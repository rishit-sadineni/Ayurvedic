"""A2 - Detail Analysis Agent with payload preparation and execution tracking."""

from __future__ import annotations

from typing import TYPE_CHECKING, Any

from pydantic import BaseModel, Field

from .a1_input_processing import A1Output

if TYPE_CHECKING:
    from ..logging_system.execution_tracker import ExecutionTracker


class A2Output(BaseModel):
    """Structured detail-analysis payloads prepared for A4 and A5 while preserving A1 inputs."""

    agent: str = "A2_DetailAnalysis"
    execution_mode: str = "REAL_AGENT"
    is_placeholder: bool = True
    routing_mode: str
    original_input_preserved: A1Output
    preprocessing_metadata: dict[str, Any] = Field(default_factory=dict)
    a4_payload: dict[str, Any] | None = None
    a5_payload: dict[str, Any] | None = None


class A2DetailAnalyzer:
    """Prepares standardized placeholder preprocessing payloads for A4 and A5."""

    def analyze(self, a1_output: A1Output, tracker: ExecutionTracker | None = None) -> A2Output:
        if tracker:
            tracker.record_agent_stage(
                "A2",
                "STARTED",
                execution_mode="REAL_AGENT",
                summary="Starting detail analysis payload preparation",
            )
            tracker.record_agent_stage(
                "A2",
                "INPUT_RECEIVED",
                execution_mode="REAL_AGENT",
                summary=f"Received A1Output routing_mode={a1_output.routing_mode}",
            )
            tracker.record_agent_stage(
                "A2",
                "PROCESSING",
                execution_mode="REAL_AGENT",
                summary="Preparing downstream A4/A5 payloads",
            )

        try:
            if not a1_output.valid:
                raise ValueError(f"Cannot run A2 on invalid A1 output: {a1_output.validation_errors}")

            run_a4 = a1_output.routing_mode in {"symptoms_only", "combined"}
            run_a5 = a1_output.routing_mode in {"plant_only", "combined"}

            preprocessing_meta = {
                "mode": "PLACEHOLDER_PREPROCESSING",
                "plant_image_pipeline": (
                    {
                        "target_resolution": "224x224",
                        "color_space": "RGB",
                        "normalization": "placeholder_imagenet_stats",
                        "source_dimensions": f"{a1_output.plant_image.width}x{a1_output.plant_image.height}",
                    }
                    if a1_output.plant_image is not None
                    else None
                ),
                "skin_image_pipeline": (
                    {
                        "target_resolution": "224x224",
                        "color_space": "RGB",
                        "normalization": "placeholder_dermatology_crop",
                        "source_dimensions": f"{a1_output.skin_image.width}x{a1_output.skin_image.height}",
                    }
                    if a1_output.skin_image is not None
                    else None
                ),
                "text_normalization": "lowercase_alphanumeric_stopword_filtered" if a1_output.symptoms_text else None,
            }

            a4_payload = (
                {
                    "symptoms_text": a1_output.symptoms_text,
                    "symptom_tokens": a1_output.extracted_symptom_tokens,
                    "skin_image_meta": a1_output.skin_image.model_dump() if a1_output.skin_image else None,
                    "preprocessing": preprocessing_meta["skin_image_pipeline"],
                }
                if run_a4
                else None
            )

            a5_payload = (
                {
                    "plant_image_meta": a1_output.plant_image.model_dump() if a1_output.plant_image else None,
                    "preprocessing": preprocessing_meta["plant_image_pipeline"],
                }
                if run_a5
                else None
            )

            output = A2Output(
                routing_mode=a1_output.routing_mode,
                original_input_preserved=a1_output,
                preprocessing_metadata=preprocessing_meta,
                a4_payload=a4_payload,
                a5_payload=a5_payload,
            )
            if tracker:
                tracker.record_agent_stage(
                    "A2",
                    "COMPLETED",
                    execution_mode="REAL_AGENT",
                    output_status="READY",
                    summary=f"Prepared a4_payload={a4_payload is not None}, a5_payload={a5_payload is not None}",
                )
                tracker.record_agent_stage(
                    "A2",
                    "OUTPUT_RETURNED",
                    execution_mode="REAL_AGENT",
                    output_status="READY",
                    summary="Returned A2Output",
                )
            return output
        except Exception as exc:
            if tracker:
                tracker.record_agent_stage(
                    "A2",
                    "FAILED",
                    execution_mode="REAL_AGENT",
                    error_message=str(exc),
                    summary=f"A2 failed: {exc}",
                )
            raise
