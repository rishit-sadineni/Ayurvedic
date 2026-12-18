"""Generalized, anti-overfitting BioCLIP 2.5 Huge training + Multi-Prompt Ensemble + WiSE-FT.

Designed so the plant model learns morphological/species features ("not by heart"):
- Multi-template botanical + morphological prompt ensemble initialization
- Strong field/smartphone augmentations (crop, flip, rotate, jitter, blur, erasing)
- Square-root inverse class balancing + label smoothing (0.15)
- L2-SP anchoring to zero-shot BioCLIP 2.5 weights to prevent domain overfitting
- WiSE-FT interpolation sweep choosing the best generalization trade-off
"""

from __future__ import annotations

import copy
import json
import os
import random
import time
from collections import Counter
from pathlib import Path

import numpy as np
import open_clip
import pandas as pd
import torch
import torch.nn as nn
import torch.nn.functional as F
from huggingface_hub import snapshot_download
from PIL import Image, ImageOps
from torch.utils.data import DataLoader, WeightedRandomSampler
from torchvision import transforms

from ayurvedic_adapter import AyurvedicAdapterHead, encode_prefix_tokens
from train_ayurvedic_bioclip import AyurvedicSplitDataset, evaluate_adapter

REPO_ID = "imageomics/bioclip-2.5-vith14"
MODEL_ID = f"hf-hub:{REPO_ID}"

CLIP_MEAN = (0.48145466, 0.4578275, 0.40821073)
CLIP_STD = (0.26862954, 0.26130258, 0.27577711)


def set_seed(seed: int = 42) -> None:
    random.seed(seed)
    np.random.seed(seed)
    torch.manual_seed(seed)
    if torch.cuda.is_available():
        torch.cuda.manual_seed_all(seed)


def build_strong_train_transform():
    return transforms.Compose(
        [
            transforms.RandomResizedCrop(
                224,
                scale=(0.50, 1.0),
                interpolation=transforms.InterpolationMode.BICUBIC,
            ),
            transforms.RandomHorizontalFlip(p=0.5),
            transforms.RandomVerticalFlip(p=0.25),
            transforms.RandomRotation(degrees=25),
            transforms.ColorJitter(brightness=0.25, contrast=0.25, saturation=0.25, hue=0.04),
            transforms.RandomAutocontrast(p=0.20),
            transforms.RandomApply([transforms.GaussianBlur(kernel_size=3, sigma=(0.2, 1.2))], p=0.20),
            transforms.ToTensor(),
            transforms.Normalize(mean=CLIP_MEAN, std=CLIP_STD),
            transforms.RandomErasing(p=0.25, scale=(0.02, 0.14)),
        ]
    )


def build_multi_prompts(class_to_idx: dict[str, int], catalog_path: Path):
    cat_df = pd.read_csv(catalog_path)
    by_cls = {row["class_label"]: row for _, row in cat_df.iterrows()}
    idx_to_class = {idx: cls for cls, idx in class_to_idx.items()}

    prompt_groups: list[list[str]] = []
    catalog_records: list[dict] = []

    for idx in range(len(idx_to_class)):
        cls_label = idx_to_class[idx]
        row = by_cls.get(cls_label)
        if row is not None:
            sci = str(row.get("scientific_name") or cls_label.replace("_", " ")).strip()
            common = str(row.get("common_name") or "").strip()
            if common.lower() == "nan":
                common = ""
            family = str(row.get("botanical_family") or "").strip()
            if family.lower() == "nan":
                family = ""
            shape = str(row.get("leaf_shape") or "").strip()
            margin = str(row.get("leaf_margin") or "").strip()
            texture = str(row.get("leaf_texture") or "").strip()
            morph_parts = [p for p in [shape, margin, texture] if p and p.lower() != "nan"]
            morph = ", ".join(morph_parts[:3])

            name_str = f"{sci} ({common})" if common else sci
            templates = [
                f"a botanical photo of {name_str}",
                f"a close-up leaf specimen of {name_str}",
                f"a natural field photograph of {sci} plant foliage",
            ]
            if family and morph:
                templates.append(f"a medicinal plant {name_str} in family {family} with {morph} leaves")
            elif family:
                templates.append(f"a medicinal plant {name_str} in family {family}")
            else:
                templates.append(f"an ayurvedic medicinal plant {name_str}")

            catalog_records.append(
                {
                    "class_id": idx,
                    "class_label": cls_label,
                    "scientific_name": sci,
                    "common_name": common,
                    "botanical_family": family,
                    "leaf_shape": "" if shape.lower() == "nan" else shape,
                    "leaf_margin": "" if margin.lower() == "nan" else margin,
                    "leaf_texture": "" if texture.lower() == "nan" else texture,
                    "medicinal_uses": str(row.get("medicinal_uses") or ""),
                    "image_count": int(row.get("image_count") or 0),
                }
            )
        else:
            sci = cls_label.replace("_", " ")
            templates = [
                f"a botanical photo of {sci}",
                f"a close-up leaf specimen of {sci}",
                f"a natural field photograph of {sci} plant",
                f"an ayurvedic medicinal plant {sci}",
            ]
            catalog_records.append(
                {
                    "class_id": idx,
                    "class_label": cls_label,
                    "scientific_name": sci,
                    "common_name": "",
                    "botanical_family": "",
                    "leaf_shape": "",
                    "leaf_margin": "",
                    "leaf_texture": "",
                    "medicinal_uses": "",
                    "image_count": 0,
                }
            )
        prompt_groups.append(templates)
    return prompt_groups, catalog_records


