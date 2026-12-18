"""
Shared PyTorch MobileNetV3-Small CNN & Real OpenCV Grad-CAM module for AURVEDHA Phase 2.
Supports fast CPU training via spatial feature caching of frozen early blocks (features[0:9])
followed by trainable convolutional block (features[9:]) + classifier head, plus full-backbone mode.
"""

from __future__ import annotations

import base64
import io
import json
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

import cv2
import numpy as np
import torch
import torch.nn as nn
from PIL import Image, ImageOps
from sklearn.metrics import accuracy_score, f1_score
from torch.utils.data import DataLoader, TensorDataset
from torchvision import models, transforms

IMAGENET_MEAN = [0.485, 0.456, 0.406]
IMAGENET_STD = [0.229, 0.224, 0.225]
IMG_SIZE = 224

EVAL_TRANSFORM = transforms.Compose(
    [
        transforms.Resize((IMG_SIZE, IMG_SIZE)),
        transforms.ToTensor(),
        transforms.Normalize(mean=IMAGENET_MEAN, std=IMAGENET_STD),
    ]
)


def build_aurvedha_cnn(num_classes: int, pretrained_backbone: bool = True) -> nn.Module:
    weights = models.MobileNet_V3_Small_Weights.DEFAULT if pretrained_backbone else None
    model = models.mobilenet_v3_small(weights=weights)
    in_features = model.classifier[3].in_features
    model.classifier[3] = nn.Linear(in_features, num_classes)
    return model


def _load_pil_rgb(path: str) -> Image.Image:
    with Image.open(path) as img:
        return ImageOps.exif_transpose(img).convert("RGB")


@torch.no_grad()
def extract_split_features(
    stem_model: nn.Module,
    records: List[Dict[str, Any]],
    batch_size: int = 64,
) -> Tuple[torch.Tensor, torch.Tensor]:
    stem_model.eval()
    feats: List[torch.Tensor] = []
    labels: List[int] = []

    batch_imgs: List[torch.Tensor] = []
    for rec in records:
        img = _load_pil_rgb(rec["abs_path"])
        batch_imgs.append(EVAL_TRANSFORM(img))
        labels.append(int(rec["label_idx"]))
        if len(batch_imgs) == batch_size:
            x = torch.stack(batch_imgs)
            feats.append(stem_model(x).cpu())
            batch_imgs.clear()

    if batch_imgs:
        x = torch.stack(batch_imgs)
        feats.append(stem_model(x).cpu())

    return torch.cat(feats, dim=0), torch.tensor(labels, dtype=torch.long)


def train_vision_model(
    *,
    train_records: List[Dict[str, Any]],
    val_records: List[Dict[str, Any]],
    test_records: List[Dict[str, Any]],
    class_entries: List[Dict[str, Any]],
    checkpoint_path: Path,
    metrics_path: Path,
    model_name: str,
    epochs: int = 25,
    lr: float = 1e-3,
) -> Dict[str, Any]:
    torch.manual_seed(42)
    num_classes = len(class_entries)
    full_model = build_aurvedha_cnn(num_classes=num_classes, pretrained_backbone=True)

    # Split MobileNetV3 into frozen early stem (features[:9]) + trainable deep conv block (features[9:]) + classifier
    stem = nn.Sequential(*list(full_model.features[:9]))
    tail_features = nn.Sequential(*list(full_model.features[9:]))
    avgpool = full_model.avgpool
    classifier = full_model.classifier

    print(f"[{model_name}] Extracting spatial convolutional features (Train={len(train_records)}, Val={len(val_records)}, Test={len(test_records)})...")
    x_train, y_train = extract_split_features(stem, train_records)
    x_val, y_val = extract_split_features(stem, val_records)
    x_test, y_test = extract_split_features(stem, test_records)

    # Class-balanced cross entropy
    counts = np.bincount(y_train.numpy(), minlength=num_classes).astype(np.float32)
    weights = counts.sum() / np.maximum(counts, 1.0)
    weights = weights / weights.mean()
    criterion = nn.CrossEntropyLoss(weight=torch.tensor(weights, dtype=torch.float32))

    trainable_params = list(tail_features.parameters()) + list(classifier.parameters())
    optimizer = torch.optim.AdamW(trainable_params, lr=lr, weight_decay=1e-4)
    scheduler = torch.optim.lr_scheduler.CosineAnnealingLR(optimizer, T_max=epochs)

    train_loader = DataLoader(TensorDataset(x_train, y_train), batch_size=64, shuffle=True)

    best_val_acc = -1.0
    best_state = None

    for epoch in range(1, epochs + 1):
        tail_features.train()
        classifier.train()
        for xb, yb in train_loader:
            optimizer.zero_grad()
            feat_map = tail_features(xb)
            pooled = torch.flatten(avgpool(feat_map), 1)
            logits = classifier(pooled)
            loss = criterion(logits, yb)
            loss.backward()
            optimizer.step()
        scheduler.step()

        # Validation check
        tail_features.eval()
        classifier.eval()
        with torch.no_grad():
            val_logits = classifier(torch.flatten(avgpool(tail_features(x_val)), 1))
            val_preds = val_logits.argmax(dim=1).numpy()
            val_acc = float(accuracy_score(y_val.numpy(), val_preds))

        if val_acc > best_val_acc:
            best_val_acc = val_acc
            best_state = {
                "tail": {k: v.clone() for k, v in tail_features.state_dict().items()},
                "classifier": {k: v.clone() for k, v in classifier.state_dict().items()},
            }
        if epoch in (1, 5, 10, 15, 20, epochs):
            print(f"[{model_name}] Epoch {epoch}/{epochs} | val_acc={val_acc:.4f}")

    if best_state is not None:
        tail_features.load_state_dict(best_state["tail"])
        classifier.load_state_dict(best_state["classifier"])

    # Copy trained tail & classifier back into full end-to-end MobileNetV3 model
    for idx, layer in enumerate(tail_features):
        full_model.features[9 + idx].load_state_dict(layer.state_dict())
    full_model.classifier.load_state_dict(classifier.state_dict())

    def eval_tensors(x_t: torch.Tensor, y_t: torch.Tensor, split_label: str) -> Dict[str, Any]:
        tail_features.eval()
        classifier.eval()
        with torch.no_grad():
            logits = classifier(torch.flatten(avgpool(tail_features(x_t)), 1))
            probs = torch.softmax(logits, dim=1).numpy()
            preds = probs.argmax(axis=1)
            y_np = y_t.numpy()
            top3 = sum(1 for i, yt in enumerate(y_np) if yt in np.argsort(probs[i])[::-1][:3])
        return {
            "split": split_label,
            "count": int(len(y_np)),
            "accuracy": round(float(accuracy_score(y_np, preds)), 4),
            "top3_accuracy": round(top3 / max(1, len(y_np)), 4),
            "macro_f1": round(float(f1_score(y_np, preds, average="macro", zero_division=0)), 4),
            "weighted_f1": round(float(f1_score(y_np, preds, average="weighted", zero_division=0)), 4),
        }

    val_metrics = eval_tensors(x_val, y_val, "Validation")
    test_metrics = eval_tensors(x_test, y_test, "Test")

    checkpoint_path.parent.mkdir(parents=True, exist_ok=True)
    metrics_path.parent.mkdir(parents=True, exist_ok=True)

    torch.save(
        {
            "model_name": model_name,
            "num_classes": num_classes,
            "classes": class_entries,
            "state_dict": full_model.state_dict(),
            "metrics": {"validation": val_metrics, "test": test_metrics},
        },
        checkpoint_path,
    )

    report = {
        "model_name": model_name,
        "checkpoint_path": str(checkpoint_path),
        "num_classes": num_classes,
        "train_count": len(train_records),
        "validation": val_metrics,
        "test": test_metrics,
    }
    metrics_path.write_text(json.dumps(report, indent=2), encoding="utf-8")
    print(f"[{model_name}] Final Validation={val_metrics['accuracy']} | Test={test_metrics['accuracy']}")
    return report


