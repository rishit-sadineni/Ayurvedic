import re
from pathlib import Path
from typing import Any, Dict, List, Optional

import joblib
import numpy as np

WEIGHTS_PATH = Path(__file__).resolve().parents[2] / "weights" / "symptom_text_model.joblib"

RED_FLAG_TERMS = [
    "chest pain",
    "difficulty breathing",
    "shortness of breath",
    "choking",
    "anaphylaxis",
    "unconscious",
    "severe bleeding",
    "శ్వాస తీసుకోవడం కష్టం",
    "ఛాతీ నొప్పి",
]


def detect_language(text: str, requested_language: str = "auto") -> str:
    if requested_language in ("en", "te"):
        return requested_language
    if re.search(r"[\u0C00-\u0C7F]", text):
        return "te"
    return "en"


class SymptomTextClassifier:
    """
    Bilingual (English + Telugu) Symptom Text Classifier across 74 condition classes.
    Loads trained TF-IDF + LogisticRegression artifact when present; falls back cleanly otherwise.
    """

    def __init__(self):
        self._artifact: Optional[Dict[str, Any]] = None
        self.model_name = "aurvedha-symptom-nlp (Untrained Mock Fallback)"
        self.model_status = "mock_placeholder_untrained"
        self.is_mock = True
        self._load_weights_if_present()

    def _load_weights_if_present(self) -> None:
        if not WEIGHTS_PATH.exists():
            return
        artifact = joblib.load(WEIGHTS_PATH)
        self._artifact = artifact
        self.model_name = artifact.get("model_name", "aurvedha-bilingual-symptom-tfidf-logreg-v1")
        self.model_status = "trained_model"
        self.is_mock = False

    def reload(self) -> bool:
        self._load_weights_if_present()
        return not self.is_mock

    def predict(self, text: str, language: str = "auto") -> Dict[str, Any]:
        cleaned = re.sub(r"\s+", " ", text.replace("\u200c", "").replace("\u200d", "").strip())
        detected = detect_language(cleaned, language)
        tokens = [t for t in re.split(r"[\s,.;:!?]+", cleaned.lower()) if t][:15]
        red_flag = any(term in cleaned.lower() for term in RED_FLAG_TERMS)

        if self._artifact is not None and not self.is_mock:
            pipeline = self._artifact["pipeline"]
            cond_meta = self._artifact["condition_meta"]
            probs = pipeline.predict_proba([cleaned])[0]
            classes = list(pipeline.classes_)
            top_indices = np.argsort(probs)[::-1][:3]

            predictions: List[Dict[str, Any]] = []
            for rank, idx in enumerate(top_indices, start=1):
                cid = str(classes[idx])
                meta = cond_meta.get(cid, {})
                label = meta.get("condition_label", cid)
                predictions.append(
                    {
                        "rank": rank,
                        "id": cid,
                        "label": cid,
                        "display_name": label,
                        "confidence": round(float(probs[idx]), 4),
                        "is_mock": False,
                        "metadata": {
                            "condition_id": cid,
                            "condition_label": label,
                            "clinical_category": meta.get("clinical_category", ""),
                            "default_urgency_level": meta.get("default_urgency_level", 4),
                        },
                    }
                )

            return {
                "modality": "symptom",
                "model_name": self.model_name,
                "model_status": self.model_status,
                "is_mock": False,
                "evaluation_summary": self._artifact.get("metrics"),
                "predictions": predictions,
                "explanation": {
                    "method": "Bilingual Word + Character TF-IDF Attribution",
                    "summary": (
                        f"Classified {detected.upper()} symptom narrative into '{predictions[0]['display_name']}' "
                        f"({predictions[0]['id']}) using {len(tokens)} extracted tokens."
                    ),
                    "tokens": tokens,
                    "detected_language": detected,
                    "red_flag_warning": red_flag,
                },
                "input_metadata": {
                    "detected_language": detected,
                    "normalized_text": cleaned.lower(),
                    "char_length": len(cleaned),
                },
                "safety_notice": (
                    "Symptom classification is for educational information and triage awareness only; "
                    "seek licensed clinical care for diagnosis or urgent symptoms."
                ),
                "limitations": [
                    "Trained on 74 Symptom_Text_Dataset conditions (5,592 English + 1,012 Telugu records); uncommon conditions outside these 74 classes are not covered.",
                    "Short or ambiguous symptom descriptions reduce confidence separation across differential candidates.",
                ],
            }

        # Honest fallback if weights missing
        fallback_preds = [
            {
                "rank": 1,
                "id": "C09",
                "label": "C09",
                "display_name": "Allergy",
                "confidence": 0.34,
                "is_mock": True,
                "metadata": {"condition_id": "C09", "condition_label": "Allergy", "default_urgency_level": 4},
            }
        ]
        return {
            "modality": "symptom",
            "model_name": self.model_name,
            "model_status": self.model_status,
            "is_mock": True,
            "evaluation_summary": None,
            "predictions": fallback_preds,
            "explanation": {
                "method": "Untrained Mock Placeholder",
                "summary": "Model weights symptom_text_model.joblib not found.",
                "tokens": tokens,
                "detected_language": detected,
                "red_flag_warning": red_flag,
            },
            "input_metadata": {"detected_language": detected, "normalized_text": cleaned.lower()},
            "safety_notice": "Untrained mock placeholder. Run training script first.",
            "limitations": ["Weights file symptom_text_model.joblib has not been generated yet."],
        }