@torch.no_grad()
def compute_ensemble_prototypes(model, tokenizer, prompt_groups: list[list[str]], device: torch.device) -> torch.Tensor:
    protos = []
    flat_prompts = [p for grp in prompt_groups for p in grp]
    counts = [len(grp) for grp in prompt_groups]
    embs = []
    for start in range(0, len(flat_prompts), 128):
        toks = tokenizer(flat_prompts[start : start + 128]).to(device)
        feats = model.encode_text(toks).float()
        feats = F.normalize(feats, dim=-1)
        embs.append(feats.cpu())
    all_embs = torch.cat(embs, dim=0)
    offset = 0
    for c in counts:
        mean_emb = all_embs[offset : offset + c].mean(dim=0)
        protos.append(F.normalize(mean_emb, dim=-1))
        offset += c
    return torch.stack(protos, dim=0)


def main() -> None:
    set_seed(42)
    base = Path(__file__).resolve().parent
    repo_dir = base.parent / "medicinal_plant_dataset"
    if not (repo_dir / "metadata.csv").exists():
        repo_dir = base / "ayurvedic_repo"

    split_idx = 30  # Adapt only final 2 ViT-H/14 blocks (30..31) + ln_post + proj
    epochs = 8
    batch_size = 32

    try:
        snapshot_download(REPO_ID, local_files_only=True)
        os.environ.setdefault("HF_HUB_OFFLINE", "1")
    except Exception:
        pass

    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    dtype = torch.bfloat16 if device.type == "cuda" and torch.cuda.is_bf16_supported() else torch.float32

    class_to_idx = json.loads((repo_dir / "class_to_idx.json").read_text(encoding="utf-8"))
    prompt_groups, catalog_records = build_multi_prompts(class_to_idx, repo_dir / "species_catalog.csv")

    t0 = time.perf_counter()
    model, _, eval_tf = open_clip.create_model_and_transforms(MODEL_ID)
    tokenizer = open_clip.get_tokenizer(MODEL_ID)
    model = model.to(device=device, dtype=dtype).eval()
    for p in model.parameters():
        p.requires_grad_(False)

    init_prototypes = compute_ensemble_prototypes(model, tokenizer, prompt_groups, device)
    init_scale = float(model.logit_scale.exp().clamp(max=100.0).item())

    train_ds = AyurvedicSplitDataset(repo_dir, "train", class_to_idx, build_strong_train_transform())
    val_ds = AyurvedicSplitDataset(repo_dir, "val", class_to_idx, eval_tf)
    test_ds = AyurvedicSplitDataset(repo_dir, "test", class_to_idx, eval_tf)

    counts = Counter(train_ds.labels)
    sample_weights = [1.0 / (counts[y] ** 0.65) for y in train_ds.labels]
    sampler = WeightedRandomSampler(sample_weights, num_samples=len(train_ds), replacement=True)

    train_loader = DataLoader(train_ds, batch_size=batch_size, sampler=sampler, num_workers=0, pin_memory=True)
    val_loader = DataLoader(val_ds, batch_size=batch_size, shuffle=False, num_workers=0, pin_memory=True)
    test_loader = DataLoader(test_ds, batch_size=batch_size, shuffle=False, num_workers=0, pin_memory=True)

    zs_adapter = AyurvedicAdapterHead(
        resblocks=model.visual.transformer.resblocks[split_idx:],
        ln_post=model.visual.ln_post,
        proj=model.visual.proj,
        init_prototypes=init_prototypes,
        init_logit_scale=init_scale,
        split_idx=split_idx,
    ).to(device=device, dtype=dtype)
    zs_adapter.class_prototypes.data = zs_adapter.class_prototypes.data.float()
    zs_adapter.logit_scale.data = zs_adapter.logit_scale.data.float()

    zs_anchor = {k: v.detach().clone() for k, v in zs_adapter.state_dict().items()}

    adapter = copy.deepcopy(zs_adapter)
    backbone_params = list(adapter.resblocks.parameters()) + list(adapter.ln_post.parameters()) + [adapter.proj]
    for p in backbone_params:
        p.requires_grad_(True)
    adapter.class_prototypes.requires_grad_(True)
    adapter.logit_scale.requires_grad_(True)

    optimizer = torch.optim.AdamW(
        [
            {"params": backbone_params, "lr": 6e-6, "weight_decay": 0.12},
            {"params": [adapter.class_prototypes, adapter.logit_scale], "lr": 2e-4, "weight_decay": 0.05},
        ]
    )
    scheduler = torch.optim.lr_scheduler.CosineAnnealingLR(optimizer, T_max=epochs, eta_min=1e-6)
    criterion = nn.CrossEntropyLoss(label_smoothing=0.15)

    zs_val = evaluate_adapter(model.visual, zs_adapter, val_loader, device, dtype, split_idx, val_ds.sources)
    zs_test = evaluate_adapter(model.visual, zs_adapter, test_loader, device, dtype, split_idx, test_ds.sources)
    print(f"Multi-Prompt Zero-Shot Val : Top-1={zs_val['top1_accuracy']*100:.2f}% | Top-5={zs_val['top5_accuracy']*100:.2f}% | F1={zs_val['macro_f1']*100:.2f}%")
    print(f"Multi-Prompt Zero-Shot Test: Top-1={zs_test['top1_accuracy']*100:.2f}% | Top-5={zs_test['top5_accuracy']*100:.2f}% | F1={zs_test['macro_f1']*100:.2f}%")

    history = []
    best_val_f1 = -1.0
    best_ft_sd = None

    for ep in range(1, epochs + 1):
        adapter.train()
        ep_t0 = time.perf_counter()
        tr_ok, tr_n, tr_loss = 0, 0, 0.0
        for imgs, labels in train_loader:
            imgs = imgs.to(device=device, dtype=dtype, non_blocking=True)
            labels_dev = labels.to(device=device, non_blocking=True)
            prefix = encode_prefix_tokens(model.visual, imgs, split_idx=split_idx)

            optimizer.zero_grad(set_to_none=True)
            with torch.amp.autocast("cuda", dtype=dtype, enabled=(device.type == "cuda")):
                logits = adapter(prefix)
            ce_loss = criterion(logits.float(), labels_dev)

            anchor_loss = 0.0
            for name, param in adapter.named_parameters():
                if param.requires_grad and name in zs_anchor:
                    w = 0.05 if "class_prototypes" in name else 0.10
                    anchor_loss = anchor_loss + w * F.mse_loss(param.float(), zs_anchor[name].float())

            loss = ce_loss + anchor_loss
            loss.backward()
            torch.nn.utils.clip_grad_norm_(adapter.parameters(), 1.0)
            optimizer.step()

            tr_loss += float(ce_loss.item()) * imgs.size(0)
            tr_ok += int((logits.argmax(dim=1) == labels_dev).sum().item())
            tr_n += imgs.size(0)

        scheduler.step()
        val_m = evaluate_adapter(model.visual, adapter, val_loader, device, dtype, split_idx, val_ds.sources)
        ep_sec = round(time.perf_counter() - ep_t0, 1)
        row = {
            "epoch": ep,
            "stage": "generalized_vit_finetune",
            "train_loss": round(tr_loss / tr_n, 4),
            "train_top1": round(tr_ok / tr_n, 4),
            "val_loss": val_m["loss"],
            "val_top1": val_m["top1_accuracy"],
            "val_top5": val_m["top5_accuracy"],
            "val_macro_f1": val_m["macro_f1"],
            "epoch_sec": ep_sec,
        }
        history.append(row)
        print(f"[Epoch {ep}/{epochs} | {ep_sec}s] train_acc={row['train_top1']*100:.2f}% | val_top1={row['val_top1']*100:.2f}% | val_f1={row['val_macro_f1']*100:.2f}% | val_top5={row['val_top5']*100:.2f}%")
        score = 0.5 * val_m["top1_accuracy"] + 0.5 * val_m["macro_f1"]
        if score >= best_val_f1:
            best_val_f1 = score
            best_ft_sd = {k: v.detach().clone() for k, v in adapter.state_dict().items()}

    # WiSE-FT sweep (preferring alpha <= 0.70 to preserve zero-shot wild plant generalization)
    sweep_rows = []
    chosen_alpha = 0.65
    chosen_score = -1.0
    chosen_sd = best_ft_sd

    for alpha in [0.45, 0.55, 0.65, 0.75, 0.90]:
        blend = copy.deepcopy(zs_adapter)
        new_sd = {k: (1.0 - alpha) * zs_anchor[k] + alpha * best_ft_sd[k] for k in zs_anchor}
        blend.load_state_dict(new_sd)
        blend.class_prototypes.data = F.normalize(blend.class_prototypes.data.float(), dim=-1)
        blend.eval()

        v_m = evaluate_adapter(model.visual, blend, val_loader, device, dtype, split_idx, val_ds.sources)
        t_m = evaluate_adapter(model.visual, blend, test_loader, device, dtype, split_idx, test_ds.sources)
        row = {
            "alpha": alpha,
            "val_top1": v_m["top1_accuracy"],
            "val_macro_f1": v_m["macro_f1"],
            "test_top1": t_m["top1_accuracy"],
            "test_top5": t_m["top5_accuracy"],
            "test_macro_f1": t_m["macro_f1"],
            "test_by_source": t_m["by_source"],
        }
        sweep_rows.append(row)
        print(
            f"  WiSE-FT alpha={alpha:.2f} | Val={v_m['top1_accuracy']*100:.2f}% (F1 {v_m['macro_f1']*100:.2f}%) | "
            f"Test={t_m['top1_accuracy']*100:.2f}% (Top5 {t_m['top5_accuracy']*100:.2f}%, F1 {t_m['macro_f1']*100:.2f}%)"
        )
        # Select based on validation macro-F1 + Pl@ntNet outdoor generalization in validation
        plantnet_val = (v_m["by_source"].get("Pl@ntNet-300K") or {}).get("top1_accuracy", v_m["top1_accuracy"])
        sel_score = 0.45 * v_m["top1_accuracy"] + 0.35 * v_m["macro_f1"] + 0.20 * plantnet_val
        if alpha <= 0.75 and sel_score > chosen_score:
            chosen_score = sel_score
            chosen_alpha = alpha
            chosen_sd = {k: v.detach().clone() for k, v in blend.state_dict().items()}

    final_adapter = copy.deepcopy(zs_adapter)
    final_adapter.load_state_dict(chosen_sd)
    final_adapter.eval()

    ft_val = evaluate_adapter(model.visual, final_adapter, val_loader, device, dtype, split_idx, val_ds.sources)
    ft_test = evaluate_adapter(model.visual, final_adapter, test_loader, device, dtype, split_idx, test_ds.sources)

    out_model = base / "models/bioclip25_ayurvedic_391.pt"
    out_report = base / "models/ayurvedic_training_report.json"

    total_sec = round(time.perf_counter() - t0, 1)
    report = {
        "model": REPO_ID,
        "dataset_repo": "rishit-sadineni/Ayurvedic",
        "num_classes": len(class_to_idx),
        "splits": {"train": len(train_ds), "val": len(val_ds), "test": len(test_ds)},
        "architecture": f"ViT-H/14 MultiPrompt + L2-SP + WiSE-FT (alpha={chosen_alpha}, frozen 0..{split_idx-1}, adapted {split_idx}..31)",
        "trainable_params": sum(p.numel() for p in final_adapter.parameters()),
        "total_time_sec": total_sec,
        "checkpoint_path": str(out_model),
        "zero_shot_baseline": {"val": zs_val, "test": zs_test},
        "fine_tuned_best": {"val": ft_val, "test": ft_test},
        "wise_ft_sweep": sweep_rows,
        "history": history,
    }
    meta = {
        "base_model": REPO_ID,
        "dataset_repo": "rishit-sadineni/Ayurvedic",
        "num_classes": len(class_to_idx),
        "class_to_idx": class_to_idx,
        "catalog": catalog_records,
        "training_report": report,
    }
    final_adapter.save_checkpoint(out_model, meta)
    report["checkpoint_mb"] = round(out_model.stat().st_size / (1024 ** 2), 2)
    out_report.write_text(json.dumps(report, indent=2), encoding="utf-8")

    print(f"\n=== GENERALIZED BIO-CLIP COMPLETE (alpha={chosen_alpha}, {report['checkpoint_mb']} MB, {total_sec}s) ===")
    print(f"Test Top-1: {ft_test['top1_accuracy']*100:.2f}% | Top-5: {ft_test['top5_accuracy']*100:.2f}% | Macro-F1: {ft_test['macro_f1']*100:.2f}%")
    for src, m in ft_test["by_source"].items():
        print(f"  {src}: Top-1={m['top1_accuracy']*100:.2f}% | Top-5={m['top5_accuracy']*100:.2f}%")


if __name__ == "__main__":
    main()
