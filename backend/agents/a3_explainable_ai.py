"""A3 - Explainable AI Agent synthesizing grounded explanations from real A4, A5, and A6 outputs."""

from __future__ import annotations

from typing import TYPE_CHECKING, Any

from pydantic import BaseModel, Field

from ..llm.llm_service import LocalLLMService
from .a1_input_processing import A1Output
from .a4_a5_adapters import A4AdapterResult, A5AdapterResult
from .a6_symptom_plant_mapping import A6Output

if TYPE_CHECKING:
    from ..logging_system.execution_tracker import ExecutionTracker


class A3Output(BaseModel):
    """Structured explanation combining A1, A4, A5, A6, and optional external sources."""

    agent: str = "A3_ExplainableAI"
    execution_mode: str = "REAL_AGENT"
    is_placeholder: bool = False
    llm_provider: str = "none"
    selected_model: str | None = None
    llm_configured: bool = False
    llm_error: str | None = None
    routing_mode: str
    explanation_summary: str
    available_confidence_scores: dict[str, Any] = Field(default_factory=dict)
    missing_information: list[str] = Field(default_factory=list)
    safety_notices: list[str] = Field(default_factory=list)
    source_references: list[str] = Field(default_factory=list)
    external_sources: list[dict[str, str]] = Field(default_factory=list)
    llm_metadata: dict[str, Any] | None = None


def _build_factual_summary(
    a1_output: A1Output,
    a4_result: A4AdapterResult | None,
    a5_result: A5AdapterResult | None,
    a6_output: A6Output,
    external_sources: list[dict[str, str]],
) -> str:
    """Compose a clear, strictly factual explanation directly from real model and dataset outputs."""
    lines: list[str] = []

    if a5_result is not None:
        if a5_result.is_unsupported_image:
            lines.append(
                f"Could not confirm a plant specimen in the uploaded image: {a5_result.uncertainty_note}"
            )
        else:
            lines.append(
                f"Plant Identification: Best visual match is {a5_result.predicted_botanical_name} "
                f"({a5_result.predicted_common_name or 'N/A'}) at {float(a5_result.confidence_score or 0.0):.1%} confidence. "
                f"{a5_result.uncertainty_note}"
            )

    if a4_result is not None:
        if a4_result.skin_analysis:
            sa = a4_result.skin_analysis
            lines.append(
                f"Skin Condition Analysis: Top visual match is {sa['top_prediction']} "
                f"({float(sa['top_confidence']):.1%} confidence; clinical group: {sa['clinical_group']}). "
                f"{sa['uncertainty_note']}"
            )
            qs = sa.get("clarifying_symptom_questions") or []
            if qs:
                lines.append("Clarifying follow-up questions:\n- " + "\n- ".join(qs[:3]))
        if a4_result.symptom_text_analysis:
            sta = a4_result.symptom_text_analysis
            syms = ", ".join(sta.get("extracted_symptoms") or []) or "none matched"
            cats = ", ".join(sta.get("candidate_categories") or []) or "unspecified"
            urg = ", ".join(sta.get("urgency_levels") or []) or "unspecified"
            lines.append(
                f"Symptom Assessment: Extracted symptoms [{syms}]; "
                f"clinical categories [{cats}]; urgency indicators [{urg}]."
            )

    if a6_output.matched_records:
        details = []
        for r in a6_output.matched_records[:3]:
            uses = r.get("medicinal_uses") or ""
            details.append(f"{r.get('scientific_name')} ({r.get('common_name')}): {uses}")
        lines.append("Traditional Botanical References:\n- " + "\n- ".join(details))
    elif a4_result is not None or a5_result is not None or a1_output.routing_mode == "botanical_query":
        lines.append("No matching traditional botanical entries were found in the plant catalog for this query.")

    if external_sources:
        lines.append(f"Retrieved {len(external_sources)} public web reference link(s) shown in Sources below.")

    return "\n\n".join(lines).strip()


