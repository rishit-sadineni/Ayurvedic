"""
Preprocessing script for Skin_Condition_Image_Dataset.
Verifies image readability with OpenCV/PIL, preserves Patient_or_Group_ID Train/Validation/Test splits,
and generates clean split manifests in datasets/processed/skin_images/.
"""

from __future__ import annotations

import csv
import json
from collections import Counter
from pathlib import Path
from typing import Dict, List
from PIL import Image

PROJECT_ROOT = Path(__file__).resolve().parents[2]
RAW_DIR = PROJECT_ROOT / "datasets" / "raw" / "skin_images"
OUT_DIR = PROJECT_ROOT / "datasets" / "processed" / "skin_images"


def run(verify_decode: bool = True) -> Dict[str, object]:
    meta_path = RAW_DIR / "image_metadata.csv"
    classes_path = RAW_DIR / "condition_classes.csv"
    if not meta_path.exists():
        raise FileNotFoundError(f"Skin_Condition_Image_Dataset not extracted at {RAW_DIR}")

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    with classes_path.open("r", encoding="utf-8-sig", newline="") as f:
        classes = list(csv.DictReader(f))

    class_to_idx = {c["Class_Label"]: i for i, c in enumerate(classes)}
    id_to_label = {c["Condition_ID"]: c["Class_Label"] for c in classes}

    split_buckets: Dict[str, List[Dict[str, object]]] = {"Train": [], "Validation": [], "Test": []}
    class_counts = Counter()
    corrupt_files: List[str] = []

    with meta_path.open("r", encoding="utf-8-sig", newline="") as f:
        for row in csv.DictReader(f):
            split = row["Dataset_Split"]
            rel_path = row["Image_Path"]
            abs_path = RAW_DIR / rel_path
            if not abs_path.exists():
                raise FileNotFoundError(f"Missing skin image: {abs_path}")

            if verify_decode:
                try:
                    with Image.open(abs_path) as im:
                        im.verify()
                except Exception:
                    corrupt_files.append(rel_path)
                    continue

            cid = row["Condition_ID"]
            class_label = id_to_label[cid]
            split_buckets[split].append(
                {
                    "image_id": row["Image_ID"],
                    "abs_path": str(abs_path),
                    "rel_path": rel_path,
                    "condition_id": cid,
                    "condition_name": row["Condition_Name"],
                    "class_label": class_label,
                    "label_idx": class_to_idx[class_label],
                    "patient_or_group_id": row["Patient_or_Group_ID"],
                    "skin_tone_category": row["Skin_Tone_Category"],
                    "dataset_split": split,
                }
            )
            class_counts[class_label] += 1

    if corrupt_files:
        raise RuntimeError(f"Found {len(corrupt_files)} unreadable skin images: {corrupt_files[:5]}")

    for split_name, items in split_buckets.items():
        with (OUT_DIR / f"{split_name.lower()}.jsonl").open("w", encoding="utf-8") as out:
            for item in items:
                out.write(json.dumps(item) + "\n")

    (OUT_DIR / "classes.json").write_text(json.dumps(classes, indent=2), encoding="utf-8")
    summary = {
        "total_images": sum(len(v) for v in split_buckets.values()),
        "splits": {k: len(v) for k, v in split_buckets.items()},
        "class_distribution": dict(class_counts),
        "num_classes": len(classes),
        "corrupt_images": len(corrupt_files),
    }
    (OUT_DIR / "preprocess_summary.json").write_text(json.dumps(summary, indent=2), encoding="utf-8")
    return summary


if __name__ == "__main__":
    print("[Preprocess Skin Images]", json.dumps(run(), indent=2))
