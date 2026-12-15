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
DEFAULT_CKPT = os.path.join(HERE, "checkpoints", "best_densenet201.pt")
DEFAULT_CATALOG = os.path.join(HERE, "condition_catalog.csv")

CLINICAL_GROUPS = {
    "COND_ACNE": "Acne / Follicular",
    "COND_FOLLICULITIS": "Acne / Follicular",
    "COND_VITILIGO": "Pigmentary",
    "COND_ECZEMA_ATOPIC_DERMATITIS": "Eczematous / Inflammatory Rash",
    "COND_CONTACT_DERMATITIS": "Eczematous / Inflammatory Rash",
    "COND_DRUG_RASH": "Eczematous / Inflammatory Rash",
    "COND_PSORIASIS": "Papulosquamous / Fungal",
    "COND_FUNGAL_TINEA": "Papulosquamous / Fungal",
    "COND_URTICARIA": "Urticarial / Arthropod",
    "COND_INSECT_BITE": "Urticarial / Arthropod",
    "COND_HERPES": "Vesicular / Bacterial",
    "COND_IMPETIGO_BACTERIAL": "Vesicular / Bacterial",
}

SYMPTOM_PROMPTS = {
    "COND_ECZEMA_ATOPIC_DERMATITIS": "Has it been recurrent, very itchy, or located on flexural creases (elbows/knees/neck)?",
    "COND_CONTACT_DERMATITIS": "Did it appear shortly after touching a new soap, cosmetic, metal, plant, or fabric?",
    "COND_DRUG_RASH": "Did you start any new medication or antibiotic in the past 1–3 weeks?",
    "COND_PSORIASIS": "Are the plaques thick with silvery-white scales on elbows, knees, or scalp?",
    "COND_FUNGAL_TINEA": "Does the spot have a raised scaly ring border slowly expanding outward?",
    "COND_URTICARIA": "Do individual raised welts itch intensely and move or fade within 24 hours?",
    "COND_INSECT_BITE": "Were you outdoors recently or notice a central puncture point on discrete bumps?",
    "COND_HERPES": "Are there painful, burning, or tingling clustered fluid blisters on one side?",
    "COND_IMPETIGO_BACTERIAL": "Is there weeping fluid with yellowish/honey-colored crusting?",
    "COND_ACNE": "Are blackheads, whiteheads, or tender pustules mainly on the face, chest, or upper back?",
    "COND_FOLLICULITIS": "Are small pustules centered directly around hair follicles (e.g., after shaving or friction)?",
    "COND_VITILIGO": "Are the patches completely smooth and chalk-white without scaling or itching?",
}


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

    img_size = int(ckpt.get("img_size", 288))
    tf = transforms.Compose([
        transforms.Resize(int(img_size * 1.12), interpolation=transforms.InterpolationMode.BICUBIC),
        transforms.CenterCrop(img_size),
        transforms.ToTensor(),
        transforms.Normalize(mean=(0.485, 0.456, 0.406), std=(0.229, 0.224, 0.225)),
    ])
    full_tf = transforms.Compose([
        transforms.Resize((img_size, img_size), interpolation=transforms.InterpolationMode.BICUBIC),
        transforms.ToTensor(),
        transforms.Normalize(mean=(0.485, 0.456, 0.406), std=(0.229, 0.224, 0.225)),
    ])

    cat_map = {}
    if os.path.exists(catalog_path):
        df = pd.read_csv(catalog_path)
        cat_map = df.set_index("condition_id").to_dict(orient="index")

    return model, (tf, full_tf), idx_to_class, cat_map, device, model_name, bool(ckpt.get("tta", True))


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

    model, tfs, idx_to_class, cat_map, device, model_name, use_tta = _load_pipeline(checkpoint_path, catalog_path)
    tf, full_tf = tfs
    with Image.open(image_path) as im:
        rgb = im.convert("RGB")
        w, h = rgb.size
        base_t = tf(rgb)
        if use_tta:
            full_t = full_tf(rgb)
            batch = torch.stack([
                base_t,
                torch.flip(base_t, dims=[2]),
                full_t,
                torch.flip(full_t, dims=[2]),
            ]).to(device)
        else:
            batch = base_t.unsqueeze(0).to(device)

    with torch.inference_mode():
        probs = torch.softmax(model(batch), dim=-1).mean(dim=0).cpu()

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
    top_cid = predictions[0]["condition_id"] if predictions else None
    clarifying_questions = (
        [SYMPTOM_PROMPTS[p["condition_id"]] for p in predictions if p["condition_id"] in SYMPTOM_PROMPTS]
        if top_conf < 0.55
        else []
    )
    uncertainty_note = (
        "Low visual confidence — multiple skin conditions share overlapping appearance; ask the follow-up symptom questions below and combine with symptom text before guidance."
        if top_conf < 0.55
        else "Moderate-to-high visual match; combine with patient symptom history before guidance."
    )

    return {
        "model": model_name,
        "image_size": f"{w}x{h}",
        "top_prediction": predictions[0]["condition_name"] if predictions else None,
        "clinical_group": CLINICAL_GROUPS.get(top_cid, "Other") if top_cid else None,
        "top_confidence": top_conf,
        "uncertainty_note": uncertainty_note,
        "clarifying_symptom_questions": clarifying_questions,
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
