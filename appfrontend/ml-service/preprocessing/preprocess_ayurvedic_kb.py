"""
Preprocessing script for Ayurvedic_Knowledge_Base.
Validates source registry, blank templates (without fabricating rows), and reference symptom-condition index.
"""

from __future__ import annotations

import csv
import json
from pathlib import Path
from typing import Dict, List

PROJECT_ROOT = Path(__file__).resolve().parents[2]
RAW_KB = PROJECT_ROOT / "datasets" / "raw" / "ayurvedic_kb" / "Ayurvedic_Knowledge_Base"
OUT_DIR = PROJECT_ROOT / "datasets" / "processed" / "ayurvedic_kb"


def run() -> Dict[str, object]:
    if not RAW_KB.exists():
        raise FileNotFoundError(f"Extracted Ayurvedic KB not found at {RAW_KB}. Run extract_and_validate.py first.")

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    data_dir = RAW_KB / "data"

    def read_csv(name: str) -> List[Dict[str, str]]:
        with (data_dir / name).open("r", encoding="utf-8-sig", newline="") as f:
            return list(csv.DictReader(f))

    conditions = read_csv("condition_classes_from_reference.csv")
    sources = read_csv("sources_from_reference.csv")
    symptom_index = read_csv("symptom_condition_index_from_reference.csv")

    plant_tpl = read_csv("plant_records_template.csv")
    mapping_tpl = read_csv("symptom_plant_mapping_template.csv")
    safety_tpl = read_csv("safety_review_template.csv")

    summary = {
        "condition_classes_count": len(conditions),
        "reference_sources_count": len(sources),
        "symptom_condition_index_count": len(symptom_index),
        "populated_plant_records": len(plant_tpl),
        "populated_mappings": len(mapping_tpl),
        "populated_safety_reviews": len(safety_tpl),
        "note": "Therapeutic templates remain intentionally blank until Phase 3 verified citation curation.",
    }

    (OUT_DIR / "conditions_reference.json").write_text(
        json.dumps(conditions, indent=2, ensure_ascii=False), encoding="utf-8"
    )
    (OUT_DIR / "sources_reference.json").write_text(
        json.dumps(sources, indent=2, ensure_ascii=False), encoding="utf-8"
    )
    (OUT_DIR / "symptom_condition_index.json").write_text(
        json.dumps(symptom_index, indent=2, ensure_ascii=False), encoding="utf-8"
    )
    (OUT_DIR / "kb_preprocess_summary.json").write_text(
        json.dumps(summary, indent=2), encoding="utf-8"
    )
    return summary


if __name__ == "__main__":
    res = run()
    print("[Preprocess Ayurvedic KB]", json.dumps(res, indent=2))
