"""ONNX Runtime / PyTorch inference wrapper for the calibrated Plant Domain Detection Model.

Replaces uncalibrated BioCLIP zero-shot softmax as the primary image-domain gate:
  - Outputs calibrated 3-domain probabilities: [plant, human_skin, non_plant_other]
  - Outputs multi-label botanical organ probabilities (flower, leaf, herb_foliage, tree_woody, succulent_cactus, fruit, multi_plant, mixed_scene)
  - Extracts localized plant bounding boxes from the 7x7 spatial plantness grid for
    mixed scenes ("plant alongside other objects") and multi-plant photos ("multiple plants").
"""

from __future__ import annotations

import io
import json
from collections import deque
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import cv2
import numpy as np
from PIL import Image, ImageOps

BASE_DIR = Path(__file__).resolve().parent
DEFAULT_DOMAIN_ONNX = BASE_DIR / "models" / "onnx" / "plant_domain_detector.onnx"
DEFAULT_DOMAIN_META = BASE_DIR / "models" / "onnx" / "plant_domain_metadata.json"


def _softmax(x: np.ndarray, axis: int = -1) -> np.ndarray:
    shifted = x - np.max(x, axis=axis, keepdims=True)
    exps = np.exp(shifted)
    return exps / np.sum(exps, axis=axis, keepdims=True)


def _sigmoid(x: np.ndarray) -> np.ndarray:
    return 1.0 / (1.0 + np.exp(-np.clip(x, -40.0, 40.0)))


@dataclass
class PlantRegionBox:
    """Normalized [0..1] crop region detected from the spatial domain grid."""

    region_id: int
    bbox_norm: list[float]  # [x0, y0, x1, y1]
    bbox_px: list[int]      # [x0, y0, x1, y1]
    plant_score: float
    area_fraction: float


@dataclass
class PlantDomainPrediction:
    """Structured calibrated domain prediction + spatial localization telemetry."""

    domain: str                         # "Plant" | "Human skin" | "Other object" | "Unclear image"
    raw_domain_label: str               # "plant" | "human_skin" | "non_plant_other"
    plant_prob: float
    human_skin_prob: float
    non_plant_prob: float
    confidence: float
    is_uncertain: bool
    needs_verification: bool
    organ_probs: dict[str, float]
    spatial_plant_coverage: float
    spatial_plant_max: float
    multi_plant_detected: bool
    plant_regions: list[PlantRegionBox] = field(default_factory=list)
    quality_metrics: dict[str, float] = field(default_factory=dict)
    inference_ms: float = 0.0
    model_name: str = "PlantDomainNet"


def compute_image_clarity(rgb_img: Image.Image) -> dict[str, float]:
    """Compute brightness, contrast, sharpness, and adjacent-pixel flatness metrics."""
    bgr = cv2.cvtColor(np.asarray(rgb_img), cv2.COLOR_RGB2BGR)
    small = cv2.resize(bgr, (256, 256), interpolation=cv2.INTER_AREA)

    flat_h = float(np.mean(np.abs(np.diff(small.astype(np.int16), axis=1)).max(axis=2) == 0))
    flat_v = float(np.mean(np.abs(np.diff(small.astype(np.int16), axis=0)).max(axis=2) == 0))
    flat_hv = round((flat_h + flat_v) / 2.0, 4)

    thumb = cv2.resize(bgr, (128, 128), interpolation=cv2.INTER_AREA)
    gray = (0.114 * thumb[:, :, 0] + 0.587 * thumb[:, :, 1] + 0.299 * thumb[:, :, 2]).astype(np.float64)
    mean_brightness = round(float(np.mean(gray) / 255.0), 4)
    contrast_std = round(float(np.std(gray)), 2)

    gx = np.abs(gray[1:-1, 2:] - gray[1:-1, :-2])
    gy = np.abs(gray[2:, 1:-1] - gray[:-2, 1:-1])
    sharpness_score = round(float(np.mean(gx + gy)), 2)
    lap = np.abs(
        4.0 * gray[1:-1, 1:-1]
        - gray[1:-1, :-2]
        - gray[1:-1, 2:]
        - gray[:-2, 1:-1]
        - gray[2:, 1:-1]
    )
    laplacian_score = round(float(np.mean(lap)), 2)
    return {
        "mean_brightness": mean_brightness,
        "contrast_std": contrast_std,
        "sharpness_score": sharpness_score,
        "laplacian_score": laplacian_score,
        "flat_hv": flat_hv,
    }


