"""4-Model Cooperative Multi-Agent Blackboard & Message Bus (Topics 1, 2, 3, and 4).

Coordinates:
- Topic 1 (`Topic1_PlantVision`): BioCLIP 2.5 Huge / species_catalog (`external_a5.py`)
- Topic 2 (`Topic2_SymptomLLM`): Multilingual English + Telugu Symptom Triage via `agy` CLI
- Topic 3 (`Topic3_SkinVision`): Fine-tuned DenseNet201 Skin Classifier (`skin_vision.py`)
- Topic 4 (`Topic4_AyurvedicKB`): 391-species + curated Ayurvedic Knowledge Base (`ayurvedic_kb.py`)

All 4 agents post findings, uncertainties, and safety alerts onto a shared `CaseBlackboard`,
communicate across phases before synthesis, and strictly report "unknown / I don't know" whenever
a model lacks confidence, base weights are missing, or a monograph is unverified.
"""

from __future__ import annotations

import json
import re
import time
import uuid
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from typing import Any

from .agents.a1_input_processing import _tokenize_symptoms, _validate_image
from .agents.a4_a5_adapters import A4AdapterResult, A5AdapterResult
from .agents.a6_symptom_plant_mapping import A6SymptomPlantMapper
from .agents.external_a4 import (
    DEFAULT_VERIFICATION_STATUS,
    _contains_telugu_script,
    load_topic2_taxonomy,
    retrieve_topic2_references,
)
from .agents.external_a5 import identify_plant_honest
from .agents.skin_vision import run_skin_vision_model
from .knowledge.ayurvedic_kb import CURATED_MONOGRAPHS
from .llm.agy_service import DEFAULT_AGY_EFFORT, DEFAULT_AGY_MODEL, AgyLLMService

_JSON_BLOCK_RE = re.compile(r"```(?:json)?\s*(\{.*?\})\s*```", re.DOTALL)

_DOMAIN_TRIGGER_TERMS = {
    "symptom", "pain", "itch", "itching", "rash", "red", "redness", "fever", "cough", "cold",
    "headache", "skin", "acne", "eczema", "psoriasis", "vitiligo", "hives", "urticaria", "tinea",
    "fungal", "herpes", "bite", "swelling", "burn", "burning", "blister", "scale", "scaly",
    "nausea", "vomit", "diarrhea", "constipation", "fatigue", "dizzy", "throat", "stomach",
    "chest", "breath", "allergy", "plant", "leaf", "herb", "ayurved", "neem", "tulsi", "turmeric",
    "ashwagandha", "haritaki", "amla", "aloe", "brahmi", "guduchi", "moringa", "ginger", "pepper",
    "datura", "calotropis", "castor", "vepa", "pasupu", "dosage", "remedy", "medicine", "treatment",
}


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
    s = stripped.find("{")
    e = stripped.rfind("}")
    if s != -1 and e > s:
        try:
            obj = json.loads(stripped[s : e + 1])
            if isinstance(obj, dict):
                return obj
        except json.JSONDecodeError:
            pass
    return None


@dataclass
class AgentMessage:
    from_agent: str
    to_agent: str
    message_type: str
    content: str
    timestamp_ms: float


@dataclass
class CaseBlackboard:
    request_id: str
    user_message: str
    has_plant_image: bool
    has_skin_image: bool
    t0: float = field(default_factory=time.perf_counter)
    plant_finding: dict[str, Any] | None = None
    skin_finding: dict[str, Any] | None = None
    symptom_finding: dict[str, Any] | None = None
    kb_finding: dict[str, Any] | None = None
    messages: list[AgentMessage] = field(default_factory=list)
    safety_alerts: list[str] = field(default_factory=list)
    unknown_gaps: list[str] = field(default_factory=list)

    def post(self, from_agent: str, to_agent: str, message_type: str, content: str) -> None:
        self.messages.append(
            AgentMessage(
                from_agent=from_agent,
                to_agent=to_agent,
                message_type=message_type,
                content=content,
                timestamp_ms=round((time.perf_counter() - self.t0) * 1000.0, 2),
            )
        )


