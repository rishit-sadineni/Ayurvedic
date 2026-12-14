"""Download and extract a balanced subset (900 images) of medicinal leaf images."""

from __future__ import annotations

import io
import json
import random
from collections import defaultdict
from pathlib import Path

import pyarrow.parquet as pq
from huggingface_hub import hf_hub_download
from PIL import Image

DATASET_ID = "Project-AgML/medicinal_leaf_species_classification"
PARQUET_FILE = "raw/train-00000-of-00001.parquet"

CLASS_MAP = {
    0: {
        "name": "Arjun Leaf",
        "scientific": "Terminalia arjuna",
        "folder": "Arjun_Leaf",
    },
    1: {
        "name": "Curry Leaf",
        "scientific": "Murraya koenigii",
        "folder": "Curry_Leaf",
    },
    2: {
        "name": "Marsh Pennywort Leaf",
        "scientific": "Hydrocotyle vulgaris",
        "folder": "Marsh_Pennywort_Leaf",
    },
    3: {
        "name": "Mint Leaf",
        "scientific": "Mentha",
        "folder": "Mint_Leaf",
    },
    4: {
        "name": "Neem Leaf",
        "scientific": "Azadirachta indica",
        "folder": "Neem_Leaf",
    },
    5: {
        "name": "Rubble Leaf",
        "scientific": "Kalanchoe pinnata",
        "folder": "Rubble_Leaf",
    },
}


def extract_dataset(
    output_dir: Path,
    per_class: int = 150,
    seed: int = 42,
) -> dict:
    try:
        parquet_path = hf_hub_download(
            DATASET_ID, PARQUET_FILE, repo_type="dataset", local_files_only=True
        )
    except Exception:
        parquet_path = hf_hub_download(DATASET_ID, PARQUET_FILE, repo_type="dataset")

    table = pq.read_table(parquet_path)
    labels = table["label"].to_pylist()
    images_col = table["image"].to_pylist()

    by_label: dict[int, list[int]] = defaultdict(list)
    for idx, lbl in enumerate(labels):
        by_label[int(lbl)].append(idx)

    rng = random.Random(seed)
    output_dir.mkdir(parents=True, exist_ok=True)
    manifest = {
        "dataset_id": DATASET_ID,
        "split": "raw",
        "seed": seed,
        "per_class": per_class,
        "classes": CLASS_MAP,
        "samples": [],
    }

    for lbl_id in sorted(CLASS_MAP.keys()):
        meta = CLASS_MAP[lbl_id]
        indices = list(by_label[lbl_id])
        rng.shuffle(indices)
        chosen = indices[:per_class]

        cls_dir = output_dir / meta["folder"]
        cls_dir.mkdir(parents=True, exist_ok=True)

        for rank, row_idx in enumerate(chosen):
            img_entry = images_col[row_idx]
            raw_bytes = img_entry["bytes"] if isinstance(img_entry, dict) else img_entry
            img = Image.open(io.BytesIO(raw_bytes)).convert("RGB")
            fname = f"{meta['folder']}_{rank:04d}.jpg"
            rel_path = f"{meta['folder']}/{fname}"
            img.save(cls_dir / fname, format="JPEG", quality=95)
            manifest["samples"].append(
                {
                    "id": len(manifest["samples"]),
                    "row_index": row_idx,
                    "label_id": lbl_id,
                    "label_name": meta["name"],
                    "scientific_name": meta["scientific"],
                    "relative_path": rel_path,
                }
            )

    manifest["total_images"] = len(manifest["samples"])
    (output_dir / "manifest.json").write_text(
        json.dumps(manifest, indent=2), encoding="utf-8"
    )
    return manifest


if __name__ == "__main__":
    out = Path(__file__).resolve().parent / "benchmark_data" / "medicinal_leaves"
    info = extract_dataset(out, per_class=150, seed=42)
    print(f"Extracted {info['total_images']} images into {out}")
