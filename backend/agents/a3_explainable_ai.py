"""A3 - Explainable AI Agent (PLACEHOLDER or real `agy` LLM synthesis)."""

from __future__ import annotations

import json
from typing import TYPE_CHECKING, Any

from pydantic import BaseModel, Field

from ..llm.agy_service import DEFAULT_AGY_MODEL, AgyLLMService
from .a1_input_processing import A1Output
from .a4_a5_adapters import A4AdapterResult, A5AdapterResult
from .a6_symptom_plant_mapping import A6Output

if TYPE_CHECKING:
    from ..logging_system.execution_tracker import ExecutionTracker

A3_JSON_SCHEMA: dict[str, Any] = {
    "type": "object",
    "properties": {
        "explanation_summary": {
            "type": "string",
            "description": (
                "The actual 2-4 sentence user-facing explanation summarizing the findings, "
                "which components are MOCK_AGENT or DEMO_DATABASE, and safety reminders. "
                "Do NOT write meta-commentary like 'Synthesized the findings'."
            ),
        },
        "additional_missing_information": {
            "type": "array",
            "items": {"type": "string"},
        },
    },
    "required": ["explanation_summary", "additional_missing_information"],
}


class A3Output(BaseModel):
    """Structured explanation summarizing A4, A5, and A6 outputs."""

    agent: str = "A3_ExplainableAI"
    execution_mode: str = "MOCK_AGENT"
    is_placeholder: bool = True
    llm_provider: str = "placeholder"
    selected_model: str | None = None
    agy_conversation_id: str | None = None
    demo_mode_banner: str = "DEMO MODE ONLY: Test environment explanation. Not validated medical or botanical advice."
    routing_mode: str
    explanation_summary: str
    available_confidence_scores: dict[str, Any] = Field(default_factory=dict)
    missing_information: list[str] = Field(default_factory=list)
    safety_notices: list[str] = Field(default_factory=list)
    source_references: list[str] = Field(default_factory=list)
    llm_metadata: dict[str, Any] | None = None