def _needs_4agent_pipeline(text: str, has_plant: bool, has_skin: bool) -> bool:
    if has_plant or has_skin:
        return True
    if not text:
        return False
    if _contains_telugu_script(text):
        return True
    low = text.lower()
    for term in _DOMAIN_TRIGGER_TERMS:
        if term in low:
            return True
    for sci, mono in CURATED_MONOGRAPHS.items():
        if sci.lower() in low or mono["ayurvedic_name"].lower() in low:
            return True
    return False


class CoordinatedAgentPipeline:
    """Runs fast single-session general chat OR full 4-model cooperative agent coordination."""

    def __init__(self, llm_service: AgyLLMService | None = None, db_path: str | None = None) -> None:
        self.llm_service = llm_service or AgyLLMService()
        self.a6 = A6SymptomPlantMapper(db_path=db_path)

    def run_turn(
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

        chosen_model = model or DEFAULT_AGY_MODEL
        chosen_effort = effort or DEFAULT_AGY_EFFORT

        # Fast conversational path for general chat ("1+1", greetings, follow-ups, meta-questions)
        if not _needs_4agent_pipeline(text, plant_meta is not None, skin_meta is not None):
            if not use_real_llm:
                return {
                    "request_id": request_id,
                    "session_id": session_id,
                    "conversation_id": None,
                    "execution_mode": "MOCK_AGENT",
                    "model": "offline_demo",
                    "intent": "general_chat",
                    "reply": f"Offline demo mode: enable Real AGY to answer '{text}'.",
                    "tool_calls": [],
                    "agent_messages": [],
                    "duration_ms": round((time.perf_counter() - t_start) * 1000.0, 2),
                    "usage": {},
                }

            prompt = (
                "You are an honest conversational AI assistant in one persistent chat session. "
                "Do NOT run workspace tools. Answer the user concisely and directly. "
                "If you do not know something, explicitly say you do not know rather than guessing.\n\n"
                f"User: {text}"
            )
            res = self.llm_service.invoke_persistent(
                prompt,
                session_key=session_id,
                model=chosen_model,
                effort=chosen_effort,
                request_id=request_id,
                agent_name="Coordinator_GeneralChat",
            )
            parsed = _extract_json_or_none(res.response)
            reply_txt = str(parsed.get("reply")).strip() if (parsed and parsed.get("reply")) else res.response.strip()
            return {
                "request_id": request_id,
                "session_id": session_id,
                "conversation_id": res.conversation_id,
                "execution_mode": "REAL_MODEL",
                "model": res.model or chosen_model,
                "intent": "general_chat",
                "reply": reply_txt,
                "tool_calls": [],
                "agent_messages": [],
                "duration_ms": round((time.perf_counter() - t_start) * 1000.0, 2),
                "usage": res.usage,
            }

        # =====================================================================
        # FULL 4-MODEL INTER-AGENT COOPERATION PIPELINE
        # =====================================================================
        bb = CaseBlackboard(
            request_id=request_id,
            user_message=text,
            has_plant_image=plant_meta is not None,
            has_skin_image=skin_meta is not None,
        )
        tool_calls: list[dict[str, Any]] = []

        # --- PHASE 1: Topic 1 (Plant Vision) & Topic 3 (Skin Vision) run in parallel ---
        def _run_topic1() -> tuple[dict[str, Any] | None, float]:
            if plant_meta is None:
                return None, 0.0
            ts = time.perf_counter()
            out = identify_plant_honest(
                {"plant_image_meta": plant_meta.model_dump()},
                image_bytes=plant_image_bytes,
            )
            return out, round((time.perf_counter() - ts) * 1000.0, 2)

        def _run_topic3() -> tuple[dict[str, Any] | None, float]:
            if skin_meta is None:
                return None, 0.0
            ts = time.perf_counter()
            out = run_skin_vision_model(skin_image_bytes, filename=skin_meta.filename, top_k=3)  # type: ignore[arg-type]
            return out, round((time.perf_counter() - ts) * 1000.0, 2)

        with ThreadPoolExecutor(max_workers=2) as pool:
            f1 = pool.submit(_run_topic1)
            f3 = pool.submit(_run_topic3)
            t1_res, t1_ms = f1.result()
            t3_res, t3_ms = f3.result()

        out_of_domain_rejections: list[str] = []
        if t1_res is not None:
            bb.plant_finding = t1_res
            is_rejected = t1_res.get("domain_valid") is False
            tool_calls.append({
                "id": f"call_{uuid.uuid4().hex[:8]}",
                "name": "topic1_plant_identifier",
                "status": "error" if is_rejected else ("done" if t1_res.get("predicted_botanical_name") else "unknown"),
                "execution_mode": t1_res.get("execution_mode", "UNKNOWN"),
                "duration_ms": t1_ms,
                "arguments": {"filename": plant_meta.filename if plant_meta else ""},
                "result": t1_res,
            })
            if is_rejected:
                msg = f"Image '{plant_meta.filename if plant_meta else ''}' is NOT a leaf or plant photo ({t1_res.get('domain_issue')})."
                out_of_domain_rejections.append(msg)
                bb.unknown_gaps.append("Uploaded image is not a plant leaf or visible skin condition (looks like a screenshot/UI/graphic).")
                bb.post("Topic1_PlantVision", "Topic2_SymptomLLM & Topic3_SkinVision & Topic4_AyurvedicKB", "OUT_OF_DOMAIN", msg)
            elif t1_res.get("predicted_botanical_name"):
                bb.post(
                    "Topic1_PlantVision",
                    "Topic2_SymptomLLM & Topic4_AyurvedicKB",
                    "FINDING",
                    f"Identified plant {t1_res['predicted_botanical_name']} ({t1_res.get('predicted_common_name')}) "
                    f"[{t1_res.get('execution_mode')}, conf={t1_res.get('confidence_score')}].",
                )
            else:
                bb.unknown_gaps.append(str(t1_res.get("notes") or "Plant photo could not be identified."))
                bb.post(
                    "Topic1_PlantVision",
                    "Topic2_SymptomLLM & Topic4_AyurvedicKB & Coordinator",
                    "UNKNOWN_GAP",
                    str(t1_res.get("notes")),
                )
        else:
            bb.post(
                "Topic1_PlantVision",
                "Topic2_SymptomLLM & Topic4_AyurvedicKB",
                "HANDOFF",
                "No leaf image attached; standing by for plant names detected in user text by Topic2.",
            )

        if t3_res is not None:
            bb.skin_finding = t3_res
            is_skin_rejected = t3_res.get("domain_valid") is False
            tool_calls.append({
                "id": f"call_{uuid.uuid4().hex[:8]}",
                "name": "topic3_skin_vision",
                "status": "done" if t3_res.get("available") else "error",
                "execution_mode": t3_res.get("execution_mode", "UNKNOWN"),
                "duration_ms": t3_ms,
                "arguments": {"filename": skin_meta.filename if skin_meta else "", "top_k": 3},
                "result": t3_res,
            })
            if is_skin_rejected:
                msg = f"Image '{skin_meta.filename if skin_meta else ''}' is NOT a visible skin condition ({t3_res.get('domain_issue')})."
                out_of_domain_rejections.append(msg)
                bb.unknown_gaps.append("Uploaded image is not a visible skin condition (looks like a screenshot/UI/graphic).")
                bb.post("Topic3_SkinVision", "Topic1_PlantVision & Topic2_SymptomLLM & Topic4_AyurvedicKB", "OUT_OF_DOMAIN", msg)
            elif t3_res.get("available"):
                top_p = t3_res.get("top_prediction")
                top_c = t3_res.get("top_confidence", 0.0)
                qs = t3_res.get("clarifying_symptom_questions") or []
                bb.post(
                    "Topic3_SkinVision",
                    "Topic2_SymptomLLM & Topic4_AyurvedicKB",
                    "VISION_HYPOTHESIS",
                    f"DenseNet201 top match: {top_p} (conf={top_c}, group={t3_res.get('clinical_group')}). "
                    + (f"Low visual confidence — ask Topic2 to verify: {' | '.join(qs)}" if qs else "Moderate-to-high visual match."),
                )
                if top_c < 0.55:
                    bb.unknown_gaps.append(
                        f"Skin image top prediction ({top_p}) has low visual confidence ({top_c}); differential requires symptom text."
                    )
        else:
            bb.post(
                "Topic3_SkinVision",
                "Topic2_SymptomLLM & Topic4_AyurvedicKB",
                "HANDOFF",
                "No skin lesion photo attached; deferring dermatology clues to Topic2 symptom analysis.",
            )

        # Check if user explicitly named any curated plant in text when Topic 1 wasn't attached
        mentioned_plants: list[str] = []
        low_text = text.lower()
        for sci, mono in CURATED_MONOGRAPHS.items():
            if sci.lower() in low_text or mono["ayurvedic_name"].lower() in low_text:
                mentioned_plants.append(sci)
        for common_kw, sci in [
            ("neem", "Azadirachta indica"),
            ("vepa", "Azadirachta indica"),
            ("turmeric", "Curcuma longa"),
            ("pasupu", "Curcuma longa"),
            ("tulsi", "Ocimum tenuiflorum"),
            ("tulasi", "Ocimum tenuiflorum"),
            ("aloe", "Aloe vera"),
            ("kalabanda", "Aloe vera"),
            ("ginger", "Zingiber officinale"),
            ("ashwagandha", "Withania somnifera"),
            ("amla", "Phyllanthus emblica"),
            ("moringa", "Moringa oleifera"),
            ("guduchi", "Tinospora cordifolia"),
            ("haritaki", "Terminalia chebula"),
            ("brahmi", "Bacopa monnieri"),
            ("camphor", "Cinnamomum camphora"),
            ("datura", "Datura metel"),
            ("castor", "Ricinus communis"),
        ]:
            if common_kw in low_text and sci not in mentioned_plants:
                mentioned_plants.append(sci)

        # --- PHASE 2: Topic 2 Symptom Agent reads Topic 1 + Topic 3 blackboard messages ---
        tokens = _tokenize_symptoms(text) if text else []
        refs = retrieve_topic2_references(text, tokens, limit=3) if text else []
        taxonomy = load_topic2_taxonomy()

        t2_ms = 0.0
        usage: dict[str, Any] = {}
        conv_id: str | None = None

        # Short-circuit unnecessary LLM symptom extraction if ONLY an out-of-domain screenshot was sent with no real symptoms
        _generic_words = {
            "what", "this", "that", "disease", "condition", "problem", "issue",
            "image", "photo", "picture", "screenshot", "leaf", "skin", "plant",
            "check", "tell", "about", "help", "identify", "please", "whats",
        }
        actionable_tokens = [w for w in tokens if w.lower() not in _generic_words]
        only_rejected_media = (
            bool(out_of_domain_rejections)
            and (t1_res is None or t1_res.get("domain_valid") is False)
            and (t3_res is None or t3_res.get("domain_valid") is False)
            and not actionable_tokens
            and not mentioned_plants
        )

        if use_real_llm and not only_rejected_media:
            ts2 = time.perf_counter()
            t2_context = {
                "user_text": text,
                "topic1_plant_message": bb.plant_finding,
                "topic3_skin_vision_message": bb.skin_finding,
                "topic2_dataset_hints": [
                    {
                        "record_id": r["record_id"],
                        "symptoms": r["symptom_names"],
                        "category": r["condition_category"],
                        "urgency": r["urgency_level"],
                    }
                    for r in refs
                ],
                "valid_categories": taxonomy["categories"],
                "valid_urgencies": taxonomy["urgencies"],
            }
            t2_prompt = (
                "You are Topic2_SymptomLLM cooperating on a shared blackboard with Topic1_PlantVision and Topic3_SkinVision. "
                "Read the upstream vision findings below and analyze the user's English or Telugu input.\n"
                "Rules:\n"
                "- NEVER guess or invent facts. If a detail (onset, duration, plant identity, diagnosis) is missing or uncertain, state 'unspecified' or explain the uncertainty.\n"
                "- Return ONLY JSON matching:\n"
                '{"language":"en|te|te-en","normalized_text":"...","identified_symptoms":["..."],'
                '"confidence_scores":{"symptom":0.9},"body_location":["..."],"duration":"unspecified",'
                '"onset":"unspecified","severity":"unspecified","frequency":"unspecified","associated_symptoms":[],'
                '"condition_category":"<1 of valid_categories>","possible_conditions":["..."],'
                '"urgency_level":"Emergency|Urgent|Observation|Routine|Self-Care / Routine",'
                '"warning_signs":["..."],"uncertainty_notes":["..."],"mentioned_plants":["..."],'
                '"message_to_topic4":"<1 sentence request for Topic4 Ayurvedic KB>"}\n\n'
                f"BLACKBOARD:\n{json.dumps(t2_context, ensure_ascii=False)}"
            )
            res2 = self.llm_service.invoke_persistent(
                t2_prompt,
                session_key=session_id,
                model=chosen_model,
                effort=chosen_effort,
                request_id=request_id,
                agent_name="Topic2_SymptomLLM",
            )
            t2_ms = round((time.perf_counter() - ts2) * 1000.0, 2)
            conv_id = res2.conversation_id
            usage = dict(res2.usage or {})
            parsed2 = _extract_json_or_none(res2.response) or {}
        else:
            parsed2 = {
                "language": "te" if _contains_telugu_script(text) else "en",
                "normalized_text": text,
                "identified_symptoms": tokens[:5],
                "confidence_scores": {},
                "condition_category": "Dermatology" if skin_meta else "Infectious Disease / General Medicine",
                "possible_conditions": [t3_res["top_prediction"]] if (t3_res and t3_res.get("top_prediction")) else [],
                "urgency_level": "Routine",
                "warning_signs": [],
                "uncertainty_notes": (
                    ["Uploaded image was rejected as non-leaf / non-skin (screenshot or UI graphic)."]
                    if only_rejected_media
                    else ["Offline demo mode: Real AGY CLI disabled."]
                ),
                "mentioned_plants": mentioned_plants,
                "message_to_topic4": (
                    "Image is out-of-domain (not a leaf or skin condition); skip plant/condition mapping."
                    if only_rejected_media
                    else "Look up matched plants and safety warnings."
                ),
            }

        identified = [str(s).strip().lower() for s in (parsed2.get("identified_symptoms") or []) if str(s).strip()]
        if not identified and t3_res and t3_res.get("available"):
            identified = ["visible skin lesion"]
        scores = {}
        if isinstance(parsed2.get("confidence_scores"), dict):
            for k, v in parsed2["confidence_scores"].items():
                try:
                    scores[str(k).lower()] = round(max(0.0, min(1.0, float(v))), 3)
                except (TypeError, ValueError):
                    pass

        for mp in (parsed2.get("mentioned_plants") or []):
            s_mp = str(mp).strip()
            if s_mp and s_mp not in mentioned_plants:
                mentioned_plants.append(s_mp)

        category = str(parsed2.get("condition_category") or "")
        if category not in taxonomy["categories"]:
            category = "Dermatology" if skin_meta else "Infectious Disease / General Medicine"
        urgency = str(parsed2.get("urgency_level") or "Routine")
        if urgency not in taxonomy["urgencies"]:
            urgency = "Routine"

        t2_data = {
            "original_user_input": text or (skin_meta.filename if skin_meta else ""),
            "language": str(parsed2.get("language") or ("te" if _contains_telugu_script(text) else "en")),
            "normalized_text": str(parsed2.get("normalized_text") or text),
            "identified_symptoms": identified,
            "confidence_scores": scores,
            "body_location": [str(x) for x in (parsed2.get("body_location") or ["unspecified"])],
            "duration": str(parsed2.get("duration") or "unspecified"),
            "onset": str(parsed2.get("onset") or "unspecified"),
            "severity": str(parsed2.get("severity") or "unspecified"),
            "frequency": str(parsed2.get("frequency") or "unspecified"),
            "associated_symptoms": [str(x) for x in (parsed2.get("associated_symptoms") or [])],
            "condition_category": category,
            "possible_conditions": [str(x) for x in (parsed2.get("possible_conditions") or [])],
            "urgency_level": urgency,
            "warning_signs": [str(x) for x in (parsed2.get("warning_signs") or [])],
            "uncertainty_notes": [str(x) for x in (parsed2.get("uncertainty_notes") or [])],
            "matched_dataset_records": [r["record_id"] for r in refs if r.get("record_id")],
            "verification_status": DEFAULT_VERIFICATION_STATUS,
        }
        bb.symptom_finding = t2_data
        tool_calls.append({
            "id": f"call_{uuid.uuid4().hex[:8]}",
            "name": "topic2_symptom_analyzer",
            "status": "done",
            "execution_mode": "REAL_MODEL" if use_real_llm else "MOCK_AGENT",
            "duration_ms": t2_ms,
            "arguments": {"text": text or "(image)", "had_skin_context": t3_res is not None, "had_plant_context": t1_res is not None},
            "result": t2_data,
        })
        vision_ack = []
        if t1_res and t1_res.get("predicted_botanical_name"):
            vision_ack.append(f"plant={t1_res['predicted_botanical_name']}")
        if t3_res and t3_res.get("top_prediction"):
            vision_ack.append(f"skin={t3_res['top_prediction']} ({t3_res.get('top_confidence')})")
        ack_prefix = f"Reviewed upstream vision ({', '.join(vision_ack)}). " if vision_ack else ""
        bb.post(
            "Topic2_SymptomLLM",
            "Topic1_PlantVision & Topic3_SkinVision & Topic4_AyurvedicKB & Coordinator",
            "TRIAGE_AND_QUERY",
            ack_prefix + str(parsed2.get("message_to_topic4") or f"Symptoms={identified}, urgency={urgency}, category={category}."),
        )

        # --- PHASE 3: Topic 4 Knowledge Base checks ALL 3 upstream agents ---
        ts4 = time.perf_counter()
        a4_obj = A4AdapterResult(
            execution_mode="REAL_MODEL" if use_real_llm else "MOCK_AGENT",
            is_mock=not use_real_llm,
            real_model_available=use_real_llm,
            adapter_source="external_a4_agy_topic2",
            missing_files=[],
            identified_symptoms=identified,
            confidence_scores=scores,
            possible_conditions=t2_data["possible_conditions"],
        )
        plant_query_names: list[str] = []
        if t1_res and t1_res.get("predicted_botanical_name"):
            plant_query_names.append(t1_res["predicted_botanical_name"])
        for mp in mentioned_plants:
            if mp not in plant_query_names:
                plant_query_names.append(mp)

        a5_obj = (
            A5AdapterResult(
                predicted_botanical_name=plant_query_names[0] if plant_query_names else None,
                predicted_common_name=(t1_res or {}).get("predicted_common_name"),
            )
            if plant_query_names
            else None
        )
        skin_cond_names = [
            p.get("condition_name", "")
            for p in ((t3_res or {}).get("differential_predictions") or [])
            if p.get("condition_name")
        ]
        a6_out = self.a6.map_records(
            a4_result=a4_obj,
            a5_result=a5_obj,
            skin_conditions=skin_cond_names,
            use_topic4_kb=True,
        )
        t4_ms = round((time.perf_counter() - ts4) * 1000.0, 2)

        # Cross-agent safety / toxicity / urgency check
        if urgency in {"Emergency", "Urgent"}:
            msg = f"URGENT SAFETY BLOCK ({urgency}): Red-flag symptoms present; prioritize immediate physician/emergency care over herbal home remedies."
            bb.safety_alerts.append(msg)
            bb.post("Topic4_AyurvedicKB", "Coordinator & Topic2_SymptomLLM", "SAFETY_BLOCK", msg)

        for rec in a6_out.topic4_records:
            if "TOXIC" in str(rec.get("safety_warnings", "")).upper() or "POISON" in str(rec.get("safety_warnings", "")).upper():
                msg = f"TOXICITY ALERT ({rec['scientific_name']} / {rec.get('telugu_name')}): {rec['safety_warnings']}"
                bb.safety_alerts.append(msg)
                bb.post("Topic4_AyurvedicKB", "Coordinator", "TOXICITY_ALERT", msg)

        for gap in a6_out.knowledge_gaps:
            if gap not in bb.unknown_gaps:
                bb.unknown_gaps.append(gap)
        if a6_out.knowledge_gaps:
            bb.post("Topic4_AyurvedicKB", "Coordinator", "KNOWLEDGE_GAP", " | ".join(a6_out.knowledge_gaps[:3]))

        kb_payload = {
            "execution_mode": a6_out.execution_mode,
            "queried_plants": a6_out.queried_plants,
            "queried_symptoms": a6_out.queried_symptoms,
            "queried_skin_conditions": a6_out.queried_skin_conditions,
            "topic4_records": a6_out.topic4_records,
            "safety_notices": a6_out.safety_notices,
            "source_references": a6_out.source_references,
            "knowledge_gaps": a6_out.knowledge_gaps,
        }
        bb.kb_finding = kb_payload
        tool_calls.append({
            "id": f"call_{uuid.uuid4().hex[:8]}",
            "name": "topic4_ayurvedic_kb",
            "status": "done" if a6_out.topic4_records else "empty",
            "execution_mode": a6_out.execution_mode,
            "duration_ms": t4_ms,
            "arguments": {
                "plants": a6_out.queried_plants,
                "symptoms": a6_out.queried_symptoms,
                "skin_conditions": a6_out.queried_skin_conditions,
            },
            "result": kb_payload,
        })
        bb.post(
            "Topic4_AyurvedicKB",
            "Coordinator",
            "KB_REPORT",
            f"Matched {len(a6_out.topic4_records)} Topic 4 KB record(s); {len(bb.safety_alerts)} safety alert(s); {len(bb.unknown_gaps)} unknown gap(s).",
        )

        # --- PHASE 4: Coordinator Final Consensus Synthesis (strict no-hallucination) ---
        if only_rejected_media:
            if _contains_telugu_script(text):
                reply_text = (
                    "### ఆకు లేదా చర్మ సమస్య చిత్రం కాదు (Not a Leaf or Skin Condition)\n\n"
                    "మీరు అప్‌లోడ్ చేసిన చిత్రం **మొక్క ఆకు** గానీ లేదా **చర్మ వ్యాధి ఫోటో** గానీ కాదు — ఇది స్క్రీన్‌షాట్, చాట్/UI స్క్రీన్ లేదా ఇతర గ్రాఫిక్‌లా ఉంది.\n\n"
                    "- దయచేసి స్పష్టమైన **మొక్క ఆకు ఫోటో** లేదా **చర్మ సమస్య ఫోటో** అప్‌లోడ్ చేయండి.\n"
                    "- లేదా మీ లక్షణాలను తెలుగు లేదా ఇంగ్లీషులో టైప్ చేయండి (ఉదా: జ్వరం, దద్దుర్లు, దురద).\n\n"
                    "*గమనిక: ఇది సమాచారం కోసం మాత్రమే; వైద్య నిర్ధారణ కాదు.*"
                )
            else:
                reply_text = (
                    "### Not a Leaf or Skin Disease Image\n\n"
                    "The uploaded image does **not** appear to be a plant leaf or a visible skin condition — "
                    "it looks like a digital screenshot, chat/UI screen, or unrelated graphic.\n\n"
                    "- Please upload a clear photo of a **medicinal plant leaf** (as a leaf photo) or a **visible skin lesion** (as a skin photo).\n"
                    "- You can also describe your symptoms in English or Telugu, or pick a built-in **4-agent sample case** from the `+` menu.\n\n"
                    "*Disclaimer: Informational triage support only — not a medical diagnosis.*"
                )
            bb.post(
                "Coordinator",
                "All Agents (Topic1, Topic2, Topic3, Topic4)",
                "CONSENSUS",
                "All 4 agents agreed uploaded image is out-of-domain (neither a leaf nor a skin condition); halted disease/species claims.",
            )
        elif use_real_llm:
            bb.post(
                "Coordinator",
                "All Agents (Topic1, Topic2, Topic3, Topic4)",
                "CONSENSUS",
                "Synthesizing verified findings across Topic1_PlantVision, Topic2_SymptomLLM, Topic3_SkinVision, and Topic4_AyurvedicKB.",
            )
            coord_ctx = {
                "user_text": text,
                "language": t2_data["language"],
                "topic1_plant_vision": bb.plant_finding,
                "topic3_skin_vision": bb.skin_finding,
                "topic2_symptom_triage": bb.symptom_finding,
                "topic4_ayurvedic_kb_top": [
                    {
                        "plant_id": r["plant_id"],
                        "scientific_name": r["scientific_name"],
                        "common_name": r["common_name"],
                        "ayurvedic_name": r["ayurvedic_name"],
                        "telugu_name": r["telugu_name"],
                        "sanskrit_name": r["sanskrit_name"],
                        "plant_parts_used": r["plant_parts_used"],
                        "traditional_uses": r["traditional_uses"],
                        "preparation_methods": r["preparation_methods"],
                        "administration_route": r["administration_route"],
                        "contraindications": r["contraindications"],
                        "side_effects": r["side_effects"],
                        "drug_interactions": r["drug_interactions"],
                        "safety_warnings": r["safety_warnings"],
                        "dosage_information": r["dosage_information"],
                        "source_details": r["source_details"],
                        "verification_status": r["verification_status"],
                    }
                    for r in a6_out.topic4_records[:3]
                ],
                "safety_alerts": bb.safety_alerts,
                "unknown_gaps": bb.unknown_gaps,
                "inter_agent_messages": [
                    {"from": m.from_agent, "to": m.to_agent, "type": m.message_type, "content": m.content}
                    for m in bb.messages
                ],
            }
            coord_prompt = (
                "You are the Coordinator Agent synthesizing the coordinated findings of all 4 specialist models "
                "(Topic1_PlantVision, Topic2_SymptomLLM, Topic3_SkinVision, Topic4_AyurvedicKB) in the same session.\n"
                "CRITICAL HONESTY RULES:\n"
                "1. Answer in the user's language (English or Telugu if user wrote Telugu).\n"
                "2. ONLY state facts directly present in the blackboard JSON below. NEVER invent plant species, doses, preparations, or diagnoses.\n"
                "3. If `unknown_gaps` says a model is unavailable, confidence is low, or a KB field is 'Unknown / Not verified', explicitly tell the user what you DO NOT know.\n"
                "4. If `safety_alerts` has an URGENT/EMERGENCY or TOXICITY warning, put it first and advise qualified medical care.\n"
                "5. Always include a brief non-medical-diagnosis disclaimer.\n\n"
                f"COORDINATED BLACKBOARD:\n{json.dumps(coord_ctx, ensure_ascii=False)}"
            )
            res_coord = self.llm_service.invoke_persistent(
                coord_prompt,
                session_key=session_id,
                model=chosen_model,
                effort=chosen_effort,
                request_id=request_id,
                agent_name="Coordinator_4ModelConsensus",
            )
            conv_id = res_coord.conversation_id or conv_id
            reply_text = res_coord.response.strip()
            for k, v in (res_coord.usage or {}).items():
                if isinstance(v, (int, float)):
                    usage[k] = usage.get(k, 0) + v
        else:
            bb.post(
                "Coordinator",
                "All Agents (Topic1, Topic2, Topic3, Topic4)",
                "CONSENSUS",
                f"Offline consensus across {len(tool_calls)} tools ({len(bb.safety_alerts)} safety alerts, {len(bb.unknown_gaps)} gaps).",
            )
            parts = [f"Coordinated offline run: {len(tool_calls)} agent tool(s) executed."]
            if bb.unknown_gaps:
                parts.append("Unknown / Gaps: " + "; ".join(bb.unknown_gaps))
            if bb.safety_alerts:
                parts.append("Safety: " + "; ".join(bb.safety_alerts))
            reply_text = " ".join(parts)

        # Include Inter-Agent Message Bus as a transparent DSH trace block too
        bus_payload = [
            {
                "from": m.from_agent,
                "to": m.to_agent,
                "type": m.message_type,
                "content": m.content,
                "t_ms": m.timestamp_ms,
            }
            for m in bb.messages
        ]

        return {
            "request_id": request_id,
            "session_id": session_id,
            "conversation_id": conv_id,
            "execution_mode": "REAL_MODEL" if use_real_llm else "MOCK_AGENT",
            "model": chosen_model if use_real_llm else "offline_demo",
            "intent": "coordinated_4model_triage",
            "reply": reply_text,
            "tool_calls": tool_calls,
            "agent_messages": bus_payload,
            "duration_ms": round((time.perf_counter() - t_start) * 1000.0, 2),
            "usage": usage,
        }