def extract_plant_regions(
    spatial_plant_probs: np.ndarray,
    spatial_skin_probs: np.ndarray,
    orig_w: int,
    orig_h: int,
    cell_thresh: float = 0.52,
    max_regions: int = 4,
) -> list[PlantRegionBox]:
    """Find connected botanical foreground clusters on the 7x7 spatial grid."""
    gh, gw = spatial_plant_probs.shape
    mask = (spatial_plant_probs >= cell_thresh) & (spatial_plant_probs > spatial_skin_probs + 0.05)

    visited = np.zeros_like(mask, dtype=bool)
    clusters: list[tuple[float, list[tuple[int, int]]]] = []

    for r in range(gh):
        for c in range(gw):
            if not mask[r, c] or visited[r, c]:
                continue
            q: deque[tuple[int, int]] = deque([(r, c)])
            visited[r, c] = True
            cells: list[tuple[int, int]] = []
            while q:
                cr, cc = q.popleft()
                cells.append((cr, cc))
                for dr in (-1, 0, 1):
                    for dc in (-1, 0, 1):
                        if dr == 0 and dc == 0:
                            continue
                        nr, nc = cr + dr, cc + dc
                        if 0 <= nr < gh and 0 <= nc < gw and mask[nr, nc] and not visited[nr, nc]:
                            visited[nr, nc] = True
                            q.append((nr, nc))
            max_p = max(float(spatial_plant_probs[cr, cc]) for cr, cc in cells)
            mean_p = float(np.mean([spatial_plant_probs[cr, cc] for cr, cc in cells]))
            if len(cells) >= 2 and max_p >= 0.62:
                clusters.append((mean_p * len(cells), cells))

    clusters.sort(key=lambda item: item[0], reverse=True)
    regions: list[PlantRegionBox] = []
    for idx, (_score, cells) in enumerate(clusters[:max_regions], start=1):
        rs = [r for r, _ in cells]
        cs = [c for _, c in cells]
        # Map 7x7 grid cells (accounting for center crop geometry) back onto original image with 10% margin
        pad = 0.08
        x0 = max(0.0, min(cs) / gw - pad)
        y0 = max(0.0, min(rs) / gh - pad)
        x1 = min(1.0, (max(cs) + 1) / gw + pad)
        y1 = min(1.0, (max(rs) + 1) / gh + pad)
        area = round(max(0.0, (x1 - x0) * (y1 - y0)), 4)
        mean_p = round(float(np.mean([spatial_plant_probs[r, c] for r, c in cells])), 4)
        regions.append(
            PlantRegionBox(
                region_id=idx,
                bbox_norm=[round(x0, 4), round(y0, 4), round(x1, 4), round(y1, 4)],
                bbox_px=[
                    int(round(x0 * orig_w)),
                    int(round(y0 * orig_h)),
                    int(round(x1 * orig_w)),
                    int(round(y1 * orig_h)),
                ],
                plant_score=mean_p,
                area_fraction=area,
            )
        )
    return regions


