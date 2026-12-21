"""Lightweight multi-task Plant Domain Detection architecture (`MobileNetV3-Small` / `EfficientNet-B0`).

Outputs:
  1. `domain_logits`        (B, 3): [plant, human_skin, non_plant_other]
  2. `organ_logits`         (B, 8): multi-label botanical attributes
     [flower, leaf, herb_foliage, tree_woody, succulent_cactus, fruit, multi_plant, mixed_scene]
  3. `spatial_domain_logits`(B, 3, 7, 7): per-patch domain logits across the 7x7 feature grid
     computed with the exact same weights as 1x1 convolutions for zero-overhead plant localization
     and multi-plant region extraction.
"""

from __future__ import annotations

import os
from pathlib import Path
from typing import Any

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F
from torchvision import models, transforms

IMAGENET_MEAN = (0.485, 0.456, 0.406)
IMAGENET_STD = (0.229, 0.224, 0.225)
DOMAIN_IMAGE_SIZE = 224

DOMAIN_CLASSES = ["plant", "human_skin", "non_plant_other"]
ORGAN_LABELS = [
    "flower",
    "leaf",
    "herb_foliage",
    "tree_woody",
    "succulent_cactus",
    "fruit",
    "multi_plant",
    "mixed_scene",
]


def build_domain_eval_transform(img_size: int = DOMAIN_IMAGE_SIZE) -> transforms.Compose:
    """Standard Aspect-preserving Resize + CenterCrop normalization for 224x224 domain inference."""
    return transforms.Compose(
        [
            transforms.Resize(int(img_size * 1.14), interpolation=transforms.InterpolationMode.BICUBIC),
            transforms.CenterCrop(img_size),
            transforms.ToTensor(),
            transforms.Normalize(mean=IMAGENET_MEAN, std=IMAGENET_STD),
        ]
    )


def build_domain_train_transform(img_size: int = DOMAIN_IMAGE_SIZE) -> transforms.Compose:
    """Data augmentation resilient to mobile lighting, angle, color shifts, and crops."""
    return transforms.Compose(
        [
            transforms.RandomResizedCrop(
                img_size,
                scale=(0.55, 1.0),
                interpolation=transforms.InterpolationMode.BILINEAR,
            ),
            transforms.RandomHorizontalFlip(p=0.5),
            transforms.RandomVerticalFlip(p=0.20),
            transforms.ColorJitter(brightness=0.22, contrast=0.22, saturation=0.20, hue=0.025),
            transforms.ToTensor(),
            transforms.Normalize(mean=IMAGENET_MEAN, std=IMAGENET_STD),
            transforms.RandomErasing(p=0.15, scale=(0.02, 0.12)),
        ]
    )


def _load_backbone(backbone_name: str, pretrained: bool = True) -> tuple[nn.Module, int]:
    """Load convolutional stem (`features`) and channel dimension for MobileNetV3-Small or EfficientNet-B0."""
    if backbone_name == "mobilenet_v3_small":
        cached = Path(os.path.expanduser("~/.cache/torch/hub/checkpoints/mobilenet_v3_small-047dcff4.pth"))
        if pretrained and cached.is_file():
            net = models.mobilenet_v3_small(weights=None)
            net.load_state_dict(torch.load(cached, map_location="cpu", weights_only=True))
        elif pretrained:
            net = models.mobilenet_v3_small(weights=models.MobileNet_V3_Small_Weights.IMAGENET1K_V1)
        else:
            net = models.mobilenet_v3_small(weights=None)
        return net.features, 576

    if backbone_name == "efficientnet_b0":
        if pretrained:
            net = models.efficientnet_b0(weights=models.EfficientNet_B0_Weights.IMAGENET1K_V1)
        else:
            net = models.efficientnet_b0(weights=None)
        return net.features, 1280

    raise ValueError(f"Unsupported backbone '{backbone_name}'. Choose 'mobilenet_v3_small' or 'efficientnet_b0'.")


