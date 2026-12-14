"""Reusable Skin Condition Analysis Tool & CLI for the Symptom Identification Agent.

Can be imported as a Python tool (`analyze_skin_condition(image_path)`) or invoked via CLI:
    python skin_tool.py --image images/test/COND_PSORIASIS/SKIN_00578.jpg
"""

import argparse
import json
import os
from functools import lru_cache
from typing import Any, Dict

import pandas as pd
import timm
import torch
from PIL import Image
from torchvision import transforms

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_CKPT = os.path.join(HERE, "checkpoints", "best_densenet121.pt")
DEFAULT_CATALOG = os.path.join(HERE, "condition_catalog.csv")


@lru_cache(maxsize=2)
def _load_pipeline(checkpoint_path: str = DEFAULT_CKPT, catalog_path: str = DEFAULT_CATALOG):
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    ckpt = torch.load(checkpoint_path, map_location=device)
    class_to_idx = ckpt["class_to_idx"]
    idx_to_class = {int(i): c for c, i in class_to_idx.items()}
    img_size = int(ckpt.get("img_size", 256))
    model_name = ckpt["model_name"]

    create_kwargs = {"pretrained": False, "num_classes": len(class_to_idx)}
    if "vit" in model_name or "dinov2" in model_name:
        create_kwargs["dynamic_img_size"] = True
        create_kwargs["img_size"] = img_size
    model = timm.create_model(model_name, **create_kwargs).to(device)
    state = {k: v.float() if v.is_floating_point() else v for k, v in ckpt["state_dict"].items()}
    model.load_state_dict(state)
    model.eval()

    tf = transforms.Compose([
        transforms.Resize(int(img_size * 1.12), interpolation=transforms.InterpolationMode.BICUBIC),
        transforms.CenterCrop(img_size),
        transforms.ToTensor(),
        transforms.Normalize(mean=(0.485, 0.456, 0.406), std=(0.229, 0.224, 0.225)),
    ])

    cat_map = {}
    if os.path.exists(catalog_path):
        df = pd.read_csv(catalog_path)
        cat_map = df.set_index("condition_id").to_dict(orient="index")

    return model, tf, idx_to_class, cat_map, device, model_name, bool(ckpt.get("tta", True))


def analyze_skin_condition(
    image_path: str,
    top_k: int = 3,
    checkpoint_path: str = DEFAULT_CKPT,
    catalog_path: str = DEFAULT_CATALOG,
) -> Dict[str, Any]:
    """Analyze a user-uploaded skin photograph and return top-k candidate conditions with confidence scores.

    Args:
        image_path: Path to the skin photograph (.jpg/.png).
        top_k: Number of top differential predictions to return.
        checkpoint_path: Path to the fine-tuned PyTorch checkpoint.
        catalog_path: Path to condition_catalog.csv for visual features.

    Returns:
        Structured dictionary suitable for an AI agent tool response.
    """
    if not os.path.exists(image_path):
        return {"error": f"Image file not found: {image_path}"}

    model, tf, idx_to_class, cat_map, device, model_name, use_tta = _load_pipeline(checkpoint_path, catalog_path)
    with Image.open(image_path) as im:
        rgb = im.convert("RGB")
        w, h = rgb.size
        tensor = tf(rgb).unsqueeze(0).to(device)

    with torch.no_grad():
        logits = model(tensor)
        if use_tta:
            logits = 0.5 * (logits + model(torch.flip(tensor, dims=[3])))
        probs = torch.softmax(logits, dim=-1)[0].cpu()

    top_probs, top_idxs = torch.topk(probs, k=min(top_k, len(idx_to_class)))
    predictions = []
    for prob, idx in zip(top_probs.tolist(), top_idxs.tolist()):
        cid = idx_to_class[idx]
        info = cat_map.get(cid, {})
        predictions.append({
            "condition_id": cid,
            "condition_name": info.get("condition_name", cid),
            "confidence": round(prob, 4),
            "typical_visible_features": info.get("typical_visible_features", ""),
        })

    top_conf = predictions[0]["confidence"] if predictions else 0.0
    uncertainty_note = (
        "Low visual confidence — multiple skin conditions share overlapping appearance; collect symptom text (itching, pain, duration, spread) and advise clinical evaluation."
        if top_conf < 0.55
        else "Moderate-to-high visual match; combine with patient symptom history before guidance."
    )

    return {
        "model": model_name,
        "image_size": f"{w}x{h}",
        "top_prediction": predictions[0]["condition_name"] if predictions else None,
        "top_confidence": top_conf,
        "uncertainty_note": uncertainty_note,
        "differential_predictions": predictions,
        "medical_disclaimer": "AI image predictions are for decision-support and educational research only and are NOT confirmed medical diagnoses. Please consult a qualified dermatologist or healthcare professional.",
    }


def main():
    parser = argparse.ArgumentParser(description="Skin Condition Analysis Tool")
    parser.add_argument("--image", required=True, help="Path to skin image")
    parser.add_argument("--checkpoint", default=DEFAULT_CKPT)
    parser.add_argument("--top-k", type=int, default=3)
    args = parser.parse_args()

    result = analyze_skin_condition(args.image, top_k=args.top_k, checkpoint_path=args.checkpoint)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
