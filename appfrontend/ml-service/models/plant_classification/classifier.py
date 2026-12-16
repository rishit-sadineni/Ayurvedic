import hashlib
import json
from pathlib import Path
from typing import Any, Dict, List, Optional

import torch

from app.utils.image_utils import build_mock_gradcam_svg, inspect_uploaded_image
from models.common.vision_cnn import build_aurvedha_cnn, predict_with_gradcam

_CLASSES_FILE = Path(__file__).with_name("classes.json")
with _CLASSES_FILE.open("r", encoding="utf-8") as _f:
    _RAW_CLASSES = json.load(_f)

WEIGHTS_PATH = Path(__file__).resolve().parents[2] / "weights" / "plant_leaf_cnn.pt"

PLANT_CLASSES: List[Dict[str, str]] = [
    {
        "plant_id": row["Plant_ID"],
        "class_label": row["Class_Label"],
        "common_name": row["Common_Name"],
        "scientific_name": row["Scientific_Name"],
        "botanical_family": row.get("Botanical_Family", ""),
    }
    for row in _RAW_CLASSES
]


class PlantLeafClassifier:
    """
    Medicinal Plant Leaf Classifier (40 species, DIMPSAR subset).
    Uses trained MobileNetV3-Small PyTorch weights + real OpenCV Grad-CAM when available;
    falls back cleanly to clearly labelled mock output if weights have not been trained yet.
    """

    def __init__(self):
        self._model = None
        self._classes: List[Dict[str, Any]] = PLANT_CLASSES
        self._metrics: Optional[Dict[str, Any]] = None
        self.model_name = "aurvedha-plant-leaf-cnn (Untrained Mock Fallback)"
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
        self.model_name = ckpt.get("model_name", "aurvedha-plant-mobilenetv3-v1")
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
                common = c.get("Common_Name") or c.get("common_name", "")
                sci = c.get("Scientific_Name") or c.get("scientific_name", "")
                pid = c.get("Plant_ID") or c.get("plant_id", "")
                lbl = c.get("Class_Label") or c.get("class_label", "")
                predictions.append(
                    {
                        "rank": rank,
                        "id": pid,
                        "label": lbl,
                        "display_name": f"{common} ({sci})",
                        "confidence": conf,
                        "is_mock": False,
                        "metadata": {
                            "plant_id": pid,
                            "class_label": lbl,
                            "common_name": common,
                            "scientific_name": sci,
                            "botanical_family": c.get("Botanical_Family") or c.get("botanical_family", ""),
                        },
                    }
                )
            gradcam = {
                "available": True,
                "is_mock": False,
                "method": "Grad-CAM (MobileNetV3 last convolutional block)",
                "target_layer": "features[-1]",
                "summary": f"Computed gradient-weighted spatial attention map for top prediction {predictions[0]['display_name']}.",
                "attention_regions": out["attention_regions"],
                "heatmap_preview_data_url": out["gradcam_data_url"],
            }
            return {
                "modality": "plant",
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
                    "Botanical species predictions support educational identification only; verify wild plant "
                    "specimens before any human contact or preparation."
                ),
                "limitations": [
                    "Trained on 40 DIMPSAR Indian medicinal plant leaf species; species outside these 40 classes will map to the closest visual match.",
                    "Severe shadows, motion blur, or occluded leaves can reduce classification confidence.",
                ],
            }

        # Honest fallback if checkpoint not trained yet
        digest = hashlib.sha256(image_bytes or filename.encode("utf-8")).digest()
        base_idx = digest[0] % len(PLANT_CLASSES)
        picks = [
            PLANT_CLASSES[base_idx],
            PLANT_CLASSES[(base_idx + 3) % len(PLANT_CLASSES)],
            PLANT_CLASSES[(base_idx + 7) % len(PLANT_CLASSES)],
        ]
        confidences = [0.64, 0.22, 0.09]
        predictions = [
            {
                "rank": i + 1,
                "id": picks[i]["plant_id"],
                "label": picks[i]["class_label"],
                "display_name": f"{picks[i]['common_name']} ({picks[i]['scientific_name']})",
                "confidence": confidences[i],
                "is_mock": True,
                "metadata": picks[i],
            }
            for i in range(3)
        ]
        regions = [{"region": "mock_leaf_center", "x_percent": 50, "y_percent": 50, "weight": 0.7}]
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
            "modality": "plant",
            "model_name": self.model_name,
            "model_status": self.model_status,
            "is_mock": True,
            "evaluation_summary": None,
            "predictions": predictions,
            "explanation": {"method": "Mock Placeholder", "summary": gradcam["summary"], "gradcam": gradcam},
            "input_metadata": inspection,
            "safety_notice": "Untrained mock placeholder. Run training script to generate plant_leaf_cnn.pt.",
            "limitations": ["Weights file plant_leaf_cnn.pt has not been generated yet."],
        }
