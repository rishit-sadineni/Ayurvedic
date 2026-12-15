"""A2 - Detail Analysis Agent: model-exact preprocessing and real image byte/path handoff."""

from __future__ import annotations

import io
import tempfile
from pathlib import Path
from typing import TYPE_CHECKING, Any

from PIL import Image, ImageOps
from pydantic import BaseModel, Field, PrivateAttr

from .a1_input_processing import A1Output

if TYPE_CHECKING:
    from ..logging_system.execution_tracker import ExecutionTracker

CLIP_MEAN = [0.48145466, 0.4578275, 0.40821073]
CLIP_STD = [0.26862954, 0.26130258, 0.27577711]
IMAGENET_MEAN = [0.485, 0.456, 0.406]
IMAGENET_STD = [0.229, 0.224, 0.225]


def _prepare_preprocessed_png(
    raw_bytes: bytes,
    *,
    img_size: int,
    resize_short_edge: int,
) -> tuple[bytes, tuple[int, int]]:
    """Decode EXIF-normalized RGB, apply bicubic short-edge resize + center crop, and return PNG bytes."""
    with Image.open(io.BytesIO(raw_bytes)) as im:
        rgb = ImageOps.exif_transpose(im).convert("RGB")
        orig_w, orig_h = rgb.size

    if orig_w <= orig_h:
        new_w = resize_short_edge
        new_h = max(resize_short_edge, int(round(orig_h * resize_short_edge / orig_w)))
    else:
        new_h = resize_short_edge
        new_w = max(resize_short_edge, int(round(orig_w * resize_short_edge / orig_h)))

    resized = rgb.resize((new_w, new_h), resample=Image.Resampling.BICUBIC)
    left = max(0, (new_w - img_size) // 2)
    top = max(0, (new_h - img_size) // 2)
    cropped = resized.crop((left, top, left + img_size, top + img_size))

    buf = io.BytesIO()
    cropped.save(buf, format="PNG")
    return buf.getvalue(), (orig_w, orig_h)


class A2Output(BaseModel):
    """Structured detail-analysis output with JSON-safe metadata and binary runtime payloads."""

    agent: str = "A2_DetailAnalysis"
    execution_mode: str = "REAL_AGENT"
    is_placeholder: bool = False
    routing_mode: str
    original_input_preserved: A1Output
    preprocessing_metadata: dict[str, Any] = Field(default_factory=dict)
    a4_payload: dict[str, Any] | None = None
    a5_payload: dict[str, Any] | None = None

    _a4_runtime_bytes: bytes | None = PrivateAttr(default=None)
    _a5_runtime_bytes: bytes | None = PrivateAttr(default=None)
    _temp_dir: str | None = PrivateAttr(default=None)

    def get_a4_runtime_payload(self) -> dict[str, Any] | None:
        if self.a4_payload is None:
            return None
        payload = dict(self.a4_payload)
        if self._a4_runtime_bytes is not None:
            payload["skin_image_bytes"] = self._a4_runtime_bytes
        return payload

    def get_a5_runtime_payload(self) -> dict[str, Any] | None:
        if self.a5_payload is None:
            return None
        payload = dict(self.a5_payload)
        if self._a5_runtime_bytes is not None:
            payload["plant_image_bytes"] = self._a5_runtime_bytes
        return payload

    def cleanup_temp_files(self) -> None:
        if self._temp_dir:
            p = Path(self._temp_dir)
            if p.exists():
                for child in p.iterdir():
                    child.unlink(missing_ok=True)
                p.rmdir()
            self._temp_dir = None


class A2DetailAnalyzer:
    """Prepares model-specific preprocessed images and real byte/path payloads for A4 and A5."""

    def analyze(
        self,
        a1_output: A1Output,
        *,
        plant_image_bytes: bytes | None = None,
        skin_image_bytes: bytes | None = None,
        persist_temp_files: bool = True,
        tracker: ExecutionTracker | None = None,
    ) -> A2Output:
        if tracker:
            tracker.record_agent_stage(
                "A2",
                "STARTED",
                execution_mode="REAL_AGENT",
                summary="Starting detail analysis and model-specific preprocessing",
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
                summary="Running BioCLIP 224x224 & DenseNet201 288x288 preprocessing",
            )

        try:
            if not a1_output.valid:
                raise ValueError(f"Cannot run A2 on invalid A1 output: {a1_output.validation_errors}")

            run_a4 = a1_output.routing_mode in {"symptoms_only", "combined"}
            run_a5 = a1_output.routing_mode in {"plant_only", "combined"}

            temp_dir_path: Path | None = None
            if persist_temp_files and (plant_image_bytes is not None or skin_image_bytes is not None):
                temp_dir_path = Path(tempfile.mkdtemp(prefix="ayur_a2_"))

            plant_pre_bytes: bytes | None = None
            plant_temp_path: str | None = None
            if run_a5 and plant_image_bytes is not None:
                # Pass original EXIF-normalized/validated bytes (or 224x224 prepared path) so BioCLIP receives true visual pixels.
                plant_pre_bytes, _ = _prepare_preprocessed_png(
                    plant_image_bytes,
                    img_size=224,
                    resize_short_edge=224,
                )
                if temp_dir_path is not None:
                    p_file = temp_dir_path / "plant_224.png"
                    p_file.write_bytes(plant_pre_bytes)
                    plant_temp_path = str(p_file)

            skin_pre_bytes: bytes | None = None
            skin_temp_path: str | None = None
            if run_a4 and skin_image_bytes is not None:
                skin_pre_bytes, _ = _prepare_preprocessed_png(
                    skin_image_bytes,
                    img_size=288,
                    resize_short_edge=322,
                )
                if temp_dir_path is not None:
                    s_file = temp_dir_path / "skin_288.png"
                    s_file.write_bytes(skin_pre_bytes)
                    skin_temp_path = str(s_file)

            preprocessing_meta = {
                "mode": "MODEL_EXACT_PREPROCESSING",
                "plant_image_pipeline": (
                    {
                        "target_model": "BioCLIP 2.5 Huge (ViT-H/14)",
                        "resize_short_edge": 224,
                        "target_resolution": "224x224",
                        "interpolation": "BICUBIC",
                        "color_space": "RGB",
                        "mean": CLIP_MEAN,
                        "std": CLIP_STD,
                        "source_dimensions": f"{a1_output.plant_image.width}x{a1_output.plant_image.height}",
                        "bytes_attached": plant_image_bytes is not None,
                        "temp_path": plant_temp_path,
                    }
                    if a1_output.plant_image is not None
                    else None
                ),
                "skin_image_pipeline": (
                    {
                        "target_model": "DenseNet201 (288x288, 2-view TTA)",
                        "resize_short_edge": 322,
                        "target_resolution": "288x288",
                        "interpolation": "BICUBIC",
                        "color_space": "RGB",
                        "mean": IMAGENET_MEAN,
                        "std": IMAGENET_STD,
                        "source_dimensions": f"{a1_output.skin_image.width}x{a1_output.skin_image.height}",
                        "bytes_attached": skin_image_bytes is not None,
                        "temp_path": skin_temp_path,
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
                    "skin_image_path": skin_temp_path,
                    "has_skin_bytes": skin_pre_bytes is not None or skin_image_bytes is not None,
                    "preprocessing": preprocessing_meta["skin_image_pipeline"],
                }
                if run_a4
                else None
            )

            a5_payload = (
                {
                    "plant_image_meta": a1_output.plant_image.model_dump() if a1_output.plant_image else None,
                    "plant_image_path": plant_temp_path,
                    "has_plant_bytes": plant_pre_bytes is not None or plant_image_bytes is not None,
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
            # Pass raw/original EXIF-compatible bytes so model engines apply their own exact crop/resize or read the prepared path.
            output._a4_runtime_bytes = skin_image_bytes
            output._a5_runtime_bytes = plant_image_bytes
            output._temp_dir = str(temp_dir_path) if temp_dir_path is not None else None

            if tracker:
                tracker.record_agent_stage(
                    "A2",
                    "COMPLETED",
                    execution_mode="REAL_AGENT",
                    output_status="READY",
                    summary=(
                        f"Prepared a4_payload={a4_payload is not None} (skin_bytes={skin_image_bytes is not None}), "
                        f"a5_payload={a5_payload is not None} (plant_bytes={plant_image_bytes is not None})"
                    ),
                )
                tracker.record_agent_stage(
                    "A2",
                    "OUTPUT_RETURNED",
                    execution_mode="REAL_AGENT",
                    output_status="READY",
                    summary="Returned A2Output with real image handoff",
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
