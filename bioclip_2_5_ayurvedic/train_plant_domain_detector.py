"""Benchmark, train, calibrate, and export the dedicated Plant Domain Detection Model to ONNX.

Compares lightweight pretrained architectures (`mobilenet_v3_small` vs `efficientnet_b0`) on
identical train/validation splits from `domain_data/domain_manifest.csv`, fits post-hoc
temperature scaling on `val` logits, calibrates uncertainty/rejection thresholds on `val`,
evaluates once on the held-out `test` split, and exports:
  - bioclip_2_5_ayurvedic/models/onnx/plant_domain_detector.onnx
  - bioclip_2_5_ayurvedic/models/onnx/plant_domain_metadata.json
  - bioclip_2_5_ayurvedic/benchmarks/plant_domain_benchmark.json
"""

from __future__ import annotations

import argparse
import json
import os
import random
import shutil
import time
from pathlib import Path
from typing import Any

import numpy as np
import onnx
import onnxruntime as ort
import pandas as pd
import torch
import torch.nn as nn
import torch.nn.functional as F
from PIL import Image, ImageOps
from sklearn.metrics import accuracy_score, classification_report, confusion_matrix, f1_score
from torch.utils.data import DataLoader, Dataset, WeightedRandomSampler

from plant_domain_model import (
    DOMAIN_CLASSES,
    DOMAIN_IMAGE_SIZE,
    IMAGENET_MEAN,
    IMAGENET_STD,
    ORGAN_LABELS,
    PlantDomainNet,
    build_domain_eval_transform,
    build_domain_train_transform,
    compute_ece,
    fit_temperature_scaling,
)

BASE_DIR = Path(__file__).resolve().parent
ROOT_DIR = BASE_DIR.parent
MANIFEST_PATH = BASE_DIR / "domain_data" / "domain_manifest.csv"
PT_CKPT_PATH = BASE_DIR / "models" / "plant_domain_detector.pt"
ONNX_DIR = BASE_DIR / "models" / "onnx"
BENCH_PATH = BASE_DIR / "benchmarks" / "plant_domain_benchmark.json"

DOMAIN_TO_IDX = {name: i for i, name in enumerate(DOMAIN_CLASSES)}


def set_seed(seed: int = 42) -> None:
    random.seed(seed)
    np.random.seed(seed)
    torch.manual_seed(seed)


def _encode_organ_targets(tags_str: str, domain: str) -> tuple[np.ndarray, np.ndarray]:
    """Return binary targets (8,) and mask (8,) where 1=known target, 0=ignore."""
    tags = {t.strip() for t in str(tags_str or "").split(",") if t.strip()}
    targets = np.zeros(len(ORGAN_LABELS), dtype=np.float32)
    mask = np.zeros(len(ORGAN_LABELS), dtype=np.float32)

    if domain != "plant":
        # Non-plant and human skin are definitively negative for all botanical morphology tags
        mask[:] = 1.0
        return targets, mask

    for i, label in enumerate(ORGAN_LABELS):
        if label in tags:
            targets[i] = 1.0
            mask[i] = 1.0
        elif label in {"multi_plant", "mixed_scene"} and "synthetic_" not in tags_str:
            targets[i] = 0.0
            mask[i] = 0.25
        elif label == "flower" and "leaf" in tags and "wikimedia_" not in tags_str:
            # Pure isolated leaf datasets (DIMPSAR/MedLeafX) rarely depict flowers
            targets[i] = 0.0
            mask[i] = 0.5
    return targets, mask


class DomainManifestDataset(Dataset):
    """Split-preserving dataset reading `domain_data/domain_manifest.csv`."""

    def __init__(self, df: pd.DataFrame, transform) -> None:
        self.df = df.reset_index(drop=True)
        self.transform = transform
        self.domain_labels = [DOMAIN_TO_IDX[d] for d in self.df["domain"].tolist()]
        self.sources = self.df["source"].astype(str).tolist()
        self.organ_tags = self.df["organ_tags"].astype(str).tolist()

    def __len__(self) -> int:
        return len(self.df)

    def __getitem__(self, idx: int):
        row = self.df.iloc[idx]
        img_path = ROOT_DIR / str(row["image_path"])
        with Image.open(img_path) as im:
            rgb = ImageOps.exif_transpose(im).convert("RGB")
        tensor = self.transform(rgb)
        dom_y = self.domain_labels[idx]
        org_y, org_mask = _encode_organ_targets(str(row["organ_tags"]), str(row["domain"]))
        return tensor, dom_y, torch.from_numpy(org_y), torch.from_numpy(org_mask)


