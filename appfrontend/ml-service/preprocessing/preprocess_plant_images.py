"""
Preprocessing script for Medicinal_Plant_Leaf_Image_Dataset.
Verifies image decoding, preserves stratified Train / Validation / Test splits,
and generates clean split manifests in datasets/processed/plant_images/.
"""

from __future__ import annotations

import csv
import json
from collections import Counter
from pathlib import Path
from typing import Dict, List
from PIL import Image

PROJECT_ROOT = Path(__file__).resolve().parents[2]
RAW_DIR = PROJECT_ROOT / "datasets" / "raw" / "plant_images"
OUT_DIR = PROJECT_ROOT / "datasets" / "processed" / "plant_images"


def run(verify_decode: bool = True) -> Dict[str, object]:
    meta_path = RAW_DIR / "image_metadata.csv"
    classes_path = RAW_DIR / "plant_classes.csv"
    if not meta_path.exists():
        raise FileNotFoundError(f"Medicinal_Plant_Leaf_Image_Dataset not extracted at {RAW_DIR}")

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    with classes_path.open("r", encoding="utf-8-sig", newline="") as f:
        classes = list(csv.DictReader(f))

    class_to_idx = {c["Class_Label"]: i for i, c in enumerate(classes)}
    class_meta = {c["Class_Label"]: c for c in classes}

    split_buckets: Dict[str, List[Dict[str, object]]] = {"Train": [], "Validation": [], "Test": []}
    class_counts = Counter()
    corrupt_files: List[str] = []

    with meta_path.open("r", encoding="utf-8-sig", newline="") as f:
        for row in csv.DictReader(f):
            split = row["Dataset_Split"]
            rel_path = row["Image_Path"]
            abs_path = RAW_DIR / rel_path
            if not abs_path.exists():
                raise FileNotFoundError(f"Missing plant image: {abs_path}")

            if verify_decode:
                try:
                    with Image.open(abs_path) as im:
                        im.verify()
                except Exception:
                    corrupt_files.append(rel_path)
                    continue

            lbl = row["Class_Label"]
            c_info = class_meta[lbl]
            split_buckets[split].append(
                {
                    "image_id": row["Image_ID"],
                    "abs_path": str(abs_path),
                    "rel_path": rel_path,
                    "plant_id": row["Plant_ID"],
                    "class_label": lbl,
                    "common_name": c_info["Common_Name"],
                    "scientific_name": c_info["Scientific_Name"],
                    "botanical_family": c_info["Botanical_Family"],
                    "label_idx": class_to_idx[lbl],
                    "lighting_condition": row.get("Lighting_Condition", ""),
                    "dataset_split": split,
                }
            )
            class_counts[lbl] += 1

    if corrupt_files:
        raise RuntimeError(f"Found {len(corrupt_files)} unreadable plant images: {corrupt_files[:5]}")

    for split_name, items in split_buckets.items():
        with (OUT_DIR / f"{split_name.lower()}.jsonl").open("w", encoding="utf-8") as out:
            for item in items:
                out.write(json.dumps(item) + "\n")

    (OUT_DIR / "classes.json").write_text(json.dumps(classes, indent=2), encoding="utf-8")
    summary = {
        "total_images": sum(len(v) for v in split_buckets.values()),
        "splits": {k: len(v) for k, v in split_buckets.items()},
        "num_classes": len(classes),
        "min_per_class": min(class_counts.values()),
        "max_per_class": max(class_counts.values()),
        "corrupt_images": len(corrupt_files),
    }
    (OUT_DIR / "preprocess_summary.json").write_text(json.dumps(summary, indent=2), encoding="utf-8")
    return summary


if __name__ == "__main__":
    print("[Preprocess Plant Images]", json.dumps(run(), indent=2))
