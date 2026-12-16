"""
Training pipeline for Skin Condition Image Classification (6 dermatology classes).
Reads strictly separated Train / Validation / Test manifests from datasets/processed/skin_images/.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any, Dict, List

ML_SERVICE_ROOT = Path(__file__).resolve().parents[2]
if str(ML_SERVICE_ROOT) not in sys.path:
    sys.path.insert(0, str(ML_SERVICE_ROOT))

from models.common.vision_cnn import train_vision_model

PROJECT_ROOT = ML_SERVICE_ROOT.parent
PROCESSED_DIR = PROJECT_ROOT / "datasets" / "processed" / "skin_images"
WEIGHTS_PATH = ML_SERVICE_ROOT / "weights" / "skin_condition_cnn.pt"
METRICS_PATH = ML_SERVICE_ROOT / "reports" / "skin_condition_metrics.json"


def _load_jsonl(path: Path) -> List[Dict[str, Any]]:
    if not path.exists():
        raise FileNotFoundError(f"Processed split not found: {path}. Run preprocess_skin_images.py first.")
    with path.open("r", encoding="utf-8") as f:
        return [json.loads(line) for line in f if line.strip()]


def train(epochs: int = 20) -> Dict[str, Any]:
    train_rows = _load_jsonl(PROCESSED_DIR / "train.jsonl")
    val_rows = _load_jsonl(PROCESSED_DIR / "validation.jsonl")
    test_rows = _load_jsonl(PROCESSED_DIR / "test.jsonl")
    classes = json.loads((PROCESSED_DIR / "classes.json").read_text(encoding="utf-8"))

    return train_vision_model(
        train_records=train_rows,
        val_records=val_rows,
        test_records=test_rows,
        class_entries=classes,
        checkpoint_path=WEIGHTS_PATH,
        metrics_path=METRICS_PATH,
        model_name="aurvedha-skin-mobilenetv3-v1",
        epochs=epochs,
        lr=1e-3,
    )


if __name__ == "__main__":
    train()