def build_balanced_sampler(train_df: pd.DataFrame, max_samples_per_epoch: int = 3600) -> WeightedRandomSampler:
    """Balance domain classes AND upsample scarce botanical flowers/non-plant photos during training."""
    weights = np.ones(len(train_df), dtype=np.float64)
    dom_counts = train_df["domain"].value_counts().to_dict()
    for idx, row in train_df.iterrows():
        dom = str(row["domain"])
        src = str(row["source"])
        tags = str(row["organ_tags"])
        base_w = 1.0 / max(dom_counts.get(dom, 1), 1)
        # Boost scarce real non-plant objects, flowers, cacti, fruits, multi-plant & mixed scenes
        if src.startswith("wikimedia_"):
            base_w *= 14.0
        elif src.startswith("synthetic_multi") or src.startswith("synthetic_mixed"):
            base_w *= 5.0
        elif src.startswith("synthetic_ui"):
            base_w *= 1.8
        elif "flower" in tags or "succulent_cactus" in tags:
            base_w *= 3.0
        weights[idx] = base_w

    weights = weights / weights.sum()
    return WeightedRandomSampler(
        weights=torch.from_numpy(weights).double(),
        num_samples=min(max_samples_per_epoch, len(train_df)),
        replacement=True,
    )


def masked_bce_loss(logits: torch.Tensor, targets: torch.Tensor, mask: torch.Tensor) -> torch.Tensor:
    loss_per = F.binary_cross_entropy_with_logits(logits, targets, reduction="none")
    masked = loss_per * mask
    denom = mask.sum().clamp(min=1.0)
    return masked.sum() / denom


@torch.no_grad()
def evaluate_split(model: PlantDomainNet, loader: DataLoader, device: torch.device) -> dict[str, Any]:
    model.eval()
    all_logits: list[np.ndarray] = []
    all_org_probs: list[np.ndarray] = []
    all_labels: list[int] = []

    for x, dom_y, _org_y, _org_m in loader:
        x = x.to(device)
        dom_logits, org_logits, _ = model.forward_with_spatial(x)
        all_logits.append(dom_logits.cpu().numpy())
        all_org_probs.append(torch.sigmoid(org_logits).cpu().numpy())
        all_labels.extend(dom_y.numpy().tolist())

    logits_np = np.concatenate(all_logits, axis=0)
    org_np = np.concatenate(all_org_probs, axis=0)
    labels_np = np.array(all_labels, dtype=np.int64)
    probs_np = torch.softmax(torch.from_numpy(logits_np), dim=-1).numpy()
    preds_np = probs_np.argmax(axis=1)

    return {
        "logits": logits_np,
        "probs": probs_np,
        "organ_probs": org_np,
        "labels": labels_np,
        "preds": preds_np,
        "accuracy": round(float(accuracy_score(labels_np, preds_np)), 4),
        "macro_f1": round(float(f1_score(labels_np, preds_np, average="macro", zero_division=0)), 4),
        "ece": compute_ece(probs_np, labels_np),
    }


