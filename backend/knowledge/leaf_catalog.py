"""Reader for pulled leaf image & species metadata from rishit-sadineni/Ayurvedic."""

from __future__ import annotations

import csv
import importlib.util
import json
import os
import re
from functools import lru_cache
from pathlib import Path
from typing import Any

PROJECT_ROOT = Path(__file__).resolve().parents[2]


def _resolve_ayurvedic_root() -> Path:
    env_val = os.environ.get("EXTERNAL_AYURVEDIC_DIR")
    if env_val:
        return Path(env_val)
    ext = PROJECT_ROOT / "external" / "Ayurvedic"
    if (ext / "medicinal_plant_dataset").is_dir():
        return ext
    if (PROJECT_ROOT / "medicinal_plant_dataset").is_dir():
        return PROJECT_ROOT
    return ext


EXTERNAL_AYURVEDIC_DIR = _resolve_ayurvedic_root()


def _dataset_dir() -> Path:
    return EXTERNAL_AYURVEDIC_DIR / "medicinal_plant_dataset"


def _bioclip_dir() -> Path:
    return EXTERNAL_AYURVEDIC_DIR / "bioclip_2_5_ayurvedic"


@lru_cache(maxsize=1)
def load_species_catalog() -> list[dict[str, Any]]:
    """Load all species records from medicinal_plant_dataset/species_catalog.csv."""
    csv_path = _dataset_dir() / "species_catalog.csv"
    if not csv_path.is_file():
        return []
    rows: list[dict[str, Any]] = []
    with csv_path.open("r", encoding="utf-8", newline="") as fh:
        reader = csv.DictReader(fh)
        for row in reader:
            rows.append(
                {
                    "plant_id": row.get("plant_id", ""),
                    "class_label": row.get("class_label", ""),
                    "common_name": row.get("common_name", ""),
                    "scientific_name": row.get("scientific_name", ""),
                    "botanical_family": row.get("botanical_family", ""),
                    "genus": row.get("genus", ""),
                    "image_count": int(row["image_count"]) if str(row.get("image_count", "")).isdigit() else 0,
                    "sources": row.get("sources", ""),
                    "health_conditions": row.get("health_conditions", ""),
                    "leaf_shape": row.get("leaf_shape", ""),
                    "leaf_margin": row.get("leaf_margin", ""),
                    "leaf_texture": row.get("leaf_texture", ""),
                    "medicinal_uses": row.get("medicinal_uses", ""),
                }
            )
    return rows


@lru_cache(maxsize=1)
def load_leaf_image_metadata_index() -> dict[str, dict[str, Any]]:
    """Load medicinal_plant_dataset/metadata.csv indexed by image_id and basename."""
    csv_path = _dataset_dir() / "metadata.csv"
    if not csv_path.is_file():
        return {}
    index: dict[str, dict[str, Any]] = {}
    with csv_path.open("r", encoding="utf-8", newline="") as fh:
        reader = csv.DictReader(fh)
        for row in reader:
            entry = {
                "image_id": row.get("image_id", ""),
                "common_name": row.get("common_name", ""),
                "scientific_name": row.get("scientific_name", ""),
                "plant_id": row.get("plant_id", ""),
                "botanical_family": row.get("botanical_family", ""),
                "genus": row.get("genus", ""),
                "leaf_shape": row.get("leaf_shape", ""),
                "leaf_margin": row.get("leaf_margin", ""),
                "leaf_color": row.get("leaf_color", ""),
                "leaf_texture": row.get("leaf_texture", ""),
                "plant_part": row.get("plant_part", ""),
                "health_condition": row.get("health_condition", ""),
                "medicinal_uses": row.get("medicinal_uses", ""),
                "image_path": row.get("image_path", ""),
                "width": int(row["width"]) if str(row.get("width", "")).isdigit() else None,
                "height": int(row["height"]) if str(row.get("height", "")).isdigit() else None,
                "split": row.get("split", ""),
                "source": row.get("source", ""),
                "license": row.get("license", ""),
                "class_label": row.get("class_label", ""),
            }
            img_id = entry["image_id"].upper()
            if img_id:
                index[img_id] = entry
            if entry["image_path"]:
                index[Path(entry["image_path"]).name.lower()] = entry
    return index


