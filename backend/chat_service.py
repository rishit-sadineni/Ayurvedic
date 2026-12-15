"""Unified conversational chatbot + tool-calling service for normal questions and Topic 2 symptom triage.

Uses `AgyLLMService.invoke_persistent(...)` so all turns share a single warm `agy` stream-json
process & conversation session (~2-4s/turn, zero new session spawned per message).
"""

from __future__ import annotations

import json
import re
import time
import uuid
from typing import Any

from .agents.a1_input_processing import _tokenize_symptoms, _validate_image
from .agents.a4_a5_adapters import A4AdapterResult, run_a5_adapter
from .agents.a6_symptom_plant_mapping import A6SymptomPlantMapper
from .agents.external_a4 import (
    DEFAULT_VERIFICATION_STATUS,
    _contains_telugu_script,
    load_topic2_taxonomy,
    retrieve_topic2_references,
)
from .llm.agy_service import DEFAULT_AGY_EFFORT, DEFAULT_AGY_MODEL, AgyLLMService
from .logging_system.logger import log_application_event

_JSON_BLOCK_RE = re.compile(r"```(?:json)?\s*(\{.*?\})\s*```", re.DOTALL)


def _extract_json_or_none(text: str) -> dict[str, Any] | None:
    stripped = text.strip()
    if stripped.startswith("{"):
        try:
            obj = json.loads(stripped)
            if isinstance(obj, dict):
                return obj
        except json.JSONDecodeError:
            pass
    m = _JSON_BLOCK_RE.search(stripped)
    if m:
        try:
            obj = json.loads(m.group(1))
            if isinstance(obj, dict):
                return obj
        except json.JSONDecodeError:
            pass
    start = stripped.find("{")
    end = stripped.rfind("}")
    if start != -1 and end > start:
        try:
            obj = json.loads(stripped[start : end + 1])
            if isinstance(obj, dict):
                return obj
        except json.JSONDecodeError:
            pass
    return None


