"""Real A4 Symptom Identification implementation (DenseNet201 ONNX/PyTorch + Symptom Text Dataset retrieval)."""

from __future__ import annotations

import io
import json
import threading
from functools import lru_cache
from pathlib import Path
from typing import Any

import numpy as np
from PIL import Image, ImageOps

from ..knowledge.ayurvedic_knowledge import search_symptom_records

PROJECT_ROOT = Path(__file__).resolve().parents[2]
SKIN_DIR = PROJECT_ROOT / "skin_condition_dataset"
ONNX_PATH = SKIN_DIR / "models" / "onnx" / "skin_densenet201.onnx"
META_PATH = SKIN_DIR / "models" / "onnx" / "skin_metadata.json"
CKPT_PATH = SKIN_DIR / "checkpoints" / "best_densenet201.pt"

_ORT_LOCK = threading.RLock()


class A4ConfigurationError(RuntimeError):
    """Raised when required skin-condition model files or ONNX/PyTorch dependencies are missing."""


@lru_cache(maxsize=1)
def _load_skin_metadata() -> dict[str, Any]:
    if not META_PATH.is_file():
        raise A4ConfigurationError(f"Skin model metadata not found at {META_PATH}")
    return json.loads(META_PATH.read_text(encoding="utf-8"))


@lru_cache(maxsize=1)
def _load_onnx_session():
    if not ONNX_PATH.is_file():
        raise A4ConfigurationError(f"Skin ONNX model not found at {ONNX_PATH}")
    try:
        import onnxruntime as ort
    except ImportError as exc:
        raise A4ConfigurationError(
            "onnxruntime is not installed. Install onnxruntime to run skin DenseNet201 inference."
        ) from exc
    return ort.InferenceSession(str(ONNX_PATH), providers=["CPUExecutionProvider"])


