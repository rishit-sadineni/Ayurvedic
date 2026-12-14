"""A1 - Input Processing Agent with structured validation and execution tracking."""

from __future__ import annotations

import hashlib
import io
from typing import TYPE_CHECKING, Literal

from PIL import Image, UnidentifiedImageError
from pydantic import BaseModel, Field

if TYPE_CHECKING:
    from ..logging_system.execution_tracker import ExecutionTracker

MAX_IMAGE_BYTES = 10 * 1024 * 1024
ALLOWED_IMAGE_FORMATS = {"PNG", "JPEG", "JPG", "WEBP", "BMP"}


class ImagePayloadMeta(BaseModel):
    """Validated metadata for an uploaded plant or skin image."""

    filename: str
    content_type: str | None = None
    size_bytes: int
    width: int
    height: int
    image_format: str
    color_mode: str
    sha256_prefix: str


class A1Output(BaseModel):
    """Structured output returned by Agent A1."""

    agent: str = "A1_InputProcessing"
    execution_mode: str = "REAL_AGENT"
    is_placeholder: bool = True
    valid: bool
    routing_mode: Literal["plant_only", "symptoms_only", "combined", "invalid"]
    plant_image: ImagePayloadMeta | None = None
    skin_image: ImagePayloadMeta | None = None
    symptoms_text: str | None = None
    extracted_symptom_tokens: list[str] = Field(default_factory=list)
    validation_errors: list[str] = Field(default_factory=list)
    warnings: list[str] = Field(default_factory=list)


def _validate_image(
    data: bytes,
    filename: str,
    content_type: str | None,
    label: str,
) -> tuple[ImagePayloadMeta | None, str | None]:
    if not data:
        return None, f"{label} file '{filename}' is empty."
    if len(data) > MAX_IMAGE_BYTES:
        return None, f"{label} file '{filename}' exceeds {MAX_IMAGE_BYTES} byte limit."
    try:
        with Image.open(io.BytesIO(data)) as img:
            img.verify()
        with Image.open(io.BytesIO(data)) as img:
            fmt = (img.format or "UNKNOWN").upper()
            if fmt not in ALLOWED_IMAGE_FORMATS:
                return None, f"{label} format '{fmt}' is unsupported; allowed: {sorted(ALLOWED_IMAGE_FORMATS)}."
            width, height = img.size
            mode = img.mode
    except (UnidentifiedImageError, OSError, ValueError) as exc:
        return None, f"{label} '{filename}' is not a valid image: {exc}"

    digest = hashlib.sha256(data).hexdigest()[:16]
    return (
        ImagePayloadMeta(
            filename=filename,
            content_type=content_type,
            size_bytes=len(data),
            width=width,
            height=height,
            image_format=fmt,
            color_mode=mode,
            sha256_prefix=digest,
        ),
        None,
    )


def _tokenize_symptoms(text: str) -> list[str]:
    cleaned = "".join(ch.lower() if ch.isalnum() or ch.isspace() else " " for ch in text)
    stop = {"the", "and", "with", "for", "from", "have", "has", "mild", "skin", "on", "my", "of", "in", "a", "an"}
    tokens: list[str] = []
    for tok in cleaned.split():
        if len(tok) >= 3 and tok not in stop and tok not in tokens:
            tokens.append(tok)
    return tokens[:20]


