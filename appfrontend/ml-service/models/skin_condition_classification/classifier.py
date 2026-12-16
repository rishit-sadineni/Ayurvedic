import hashlib
from pathlib import Path
from typing import Any, Dict, List, Optional

import torch

from app.utils.image_utils import build_mock_gradcam_svg, inspect_uploaded_image
from models.common.vision_cnn import build_aurvedha_cnn, predict_with_gradcam

WEIGHTS_PATH = Path(__file__).resolve().parents[2] / "weights" / "skin_condition_cnn.pt"

SKIN_CLASSES: List[Dict[str, str]] = [
    {"Condition_ID": "P01", "Condition_Name": "Acne", "Class_Label": "acne"},
    {"Condition_ID": "P02", "Condition_Name": "Eczema", "Class_Label": "eczema"},
    {"Condition_ID": "P03", "Condition_Name": "Psoriasis", "Class_Label": "psoriasis"},
    {"Condition_ID": "P04", "Condition_Name": "Vitiligo", "Class_Label": "vitiligo"},
    {"Condition_ID": "P05", "Condition_Name": "Contact Dermatitis", "Class_Label": "contact_dermatitis"},
    {"Condition_ID": "P06", "Condition_Name": "Normal Skin", "Class_Label": "normal_skin"},
]


class SkinConditionClassifier:
    """
    Skin Condition Image Classifier (6 dermatology classes).
    Uses trained MobileNetV3-Small PyTorch weights + real OpenCV Grad-CAM when available.
    """

    def __init__(self):
        self._model = None
        self._classes: List[Dict[str, Any]] = SKIN_CLASSES
        self._metrics: Optional[Dict[str, Any]] = None
        self.model_name = "aurvedha-skin-vision (Untrained Mock Fallback)"
        self.model_status = "mock_placeholder_untrained"
        self.is_mock = True
        self._load_weights_if_present()

    def _load_weights_if_present(self) -> None:
        if not WEIGHTS_PATH.exists():
            return
        ckpt = torch.load(WEIGHTS_PATH, map_location="cpu", weights_only=False)
        classes = ckpt["classes"]
        model = build_aurvedha_cnn(num_classes=len(classes), pretrained_backbone=False)
        model.load_state_dict(ckpt["state_dict"])
        model.eval()

        self._model = model
        self._classes = classes
        self._metrics = ckpt.get("metrics")
        self.model_name = ckpt.get("model_name", "aurvedha-skin-mobilenetv3-v1")
        self.model_status = "trained_model"
        self.is_mock = False

    def reload(self) -> bool:
        self._load_weights_if_present()
        return not self.is_mock

    def predict(self, image_bytes: bytes, filename: str, content_type: str | None = None) -> Dict[str, Any]:
        inspection = inspect_uploaded_image(image_bytes, filename, content_type)
        if inspection.get("width") is None:
            raise ValueError("Uploaded file could not be decoded as a valid image.")

        if self._model is not None and not self.is_mock:
            out = predict_with_gradcam(self._model, image_bytes, top_k=3)
            predictions = []
            for rank, (idx, conf) in enumerate(zip(out["top_indices"], out["top_confidences"]), start=1):
                c = self._classes[idx]
                cid = c.get("Condition_ID", "")
                cname = c.get("Condition_Name", "")
                lbl = c.get("Class_Label", "")
                predictions.append(
                    {
                        "rank": rank,
                        "id": cid,
                        "label": lbl,
                        "display_name": cname,
                        "confidence": conf,
                        "is_mock": False,
                        "metadata": {
                            "condition_id": cid,
                            "condition_name": cname,
                            "class_label": lbl,
                        },
                    }
                )
            gradcam = {
                "available": True,
                "is_mock": False,
                "method": "Grad-CAM (MobileNetV3 last convolutional block)",
                "target_layer": "features[-1]",
                "summary": f"Computed spatial Grad-CAM localization for top screening class {predictions[0]['display_name']}.",
                "attention_regions": out["attention_regions"],
                "heatmap_preview_data_url": out["gradcam_data_url"],
            }
            return {
                "modality": "skin",
                "model_name": self.model_name,
                "model_status": self.model_status,
                "is_mock": False,
                "evaluation_summary": self._metrics,
                "predictions": predictions,
                "explanation": {
                    "method": "Grad-CAM Visual Attribution",
                    "summary": gradcam["summary"],
                    "gradcam": gradcam,
                },
                "input_metadata": inspection,
                "safety_notice": (
                    "Skin image screening output is NOT a confirmed medical diagnosis. Visible lesions overlap "
                    "across dermatological conditions; consult a licensed dermatologist."
                ),
                "limitations": [
                    "Trained exclusively on 6 dataset classes (Acne, Eczema, Psoriasis, Vitiligo, Contact Dermatitis, Normal Skin).",
                    "Flash glare, skin-tone lighting variation, and out-of-distribution lesions may cause misclassification.",
                ],
            }

        digest = hashlib.sha256(image_bytes or filename.encode("utf-8")).digest()
        base_idx = digest[1] % len(SKIN_CLASSES)
        picks = [SKIN_CLASSES[base_idx], SKIN_CLASSES[(base_idx + 1) % 6], SKIN_CLASSES[(base_idx + 4) % 6]]
        confs = [0.58, 0.25, 0.11]
        predictions = [
            {
                "rank": i + 1,
                "id": picks[i]["Condition_ID"],
                "label": picks[i]["Class_Label"],
                "display_name": picks[i]["Condition_Name"],
                "confidence": confs[i],
                "is_mock": True,
                "metadata": picks[i],
            }
            for i in range(3)
        ]
        regions = [{"region": "mock_surface", "x_percent": 50, "y_percent": 50, "weight": 0.7}]
        gradcam = {
            "available": True,
            "is_mock": True,
            "method": "Grad-CAM (Untrained Mock Placeholder)",
            "target_layer": "features[-1]",
            "summary": "Model weights not found; returning clearly labelled mock preview.",
            "attention_regions": regions,
            "heatmap_preview_data_url": build_mock_gradcam_svg("Untrained Mock", regions),
        }
        return {
            "modality": "skin",
            "model_name": self.model_name,
            "model_status": self.model_status,
            "is_mock": True,
            "evaluation_summary": None,
            "predictions": predictions,
            "explanation": {"method": "Mock Placeholder", "summary": gradcam["summary"], "gradcam": gradcam},
            "input_metadata": inspection,
            "safety_notice": "Untrained mock placeholder. Run training script to generate skin_condition_cnn.pt.",
            "limitations": ["Weights file skin_condition_cnn.pt has not been generated yet."],
        }
