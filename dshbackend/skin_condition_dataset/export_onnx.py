"""Export fine-tuned DenseNet201 skin condition classifier to ONNX and verify PyTorch parity.

Outputs under models/onnx/:
- skin_densenet201.onnx  (dynamic batch axis so Rust can run 2-view TTA in one call)
- skin_metadata.json     (class mapping, condition profiles, clinical groups, symptom prompts, accuracies)
- onnxruntime.dll        (copied from Python onnxruntime if present for zero-config Windows Rust execution)
"""

import json
import os
import shutil

import numpy as np
import onnx
import onnxruntime as ort
import pandas as pd
import timm
import torch
from PIL import Image
from torchvision import transforms

HERE = os.path.dirname(os.path.abspath(__file__))
CKPT_PATH = os.path.join(HERE, "checkpoints", "best_densenet201.pt")
CATALOG_PATH = os.path.join(HERE, "condition_catalog.csv")
EVAL_REPORT_PATH = os.path.join(HERE, "evaluation_report.json")
UNCLEAN_REPORT_PATH = os.path.join(HERE, "unclean_external_report.json")
OUT_DIR = os.path.join(HERE, "models", "onnx")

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


def main():
    os.makedirs(OUT_DIR, exist_ok=True)
    ckpt = torch.load(CKPT_PATH, map_location="cpu")
    model_name = ckpt["model_name"]
    class_to_idx = ckpt["class_to_idx"]
    img_size = int(ckpt.get("img_size", 288))
    use_tta = bool(ckpt.get("tta", True))

    model = timm.create_model(model_name, pretrained=False, num_classes=len(class_to_idx))
    state = {k: v.float() if v.is_floating_point() else v for k, v in ckpt["state_dict"].items()}
    model.load_state_dict(state)
    model.eval()
    temperature = float(ckpt.get("temperature", 1.0))

    class CalibratedWrapper(torch.nn.Module):
        def __init__(self, inner: torch.nn.Module, temp: float):
            super().__init__()
            self.inner = inner
            self.temp = temp

        def forward(self, x: torch.Tensor) -> torch.Tensor:
            logits = self.inner(x)
            return logits / self.temp if self.temp != 1.0 else logits

    export_model = CalibratedWrapper(model, temperature).eval()

    onnx_path = os.path.join(OUT_DIR, "skin_densenet201.onnx")
    dummy = torch.randn(2, 3, img_size, img_size, dtype=torch.float32)

    torch.onnx.export(
        export_model,
        (dummy,),
        onnx_path,
        input_names=["pixel_values"],
        output_names=["logits"],
        dynamic_axes={"pixel_values": {0: "batch"}, "logits": {0: "batch"}},
        opset_version=17,
        dynamo=False,
    )
    onnx_model = onnx.load(onnx_path)
    onnx.checker.check_model(onnx_model)
    onnx_mb = os.path.getsize(onnx_path) / (1024 * 1024)
    print(f"Exported ONNX ({onnx_mb:.2f} MB) -> {onnx_path}")

    # Build skin_metadata.json
    cat_df = pd.read_csv(CATALOG_PATH).set_index("condition_id")
    idx_to_class = {int(v): k for k, v in class_to_idx.items()}
    classes = []
    for idx in range(len(idx_to_class)):
        cid = idx_to_class[idx]
        row = cat_df.loc[cid] if cid in cat_df.index else {}
        classes.append({
            "class_id": idx,
            "condition_id": cid,
            "condition_name": str(row["condition_name"]) if "condition_name" in row else cid,
            "typical_visible_features": str(row["typical_visible_features"]) if "typical_visible_features" in row else "",
            "clinical_group": CLINICAL_GROUPS.get(cid, "Other"),
            "clarifying_symptom_question": SYMPTOM_PROMPTS.get(cid, ""),
        })

    eval_metrics = json.load(open(EVAL_REPORT_PATH, "r", encoding="utf-8")) if os.path.exists(EVAL_REPORT_PATH) else {}
    unclean_metrics = json.load(open(UNCLEAN_REPORT_PATH, "r", encoding="utf-8")) if os.path.exists(UNCLEAN_REPORT_PATH) else {}

    metadata = {
        "model_name": model_name,
        "img_size": img_size,
        "resize_short_edge": int(img_size * 1.12),
        "tta": use_tta,
        "mean": [0.485, 0.456, 0.406],
        "std": [0.229, 0.224, 0.225],
        "confidence_threshold": 0.55,
        "num_classes": len(classes),
        "benchmarks": {
            "held_out_test_top1": eval_metrics.get("test_top1_accuracy"),
            "held_out_test_top3": eval_metrics.get("test_top3_accuracy"),
            "held_out_test_macro_f1": eval_metrics.get("test_macro_f1"),
            "unclean_external_top1": (unclean_metrics.get("suite_a_raw_unclean") or {}).get("top1_accuracy"),
            "unclean_external_top3": (unclean_metrics.get("suite_a_raw_unclean") or {}).get("top3_accuracy"),
        },
        "classes": classes,
    }
    meta_path = os.path.join(OUT_DIR, "skin_metadata.json")
    with open(meta_path, "w", encoding="utf-8") as f:
        json.dump(metadata, f, indent=2)
    print(f"Saved metadata -> {meta_path}")

    # Copy onnxruntime shared library locally so Rust load-dynamic works out of the box
    ort_dir = os.path.join(os.path.dirname(ort.__file__), "capi")
    dll_src = os.path.join(ort_dir, "onnxruntime.dll" if os.name == "nt" else "libonnxruntime.so")
    if os.path.exists(dll_src):
        dll_dst = os.path.join(OUT_DIR, os.path.basename(dll_src))
        shutil.copy2(dll_src, dll_dst)
        print(f"Copied runtime DLL -> {dll_dst}")

    # Verify PyTorch vs ONNX Runtime numeric parity on a real held-out image
    sample_img = os.path.join(HERE, "images", "test", "COND_ACNE", "SKIN_00527.jpg")
    tf = transforms.Compose([
        transforms.Resize(int(img_size * 1.12), interpolation=transforms.InterpolationMode.BICUBIC),
        transforms.CenterCrop(img_size),
        transforms.ToTensor(),
        transforms.Normalize(mean=(0.485, 0.456, 0.406), std=(0.229, 0.224, 0.225)),
    ])
    with Image.open(sample_img) as im:
        x = tf(im.convert("RGB")).unsqueeze(0)
    x_tta = torch.cat([x, torch.flip(x, dims=[3])], dim=0)

    with torch.no_grad():
        pt_logits = export_model(x_tta).mean(dim=0)
        pt_probs = torch.softmax(pt_logits, dim=-1).numpy()

    sess = ort.InferenceSession(onnx_path, providers=["CPUExecutionProvider"])
    ort_logits = sess.run(["logits"], {"pixel_values": x_tta.numpy()})[0].mean(axis=0)
    exp = np.exp(ort_logits - np.max(ort_logits))
    ort_probs = exp / exp.sum()

    max_diff = float(np.max(np.abs(pt_probs - ort_probs)))
    top_i = int(np.argmax(ort_probs))
    print(f"Parity check on SKIN_00527.jpg -> Top: {idx_to_class[top_i]} ({ort_probs[top_i]:.4f}) | max |pt - ort| = {max_diff:.2e}")
    assert max_diff < 1e-4, f"ONNX parity mismatch: {max_diff}"


if __name__ == "__main__":
    main()