class A1InputProcessor:
    """Validates multimodal inputs and determines orchestrator routing."""

    def process(
        self,
        plant_image_bytes: bytes | None = None,
        plant_filename: str | None = None,
        plant_content_type: str | None = None,
        skin_image_bytes: bytes | None = None,
        skin_filename: str | None = None,
        skin_content_type: str | None = None,
        symptoms_text: str | None = None,
        tracker: ExecutionTracker | None = None,
    ) -> A1Output:
        if tracker:
            tracker.record_agent_stage(
                "A1",
                "STARTED",
                execution_mode="REAL_AGENT",
                summary="Starting input validation",
            )
            tracker.record_agent_stage(
                "A1",
                "INPUT_RECEIVED",
                execution_mode="REAL_AGENT",
                summary=(
                    f"has_plant={plant_image_bytes is not None}, "
                    f"has_skin={skin_image_bytes is not None}, "
                    f"symptoms_chars={len(symptoms_text.strip()) if symptoms_text else 0}"
                ),
            )
            tracker.record_agent_stage(
                "A1",
                "PROCESSING",
                execution_mode="REAL_AGENT",
                summary="Validating image formats and symptom text",
            )

        try:
            errors: list[str] = []
            warnings: list[str] = []

            plant_meta: ImagePayloadMeta | None = None
            skin_meta: ImagePayloadMeta | None = None
            clean_symptoms = symptoms_text.strip() if symptoms_text else None
            if clean_symptoms == "":
                clean_symptoms = None

            if plant_image_bytes is not None:
                plant_meta, err = _validate_image(
                    plant_image_bytes,
                    plant_filename or "plant_image.png",
                    plant_content_type,
                    "Plant image",
                )
                if err:
                    errors.append(err)

            if skin_image_bytes is not None:
                skin_meta, err = _validate_image(
                    skin_image_bytes,
                    skin_filename or "skin_image.png",
                    skin_content_type,
                    "Skin image",
                )
                if err:
                    errors.append(err)

            if clean_symptoms and len(clean_symptoms) > 2000:
                errors.append("Symptoms text exceeds 2000 character limit.")

            has_plant = plant_meta is not None
            has_symptoms = (skin_meta is not None) or (clean_symptoms is not None)

            if not has_plant and not has_symptoms and not errors:
                errors.append("At least one input is required: plant image, skin image, or symptom text.")

            if errors:
                routing: Literal["plant_only", "symptoms_only", "combined", "invalid"] = "invalid"
            elif has_plant and has_symptoms:
                routing = "combined"
            elif has_plant:
                routing = "plant_only"
            else:
                routing = "symptoms_only"

            if has_symptoms and skin_meta is None:
                warnings.append("No skin image provided; symptom analysis relies on text input only.")
            if has_symptoms and clean_symptoms is None:
                warnings.append("No symptom text provided; symptom analysis relies on skin image metadata only.")

            tokens = _tokenize_symptoms(clean_symptoms) if clean_symptoms else []

            output = A1Output(
                valid=len(errors) == 0,
                routing_mode=routing,
                plant_image=plant_meta,
                skin_image=skin_meta,
                symptoms_text=clean_symptoms,
                extracted_symptom_tokens=tokens,
                validation_errors=errors,
                warnings=warnings,
            )
            if tracker:
                if output.valid:
                    tracker.set_workflow(routing)
                    tracker.set_validation_status("VALID")
                    tracker.record_agent_stage(
                        "A1",
                        "COMPLETED",
                        execution_mode="REAL_AGENT",
                        input_validation_status="VALID",
                        output_status="VALID",
                        summary=f"Validated routing_mode={routing}, tokens={len(tokens)}",
                    )
                    tracker.record_agent_stage(
                        "A1",
                        "OUTPUT_RETURNED",
                        execution_mode="REAL_AGENT",
                        input_validation_status="VALID",
                        output_status="VALID",
                        summary=f"Returned A1Output ({routing})",
                    )
                else:
                    tracker.set_validation_status("INVALID")
                    err_text = "; ".join(errors)
                    tracker.record_agent_stage(
                        "A1",
                        "FAILED",
                        execution_mode="REAL_AGENT",
                        input_validation_status="INVALID",
                        output_status="FAILED",
                        error_message=err_text,
                        summary=err_text,
                    )
            return output
        except Exception as exc:
            if tracker:
                tracker.record_agent_stage(
                    "A1",
                    "FAILED",
                    execution_mode="REAL_AGENT",
                    error_message=str(exc),
                    summary=f"Unexpected A1 exception: {exc}",
                )
            raise
