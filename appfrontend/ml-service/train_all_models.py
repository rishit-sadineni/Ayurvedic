"""Run all three Phase 2 model training pipelines and generate a combined evaluation report."""

from __future__ import annotations

import json
import sys
from pathlib import Path

ML_SERVICE_ROOT = Path(__file__).resolve().parent
if str(ML_SERVICE_ROOT) not in sys.path:
    sys.path.insert(0, str(ML_SERVICE_ROOT))

from models.plant_classification.train import train as train_plant
from models.skin_condition_classification.train import train as train_skin
from models.symptom_text_classification.train import train as train_symptom


def main():
    symptom_rep = train_symptom()
    skin_rep = train_skin(epochs=20)
    plant_rep = train_plant(epochs=25)

    combined = {
        "symptom_text_classification": symptom_rep,
        "skin_condition_classification": skin_rep,
        "plant_classification": plant_rep,
    }
    reports_dir = ML_SERVICE_ROOT / "reports"
    reports_dir.mkdir(parents=True, exist_ok=True)
    (reports_dir / "model_evaluation_report.json").write_text(
        json.dumps(combined, indent=2), encoding="utf-8"
    )

    md = f"""# AURVEDHA — Phase 2 Model Evaluation Report

All three models were trained exclusively on their preserved `Train` splits, tuned on `Validation`, and evaluated once on held-out `Test` splits.

## 1. Symptom Text Classification (English + Telugu, {symptom_rep['num_classes']} classes)
- **Model:** `{symptom_rep['model_name']}`
- **Train Records:** {symptom_rep['train_count']}
- **Validation Accuracy:** {symptom_rep['validation']['accuracy']:.4f} (Top-3: {symptom_rep['validation']['top3_accuracy']:.4f}, Macro-F1: {symptom_rep['validation']['macro_f1']:.4f})
- **Test Accuracy:** {symptom_rep['test']['accuracy']:.4f} (Top-3: {symptom_rep['test']['top3_accuracy']:.4f}, Macro-F1: {symptom_rep['test']['macro_f1']:.4f})
- **Test Per-Language Accuracy:** EN={symptom_rep['test']['per_language'].get('en', {}).get('accuracy', 'N/A')} | TE={symptom_rep['test']['per_language'].get('te', {}).get('accuracy', 'N/A')}

## 2. Skin Condition Image Classification ({skin_rep['num_classes']} classes)
- **Model:** `{skin_rep['model_name']}`
- **Train Images:** {skin_rep['train_count']}
- **Validation Accuracy:** {skin_rep['validation']['accuracy']:.4f} (Top-3: {skin_rep['validation']['top3_accuracy']:.4f}, Macro-F1: {skin_rep['validation']['macro_f1']:.4f})
- **Test Accuracy:** {skin_rep['test']['accuracy']:.4f} (Top-3: {skin_rep['test']['top3_accuracy']:.4f}, Macro-F1: {skin_rep['test']['macro_f1']:.4f})

## 3. Medicinal Plant Leaf Image Classification ({plant_rep['num_classes']} species)
- **Model:** `{plant_rep['model_name']}`
- **Train Images:** {plant_rep['train_count']}
- **Validation Accuracy:** {plant_rep['validation']['accuracy']:.4f} (Top-3: {plant_rep['validation']['top3_accuracy']:.4f}, Macro-F1: {plant_rep['validation']['macro_f1']:.4f})
- **Test Accuracy:** {plant_rep['test']['accuracy']:.4f} (Top-3: {plant_rep['test']['top3_accuracy']:.4f}, Macro-F1: {plant_rep['test']['macro_f1']:.4f})
"""
    (reports_dir / "model_evaluation_report.md").write_text(md, encoding="utf-8")
    print("\n=== SAVED COMBINED MODEL EVALUATION REPORT ===")


if __name__ == "__main__":
    main()
