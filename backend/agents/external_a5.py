"""Topic 1: Honest Plant Identification Adapter (BioCLIP 2.5 Huge + medicinal_plant_dataset).

Strict no-hallucination rule:
- Runs live BioCLIP 2.5 Huge visual inference ONLY when `open_clip_torch`, the fine-tuned
  `bioclip25_ayurvedic_391.pt` adapter, AND the `imageomics/bioclip-2.5-vith14` base weights
  are locally available.
- If live visual weights are unavailable and the uploaded filename does not explicitly match a known
  dataset image/species name, returns `predicted_botanical_name=None` and explicitly states that
  visual plant identity is UNKNOWN rather than guessing a random species.
"""

from __future__ import annotations

import importlib.util
import os
import sys
import tempfile
from pathlib import Path
from typing import Any

from ..knowledge.leaf_catalog import (
    get_bioclip_and_dataset_status,
    lookup_leaf_image_details,
    lookup_species_details,
)
from .image_domain_guard import inspect_image_domain

PROJECT_ROOT = Path(__file__).resolve().parents[2]
BIOCLIP_DIR = PROJECT_ROOT / "bioclip_2_5_ayurvedic"
BIOCLIP_CKPT = BIOCLIP_DIR / "models" / "bioclip25_ayurvedic_391.pt"

_BIOCLIP_ENGINE_SINGLETON: Any = None


def _get_live_bioclip_engine():
    global _BIOCLIP_ENGINE_SINGLETON
    if _BIOCLIP_ENGINE_SINGLETON is not None:
        return _BIOCLIP_ENGINE_SINGLETON

    if importlib.util.find_spec("open_clip") is None or not BIOCLIP_CKPT.is_file():
        return None

    # Verify base HF weights are cached locally so we do not stall an HTTP request with a 3.9 GB download
    try:
        from huggingface_hub import snapshot_download

        snapshot_download("imageomics/bioclip-2.5-vith14", local_files_only=True)
    except Exception:
        return None

    bio_str = str(BIOCLIP_DIR)
    if bio_str not in sys.path:
        sys.path.insert(0, bio_str)

    from bioclip_engine import BioCLIP25Engine  # type: ignore[import-not-found]

    engine = BioCLIP25Engine()
    engine.ensure_loaded()
    engine.load_ayurvedic_adapter(BIOCLIP_CKPT)
    _BIOCLIP_ENGINE_SINGLETON = engine
    return engine


