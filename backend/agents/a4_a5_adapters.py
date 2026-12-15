"""Adapters connecting A4 (Symptom Identification) and A5 (Plant Identification) to real models."""

from __future__ import annotations

from typing import TYPE_CHECKING, Any

from pydantic import BaseModel, Field

from .external_a4 import A4ConfigurationError, identify_symptoms
from .external_a5 import A5ConfigurationError, identify_plant

if TYPE_CHECKING:
    from ..logging_system.execution_tracker import ExecutionTracker


class A4AdapterResult(BaseModel):
    """Output contract for A4 Symptom Identification (DenseNet201 + symptom_text_dataset)."""

    agent: str = "A4_SymptomIdentification"
    execution_mode: str = "REAL_MODEL"
    is_mock: bool = False
    real_model_available: bool = True
    adapter_source: str = "external_a4"
    missing_files: list[str] = Field(default_factory=list)
    identified_symptoms: list[str] = Field(default_factory=list)
    confidence_scores: dict[str, float] = Field(default_factory=dict)
    skin_analysis: dict[str, Any] | None = None
    symptom_text_analysis: dict[str, Any] | None = None
    skin_condition_ids: list[str] = Field(default_factory=list)
    urgency_levels: list[str] = Field(default_factory=list)
    red_flags: list[str] = Field(default_factory=list)
    candidate_categories: list[str] = Field(default_factory=list)
    notes: str = ""


class A5AdapterResult(BaseModel):
    """Output contract for A5 Plant Identification (BioCLIP 2.5 Huge + 391-species adapter)."""

    agent: str = "A5_PlantIdentification"
    execution_mode: str = "REAL_MODEL"
    is_mock: bool = False
    real_model_available: bool = True
    adapter_source: str = "external_a5"
    missing_files: list[str] = Field(default_factory=list)
    predicted_botanical_name: str | None = None
    predicted_common_name: str | None = None
    confidence_score: float | None = None
    botanical_domain_score: float | None = None
    is_uncertain: bool = False
    is_unsupported_image: bool = False
    uncertainty_note: str = ""
    inference_ms: float | None = None
    candidate_plants: list[dict[str, Any]] = Field(default_factory=list)
    leaf_details: dict[str, Any] | None = None
    bioclip_status: dict[str, Any] | None = None
    notes: str = ""


def run_a4_adapter(
    a4_payload: dict[str, Any],
    *,
    tracker: ExecutionTracker | None = None,
) -> A4AdapterResult:
    """Execute real A4 Symptom Identification (DenseNet201 ONNX + symptom_text_dataset)."""
    has_skin = bool(a4_payload.get("skin_image_bytes") or a4_payload.get("skin_image_path"))
    mode = "REAL_MODEL" if has_skin else "REAL_AGENT"

    if tracker:
        tracker.record_agent_stage(
            "A4",
            "STARTED",
            execution_mode=mode,
            summary="Starting A4 Symptom Identification",
        )
        tracker.record_agent_stage(
            "A4",
            "INPUT_RECEIVED",
            execution_mode=mode,
            summary=f"has_skin_image={has_skin}, has_text={bool(a4_payload.get('symptoms_text'))}",
        )
        tracker.record_agent_stage(
            "A4",
            "PROCESSING",
            execution_mode=mode,
            summary="Running DenseNet201 skin model and symptom_text_dataset retrieval",
        )

    try:
        raw = identify_symptoms(a4_payload)
        result = A4AdapterResult(
            execution_mode=mode,
            is_mock=False,
            real_model_available=True,
            adapter_source="external_a4 (DenseNet201 + symptom_text_dataset)",
            **raw,
        )
        if tracker:
            tracker.record_agent_stage(
                "A4",
                "COMPLETED",
                execution_mode=mode,
                output_status="REAL_MODEL_OUTPUT",
                summary=f"A4 identified {len(result.identified_symptoms)} finding(s)",
            )
            tracker.record_agent_stage(
                "A4",
                "OUTPUT_RETURNED",
                execution_mode=mode,
                output_status="REAL_MODEL_OUTPUT",
                summary="Returned A4AdapterResult",
            )
        return result
    except (A4ConfigurationError, Exception) as exc:
        if tracker:
            tracker.record_agent_stage(
                "A4",
                "FAILED",
                execution_mode=mode,
                error_message=str(exc),
                summary=f"A4 failed: {exc}",
            )
        raise


def run_a5_adapter(
    a5_payload: dict[str, Any],
    *,
    tracker: ExecutionTracker | None = None,
) -> A5AdapterResult:
    """Execute real A5 Plant Identification (BioCLIP 2.5 Huge + bioclip25_ayurvedic_391.pt)."""
    if tracker:
        tracker.record_agent_stage(
            "A5",
            "STARTED",
            execution_mode="REAL_MODEL",
            summary="Starting BioCLIP 2.5 Ayurvedic plant identification",
        )
        tracker.record_agent_stage(
            "A5",
            "INPUT_RECEIVED",
            execution_mode="REAL_MODEL",
            summary=f"filename={(a5_payload.get('plant_image_meta') or {}).get('filename')}",
        )
        tracker.record_agent_stage(
            "A5",
            "PROCESSING",
            execution_mode="REAL_MODEL",
            summary="Running BioCLIP 2.5 ViT-H/14 391-species inference",
        )

    try:
        raw = identify_plant(a5_payload)
        result = A5AdapterResult(
            execution_mode="REAL_MODEL",
            is_mock=False,
            real_model_available=True,
            adapter_source="external_a5 (BioCLIP 2.5 Huge + bioclip25_ayurvedic_391.pt)",
            **raw,
        )
        if tracker:
            tracker.record_agent_stage(
                "A5",
                "COMPLETED",
                execution_mode="REAL_MODEL",
                output_status="REAL_MODEL_OUTPUT",
                summary=(
                    f"BioCLIP predicted {result.predicted_botanical_name or 'uncertain/non-plant'} "
                    f"({result.confidence_score})"
                ),
            )
            tracker.record_agent_stage(
                "A5",
                "OUTPUT_RETURNED",
                execution_mode="REAL_MODEL",
                output_status="REAL_MODEL_OUTPUT",
                summary="Returned A5AdapterResult",
            )
        return result
    except (A5ConfigurationError, Exception) as exc:
        if tracker:
            tracker.record_agent_stage(
                "A5",
                "FAILED",
                execution_mode="REAL_MODEL",
                error_message=str(exc),
                summary=f"A5 failed: {exc}",
            )
        raise
