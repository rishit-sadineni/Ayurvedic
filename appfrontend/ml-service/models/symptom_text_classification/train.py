"""
Training pipeline for Symptom Text Classification (English + Telugu, 74 conditions).
Reads strictly separated Train / Validation / Test JSONL files from
datasets/processed/symptom_text/ and saves trained model + metrics.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any, Dict, List, Tuple

import joblib
import numpy as np
from sklearn.feature_extraction.text import TfidfVectorizer
from sklearn.linear_model import LogisticRegression
from sklearn.metrics import accuracy_score, classification_report, f1_score
from sklearn.pipeline import FeatureUnion, Pipeline

PROJECT_ROOT = Path(__file__).resolve().parents[3]
PROCESSED_DIR = PROJECT_ROOT / "datasets" / "processed" / "symptom_text"
WEIGHTS_DIR = PROJECT_ROOT / "ml-service" / "weights"
REPORTS_DIR = PROJECT_ROOT / "ml-service" / "reports"


def load_jsonl(path: Path) -> List[Dict[str, Any]]:
    if not path.exists():
        raise FileNotFoundError(f"Processed split not found: {path}. Run preprocessing first.")
    with path.open("r", encoding="utf-8") as f:
        return [json.loads(line) for line in f if line.strip()]


def build_pipeline() -> Pipeline:
    # Combine word n-grams (English & spaced Telugu) + character n-grams (Telugu script morphology)
    features = FeatureUnion(
        [
            (
                "word_tfidf",
                TfidfVectorizer(
                    ngram_range=(1, 2),
                    min_df=2,
                    max_features=45000,
                    sublinear_tf=True,
                ),
            ),
            (
                "char_tfidf",
                TfidfVectorizer(
                    analyzer="char_wb",
                    ngram_range=(3, 5),
                    min_df=3,
                    max_features=55000,
                    sublinear_tf=True,
                ),
            ),
        ]
    )
    clf = LogisticRegression(
        C=4.0,
        max_iter=600,
        class_weight="balanced",
        random_state=42,
    )
    return Pipeline([("features", features), ("clf", clf)])


def evaluate_split(
    pipeline: Pipeline, rows: List[Dict[str, Any]], split_name: str
) -> Dict[str, Any]:
    texts = [r["text"] for r in rows]
    y_true = [r["condition_id"] for r in rows]
    langs = [r["language"] for r in rows]

    y_pred = pipeline.predict(texts)
    proba = pipeline.predict_proba(texts)
    classes = list(pipeline.classes_)
    class_idx = {c: i for i, c in enumerate(classes)}

    # Top-3 accuracy
    top3_hits = 0
    for i, true_lbl in enumerate(y_true):
        top3_indices = np.argsort(proba[i])[::-1][:3]
        if class_idx.get(true_lbl) in top3_indices:
            top3_hits += 1

    per_lang = {}
    for lang in ("en", "te"):
        idx = [i for i, l in enumerate(langs) if l == lang]
        if idx:
            per_lang[lang] = {
                "count": len(idx),
                "accuracy": round(
                    accuracy_score([y_true[i] for i in idx], [y_pred[i] for i in idx]), 4
                ),
                "macro_f1": round(
                    f1_score(
                        [y_true[i] for i in idx],
                        [y_pred[i] for i in idx],
                        average="macro",
                        zero_division=0,
                    ),
                    4,
                ),
            }

    return {
        "split": split_name,
        "count": len(rows),
        "accuracy": round(float(accuracy_score(y_true, y_pred)), 4),
        "top3_accuracy": round(top3_hits / max(1, len(rows)), 4),
        "macro_f1": round(float(f1_score(y_true, y_pred, average="macro", zero_division=0)), 4),
        "weighted_f1": round(float(f1_score(y_true, y_pred, average="weighted", zero_division=0)), 4),
        "per_language": per_lang,
    }


def train() -> Dict[str, Any]:
    train_rows = load_jsonl(PROCESSED_DIR / "train.jsonl")
    val_rows = load_jsonl(PROCESSED_DIR / "validation.jsonl")
    test_rows = load_jsonl(PROCESSED_DIR / "test.jsonl")

    conditions = json.loads((PROCESSED_DIR / "condition_classes.json").read_text(encoding="utf-8"))
    condition_meta = {
        c["Condition_ID"]: {
            "condition_label": c["Condition_Label"],
            "clinical_category": c["Clinical_Code_or_Category"],
            "default_urgency_level": int(c["Default_Urgency_Level"]),
        }
        for c in conditions
    }

    print(f"[Symptom NLP] Training TF-IDF + LogisticRegression on {len(train_rows)} records...")
    pipeline = build_pipeline()
    pipeline.fit([r["text"] for r in train_rows], [r["condition_id"] for r in train_rows])

    val_metrics = evaluate_split(pipeline, val_rows, "Validation")
    test_metrics = evaluate_split(pipeline, test_rows, "Test")

    WEIGHTS_DIR.mkdir(parents=True, exist_ok=True)
    REPORTS_DIR.mkdir(parents=True, exist_ok=True)

    artifact = {
        "pipeline": pipeline,
        "condition_meta": condition_meta,
        "model_name": "aurvedha-bilingual-symptom-tfidf-logreg-v1",
        "metrics": {"validation": val_metrics, "test": test_metrics},
    }
    model_path = WEIGHTS_DIR / "symptom_text_model.joblib"
    joblib.dump(artifact, model_path, compress=3)

    report = {
        "model_name": artifact["model_name"],
        "artifact_path": str(model_path),
        "num_classes": len(pipeline.classes_),
        "train_count": len(train_rows),
        "validation": val_metrics,
        "test": test_metrics,
    }
    (REPORTS_DIR / "symptom_text_metrics.json").write_text(
        json.dumps(report, indent=2), encoding="utf-8"
    )
    print("[Symptom NLP] Evaluation:", json.dumps({"validation": val_metrics, "test": test_metrics}, indent=2))
    return report


if __name__ == "__main__":
    train()
