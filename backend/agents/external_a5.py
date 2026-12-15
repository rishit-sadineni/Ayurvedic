"""Real A5 Plant Identification implementation backed by BioCLIP 2.5 Huge + 391-species adapter."""

from __future__ import annotations

import io
import sys
import threading
from functools import lru_cache
from pathlib import Path
from typing import Any

from PIL import Image, ImageOps

from ..knowledge.leaf_catalog import (
    EXTERNAL_AYURVEDIC_DIR,
    get_bioclip_and_dataset_status,
    lookup_species_details,
)

PROJECT_ROOT = Path(__file__).resolve().parents[2]
BIOCLIP_DIR = (
    EXTERNAL_AYURVEDIC_DIR / "bioclip_2_5_ayurvedic"
    if (EXTERNAL_AYURVEDIC_DIR / "bioclip_2_5_ayurvedic").is_dir()
    else PROJECT_ROOT / "bioclip_2_5_ayurvedic"
)

_ENGINE_LOCK = threading.RLock()

_DOMAIN_CHECK_LABELS = [
    "a botanical photograph of a plant, leaf, flower, herb, fruit, seed, bark, or tree",
    "a non-plant photograph of human skin, a person, face, animal, building, text, or manufactured object",
]


class A5ConfigurationError(RuntimeError):
    """Raised when BioCLIP 2.5 dependencies, checkpoint, or HuggingFace base weights are missing."""


@lru_cache(maxsize=1)
def _get_bioclip_engine():
    ckpt = BIOCLIP_DIR / "models" / "bioclip25_ayurvedic_391.pt"
    if not ckpt.is_file():
        raise A5ConfigurationError(f"BioCLIP Ayurvedic checkpoint not found at {ckpt}")
    bioclip_str = str(BIOCLIP_DIR)
    if bioclip_str not in sys.path:
        sys.path.insert(0, bioclip_str)
    try:
        from bioclip_engine import BioCLIP25Engine
    except ImportError as exc:
        raise A5ConfigurationError(
            f"Unable to import BioCLIP25Engine (ensure torch and open_clip_torch are installed): {exc}"
        ) from exc

    engine = BioCLIP25Engine()
    try:
        engine.ensure_ayurvedic_loaded(ckpt)
    except Exception as exc:
        raise A5ConfigurationError(
            f"Failed to load BioCLIP 2.5 Huge base model or Ayurvedic adapter checkpoint: {exc}"
        ) from exc
    return engine


def identify_plant(a5_payload: dict[str, Any]) -> dict[str, Any]:
    """Run real BioCLIP 2.5 ViT-H/14 391-species inference on the uploaded plant image."""
    plant_bytes: bytes | None = a5_payload.get("plant_image_bytes")
    plant_path: str | None = a5_payload.get("plant_image_path")

    if plant_bytes is not None:
        with Image.open(io.BytesIO(plant_bytes)) as im:
            rgb_img = ImageOps.exif_transpose(im).convert("RGB")
    elif plant_path and Path(plant_path).is_file():
        with Image.open(plant_path) as im:
            rgb_img = ImageOps.exif_transpose(im).convert("RGB")
    else:
        raise ValueError("No plant image bytes or valid image path provided to A5.")

    engine = _get_bioclip_engine()
    with _ENGINE_LOCK:
        domain_res = engine.classify_zero_shot(
            rgb_img,
            labels=_DOMAIN_CHECK_LABELS,
            template="{label}",
            top_k=2,
        )
        cls_res = engine.classify_ayurvedic(rgb_img, top_k=5)

    domain_preds = domain_res.get("predictions") or []
    botanical_domain_prob = 1.0
    for dp in domain_preds:
        if "botanical photograph" in dp.get("label", ""):
            botanical_domain_prob = float(dp.get("probability", 1.0))
            break

    preds = cls_res.get("predictions") or []
    top = preds[0] if preds else {}
    second = preds[1] if len(preds) > 1 else {}

    top_prob = float(top.get("probability", 0.0))
    margin = top_prob - float(second.get("probability", 0.0))
    scientific_name = str(top.get("scientific_name") or top.get("class_label", "")).replace("_", " ").strip()
    common_name = str(top.get("common_name") or "").strip()

    is_non_plant = botanical_domain_prob < 0.40
    is_uncertain = is_non_plant or top_prob < 0.35 or (top_prob < 0.60 and margin < 0.12)

    if is_non_plant:
        uncertainty_note = (
            f"Out-of-domain / unsupported image warning: BioCLIP domain check scored botanical likelihood at "
            f"{botanical_domain_prob:.1%}. The uploaded image may not depict a plant or leaf."
        )
    elif top_prob < 0.35:
        uncertainty_note = (
            f"Low species confidence ({top_prob:.1%}) across 391 classes; consider uploading a clearer "
            "close-up of a single leaf on a plain background."
        )
    elif is_uncertain:
        uncertainty_note = (
            f"Moderate uncertainty ({top_prob:.1%}, margin {margin:.1%} over second candidate); "
            "review top differential species below."
        )
    else:
        uncertainty_note = (
            f"High-confidence BioCLIP 2.5 match ({top_prob:.1%}) within the 391-species Ayurvedic classifier."
        )

    species_hits = lookup_species_details(scientific_name)
    sp = species_hits[0] if species_hits else {}
    leaf_details = {
        "matched_from": "bioclip_2_5_ayurvedic + medicinal_plant_dataset/species_catalog.csv",
        "scientific_name": scientific_name,
        "common_name": common_name or sp.get("common_name", ""),
        "botanical_family": top.get("botanical_family") or sp.get("botanical_family", ""),
        "genus": sp.get("genus", ""),
        "leaf_shape": top.get("leaf_shape") or sp.get("leaf_shape", ""),
        "leaf_margin": top.get("leaf_margin") or sp.get("leaf_margin", ""),
        "leaf_texture": top.get("leaf_texture") or sp.get("leaf_texture", ""),
        "health_conditions": sp.get("health_conditions", ""),
        "medicinal_uses": top.get("medicinal_uses") or sp.get("medicinal_uses", ""),
        "species_image_count": sp.get("image_count"),
        "dataset_sources": sp.get("sources", ""),
    }

    candidates = [
        {
            "class_label": p.get("class_label"),
            "botanical_name": p.get("scientific_name") or str(p.get("class_label", "")).replace("_", " "),
            "common_name": p.get("common_name", ""),
            "botanical_family": p.get("botanical_family", ""),
            "confidence": round(float(p.get("probability", 0.0)), 4),
            "medicinal_uses": p.get("medicinal_uses", ""),
        }
        for p in preds
    ]

    status = get_bioclip_and_dataset_status()
    return {
        "predicted_botanical_name": None if is_non_plant else scientific_name,
        "predicted_common_name": None if is_non_plant else (common_name or sp.get("common_name", "")),
        "confidence_score": round(top_prob, 4),
        "botanical_domain_score": round(botanical_domain_prob, 4),
        "is_uncertain": is_uncertain,
        "is_unsupported_image": is_non_plant,
        "uncertainty_note": uncertainty_note,
        "inference_ms": cls_res.get("inference_ms"),
        "candidate_plants": candidates,
        "leaf_details": None if is_non_plant else leaf_details,
        "bioclip_status": {
            "model": "BioCLIP 2.5 Huge (ViT-H/14) + bioclip25_ayurvedic_391.pt",
            "num_species": cls_res.get("num_species", 391),
            "bioclip_live_inference_ready": True,
            "species_count": status.get("species_count"),
        },
        "notes": uncertainty_note,
    }