class A3ExplainableAI:
    """Produces transparent explanations using either placeholder rules or real `agy` LLM."""

    def explain(
        self,
        a1_output: A1Output,
        a4_result: A4AdapterResult | None,
        a5_result: A5AdapterResult | None,
        a6_output: A6Output,
        llm_service: AgyLLMService | None = None,
        model: str | None = None,
        conversation_id: str | None = None,
        tracker: ExecutionTracker | None = None,
    ) -> A3Output:
        target_mode = "REAL_MODEL" if llm_service is not None else "MOCK_AGENT"
        if tracker:
            tracker.record_agent_stage(
                "A3",
                "STARTED",
                execution_mode=target_mode,
                summary=f"Starting A3 explanation ({target_mode})",
            )
            tracker.record_agent_stage(
                "A3",
                "INPUT_RECEIVED",
                execution_mode=target_mode,
                summary=f"Received A4={a4_result is not None}, A5={a5_result is not None}, A6_matches={len(a6_output.matched_records)}",
            )

        try:
            missing: list[str] = []
            if a1_output.plant_image is None:
                missing.append("Plant image was not provided.")
            if a1_output.skin_image is None:
                missing.append("Skin image was not provided.")
            if not a1_output.symptoms_text:
                missing.append("Symptom text description was not provided.")
            if a4_result is not None and a4_result.is_mock:
                missing.append("Real A4 Symptom Identification model unavailable (MOCK_AGENT used).")
            if a5_result is not None and a5_result.is_mock:
                missing.append("Real A5 Plant Identification model unavailable (MOCK_AGENT used).")
            if not a6_output.matched_records:
                missing.append("No matching Dataset 4 demo records were found for the provided inputs.")

            confidence_scores: dict[str, Any] = {}
            if a5_result is not None and a5_result.confidence_score is not None:
                confidence_scores["a5_plant_confidence"] = {
                    "botanical_name": a5_result.predicted_botanical_name,
                    "score": a5_result.confidence_score,
                    "is_mock": a5_result.is_mock,
                }
            if a4_result is not None and a4_result.confidence_scores:
                confidence_scores["a4_symptom_confidences"] = {
                    "scores": a4_result.confidence_scores,
                    "is_mock": a4_result.is_mock,
                }

            if llm_service is not None:
                chosen_model = model or DEFAULT_AGY_MODEL
                if tracker:
                    tracker.record_agent_stage(
                        "A3",
                        "PROCESSING",
                        execution_mode="REAL_MODEL",
                        summary=f"Calling real AGY CLI ({chosen_model}) for A3 explanation synthesis",
                    )

                context_payload = {
                    "routing_mode": a1_output.routing_mode,
                    "a4_result": a4_result.model_dump() if a4_result else None,
                    "a5_result": a5_result.model_dump() if a5_result else None,
                    "a6_matched_records": [r.model_dump() for r in a6_output.matched_records],
                    "known_missing_info": missing,
                }
                prompt = (
                    "You are Agent A3 (Explainable AI Synthesizer in a DEMO TEST ENVIRONMENT) continuing one single chat session. "
                    "Do NOT read or scan any files in the workspace. Base your answer ONLY on the JSON payload below and prior turns in this chat.\n"
                    "Write `explanation_summary` as the direct 2-4 sentence user-facing explanation itself "
                    "(never meta-text like 'Synthesized the payload'). Include:\n"
                    "- The symptoms/plant identified, any real leaf details from medicinal_plant_dataset (`leaf_details`), and any matched Dataset 4 demo records (`DEMO_DATABASE`).\n"
                    "- A clear note on which upstream steps are `MOCK_AGENT` (missing ML models) vs `DEMO_DATABASE`.\n"
                    "- No fabricated plant identities, medical evidence, clinical advice, or missing confidence scores.\n\n"
                    f"PAYLOAD:\n{json.dumps(context_payload, ensure_ascii=False)}"
                )
                res = llm_service.invoke(
                    prompt,
                    json_schema=A3_JSON_SCHEMA,
                    model=chosen_model,
                    conversation_id=conversation_id,
                    request_id=tracker.request_id if tracker else None,
                    agent_name="A3_ExplainableAI",
                )
                parsed = res.structured_output if isinstance(res.structured_output, dict) else {}
                extra_missing = [
                    str(item) for item in parsed.get("additional_missing_information", []) if str(item).strip()
                ]
                for item in extra_missing:
                    if item not in missing:
                        missing.append(item)
                summary_text = str(parsed.get("explanation_summary") or res.response).strip()
                output = A3Output(
                    execution_mode="REAL_MODEL",
                    is_placeholder=False,
                    llm_provider="agy_cli_headless",
                    selected_model=res.model or chosen_model,
                    agy_conversation_id=res.conversation_id,
                    routing_mode=a1_output.routing_mode,
                    explanation_summary=summary_text,
                    available_confidence_scores=confidence_scores,
                    missing_information=missing,
                    safety_notices=a6_output.safety_notices,
                    source_references=a6_output.source_references,
                    llm_metadata={
                        "conversation_id": res.conversation_id,
                        "status": res.status,
                        "exit_code": res.exit_code,
                        "retry_count": res.retry_count,
                        "duration_seconds": res.duration_seconds,
                        "duration_ms": res.duration_ms,
                        "usage": res.usage,
                    },
                )
                if tracker:
                    tracker.record_agent_stage(
                        "A3",
                        "COMPLETED",
                        execution_mode="REAL_MODEL",
                        retry_count=res.retry_count,
                        output_status="REAL_AGY_RESPONSE",
                        summary=f"AGY ({output.selected_model}) returned {len(summary_text)} chars",
                    )
                    tracker.record_agent_stage(
                        "A3",
                        "OUTPUT_RETURNED",
                        execution_mode="REAL_MODEL",
                        retry_count=res.retry_count,
                        output_status="REAL_AGY_RESPONSE",
                        summary="Returned A3Output (REAL_MODEL)",
                    )
                return output

            if tracker:
                tracker.record_agent_stage(
                    "A3",
                    "PROCESSING",
                    execution_mode="MOCK_AGENT",
                    summary="Generating deterministic placeholder explanation (Real AGY disabled)",
                )

            parts: list[str] = [f"Executed '{a1_output.routing_mode}' demo workflow."]
            if a5_result is not None:
                parts.append(
                    f"A5 ({a5_result.execution_mode}) returned candidate plant "
                    f"'{a5_result.predicted_botanical_name}' ({a5_result.predicted_common_name})."
                )
            if a4_result is not None:
                syms = ", ".join(a4_result.identified_symptoms) or "none extracted"
                parts.append(f"A4 ({a4_result.execution_mode}) extracted symptoms: {syms}.")
            parts.append(
                f"A6 (DEMO_DATABASE) retrieved {len(a6_output.matched_records)} Dataset 4 demo record(s)."
            )

            output = A3Output(
                execution_mode="MOCK_AGENT",
                is_placeholder=True,
                llm_provider="placeholder",
                selected_model=None,
                routing_mode=a1_output.routing_mode,
                explanation_summary=" ".join(parts),
                available_confidence_scores=confidence_scores,
                missing_information=missing,
                safety_notices=a6_output.safety_notices,
                source_references=a6_output.source_references,
            )
            if tracker:
                tracker.record_agent_stage(
                    "A3",
                    "COMPLETED",
                    execution_mode="MOCK_AGENT",
                    output_status="PLACEHOLDER_OUTPUT",
                    summary="Placeholder A3 summary generated",
                )
                tracker.record_agent_stage(
                    "A3",
                    "OUTPUT_RETURNED",
                    execution_mode="MOCK_AGENT",
                    output_status="PLACEHOLDER_OUTPUT",
                    summary="Returned A3Output (MOCK_AGENT)",
                )
            return output
        except Exception as exc:
            if tracker:
                tracker.record_agent_stage(
                    "A3",
                    "FAILED",
                    execution_mode=target_mode,
                    error_message=str(exc),
                    summary=f"A3 failed: {exc}",
                )
            raise