class A3ExplainableAI:
    """Produces grounded, uncertainty-aware explanations directly from real A4, A5, and A6 outputs."""

    def explain(
        self,
        a1_output: A1Output,
        a4_result: A4AdapterResult | None,
        a5_result: A5AdapterResult | None,
        a6_output: A6Output,
        llm_service: LocalLLMService | None = None,
        history_messages: list[dict[str, str]] | None = None,
        external_research_context: dict[str, Any] | None = None,
        model: str | None = None,
        conversation_id: str | None = None,
        tracker: ExecutionTracker | None = None,
    ) -> A3Output:
        service = llm_service or LocalLLMService()
        status = service.get_status()

        if tracker:
            tracker.record_agent_stage(
                "A3",
                "STARTED",
                execution_mode="REAL_AGENT",
                summary="Starting A3 grounded explanation synthesis",
            )
            tracker.record_agent_stage(
                "A3",
                "INPUT_RECEIVED",
                execution_mode="REAL_AGENT",
                summary=f"Received A4={a4_result is not None}, A5={a5_result is not None}, A6_matches={len(a6_output.matched_records)}",
            )

        try:
            missing: list[str] = []
            if a1_output.plant_image is None and a5_result is None:
                missing.append("No plant image provided.")
            if a1_output.skin_image is None and (a4_result is None or a4_result.skin_analysis is None):
                missing.append("No skin photograph provided.")
            if not a1_output.symptoms_text:
                missing.append("No written symptom description provided.")
            if a5_result is not None and a5_result.is_uncertain:
                missing.append(a5_result.uncertainty_note)
            if a4_result is not None and a4_result.skin_analysis and a4_result.skin_analysis.get("clarifying_symptom_questions"):
                missing.extend(a4_result.skin_analysis["clarifying_symptom_questions"][:2])

            confidence_scores: dict[str, Any] = {}
            if a5_result is not None and a5_result.confidence_score is not None:
                confidence_scores["a5_plant_confidence"] = {
                    "botanical_name": a5_result.predicted_botanical_name,
                    "common_name": a5_result.predicted_common_name,
                    "score": a5_result.confidence_score,
                    "botanical_domain_score": a5_result.botanical_domain_score,
                    "is_uncertain": a5_result.is_uncertain,
                    "is_unsupported_image": a5_result.is_unsupported_image,
                }
            if a4_result is not None and a4_result.confidence_scores:
                confidence_scores["a4_symptom_confidences"] = {
                    "scores": a4_result.confidence_scores,
                    "top_prediction": (a4_result.skin_analysis or {}).get("top_prediction"),
                    "top_confidence": (a4_result.skin_analysis or {}).get("top_confidence"),
                }

            external_sources: list[dict[str, str]] = []
            if external_research_context:
                for item in (external_research_context.get("search_results") or []):
                    if item.get("url"):
                        external_sources.append({
                            "title": str(item.get("title") or item["url"]),
                            "url": str(item["url"]),
                            "snippet": str(item.get("snippet") or ""),
                        })
                for page in (external_research_context.get("fetched_pages") or []):
                    if page.get("final_url"):
                        external_sources.append({
                            "title": str(page.get("title") or page["final_url"]),
                            "url": str(page["final_url"]),
                            "snippet": str(page.get("extracted_text") or "")[:300],
                        })

            if tracker:
                tracker.record_agent_stage(
                    "A3",
                    "PROCESSING",
                    execution_mode="REAL_AGENT",
                    summary="Composing grounded factual summary from real A4/A5/A6 outputs",
                )

            factual = _build_factual_summary(a1_output, a4_result, a5_result, a6_output, external_sources)
            output = A3Output(
                execution_mode="REAL_AGENT",
                is_placeholder=False,
                llm_provider=status.provider,
                selected_model=status.model,
                llm_configured=False,
                llm_error=None,
                routing_mode=a1_output.routing_mode,
                explanation_summary=factual,
                available_confidence_scores=confidence_scores,
                missing_information=missing,
                safety_notices=a6_output.safety_notices,
                source_references=a6_output.source_references,
                external_sources=external_sources,
            )
            if tracker:
                tracker.record_agent_stage(
                    "A3",
                    "COMPLETED",
                    execution_mode="REAL_AGENT",
                    output_status="FACTUAL_MODEL_SUMMARY",
                    summary="Returned grounded A3 summary",
                )
                tracker.record_agent_stage(
                    "A3",
                    "OUTPUT_RETURNED",
                    execution_mode="REAL_AGENT",
                    output_status="FACTUAL_MODEL_SUMMARY",
                    summary="Returned A3Output",
                )
            return output
        except Exception as exc:
            if tracker:
                tracker.record_agent_stage(
                    "A3",
                    "FAILED",
                    execution_mode="REAL_AGENT",
                    error_message=str(exc),
                    summary=f"A3 failed: {exc}",
                )
            raise
