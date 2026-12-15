"""A1 - Input Processing Agent: multimodal validation, image quality checks, and intent routing."""

from __future__ import annotations

import hashlib
import io
import re
from typing import TYPE_CHECKING, Literal

from PIL import Image, ImageOps, ImageStat, UnidentifiedImageError
from pydantic import BaseModel, Field

if TYPE_CHECKING:
    from ..logging_system.execution_tracker import ExecutionTracker

MAX_IMAGE_BYTES = 10 * 1024 * 1024
MIN_IMAGE_DIM = 16
LOW_RES_WARN_DIM = 128
ALLOWED_IMAGE_FORMATS = {"PNG", "JPEG", "JPG", "WEBP", "BMP"}

_URL_RE = re.compile(r"https?://\S+", re.IGNORECASE)
_CODE_OR_MATH_RE = re.compile(
    r"(?:\b(?:java|python|javascript|typescript|c\+\+|sql|html|css|constructor|class|function|loop|array|algorithm|code|program|script|compile|syntax|equation|integral|derivative|matrix|algebra|calculus)\b|\d+(?:\.\d+)?\s*[+\-*/^]\s*\d+)",
    re.IGNORECASE,
)
_SYMPTOM_OR_SKIN_RE = re.compile(
    r"\b(?:symptom|symptoms|rash|itch|itching|itchy|redness|swelling|swollen|pain|ache|fever|cough|acne|eczema|psoriasis|vitiligo|tinea|fungal|urticaria|hives|herpes|impetigo|folliculitis|dermatitis|blister|lesion|bump|bitten|bite|nausea|dizzy|headache|chest|throat|stomach|skin|wound|burn|allergy|infection|diagnosis|triage|bleeding|crust)\b",
    re.IGNORECASE,
)
_PLANT_OR_AYURVEDA_RE = re.compile(
    r"\b(?:ayurved|ayurvedic|plant|leaf|leaves|herb|herbal|botanical|species|neem|azadirachta|turmeric|curcuma|tulsi|ocimum|aloe|ashwagandha|withania|brahmi|centella|triphala|haritaki|amla|giloy|moringa|medicinal|flora|foliage|genus|family)\b",
    re.IGNORECASE,
)
_WEB_RESEARCH_RE = re.compile(
    r"\b(?:search\s+the\s+web|web\s+search|look\s+up\s+online|latest|recent|current|news|today|2025|2026|website|webpage|pubmed|nccih|wikipedia|source\s+link)\b",
    re.IGNORECASE,
)


class ImagePayloadMeta(BaseModel):
    """Validated metadata and basic quality diagnostics for an uploaded image."""

    filename: str
    content_type: str | None = None
    size_bytes: int
    width: int
    height: int
    image_format: str
    color_mode: str
    mean_brightness: float
    mean_contrast_std: float
    quality_warnings: list[str] = Field(default_factory=list)
    sha256_prefix: str


class A1Output(BaseModel):
    """Structured output returned by Agent A1."""

    agent: str = "A1_InputProcessing"
    execution_mode: str = "REAL_AGENT"
    is_placeholder: bool = False
    valid: bool
    routing_mode: Literal[
        "plant_only",
        "symptoms_only",
        "combined",
        "botanical_query",
        "general_chat",
        "external_research",
        "invalid",
    ]
    needs_web_search: bool = False
    plant_image: ImagePayloadMeta | None = None
    skin_image: ImagePayloadMeta | None = None
    symptoms_text: str | None = None
    extracted_symptom_tokens: list[str] = Field(default_factory=list)
    detected_urls: list[str] = Field(default_factory=list)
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

    quality_warnings: list[str] = []
    try:
        with Image.open(io.BytesIO(data)) as img:
            img.verify()
        with Image.open(io.BytesIO(data)) as img:
            fmt = (img.format or "UNKNOWN").upper()
            if fmt not in ALLOWED_IMAGE_FORMATS:
                return None, f"{label} format '{fmt}' is unsupported; allowed: {sorted(ALLOWED_IMAGE_FORMATS)}."
            orig_mode = img.mode
            rgb = ImageOps.exif_transpose(img).convert("RGB")
            width, height = rgb.size
            if width < MIN_IMAGE_DIM or height < MIN_IMAGE_DIM:
                return None, f"{label} '{filename}' resolution ({width}x{height}) is too small (minimum {MIN_IMAGE_DIM}x{MIN_IMAGE_DIM})."
            stat = ImageStat.Stat(rgb)
            mean_brightness = round(sum(stat.mean) / 3.0, 2)
            mean_contrast = round(sum(stat.stddev) / 3.0, 2)
            if width < LOW_RES_WARN_DIM or height < LOW_RES_WARN_DIM:
                quality_warnings.append(f"Low resolution ({width}x{height}); higher-resolution photos improve accuracy.")
            if mean_contrast < 4.0:
                quality_warnings.append("Image has very low contrast/detail and may be blank or uniform.")
            if mean_brightness < 18.0:
                quality_warnings.append("Image appears very dark; lighting may affect visual accuracy.")
            elif mean_brightness > 245.0:
                quality_warnings.append("Image appears overexposed; bright glare may reduce detail.")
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
            color_mode=orig_mode,
            mean_brightness=mean_brightness,
            mean_contrast_std=mean_contrast,
            quality_warnings=quality_warnings,
            sha256_prefix=digest,
        ),
        None,
    )