def train_and_eval_candidate(
    backbone_name: str,
    train_df: pd.DataFrame,
    val_df: pd.DataFrame,
    device: torch.device,
    epochs_warmup: int = 1,
    epochs_ft: int = 3,
    batch_size: int = 64,
) -> dict[str, Any]:
    set_seed(42)
    train_tf = build_domain_train_transform(DOMAIN_IMAGE_SIZE)
    eval_tf = build_domain_eval_transform(DOMAIN_IMAGE_SIZE)

    train_ds = DomainManifestDataset(train_df, train_tf)
    val_ds = DomainManifestDataset(val_df, eval_tf)

    sampler = build_balanced_sampler(train_df, max_samples_per_epoch=1280)
    train_loader = DataLoader(train_ds, batch_size=batch_size, sampler=sampler, num_workers=0)
    val_loader = DataLoader(val_ds, batch_size=64, shuffle=False, num_workers=0)

    model = PlantDomainNet(backbone_name=backbone_name, pretrained=True).to(device)
    dom_criterion = nn.CrossEntropyLoss(label_smoothing=0.05)

    t0 = time.perf_counter()
    best_val_f1 = -1.0
    best_state: dict[str, torch.Tensor] | None = None
    history: list[dict[str, Any]] = []

    # Stage 1: Warm up heads with frozen backbone
    for p in model.features.parameters():
        p.requires_grad_(False)
    head_params = [p for p in model.parameters() if p.requires_grad]
    opt_head = torch.optim.AdamW(head_params, lr=1.2e-3, weight_decay=2e-2)

    for ep in range(1, epochs_warmup + 1):
        model.train()
        running_loss = 0.0
        for x, dom_y, org_y, org_m in train_loader:
            x, dom_y = x.to(device), dom_y.to(device)
            org_y, org_m = org_y.to(device), org_m.to(device)
            opt_head.zero_grad(set_to_none=True)
            d_logits, o_logits, _ = model.forward_with_spatial(x)
            loss = dom_criterion(d_logits, dom_y) + 0.35 * masked_bce_loss(o_logits, org_y, org_m)
            loss.backward()
            opt_head.step()
            running_loss += float(loss.item())

        val_res = evaluate_split(model, val_loader, device)
        row = {
            "stage": "warmup",
            "epoch": ep,
            "train_loss": round(running_loss / max(len(train_loader), 1), 4),
            "val_acc": val_res["accuracy"],
            "val_macro_f1": val_res["macro_f1"],
            "val_ece": val_res["ece"],
        }
        history.append(row)
        print(f"[{backbone_name}] Warmup {ep}/{epochs_warmup} | loss={row['train_loss']:.4f} | val_acc={row['val_acc']:.4f} | val_f1={row['val_macro_f1']:.4f}")
        if val_res["macro_f1"] > best_val_f1:
            best_val_f1 = val_res["macro_f1"]
            best_state = {k: v.cpu().clone() for k, v in model.state_dict().items()}

    # Stage 2: Unfreeze upper feature blocks (-4..) and fine-tune with discriminative LRs
    total_blocks = len(model.features)
    freeze_until = max(0, total_blocks - 4)
    for b_idx, block in enumerate(model.features):
        req = b_idx >= freeze_until
        for p in block.parameters():
            p.requires_grad_(req)
    upper_params = [p for p in model.features.parameters() if p.requires_grad]
    opt_ft = torch.optim.AdamW(
        [
            {"params": upper_params, "lr": 1.8e-4},
            {
                "params": list(model.fc1.parameters())
                + list(model.domain_head.parameters())
                + list(model.organ_head.parameters()),
                "lr": 6e-4,
            },
        ],
        weight_decay=3e-2,
    )
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt_ft, T_max=max(epochs_ft, 1))

    for ep in range(1, epochs_ft + 1):
        model.train()
        running_loss = 0.0
        for x, dom_y, org_y, org_m in train_loader:
            x, dom_y = x.to(device), dom_y.to(device)
            org_y, org_m = org_y.to(device), org_m.to(device)
            opt_ft.zero_grad(set_to_none=True)
            d_logits, o_logits, _ = model.forward_with_spatial(x)
            loss = dom_criterion(d_logits, dom_y) + 0.35 * masked_bce_loss(o_logits, org_y, org_m)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(model.parameters(), 2.0)
            opt_ft.step()
            running_loss += float(loss.item())
        sched.step()

        val_res = evaluate_split(model, val_loader, device)
        row = {
            "stage": "finetune",
            "epoch": ep,
            "train_loss": round(running_loss / max(len(train_loader), 1), 4),
            "val_acc": val_res["accuracy"],
            "val_macro_f1": val_res["macro_f1"],
            "val_ece": val_res["ece"],
        }
        history.append(row)
        print(f"[{backbone_name}] FT     {ep}/{epochs_ft} | loss={row['train_loss']:.4f} | val_acc={row['val_acc']:.4f} | val_f1={row['val_macro_f1']:.4f}")
        if val_res["macro_f1"] >= best_val_f1:
            best_val_f1 = val_res["macro_f1"]
            best_state = {k: v.cpu().clone() for k, v in model.state_dict().items()}

    train_sec = round(time.perf_counter() - t0, 1)
    assert best_state is not None
    model.load_state_dict(best_state)
    val_final = evaluate_split(model, val_loader, device)

    # Fit temperature scaling on validation logits
    temp, ece_before, ece_after = fit_temperature_scaling(val_final["logits"], val_final["labels"])

    # Measure validation flower recall & multi-plant/mixed recall specifically
    val_srcs = val_df["source"].astype(str).tolist()
    val_tags = val_df["organ_tags"].astype(str).tolist()
    flower_idxs = [i for i, t in enumerate(val_tags) if "flower" in t]
    flower_acc = (
        round(float(np.mean(val_final["preds"][flower_idxs] == DOMAIN_TO_IDX["plant"])), 4)
        if flower_idxs
        else None
    )
    mixed_idxs = [i for i, s in enumerate(val_srcs) if s.startswith("synthetic_multi") or s.startswith("synthetic_mixed")]
    mixed_acc = (
        round(float(np.mean(val_final["preds"][mixed_idxs] == DOMAIN_TO_IDX["plant"])), 4)
        if mixed_idxs
        else None
    )

    param_count = sum(p.numel() for p in model.parameters())
    return {
        "backbone": backbone_name,
        "params": param_count,
        "train_sec": train_sec,
        "val_accuracy": val_final["accuracy"],
        "val_macro_f1": val_final["macro_f1"],
        "val_flower_recall": flower_acc,
        "val_mixed_multi_recall": mixed_acc,
        "temperature": temp,
        "val_ece_before": ece_before,
        "val_ece_after": ece_after,
        "history": history,
        "model": model,
    }


