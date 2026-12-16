"""
Preprocessing script for Symptom_Text_Dataset (English + Telugu).
Preserves official Train / Validation / Test splits strictly without leakage.
Uses Original_User_Input so both English and Telugu script inputs are preserved for training.
"""

from __future__ import annotations

import csv
import json
import re
from collections import Counter
from pathlib import Path
from typing import Dict, List

PROJECT_ROOT = Path(__file__).resolve().parents[2]
RAW_DIR = PROJECT_ROOT / "datasets" / "raw" / "symptom_text"
OUT_DIR = PROJECT_ROOT / "datasets" / "processed" / "symptom_text"


def clean_bilingual_text(text: str) -> str:
    # Normalize whitespace and zero-width characters while keeping Telugu Unicode (U+0C00-U+0C7F) intact
    text = text.replace("\u200c", "").replace("\u200d", "")
    return re.sub(r"\s+", " ", text.strip())


def run() -> Dict[str, object]:
    csv_path = RAW_DIR / "symptom_records.csv"
    cond_path = RAW_DIR / "condition_classes.csv"
    if not csv_path.exists():
        raise FileNotFoundError(f"Symptom_Text_Dataset not extracted at {RAW_DIR}")

    OUT_DIR.mkdir(parents=True, exist_ok=True)

    with cond_path.open("r", encoding="utf-8-sig", newline="") as f:
        conditions = list(csv.DictReader(f))
    condition_lookup = {c["Condition_ID"]: c for c in conditions}

    split_buckets: Dict[str, List[Dict[str, object]]] = {"Train": [], "Validation": [], "Test": []}
    lang_by_split: Dict[str, Counter] = {"Train": Counter(), "Validation": Counter(), "Test": Counter()}
    all_rows: List[Dict[str, str]] = []

    with csv_path.open("r", encoding="utf-8-sig", newline="") as f:
        all_rows = list(csv.DictReader(f))

    train_shas = {r["SHA256"] for r in all_rows if r["Dataset_Split"] == "Train"}
    excluded_cross_split_dups: List[str] = []

    for row in all_rows:
        split = row["Dataset_Split"]
        if split not in split_buckets:
            raise ValueError(f"Unexpected Dataset_Split: {split}")

        # Prevent Train->Validation/Test leakage for identical SHA256 text rows without modifying source CSV
        if split in ("Validation", "Test") and row["SHA256"] in train_shas:
            excluded_cross_split_dups.append(row["Record_ID"])
            continue

        raw_text = clean_bilingual_text(row["Original_User_Input"])
        if not raw_text:
            continue

        cid = row["Condition_ID"]
        cond_meta = condition_lookup.get(cid, {})
        record = {
            "record_id": row["Record_ID"],
            "text": raw_text,
            "normalized_english_gloss": clean_bilingual_text(row["Normalized_Text"]).lower(),
            "language": row["Language"],
            "condition_id": cid,
            "condition_label": row["Condition_Label"],
            "clinical_category": cond_meta.get("Clinical_Code_or_Category", ""),
            "default_urgency_level": int(cond_meta.get("Default_Urgency_Level") or 4),
            "symptom_names": row["Symptom_Names"],
            "medical_warning_signs": row["Medical_Warning_Signs"],
            "case_group_id": row["Case_Group_ID"],
            "dataset_split": split,
        }
        split_buckets[split].append(record)
        lang_by_split[split][row["Language"]] += 1

    for split_name, items in split_buckets.items():
        out_file = OUT_DIR / f"{split_name.lower()}.jsonl"
        with out_file.open("w", encoding="utf-8") as out:
            for item in items:
                out.write(json.dumps(item, ensure_ascii=False) + "\n")

    (OUT_DIR / "condition_classes.json").write_text(
        json.dumps(conditions, indent=2, ensure_ascii=False), encoding="utf-8"
    )

    summary = {
        "total_processed": sum(len(v) for v in split_buckets.values()),
        "splits": {k: len(v) for k, v in split_buckets.items()},
        "languages_per_split": {k: dict(v) for k, v in lang_by_split.items()},
        "excluded_train_sha256_duplicates": excluded_cross_split_dups,
        "num_classes": len(conditions),
    }
    (OUT_DIR / "preprocess_summary.json").write_text(json.dumps(summary, indent=2), encoding="utf-8")
    return summary


if __name__ == "__main__":
    print("[Preprocess Symptom Text]", json.dumps(run(), indent=2))