def lookup_leaf_image_details(filename: str | None) -> dict[str, Any] | None:
    """Match an uploaded filename (e.g., LEAF_03829.jpg) to exact metadata.csv details."""
    if not filename:
        return None
    idx = load_leaf_image_metadata_index()
    base = Path(filename).name.lower()
    stem = Path(filename).stem.upper()
    if base in idx or stem in idx:
        return idx.get(base) or idx.get(stem)
    m = re.search(r"(LEAF_\d+)", filename, re.IGNORECASE)
    if m:
        return idx.get(m.group(1).upper())
    return None


def lookup_species_details(query: str) -> list[dict[str, Any]]:
    """Find species records matching botanical, common, class_label, or medicinal uses."""
    q = query.strip().lower()
    if not q:
        return []
    matches: list[dict[str, Any]] = []
    for sp in load_species_catalog():
        haystack = " ".join(
            [
                sp["scientific_name"],
                sp["common_name"],
                sp["class_label"],
                sp["botanical_family"],
                sp["leaf_shape"],
                sp["medicinal_uses"],
            ]
        ).lower()
        if q in haystack:
            matches.append(sp)
    return matches[:15]


def get_bioclip_and_dataset_status() -> dict[str, Any]:
    """Inspect pulled bioclip_2_5_ayurvedic and medicinal_plant_dataset status."""
    species = load_species_catalog()
    images_index = load_leaf_image_metadata_index()
    unique_images = sum(1 for k in images_index if k.startswith("LEAF_"))

    bioclip_dir = _bioclip_dir()
    engine_py = bioclip_dir / "bioclip_engine.py"
    adapter_py = bioclip_dir / "ayurvedic_adapter.py"
    ckpt_pt = bioclip_dir / "models" / "bioclip25_ayurvedic_391.pt"
    report_json = bioclip_dir / "models" / "ayurvedic_training_report.json"

    training_summary: dict[str, Any] | None = None
    if report_json.is_file():
        try:
            rep = json.loads(report_json.read_text(encoding="utf-8"))
            ft_test = (rep.get("fine_tuned_best") or {}).get("test") or {}
            training_summary = {
                "model": rep.get("model"),
                "dataset_repo": rep.get("dataset_repo"),
                "num_classes": rep.get("num_classes"),
                "architecture": rep.get("architecture"),
                "test_top1_accuracy": ft_test.get("top1_accuracy"),
                "test_top5_accuracy": ft_test.get("top5_accuracy"),
                "test_macro_f1": ft_test.get("macro_f1"),
            }
        except (OSError, json.JSONDecodeError):
            training_summary = None

    sample_dir = _dataset_dir() / "images" / "test"
    local_sample_images = (
        [
            str(p.relative_to(EXTERNAL_AYURVEDIC_DIR)).replace("\\", "/")
            for p in sorted(sample_dir.rglob("*.jpg"))[:20]
        ]
        if sample_dir.is_dir()
        else []
    )

    open_clip_installed = importlib.util.find_spec("open_clip") is not None
    torch_installed = importlib.util.find_spec("torch") is not None

    return {
        "source_repo": "https://github.com/rishit-sadineni/Ayurvedic",
        "dataset_pulled": len(species) > 0,
        "species_count": len(species),
        "leaf_image_metadata_count": unique_images,
        "local_test_leaf_images": local_sample_images,
        "bioclip_source_pulled": engine_py.is_file() and adapter_py.is_file(),
        "bioclip_checkpoint_present": ckpt_pt.is_file(),
        "torch_installed": torch_installed,
        "open_clip_installed": open_clip_installed,
        "bioclip_live_inference_ready": (
            engine_py.is_file() and ckpt_pt.is_file() and torch_installed and open_clip_installed
        ),
        "training_benchmark": training_summary,
    }
