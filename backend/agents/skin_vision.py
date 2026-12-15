"""Topic 3: Real Skin Condition Image Classifier wrapper (`skin_condition_dataset/skin_tool.py`, DenseNet201)."""

from __future__ import annotations

import os
import sys
import tempfile
from pathlib import Path
from typing import Any

from .image_domain_guard import inspect_image_domain

PROJECT_ROOT = Path(__file__).resolve().parents[2]
SKIN_DS_DIR = PROJECT_ROOT / "skin_condition_dataset"


def run_skin_vision_model(image_bytes: bytes, filename: str = "skin.jpg", top_k: int = 3) -> dict[str, Any]:
    """Run real fine-tuned DenseNet201 (`best_densenet201.pt`) inference on uploaded skin image bytes."""
    domain = inspect_image_domain(image_bytes, expected_role="skin")
    if not domain["is_valid_biological"]:
        return {
            "available": False,
            "domain_valid": False,
            "domain_issue": domain["detected_kind"],
            "domain_metrics": domain["metrics"],
            "execution_mode": "OUT_OF_DOMAIN_REJECTED",
            "error": domain["reason"],
        }

    ckpt_path = SKIN_DS_DIR / "checkpoints" / "best_densenet201.pt"
    if not ckpt_path.is_file():
        return {
            "available": False,
            "execution_mode": "UNAVAILABLE",
            "error": f"Skin checkpoint not found: {ckpt_path}",
        }

    skin_dir_str = str(SKIN_DS_DIR)
    if skin_dir_str not in sys.path:
        sys.path.insert(0, skin_dir_str)

    from skin_tool import analyze_skin_condition  # type: ignore[import-not-found]

    suffix = Path(filename).suffix.lower()
    if suffix not in {".jpg", ".jpeg", ".png", ".webp", ".bmp"}:
        suffix = ".jpg"

    tmp_path: str | None = None
    try:
        with tempfile.NamedTemporaryFile(delete=False, suffix=suffix) as fh:
            fh.write(image_bytes)
            tmp_path = fh.name
        res = analyze_skin_condition(tmp_path, top_k=top_k, checkpoint_path=str(ckpt_path))
        if res.get("error"):
            return {
                "available": False,
                "execution_mode": "FAILED",
                "error": res["error"],
            }
        return {
            "available": True,
            "domain_valid": True,
            "execution_mode": "REAL_MODEL",
            "checkpoint": "best_densenet201.pt",
            **res,
        }
    finally:
        if tmp_path and os.path.exists(tmp_path):
            try:
                os.remove(tmp_path)
            except OSError:
                pass