def calibrate_thresholds_on_val(probs: np.ndarray, labels: np.ndarray) -> dict[str, Any]:
    """Select calibrated uncertain/accept thresholds using validation coverage vs error curve."""
    max_probs = probs.max(axis=1)
    preds = probs.argmax(axis=1)
    plant_idx = DOMAIN_TO_IDX["plant"]

    best_thresh = 0.65
    best_score = -1.0
    sweep = []
    for t in [0.50, 0.55, 0.60, 0.65, 0.70, 0.75]:
        accepted = max_probs >= t
        cov = float(np.mean(accepted))
        acc_on_acc = float(np.mean(preds[accepted] == labels[accepted])) if np.any(accepted) else 0.0
        non_plant_mask = labels != plant_idx
        plant_accept_mask = accepted & (preds == plant_idx)
        false_plant_rate = (
            float(np.mean(plant_accept_mask[non_plant_mask])) if np.any(non_plant_mask) else 0.0
        )
        utility = acc_on_acc * (0.85 + 0.15 * cov) - 0.5 * false_plant_rate
        sweep.append(
            {
                "threshold": t,
                "coverage": round(cov, 4),
                "accepted_accuracy": round(acc_on_acc, 4),
                "non_plant_false_accept_rate": round(false_plant_rate, 4),
            }
        )
        if cov >= 0.90 and utility > best_score:
            best_score = utility
            best_thresh = t

    return {
        "confident_accept_threshold": best_thresh,
        "uncertain_floor_threshold": 0.45,
        "sweep": sweep,
    }