class UnifiedChatService:
    """Single-session conversational assistant routing general questions and Topic 2 symptom tools."""

    def __init__(
        self,
        llm_service: AgyLLMService | None = None,
        db_path: str | None = None,
    ) -> None:
        self.llm_service = llm_service or AgyLLMService()
        self.a6 = A6SymptomPlantMapper(db_path=db_path)

    def handle_turn(
        self,
        *,
        message: str | None = None,
        plant_image_bytes: bytes | None = None,
        plant_filename: str | None = None,
        plant_content_type: str | None = None,
        skin_image_bytes: bytes | None = None,
        skin_filename: str | None = None,
        skin_content_type: str | None = None,
        session_id: str = "default",
        use_real_llm: bool = True,
        model: str | None = None,
        effort: str | None = None,
    ) -> dict[str, Any]:
        t_start = time.perf_counter()
        request_id = f"chat_{uuid.uuid4().hex[:12]}"
        text = (message or "").strip()

        plant_meta = None
        skin_meta = None
        if plant_image_bytes is not None:
            plant_meta, err = _validate_image(plant_image_bytes, plant_filename or "plant.png", plant_content_type, "Plant image")
            if err:
                raise ValueError(err)
        if skin_image_bytes is not None:
            skin_meta, err = _validate_image(skin_image_bytes, skin_filename or "skin.png", skin_content_type, "Skin image")
            if err:
                raise ValueError(err)
        if not text and plant_meta is None and skin_meta is None:
            raise ValueError("Please enter a message or attach a leaf/skin image.")

        tool_calls: list[dict[str, Any]] = []
        a5_out = None
        if plant_meta is not None:
            t5 = time.perf_counter()
            a5_out = run_a5_adapter(
                {"plant_image_meta": plant_meta.model_dump()},
                fabricate_demo_scores=not use_real_llm,
            )
            tool_calls.append({
                "id": f"call_{uuid.uuid4().hex[:8]}",
                "name": "a5_plant_lookup",
                "status": "done",
                "execution_mode": a5_out.execution_mode,
                "duration_ms": round((time.perf_counter() - t5) * 1000.0, 2),
                "arguments": {"filename": plant_meta.filename},
                "result": {
                    "predicted_botanical_name": a5_out.predicted_botanical_name,
                    "predicted_common_name": a5_out.predicted_common_name,
                    "leaf_details": a5_out.leaf_details,
                },
            })

        if not use_real_llm:
            reply = (
                f"Demo echo for '{text}'. Enable Real AGY LLM for live single-session chat and Topic 2 symptom analysis."
                if text
                else "Received image attachment in offline demo mode."
            )
            return {
                "request_id": request_id,
                "session_id": session_id,
                "conversation_id": None,
                "execution_mode": "MOCK_AGENT",
                "model": "offline_demo",
                "intent": "general_chat",
                "reply": reply,
                "tool_calls": tool_calls,
                "duration_ms": round((time.perf_counter() - t_start) * 1000.0, 2),
                "usage": {},
            }

        tokens = _tokenize_symptoms(text) if text else []
        refs = retrieve_topic2_references(text, tokens, limit=3) if text else []
        taxonomy = load_topic2_taxonomy()
        chosen_model = model or DEFAULT_AGY_MODEL
        chosen_effort = effort or DEFAULT_AGY_EFFORT

        turn_payload: dict[str, Any] = {
            "user_message": text,
            "has_plant_image": plant_meta is not None,
            "plant_lookup": (
                {
                    "botanical_name": a5_out.predicted_botanical_name,
                    "common_name": a5_out.predicted_common_name,
                    "uses": (a5_out.leaf_details or {}).get("medicinal_uses"),
                }
                if a5_out
                else None
            ),
            "has_skin_image": skin_meta is not None,
            "skin_filename": skin_meta.filename if skin_meta else None,
        }
        if refs:
            turn_payload["topic2_dataset_hints"] = [
                {
                    "record_id": r["record_id"],
                    "symptoms": r["symptom_names"],
                    "category": r["condition_category"],
                    "urgency": r["urgency_level"],
                }
                for r in refs
            ]

        prompt = (
            "You are a fast, helpful Ayurvedic & General Assistant running inside one continuous chat session. "
            "Do NOT run workspace shell/file tools.\n"
            "Return ONLY a single compact JSON object (no extra prose outside JSON):\n"
            "- If user asks a normal/general question, greeting, math (e.g. '1+1'), follow-up, or general plant question with NO active symptoms reported:\n"
            '  {"intent":"general_chat","reply":"<direct, concise, helpful natural answer>"}\n'
            "- If user describes physical/health symptoms (English or Telugu Unicode/transliteration) OR attaches a skin/plant check needing symptom triage:\n"
            '  {"intent":"symptom_triage","reply":"<concise 2-4 sentence triage answer with non-diagnosis reminder>",'
            '"symptom_analysis":{"language":"en|te|te-en","normalized_text":"<English>",'
            '"identified_symptoms":["<lowercase english symptom>"],"confidence_scores":{"<symptom>":0.9},'
            '"body_location":["..."],"duration":"unspecified","onset":"unspecified","severity":"unspecified","frequency":"unspecified",'
            '"associated_symptoms":[],"condition_category":"<1 of: ' + ", ".join(taxonomy["categories"]) + '>",'
            '"possible_conditions":["..."],"urgency_level":"Emergency|Urgent|Observation|Routine|Self-Care / Routine",'
            '"warning_signs":["..."],"uncertainty_notes":["..."]}}\n\n'
            f"USER TURN:\n{json.dumps(turn_payload, ensure_ascii=False)}"
        )

        res = self.llm_service.invoke_persistent(
            prompt,
            session_key=session_id,
            model=chosen_model,
            effort=chosen_effort,
            request_id=request_id,
            agent_name="UnifiedChat_AGY",
        )

        parsed = _extract_json_or_none(res.response)
        intent = "general_chat"
        reply = res.response.strip()

        if parsed:
            intent = str(parsed.get("intent") or "general_chat")
            if parsed.get("reply"):
                reply = str(parsed["reply"]).strip()
            sym = parsed.get("symptom_analysis")
            if isinstance(sym, dict) and (intent == "symptom_triage" or sym.get("identified_symptoms")):
                intent = "symptom_triage"
                identified = [str(s).strip().lower() for s in (sym.get("identified_symptoms") or []) if str(s).strip()]
                raw_scores = sym.get("confidence_scores") or {}
                scores = {}
                if isinstance(raw_scores, dict):
                    for k, v in raw_scores.items():
                        try:
                            scores[str(k).lower()] = round(max(0.0, min(1.0, float(v))), 3)
                        except (TypeError, ValueError):
                            pass
                for s in identified:
                    scores.setdefault(s, 0.85)

                category = str(sym.get("condition_category") or "Dermatology")
                if category not in taxonomy["categories"]:
                    category = "Dermatology" if skin_meta is not None else "Infectious Disease / General Medicine"
                urgency = str(sym.get("urgency_level") or "Routine")
                if urgency not in taxonomy["urgencies"]:
                    urgency = "Routine"

                a4_data = {
                    "original_user_input": text or (skin_meta.filename if skin_meta else ""),
                    "language": str(sym.get("language") or ("te" if _contains_telugu_script(text) else "en")),
                    "normalized_text": str(sym.get("normalized_text") or text),
                    "identified_symptoms": identified,
                    "confidence_scores": scores,
                    "body_location": [str(x) for x in (sym.get("body_location") or ["unspecified"])],
                    "duration": str(sym.get("duration") or "unspecified"),
                    "onset": str(sym.get("onset") or "unspecified"),
                    "severity": str(sym.get("severity") or "unspecified"),
                    "frequency": str(sym.get("frequency") or "unspecified"),
                    "associated_symptoms": [str(x) for x in (sym.get("associated_symptoms") or [])],
                    "condition_category": category,
                    "possible_conditions": [str(x) for x in (sym.get("possible_conditions") or [])],
                    "urgency_level": urgency,
                    "warning_signs": [str(x) for x in (sym.get("warning_signs") or [])],
                    "uncertainty_notes": [str(x) for x in (sym.get("uncertainty_notes") or [])],
                    "matched_dataset_records": [r["record_id"] for r in refs if r.get("record_id")],
                    "verification_status": DEFAULT_VERIFICATION_STATUS,
                }
                tool_calls.append({
                    "id": f"call_{uuid.uuid4().hex[:8]}",
                    "name": "topic2_symptom_analyzer",
                    "status": "done",
                    "execution_mode": "REAL_MODEL",
                    "duration_ms": res.duration_ms,
                    "arguments": {"text": text or "(image)", "language_hint": "te" if _contains_telugu_script(text) else "auto"},
                    "result": a4_data,
                })

                # Tool 2: Local Dataset 4 symptom-plant mapping lookup (<2ms)
                t6 = time.perf_counter()
                a4_obj = A4AdapterResult(
                    execution_mode="REAL_MODEL",
                    is_mock=False,
                    real_model_available=True,
                    adapter_source="external_a4_agy_topic2",
                    missing_files=[],
                    identified_symptoms=identified,
                    confidence_scores=scores,
                )
                a6_out = self.a6.map_records(a4_result=a4_obj, a5_result=a5_out)
                tool_calls.append({
                    "id": f"call_{uuid.uuid4().hex[:8]}",
                    "name": "ayurvedic_knowledge_lookup",
                    "status": "done",
                    "execution_mode": a6_out.execution_mode,
                    "duration_ms": round((time.perf_counter() - t6) * 1000.0, 2),
                    "arguments": {"symptoms": identified, "plants": a6_out.queried_plants},
                    "result": {
                        "matched_count": len(a6_out.matched_records),
                        "matched_records": [r.model_dump() for r in a6_out.matched_records],
                        "safety_notices": a6_out.safety_notices,
                    },
                })

        total_ms = round((time.perf_counter() - t_start) * 1000.0, 2)
        log_application_event({
            "request_id": request_id,
            "agent_name": "UnifiedChat",
            "event": "CHAT_TURN",
            "session_id": session_id,
            "conversation_id": res.conversation_id,
            "intent": intent,
            "tool_count": len(tool_calls),
            "duration_ms": total_ms,
        })
        return {
            "request_id": request_id,
            "session_id": session_id,
            "conversation_id": res.conversation_id,
            "execution_mode": "REAL_MODEL",
            "model": res.model or chosen_model,
            "intent": intent,
            "reply": reply,
            "tool_calls": tool_calls,
            "duration_ms": total_ms,
            "usage": res.usage,
        }