def _tokenize_symptoms(text: str) -> list[str]:
    cleaned = "".join(ch.lower() if ch.isalnum() or ch.isspace() else " " for ch in text)
    stop = {
        "the", "and", "with", "for", "from", "have", "has", "had", "mild",
        "skin", "on", "my", "of", "in", "a", "an", "is", "are", "was",
        "feel", "feeling", "been", "this", "that", "very", "some",
    }
    tokens: list[str] = []
    for tok in cleaned.split():
        if len(tok) >= 3 and tok not in stop and tok not in tokens:
            tokens.append(tok)
    return tokens[:24]


def classify_text_intent(
    text: str,
    *,
    has_plant_image: bool,
    has_skin_image: bool,
) -> tuple[Literal["plant_only", "symptoms_only", "combined", "botanical_query", "general_chat", "external_research"], bool]:
    """Determine whether the request needs Ayurvedic agents, external research, or Local General AI."""
    if has_plant_image and (has_skin_image or bool(text)):
        if has_skin_image or _SYMPTOM_OR_SKIN_RE.search(text or ""):
            return "combined", False
        return "plant_only", False
    if has_plant_image:
        return "plant_only", False
    if has_skin_image:
        return "symptoms_only", False

    urls = _URL_RE.findall(text)
    wants_web = bool(urls) or bool(_WEB_RESEARCH_RE.search(text))

    if urls and not _SYMPTOM_OR_SKIN_RE.search(text):
        return "external_research", True

    has_symptom_terms = bool(_SYMPTOM_OR_SKIN_RE.search(text))
    has_plant_terms = bool(_PLANT_OR_AYURVEDA_RE.search(text))
    has_code_or_math = bool(_CODE_OR_MATH_RE.search(text))

    if has_code_or_math and not has_symptom_terms and not has_plant_terms:
        return "general_chat", wants_web

    if has_symptom_terms and has_plant_terms:
        return "symptoms_only", wants_web
    if has_symptom_terms:
        return "symptoms_only", wants_web
    if has_plant_terms and not has_code_or_math:
        return "botanical_query", wants_web

    return "general_chat", wants_web


class A1InputProcessor:
    """Validates multimodal inputs, checks image quality, and determines routing."""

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
        force_ayurvedic: bool = False,
    ) -> A1Output:
        if tracker:
            tracker.record_agent_stage(
                "A1",
                "STARTED",
                execution_mode="REAL_AGENT",
                summary="Starting input validation and quality analysis",
            )
            tracker.record_agent_stage(
                "A1",
                "INPUT_RECEIVED",
                execution_mode="REAL_AGENT",
                summary=(
                    f"has_plant={plant_image_bytes is not None}, "
                    f"has_skin={skin_image_bytes is not None}, "
                    f"text_chars={len(symptoms_text.strip()) if symptoms_text else 0}"
                ),
            )
            tracker.record_agent_stage(
                "A1",
                "PROCESSING",
                execution_mode="REAL_AGENT",
                summary="Validating image integrity, dimensions, lighting, and query intent",
            )

        try:
            errors: list[str] = []
            warnings: list[str] = []

            plant_meta: ImagePayloadMeta | None = None
            skin_meta: ImagePayloadMeta | None = None
            clean_text = symptoms_text.strip() if symptoms_text else None
            if clean_text == "":
                clean_text = None

            if plant_image_bytes is not None:
                plant_meta, err = _validate_image(
                    plant_image_bytes,
                    plant_filename or "plant_image.png",
                    plant_content_type,
                    "Plant image",
                )
                if err:
                    errors.append(err)
                elif plant_meta and plant_meta.quality_warnings:
                    warnings.extend([f"Plant image: {w}" for w in plant_meta.quality_warnings])

            if skin_image_bytes is not None:
                skin_meta, err = _validate_image(
                    skin_image_bytes,
                    skin_filename or "skin_image.png",
                    skin_content_type,
                    "Skin image",
                )
                if err:
                    errors.append(err)
                elif skin_meta and skin_meta.quality_warnings:
                    warnings.extend([f"Skin image: {w}" for w in skin_meta.quality_warnings])

            if clean_text and len(clean_text) > 4000:
                errors.append("Input text exceeds 4000 character limit.")

            has_plant = plant_meta is not None
            has_skin = skin_meta is not None
            if not has_plant and not has_skin and not clean_text and not errors:
                errors.append("At least one input is required: message text, plant image, or skin image.")

            urls = _URL_RE.findall(clean_text) if clean_text else []
            needs_web = False

            if errors:
                routing: Literal[
                    "plant_only", "symptoms_only", "combined", "botanical_query", "general_chat", "external_research", "invalid"
                ] = "invalid"
            elif force_ayurvedic:
                if has_plant and (has_skin or clean_text):
                    routing = "combined"
                elif has_plant:
                    routing = "plant_only"
                else:
                    routing = "symptoms_only"
            else:
                routing, needs_web = classify_text_intent(
                    clean_text or "",
                    has_plant_image=has_plant,
                    has_skin_image=has_skin,
                )

            if routing == "symptoms_only" and not has_skin:
                warnings.append("No skin image provided; symptom analysis relies on text input and dataset retrieval.")
            if routing == "symptoms_only" and has_skin and not clean_text:
                warnings.append("No symptom text provided; analysis relies on the skin photograph only.")

            tokens = _tokenize_symptoms(clean_text) if clean_text else []

            output = A1Output(
                valid=len(errors) == 0,
                routing_mode=routing,
                needs_web_search=needs_web,
                plant_image=plant_meta,
                skin_image=skin_meta,
                symptoms_text=clean_text,
                extracted_symptom_tokens=tokens,
                detected_urls=urls,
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