def _preprocess_skin_image(image_bytes: bytes | None, image_path: str | None, meta: dict[str, Any]) -> tuple[np.ndarray, tuple[int, int]]:
    img_size = int(meta.get("img_size", 288))
    short_edge = int(meta.get("resize_short_edge", int(img_size * 1.12)))
    mean = np.array(meta.get("mean", [0.485, 0.456, 0.406]), dtype=np.float32).reshape(1, 3, 1, 1)
    std = np.array(meta.get("std", [0.229, 0.224, 0.225]), dtype=np.float32).reshape(1, 3, 1, 1)

    if image_bytes:
        im_ctx = Image.open(io.BytesIO(image_bytes))
    elif image_path and Path(image_path).is_file():
        im_ctx = Image.open(image_path)
    else:
        raise ValueError("No skin image bytes or valid image path provided to A4.")

    with im_ctx as im:
        rgb = ImageOps.exif_transpose(im).convert("RGB")
        orig_w, orig_h = rgb.size

    # Match torchvision.transforms.Resize(int(img_size * 1.12), BICUBIC) + CenterCrop(img_size)
    if orig_w <= orig_h:
        new_w = short_edge
        new_h = max(short_edge, int(round(orig_h * short_edge / orig_w)))
    else:
        new_h = short_edge
        new_w = max(short_edge, int(round(orig_w * short_edge / orig_h)))

    resized = rgb.resize((new_w, new_h), resample=Image.Resampling.BICUBIC)
    left = max(0, (new_w - img_size) // 2)
    top = max(0, (new_h - img_size) // 2)
    cropped = resized.crop((left, top, left + img_size, top + img_size))

    arr = np.asarray(cropped, dtype=np.float32) / 255.0  # HWC
    nchw = np.transpose(arr, (2, 0, 1))[None, ...]       # 1x3xHxW
    norm = (nchw - mean) / std
    return norm.astype(np.float32), (orig_w, orig_h)


def _softmax(x: np.ndarray) -> np.ndarray:
    shifted = x - np.max(x)
    exp = np.exp(shifted)
    return exp / np.sum(exp)


def run_skin_inference(
    *,
    image_bytes: bytes | None = None,
    image_path: str | None = None,
    top_k: int = 3,
) -> dict[str, Any]:
    """Run real DenseNet201 288x288 2-view TTA inference on the uploaded skin image."""
    meta = _load_skin_metadata()
    tensor, (orig_w, orig_h) = _preprocess_skin_image(image_bytes, image_path, meta)
    use_tta = bool(meta.get("tta", True))
    classes_by_id = {int(c["class_id"]): c for c in meta.get("classes", [])}

    sess = _load_onnx_session()
    batch = np.concatenate([tensor, tensor[:, :, :, ::-1]], axis=0) if use_tta else tensor
    with _ORT_LOCK:
        (logits_batch,) = sess.run(["logits"], {"pixel_values": batch})

    logits = logits_batch.mean(axis=0) if use_tta else logits_batch[0]
    probs = _softmax(logits)
    top_idxs = np.argsort(probs)[::-1][: min(top_k, len(probs))]

    predictions: list[dict[str, Any]] = []
    for idx in top_idxs.tolist():
        info = classes_by_id.get(idx, {})
        predictions.append({
            "condition_id": info.get("condition_id", f"CLASS_{idx}"),
            "condition_name": info.get("condition_name", f"Class {idx}"),
            "confidence": round(float(probs[idx]), 4),
            "clinical_group": info.get("clinical_group", "Other"),
            "typical_visible_features": info.get("typical_visible_features", ""),
            "clarifying_symptom_question": info.get("clarifying_symptom_question", ""),
        })

    top_pred = predictions[0] if predictions else {}
    top_conf = float(top_pred.get("confidence", 0.0))
    threshold = float(meta.get("confidence_threshold", 0.55))

    clarifying = [
        p["clarifying_symptom_question"]
        for p in predictions
        if p.get("clarifying_symptom_question")
    ] if top_conf < threshold else []

    if top_conf < 0.35:
        uncertainty_note = (
            "Low visual confidence — skin conditions often overlap visually; treat these as broad "
            "differential candidates and confirm with symptom history and a dermatologist."
        )
    elif top_conf < threshold:
        uncertainty_note = (
            "Moderate visual ambiguity — multiple conditions share overlapping features; review "
            "the clarifying questions below alongside symptom history."
        )
    else:
        uncertainty_note = (
            "Stronger visual match within the 12-class DenseNet201 model; still requires clinical "
            "correlation and professional evaluation for diagnosis."
        )

    return {
        "model": meta.get("model_name", "densenet201"),
        "runtime": "onnxruntime_2view_tta" if use_tta else "onnxruntime",
        "image_size": f"{orig_w}x{orig_h}",
        "preprocessed_size": f"{meta.get('img_size', 288)}x{meta.get('img_size', 288)}",
        "top_condition_id": top_pred.get("condition_id"),
        "top_prediction": top_pred.get("condition_name"),
        "clinical_group": top_pred.get("clinical_group"),
        "top_confidence": top_conf,
        "uncertainty_note": uncertainty_note,
        "clarifying_symptom_questions": clarifying,
        "differential_predictions": predictions,
    }


def identify_symptoms(a4_payload: dict[str, Any]) -> dict[str, Any]:
    """Run real skin-image DenseNet201 inference and/or symptom_text_dataset retrieval."""
    symptoms_text = str(a4_payload.get("symptoms_text") or "").strip()
    skin_bytes: bytes | None = a4_payload.get("skin_image_bytes")
    skin_path: str | None = a4_payload.get("skin_image_path")

    skin_analysis: dict[str, Any] | None = None
    if skin_bytes is not None or skin_path is not None:
        skin_analysis = run_skin_inference(image_bytes=skin_bytes, image_path=skin_path, top_k=3)

    text_retrieval: dict[str, Any] | None = None
    if symptoms_text:
        text_retrieval = search_symptom_records(symptoms_text, top_k=5)

    identified_symptoms: list[str] = []
    confidence_scores: dict[str, float] = {}
    skin_condition_ids: list[str] = []
    urgency_levels: list[str] = []
    red_flags: list[str] = []
    candidate_categories: list[str] = []
    notes_parts: list[str] = []

    if skin_analysis is not None:
        for pred in skin_analysis.get("differential_predictions", []):
            cname = pred["condition_name"]
            cid = pred["condition_id"]
            conf = float(pred["confidence"])
            if cname not in identified_symptoms:
                identified_symptoms.append(cname)
            confidence_scores[cname] = conf
            if cid not in skin_condition_ids and conf >= 0.15:
                skin_condition_ids.append(cid)
        if not skin_condition_ids and skin_analysis.get("top_condition_id"):
            skin_condition_ids.append(skin_analysis["top_condition_id"])
        notes_parts.append(
            f"DenseNet201 ({skin_analysis['runtime']}) top skin match: "
            f"{skin_analysis['top_prediction']} ({skin_analysis['top_confidence']:.1%})."
        )

    if text_retrieval is not None:
        for sym in text_retrieval.get("extracted_symptoms", []):
            if sym not in identified_symptoms:
                identified_symptoms.append(sym)
        if not identified_symptoms:
            for tok in text_retrieval.get("query_tokens", [])[:6]:
                if tok not in identified_symptoms:
                    identified_symptoms.append(tok)
        urgency_levels = list(text_retrieval.get("urgency_levels") or [])
        red_flags = list(text_retrieval.get("red_flags") or [])
        candidate_categories = list(text_retrieval.get("candidate_categories") or [])
        matched = text_retrieval.get("matched_records") or []
        if matched:
            notes_parts.append(
                f"Matched {len(matched)} record(s) from symptom_text_dataset "
                f"(top category: {candidate_categories[0] if candidate_categories else 'unspecified'}, "
                f"urgency: {urgency_levels[0] if urgency_levels else 'unspecified'})."
            )
        else:
            notes_parts.append(
                "No direct close match found in symptom_text_dataset; extracted query symptom terms only."
            )

    return {
        "identified_symptoms": identified_symptoms,
        "confidence_scores": confidence_scores,
        "skin_analysis": skin_analysis,
        "symptom_text_analysis": text_retrieval,
        "skin_condition_ids": skin_condition_ids,
        "urgency_levels": urgency_levels,
        "red_flags": red_flags,
        "candidate_categories": candidate_categories,
        "notes": " ".join(notes_parts).strip(),
    }