def predict_with_gradcam(
    model: nn.Module,
    image_bytes: bytes,
    top_k: int = 3,
) -> Dict[str, Any]:
    """Run forward inference and compute real PyTorch + OpenCV Grad-CAM on the top predicted class."""
    with Image.open(io.BytesIO(image_bytes)) as img:
        pil_img = ImageOps.exif_transpose(img).convert("RGB")

    orig_rgb = np.array(pil_img.resize((320, 240)))
    x = EVAL_TRANSFORM(pil_img).unsqueeze(0).requires_grad_(True)

    activations: List[torch.Tensor] = []
    gradients: List[torch.Tensor] = []

    target_layer = model.features[-1]
    fwd_handle = target_layer.register_forward_hook(lambda _m, _inp, out: activations.append(out))
    bwd_handle = target_layer.register_full_backward_hook(
        lambda _m, _gin, gout: gradients.append(gout[0])
    )

    try:
        model.eval()
        model.zero_grad()
        logits = model(x)
        probs = torch.softmax(logits, dim=1)[0]
        top_vals, top_idxs = torch.topk(probs, k=min(top_k, probs.shape[0]))

        top_class_idx = int(top_idxs[0].item())
        logits[0, top_class_idx].backward()

        act = activations[0][0].detach().cpu().numpy()  # (C, H, W)
        grad = gradients[0][0].detach().cpu().numpy()  # (C, H, W)
        weights = grad.mean(axis=(1, 2))
        cam = np.maximum((weights[:, None, None] * act).sum(axis=0), 0.0)
        if cam.max() > 0:
            cam = cam / cam.max()

        cam_resized = cv2.resize(cam.astype(np.float32), (320, 240))
        heatmap_bgr = cv2.applyColorMap(np.uint8(255 * cam_resized), cv2.COLORMAP_JET)
        heatmap_rgb = cv2.cvtColor(heatmap_bgr, cv2.COLOR_BGR2RGB)
        overlay_rgb = np.uint8(0.58 * orig_rgb + 0.42 * heatmap_rgb)
        overlay_bgr = cv2.cvtColor(overlay_rgb, cv2.COLOR_RGB2BGR)
        ok, png_buf = cv2.imencode(".png", overlay_bgr)
        data_url = (
            "data:image/png;base64," + base64.b64encode(png_buf.tobytes()).decode("ascii")
            if ok
            else None
        )

        # Extract peak attention coordinates
        y_peak, x_peak = np.unravel_index(np.argmax(cam_resized), cam_resized.shape)
        regions = [
            {
                "region": "peak_activation",
                "x_percent": round(float(x_peak / 320.0 * 100.0), 1),
                "y_percent": round(float(y_peak / 240.0 * 100.0), 1),
                "weight": round(float(cam.max()), 3),
            }
        ]

        return {
            "top_indices": [int(i.item()) for i in top_idxs],
            "top_confidences": [round(float(v.item()), 4) for v in top_vals],
            "gradcam_data_url": data_url,
            "attention_regions": regions,
        }
    finally:
        fwd_handle.remove()
        bwd_handle.remove()