def export_to_onnx(
    model: PlantDomainNet,
    meta: dict[str, Any],
    onnx_path: Path,
    meta_path: Path,
) -> dict[str, Any]:
    model_cpu = model.cpu().eval()
    dummy = torch.randn(1, 3, DOMAIN_IMAGE_SIZE, DOMAIN_IMAGE_SIZE, dtype=torch.float32)
    with torch.no_grad():
        pt_dom, pt_org, pt_sp = model_cpu(dummy)

    onnx_path.parent.mkdir(parents=True, exist_ok=True)
    torch.onnx.export(
        model_cpu,
        (dummy,),
        str(onnx_path),
        input_names=["pixel_values"],
        output_names=["domain_logits", "organ_logits", "spatial_domain_logits"],
        dynamic_axes={
            "pixel_values": {0: "batch"},
            "domain_logits": {0: "batch"},
            "organ_logits": {0: "batch"},
            "spatial_domain_logits": {0: "batch"},
        },
        opset_version=17,
        dynamo=False,
    )
    onnx_model = onnx.load(str(onnx_path))
    onnx.checker.check_model(onnx_model)

    sess = ort.InferenceSession(str(onnx_path), providers=["CPUExecutionProvider"])
    t0 = time.perf_counter()
    for _ in range(25):
        ort_dom, ort_org, ort_sp = sess.run(None, {"pixel_values": dummy.numpy()})
    cpu_ms = round((time.perf_counter() - t0) * 1000.0 / 25.0, 2)

    parity = {
        "domain_max_diff": round(float(np.max(np.abs(pt_dom.numpy() - ort_dom))), 6),
        "organ_max_diff": round(float(np.max(np.abs(pt_org.numpy() - ort_org))), 6),
        "spatial_max_diff": round(float(np.max(np.abs(pt_sp.numpy() - ort_sp))), 6),
        "onnx_size_mb": round(onnx_path.stat().st_size / (1024 * 1024), 3),
        "cpu_ms_per_image": cpu_ms,
    }
    meta["onnx_verification"] = parity
    meta_path.write_text(json.dumps(meta, indent=2), encoding="utf-8")

    # Copy runtime DLL alongside models/onnx if not yet present (gitignored DLLs)
    ort_capi = Path(ort.__file__).parent / "capi"
    for dll in ["onnxruntime.dll", "onnxruntime_providers_shared.dll"]:
        src = ort_capi / dll
        dst = onnx_path.parent / dll
        if src.exists() and not dst.exists():
            shutil.copy2(src, dst)

    return parity


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--manifest", default=str(MANIFEST_PATH))
    parser.add_argument("--epochs-warmup", type=int, default=2)
    parser.add_argument("--epochs-ft", type=int, default=6)
    args = parser.parse_args()

    df = pd.read_csv(args.manifest)
    # Filter missing files safely just in case
    exists_mask = df["image_path"].apply(lambda p: (ROOT_DIR / str(p)).is_file())
    df = df[exists_mask].reset_index(drop=True)

    train_df = df[df["split"] == "train"].reset_index(drop=True)
    val_df = df[df["split"] == "val"].reset_index(drop=True)
    test_df = df[df["split"] == "test"].reset_index(drop=True)

    print("Dataset split summary:")
    print(df.groupby(["split", "domain"]).size())

    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    if device.type == "cpu":
        torch.set_num_threads(min(4, os.cpu_count() or 4))
    print(f"Training device: {device} (threads={torch.get_num_threads()})", flush=True)

    candidates = []
    for bb in ["mobilenet_v3_small", "efficientnet_b0"]:
        try:
            res = train_and_eval_candidate(
                bb,
                train_df=train_df,
                val_df=val_df,
                device=device,
                epochs_warmup=args.epochs_warmup,
                epochs_ft=args.epochs_ft,
            )
            candidates.append(res)
        except Exception as exc:
            print(f"[WARN] Candidate {bb} failed: {exc}")

    assert candidates, "No candidate backbone succeeded!"
    # Select best candidate balancing validation macro_f1 (95%) and compact latency
    winner = max(candidates, key=lambda c: (c["val_macro_f1"], -c["val_ece_after"], -c["params"]))
    print(f"\nSelected Architecture: {winner['backbone']} (val_f1={winner['val_macro_f1']}, params={winner['params']:,})")

    # Calibrate thresholds on val set
    val_eval_ds = DomainManifestDataset(val_df, build_domain_eval_transform(DOMAIN_IMAGE_SIZE))
    val_loader = DataLoader(val_eval_ds, batch_size=64, shuffle=False, num_workers=0)
    val_out = evaluate_split(winner["model"], val_loader, device)
    cal_val_probs = torch.softmax(torch.from_numpy(val_out["logits"] / winner["temperature"]), dim=-1).numpy()
    cal_cfg = calibrate_thresholds_on_val(cal_val_probs, val_out["labels"])

    # Held-out TEST evaluation (untouched until now)
    test_eval_ds = DomainManifestDataset(test_df, build_domain_eval_transform(DOMAIN_IMAGE_SIZE))
    test_loader = DataLoader(test_eval_ds, batch_size=64, shuffle=False, num_workers=0)
    test_out = evaluate_split(winner["model"], test_loader, device)
    cal_test_probs = torch.softmax(torch.from_numpy(test_out["logits"] / winner["temperature"]), dim=-1).numpy()
    test_preds = cal_test_probs.argmax(axis=1)
    test_acc = round(float(accuracy_score(test_out["labels"], test_preds)), 4)
    test_f1 = round(float(f1_score(test_out["labels"], test_preds, average="macro", zero_division=0)), 4)
    test_ece = compute_ece(cal_test_probs, test_out["labels"])
    test_cm = confusion_matrix(test_out["labels"], test_preds).tolist()
    test_report = classification_report(
        test_out["labels"], test_preds, target_names=DOMAIN_CLASSES, output_dict=True, zero_division=0
    )

    test_tags = test_df["organ_tags"].astype(str).tolist()
    test_srcs = test_df["source"].astype(str).tolist()
    t_flower = [i for i, t in enumerate(test_tags) if "flower" in t]
    t_succ = [i for i, t in enumerate(test_tags) if "succulent_cactus" in t]
    t_multi = [i for i, s in enumerate(test_srcs) if s.startswith("synthetic_multi") or s.startswith("synthetic_mixed")]
    t_ui = [i for i, s in enumerate(test_srcs) if s == "synthetic_ui"]
    t_real_obj = [i for i, s in enumerate(test_srcs) if s.startswith("wikimedia_obj_")]

    def _sub_acc(idxs):
        if not idxs:
            return None
        return {"count": len(idxs), "acc": round(float(np.mean(test_preds[idxs] == test_out["labels"][idxs])), 4)}

    PT_CKPT_PATH.parent.mkdir(parents=True, exist_ok=True)
    torch.save(
        {
            "backbone": winner["backbone"],
            "domain_classes": DOMAIN_CLASSES,
            "organ_labels": ORGAN_LABELS,
            "temperature": winner["temperature"],
            "calibration": cal_cfg,
            "state_dict": winner["model"].cpu().state_dict(),
        },
        PT_CKPT_PATH,
    )

    meta = {
        "model_name": f"PlantDomainNet ({winner['backbone']})",
        "backbone": winner["backbone"],
        "img_size": DOMAIN_IMAGE_SIZE,
        "resize_short_edge": int(DOMAIN_IMAGE_SIZE * 1.14),
        "mean": list(IMAGENET_MEAN),
        "std": list(IMAGENET_STD),
        "domain_classes": DOMAIN_CLASSES,
        "organ_labels": ORGAN_LABELS,
        "temperature": winner["temperature"],
        "confident_accept_threshold": cal_cfg["confident_accept_threshold"],
        "uncertain_floor_threshold": cal_cfg["uncertain_floor_threshold"],
    }
    onnx_path = ONNX_DIR / "plant_domain_detector.onnx"
    meta_path = ONNX_DIR / "plant_domain_metadata.json"
    parity = export_to_onnx(winner["model"], meta, onnx_path, meta_path)

    report_payload = {
        "architecture_comparison": [
            {
                "backbone": c["backbone"],
                "params": c["params"],
                "train_sec": c["train_sec"],
                "val_accuracy": c["val_accuracy"],
                "val_macro_f1": c["val_macro_f1"],
                "val_flower_recall": c["val_flower_recall"],
                "val_mixed_multi_recall": c["val_mixed_multi_recall"],
                "temperature": c["temperature"],
                "val_ece_before": c["val_ece_before"],
                "val_ece_after": c["val_ece_after"],
            }
            for c in candidates
        ],
        "selected_model": {
            "backbone": winner["backbone"],
            "params": winner["params"],
            "temperature": winner["temperature"],
            "calibration": cal_cfg,
            "onnx_parity": parity,
        },
        "held_out_test": {
            "total": len(test_df),
            "accuracy": test_acc,
            "macro_f1": test_f1,
            "calibrated_ece": test_ece,
            "confusion_matrix": test_cm,
            "classification_report": test_report,
            "subsets": {
                "flowers": _sub_acc(t_flower),
                "cacti_succulents": _sub_acc(t_succ),
                "multi_or_mixed_scenes": _sub_acc(t_multi),
                "ui_screenshots": _sub_acc(t_ui),
                "real_non_plant_objects": _sub_acc(t_real_obj),
            },
        },
    }
    BENCH_PATH.parent.mkdir(parents=True, exist_ok=True)
    BENCH_PATH.write_text(json.dumps(report_payload, indent=2), encoding="utf-8")
    print("\nHeld-out TEST results:")
    print(json.dumps(report_payload["held_out_test"], indent=2))
    print(f"\nExported ONNX: {onnx_path} ({parity['onnx_size_mb']} MB, {parity['cpu_ms_per_image']} ms/img CPU)")


if __name__ == "__main__":
    main()