def identify_plant_honest(
    a5_payload: dict[str, Any],
    *,
    image_bytes: bytes | None = None,
) -> dict[str, Any]:
    """Identify a medicinal plant visually via BioCLIP 2.5, or report honest unknown/catalog match."""
    meta = a5_payload.get("plant_image_meta") or {}
    filename = str(meta.get("filename") or "plant_image.jpg")

    domain_info: dict[str, Any] | None = None
    if image_bytes:
        domain_info = inspect_image_domain(image_bytes, expected_role="plant")
        if not domain_info["is_valid_biological"]:
            return {
                "execution_mode": "OUT_OF_DOMAIN_REJECTED",
                "is_mock": False,
                "real_model_available": False,
                "domain_valid": False,
                "domain_issue": domain_info["detected_kind"],
                "domain_metrics": domain_info["metrics"],
                "adapter_source": "image_domain_guard",
                "predicted_botanical_name": None,
                "predicted_common_name": None,
                "confidence_score": None,
                "candidate_plants": [],
                "leaf_details": None,
                "notes": (
                    "This image is not a plant leaf or visible skin condition "
                    "(detected a digital screenshot, chat/UI screen, or graphic)."
                ),
            }

    # 1. Try real live BioCLIP 2.5 Huge neural inference if installed & cached locally
    if image_bytes:
        engine = _get_live_bioclip_engine()
        if engine is not None:
            suffix = Path(filename).suffix.lower() or ".jpg"
            tmp_path: str | None = None
            try:
                with tempfile.NamedTemporaryFile(delete=False, suffix=suffix) as fh:
                    fh.write(image_bytes)
                    tmp_path = fh.name
                out = engine.classify_ayurvedic(tmp_path, top_k=5)
                preds = out.get("predictions") or []
                top = preds[0] if preds else {}
                botanical = top.get("scientific_name")
                species_hits = lookup_species_details(botanical) if botanical else []
                return {
                    "execution_mode": "REAL_MODEL",
                    "is_mock": False,
                    "real_model_available": True,
                    "adapter_source": "bioclip_2_5_ayurvedic_391",
                    "predicted_botanical_name": botanical,
                    "predicted_common_name": top.get("common_name"),
                    "confidence_score": top.get("probability"),
                    "candidate_plants": preds,
                    "leaf_details": species_hits[0] if species_hits else top,
                    "notes": f"Identified visually using fine-tuned BioCLIP 2.5 Huge ({out.get('inference_ms')} ms).",
                }
            finally:
                if tmp_path and os.path.exists(tmp_path):
                    try:
                        os.remove(tmp_path)
                    except OSError:
                        pass

    # 2. Honest catalog lookup ONLY if filename matches an exact dataset image_id or botanical/common cue
    exact_leaf = lookup_leaf_image_details(filename)
    if exact_leaf is not None:
        botanical = exact_leaf["scientific_name"]
        species_hits = lookup_species_details(botanical)
        return {
            "execution_mode": "CATALOG_MATCH_NO_VISION",
            "is_mock": True,
            "real_model_available": False,
            "adapter_source": "medicinal_plant_dataset_filename_match",
            "predicted_botanical_name": botanical,
            "predicted_common_name": exact_leaf["common_name"],
            "confidence_score": None,
            "candidate_plants": [{"botanical_name": botanical, "common_name": exact_leaf["common_name"]}],
            "leaf_details": {
                "matched_from": "medicinal_plant_dataset/metadata.csv",
                **exact_leaf,
                "species_image_count": (species_hits[0].get("image_count") if species_hits else None),
            },
            "notes": (
                "Matched exact dataset image ID from medicinal_plant_dataset/metadata.csv; live BioCLIP 2.5 ViT-H/14 "
                "visual weights/open_clip_torch are not installed locally, so no visual score was fabricated."
            ),
        }

    # Check explicit species cue in filename (e.g., turmeric_sample.png) without guessing unknown photos as Neem!
    stem_tokens = [tok for tok in Path(filename).stem.lower().replace("-", "_").split("_") if len(tok) >= 4]
    for tok in stem_tokens:
        if tok in {"plant", "leaf", "image", "photo", "sample", "upload", "test", "img"}:
            continue
        hits = lookup_species_details(tok)
        if hits:
            sp = hits[0]
            return {
                "execution_mode": "CATALOG_MATCH_NO_VISION",
                "is_mock": True,
                "real_model_available": False,
                "adapter_source": "medicinal_plant_dataset_name_cue",
                "predicted_botanical_name": sp["scientific_name"],
                "predicted_common_name": sp["common_name"],
                "confidence_score": None,
                "candidate_plants": [{"botanical_name": sp["scientific_name"], "common_name": sp["common_name"]}],
                "leaf_details": {"matched_from": "medicinal_plant_dataset/species_catalog.csv", **sp},
                "notes": (
                    f"Matched species name cue '{tok}' from filename; live BioCLIP 2.5 ViT-H/14 visual inference is unavailable "
                    "on this host (open_clip_torch / ViT-H/14 base weights not downloaded)."
                ),
            }

    # 3. Unknown leaf image -> explicitly say I don't know!
    bio_status = get_bioclip_and_dataset_status()
    return {
        "execution_mode": "UNKNOWN_UNAVAILABLE_MODEL",
        "is_mock": True,
        "real_model_available": False,
        "adapter_source": "bioclip_2_5_unavailable_honest_unknown",
        "predicted_botanical_name": None,
        "predicted_common_name": None,
        "confidence_score": None,
        "candidate_plants": [],
        "leaf_details": None,
        "bioclip_status": bio_status,
        "notes": (
            "I cannot visually identify this plant photo: live BioCLIP 2.5 ViT-H/14 inference requires "
            "`open_clip_torch` and the `imageomics/bioclip-2.5-vith14` base weights cached locally (not present on this host). "
            "If you know the plant name, please type it or upload a dataset test sample (e.g. LEAF_03829.jpg)."
        ),
    }