class PlantDomainDetector:
    """Calibrated lightweight ONNX plant domain & region detector."""

    def __init__(
        self,
        onnx_path: Path = DEFAULT_DOMAIN_ONNX,
        meta_path: Path = DEFAULT_DOMAIN_META,
    ) -> None:
        import onnxruntime as ort

        self.onnx_path = Path(onnx_path)
        self.meta_path = Path(meta_path)
        if not self.onnx_path.is_file() or not self.meta_path.is_file():
            raise FileNotFoundError(
                f"Plant domain detector ONNX/metadata not found in {self.onnx_path.parent}"
            )
        self.meta: dict[str, Any] = json.loads(self.meta_path.read_text(encoding="utf-8"))
        self.session = ort.InferenceSession(
            str(self.onnx_path),
            providers=["CPUExecutionProvider"],
        )
        self.img_size = int(self.meta.get("img_size", 224))
        self.short_edge = int(self.meta.get("resize_short_edge", int(self.img_size * 1.14)))
        self.mean = np.array(self.meta.get("mean", [0.485, 0.456, 0.406]), dtype=np.float32).reshape(1, 3, 1, 1)
        self.std = np.array(self.meta.get("std", [0.229, 0.224, 0.225]), dtype=np.float32).reshape(1, 3, 1, 1)
        self.temperature = float(self.meta.get("temperature", 1.0))
        self.confident_thresh = float(self.meta.get("confident_accept_threshold", 0.65))
        self.uncertain_floor = float(self.meta.get("uncertain_floor_threshold", 0.45))
        self.domain_classes: list[str] = list(self.meta.get("domain_classes", ["plant", "human_skin", "non_plant_other"]))
        self.organ_labels: list[str] = list(self.meta.get("organ_labels", []))

    def preprocess(self, rgb_img: Image.Image) -> np.ndarray:
        w, h = rgb_img.size
        if w <= h:
            nw = self.short_edge
            nh = max(self.img_size, int(round(h * self.short_edge / max(w, 1))))
        else:
            nh = self.short_edge
            nw = max(self.img_size, int(round(w * self.short_edge / max(h, 1))))
        resized = rgb_img.resize((nw, nh), resample=Image.Resampling.BICUBIC)
        left = max(0, (nw - self.img_size) // 2)
        top = max(0, (nh - self.img_size) // 2)
        cropped = resized.crop((left, top, left + self.img_size, top + self.img_size))
        arr = np.asarray(cropped, dtype=np.float32) / 255.0
        nchw = np.transpose(arr, (2, 0, 1))[None, ...]
        return ((nchw - self.mean) / self.std).astype(np.float32)

    def predict(self, source: Image.Image | bytes | str | Path) -> PlantDomainPrediction:
        import time

        t0 = time.perf_counter()
        if isinstance(source, Image.Image):
            rgb_img = ImageOps.exif_transpose(source).convert("RGB")
        elif isinstance(source, (bytes, bytearray)):
            with Image.open(io.BytesIO(source)) as im:
                rgb_img = ImageOps.exif_transpose(im).convert("RGB")
        else:
            with Image.open(source) as im:
                rgb_img = ImageOps.exif_transpose(im).convert("RGB")

        clarity = compute_image_clarity(rgb_img)
        extreme_exposure = clarity["mean_brightness"] < 0.04 or clarity["mean_brightness"] > 0.97
        flat_blank = clarity["contrast_std"] < 3.0 or clarity["flat_hv"] >= 0.96
        very_blurry = clarity["sharpness_score"] < 1.8 or clarity["laplacian_score"] < 1.6

        x = self.preprocess(rgb_img)
        dom_logits, org_logits, spatial_logits = self.session.run(None, {"pixel_values": x})

        cal_probs = _softmax(dom_logits[0] / max(self.temperature, 0.25))
        plant_p = float(cal_probs[0])
        skin_p = float(cal_probs[1])
        non_plant_p = float(cal_probs[2])

        org_probs_arr = _sigmoid(org_logits[0])
        organ_map = {lbl: round(float(org_probs_arr[i]), 4) for i, lbl in enumerate(self.organ_labels)}

        sp_probs = _softmax(spatial_logits[0] / max(self.temperature, 0.25), axis=0)
        sp_plant = sp_probs[0]
        sp_skin = sp_probs[1]
        spatial_cov = round(float(np.mean(sp_plant >= 0.50)), 4)
        spatial_max = round(float(np.max(sp_plant)), 4)

        orig_w, orig_h = rgb_img.size
        regions = extract_plant_regions(sp_plant, sp_skin, orig_w, orig_h)
        multi_plant = len(regions) >= 2

        raw_idx = int(np.argmax(cal_probs))
        raw_label = self.domain_classes[raw_idx]
        max_p = float(cal_probs[raw_idx])

        # Determine final domain with spatial plant rescue + unclear/uncertain states
        if extreme_exposure or (flat_blank and clarity["contrast_std"] < 3.0) or clarity["laplacian_score"] < 1.6 or (very_blurry and max_p < 0.80):
            domain = "Unclear image"
            is_uncertain = True
            needs_ver = True
        elif raw_label == "plant":
            domain = "Plant"
            is_uncertain = max_p < self.confident_thresh
            needs_ver = is_uncertain
        elif spatial_cov >= 0.28 and spatial_max >= 0.72 and skin_p < 0.82:
            # Plant occupies a clear local region alongside objects / non-plant background
            domain = "Plant"
            is_uncertain = True
            needs_ver = True
        elif raw_label == "human_skin":
            domain = "Human skin"
            is_uncertain = max_p < self.confident_thresh
            needs_ver = is_uncertain
        else:
            domain = "Other object"
            is_uncertain = max_p < self.confident_thresh
            needs_ver = is_uncertain

        return PlantDomainPrediction(
            domain=domain,
            raw_domain_label=raw_label,
            plant_prob=round(plant_p, 4),
            human_skin_prob=round(skin_p, 4),
            non_plant_prob=round(non_plant_p, 4),
            confidence=round(max_p, 4),
            is_uncertain=is_uncertain,
            needs_verification=needs_ver,
            organ_probs=organ_map,
            spatial_plant_coverage=spatial_cov,
            spatial_plant_max=spatial_max,
            multi_plant_detected=multi_plant,
            plant_regions=regions,
            quality_metrics=clarity,
            inference_ms=round((time.perf_counter() - t0) * 1000.0, 2),
            model_name=str(self.meta.get("model_name", "PlantDomainNet")),
        )