class PlantDomainNet(nn.Module):
    """Multi-task plant-domain + botanical-attribute classifier with spatial 7x7 localization head."""

    def __init__(
        self,
        backbone_name: str = "mobilenet_v3_small",
        pretrained: bool = True,
        hidden_dim: int = 256,
        dropout: float = 0.30,
    ) -> None:
        super().__init__()
        self.backbone_name = backbone_name
        self.hidden_dim = hidden_dim
        self.features, self.feat_dim = _load_backbone(backbone_name, pretrained=pretrained)

        self.pool = nn.AdaptiveAvgPool2d(1)
        self.fc1 = nn.Linear(self.feat_dim, hidden_dim)
        self.act = nn.SiLU()
        self.drop = nn.Dropout(p=dropout)
        self.domain_head = nn.Linear(hidden_dim, len(DOMAIN_CLASSES))
        self.organ_head = nn.Linear(hidden_dim, len(ORGAN_LABELS))

    def forward_with_spatial(
        self, pixel_values: torch.Tensor
    ) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
        feat_map = self.features(pixel_values)  # (B, C, 7, 7)
        pooled = self.pool(feat_map).flatten(1)  # (B, C)
        hidden = self.drop(self.act(self.fc1(pooled)))
        domain_logits = self.domain_head(hidden)
        organ_logits = self.organ_head(hidden)

        # Apply the same fc1 -> act -> domain_head weights across every 7x7 spatial cell via 1x1 conv
        w1 = self.fc1.weight.view(self.hidden_dim, self.feat_dim, 1, 1)
        spatial_h = F.silu(F.conv2d(feat_map, w1, self.fc1.bias))
        w2 = self.domain_head.weight.view(len(DOMAIN_CLASSES), self.hidden_dim, 1, 1)
        spatial_domain_logits = F.conv2d(spatial_h, w2, self.domain_head.bias)

        return domain_logits, organ_logits, spatial_domain_logits

    def forward(self, pixel_values: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
        return self.forward_with_spatial(pixel_values)


def compute_ece(probs: np.ndarray, labels: np.ndarray, n_bins: int = 10) -> float:
    """Compute Expected Calibration Error (ECE) for multi-class probabilities."""
    if len(labels) == 0:
        return 0.0
    confidences = probs.max(axis=1)
    preds = probs.argmax(axis=1)
    accuracies = (preds == labels).astype(np.float64)
    bins = np.linspace(0.0, 1.0, n_bins + 1)
    ece = 0.0
    n = float(len(labels))
    for i in range(n_bins):
        lo, hi = bins[i], bins[i + 1]
        mask = (confidences > lo) & (confidences <= hi) if i > 0 else (confidences >= lo) & (confidences <= hi)
        if np.any(mask):
            ece += (float(np.sum(mask)) / n) * abs(float(np.mean(accuracies[mask])) - float(np.mean(confidences[mask])))
    return float(round(ece, 5))


def fit_temperature_scaling(val_logits: np.ndarray, val_labels: np.ndarray) -> tuple[float, float, float]:
    """Find optimal scalar temperature T > 0 minimizing validation NLL via L-BFGS."""
    logits_t = torch.tensor(val_logits, dtype=torch.float32)
    labels_t = torch.tensor(val_labels, dtype=torch.long)

    probs_before = torch.softmax(logits_t, dim=-1).numpy()
    ece_before = compute_ece(probs_before, val_labels)

    log_temp = nn.Parameter(torch.zeros(1, dtype=torch.float32))
    optimizer = torch.optim.LBFGS([log_temp], lr=0.05, max_iter=80)
    criterion = nn.CrossEntropyLoss()

    def _closure():
        optimizer.zero_grad()
        temp = log_temp.exp().clamp(min=0.25, max=10.0)
        loss = criterion(logits_t / temp, labels_t)
        loss.backward()
        return loss

    optimizer.step(_closure)
    best_temp = float(log_temp.detach().exp().clamp(min=0.25, max=10.0).item())
    probs_after = torch.softmax(logits_t / best_temp, dim=-1).numpy()
    ece_after = compute_ece(probs_after, val_labels)
    return round(best_temp, 4), ece_before, ece_after
