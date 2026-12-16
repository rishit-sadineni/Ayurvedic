"""Run validation and all four dataset preprocessing pipelines in sequence."""

from __future__ import annotations

import json
import sys
from pathlib import Path

ML_SERVICE_ROOT = Path(__file__).resolve().parents[1]
if str(ML_SERVICE_ROOT) not in sys.path:
    sys.path.insert(0, str(ML_SERVICE_ROOT))

from datasets_tools.extract_and_validate import main as extract_and_validate_main
from preprocessing import (
    preprocess_ayurvedic_kb,
    preprocess_plant_images,
    preprocess_skin_images,
    preprocess_symptom_text,
)


def main():
    extract_and_validate_main()
    summaries = {
        "ayurvedic_kb": preprocess_ayurvedic_kb.run(),
        "symptom_text": preprocess_symptom_text.run(),
        "skin_images": preprocess_skin_images.run(),
        "plant_images": preprocess_plant_images.run(),
    }
    print("\n=== ALL 4 PREPROCESSING SUMMARIES ===")
    print(json.dumps(summaries, indent=2))


if __name__ == "__main__":
    main()
