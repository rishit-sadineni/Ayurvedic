"""Fine-tune BioCLIP 2.5 Huge on the 391-species Ayurvedic dataset (ayurvedic_repo)."""

from __future__ import annotations

import argparse
import json
import os
import random
import time
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
import open_clip
import pandas as pd
import torch
import torch.nn as nn
import torch.nn.functional as F
from huggingface_hub import snapshot_download
from PIL import Image, ImageOps
from sklearn.metrics import accuracy_score, f1_score
from torch.utils.data import DataLoader, Dataset
from torchvision import transforms

from ayurvedic_adapter import AyurvedicAdapterHead, encode_prefix_tokens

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


class AyurvedicSplitDataset(Dataset):
    """Loads split rows from ayurvedic_repo/metadata.csv."""

    def __init__(
        self,
        repo_dir: Path,
        split: str,
        class_to_idx: dict[str, int],
        transform,
    ) -> None:
        self.repo_dir = Path(repo_dir)
        self.transform = transform
        df = pd.read_csv(self.repo_dir / "metadata.csv")
        self.df = df[df["split"] == split].reset_index(drop=True)
        self.labels = [class_to_idx[c] for c in self.df["class_label"].tolist()]
        self.sources = self.df["source"].fillna("unknown").tolist()

    def __len__(self) -> int:
        return len(self.df)

    def __getitem__(self, idx: int):
        rel = self.df.iloc[idx]["image_path"]
        with Image.open(self.repo_dir / rel) as im:
            img = ImageOps.exif_transpose(im).convert("RGB")
        return self.transform(img), self.labels[idx]


def build_train_transform():
    return transforms.Compose(
        [
            transforms.RandomResizedCrop(
                224,
                scale=(0.65, 1.0),
                interpolation=transforms.InterpolationMode.BICUBIC,
            ),
            transforms.RandomHorizontalFlip(p=0.5),
            transforms.RandomVerticalFlip(p=0.15),
            transforms.ColorJitter(brightness=0.18, contrast=0.18, saturation=0.18),
            transforms.ToTensor(),
            transforms.Normalize(mean=CLIP_MEAN, std=CLIP_STD),
        ]
    )


def build_species_prompts(
    class_to_idx: dict[str, int],
    catalog_path: Path,
) -> tuple[list[str], list[dict]]:
    cat_df = pd.read_csv(catalog_path)
    by_cls = {row["class_label"]: row for _, row in cat_df.iterrows()}

    idx_to_class = {idx: cls for cls, idx in class_to_idx.items()}
    prompts = []
    catalog_records = []
    for idx in range(len(idx_to_class)):
        cls_label = idx_to_class[idx]
        row = by_cls.get(cls_label)
        if row is not None:
            sci = str(row.get("scientific_name") or cls_label.replace("_", " ")).strip()
            common = str(row.get("common_name") or "").strip()
            if common and common.lower() != "nan":
                prompt = f"a botanical photo of {sci} ({common})"
            else:
                prompt = f"a botanical photo of {sci}"
            catalog_records.append(
                {
                    "class_id": idx,
                    "class_label": cls_label,
                    "scientific_name": sci,
                    "common_name": common if common.lower() != "nan" else "",
                    "botanical_family": str(row.get("botanical_family") or ""),
                    "leaf_shape": str(row.get("leaf_shape") or ""),
                    "leaf_margin": str(row.get("leaf_margin") or ""),
                    "leaf_texture": str(row.get("leaf_texture") or ""),
                    "medicinal_uses": str(row.get("medicinal_uses") or ""),
                    "image_count": int(row.get("image_count") or 0),
                }
            )
        else:
            sci = cls_label.replace("_", " ")
            prompt = f"a botanical photo of {sci}"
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
        prompts.append(prompt)
    return prompts, catalog_records


@torch.no_grad()
def compute_text_prototypes(
    model,
    tokenizer,
    prompts: list[str],
    device: torch.device,
) -> torch.Tensor:
    embs = []
    for start in range(0, len(prompts), 64):
        tokens = tokenizer(prompts[start : start + 64]).to(device)
        feats = model.encode_text(tokens).float()
        feats = F.normalize(feats, dim=-1)
        embs.append(feats.cpu())
    return torch.cat(embs, dim=0)


@torch.no_grad()
def evaluate_adapter(
    base_visual: nn.Module,
    adapter: AyurvedicAdapterHead,
    loader: DataLoader,
    device: torch.device,
    dtype: torch.dtype,
    split_idx: int,
    sources: list[str] | None = None,
) -> dict:
    adapter.eval()
    all_logits = []
    all_labels = []
    criterion = nn.CrossEntropyLoss()
    total_loss = 0.0
    total_n = 0

    for imgs, labels in loader:
        imgs = imgs.to(device=device, dtype=dtype, non_blocking=True)
        labels_dev = labels.to(device=device, non_blocking=True)
        prefix = encode_prefix_tokens(base_visual, imgs, split_idx=split_idx)
        with torch.amp.autocast("cuda", dtype=dtype, enabled=(device.type == "cuda")):
            logits = adapter(prefix)
        loss = criterion(logits.float(), labels_dev)
        total_loss += float(loss.item()) * imgs.size(0)
        total_n += imgs.size(0)
        all_logits.append(logits.float().cpu().numpy())
        all_labels.append(labels.numpy())

    logits_np = np.vstack(all_logits)
    y_true = np.concatenate(all_labels)
    y_pred = np.argmax(logits_np, axis=1)

    top1 = float(accuracy_score(y_true, y_pred))
    top5 = sum(
        int(t in np.argsort(row)[-5:]) for t, row in zip(y_true, logits_np)
    ) / len(y_true)
    macro_f1 = float(f1_score(y_true, y_pred, average="macro", zero_division=0))
    weighted_f1 = float(f1_score(y_true, y_pred, average="weighted", zero_division=0))

    by_source = {}
    if sources is not None:
        src_arr = np.array(sources)
        for src in sorted(set(sources)):
            mask = src_arr == src
            yt = y_true[mask]
            yp = y_pred[mask]
            lg = logits_np[mask]
            t1 = float((yt == yp).mean())
            t5 = sum(int(t in np.argsort(r)[-5:]) for t, r in zip(yt, lg)) / len(yt)
            by_source[src] = {
                "samples": int(mask.sum()),
                "top1_accuracy": round(t1, 4),
                "top5_accuracy": round(float(t5), 4),
            }

    return {
        "loss": round(total_loss / max(total_n, 1), 4),
        "samples": int(total_n),
        "correct": int((y_true == y_pred).sum()),
        "top1_accuracy": round(top1, 4),
        "top5_accuracy": round(float(top5), 4),
        "macro_f1": round(macro_f1, 4),
        "weighted_f1": round(weighted_f1, 4),
        "by_source": by_source,
    }


def _default_repo_dir() -> Path:
    for cand in [Path("../medicinal_plant_dataset"), Path("ayurvedic_repo"), Path(".")]:
        if (cand / "metadata.csv").exists():
            return cand
    return Path("../medicinal_plant_dataset")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo-dir", type=Path, default=_default_repo_dir())
    parser.add_argument("--out-model", type=Path, default=Path("models/bioclip25_ayurvedic_391.pt"))
    parser.add_argument("--out-report", type=Path, default=Path("models/ayurvedic_training_report.json"))
    parser.add_argument("--out-chart", type=Path, default=Path("benchmarks/ayurvedic_training_charts.png"))
    parser.add_argument("--split-idx", type=int, default=28, help="Unfreeze ViT blocks [split_idx..31]")
    parser.add_argument("--warmup-epochs", type=int, default=2)
    parser.add_argument("--finetune-epochs", type=int, default=6)
    parser.add_argument("--batch-size", type=int, default=32)
    parser.add_argument("--seed", type=int, default=42)
    args = parser.parse_args()

    set_seed(args.seed)

    try:
        snapshot_download(REPO_ID, local_files_only=True)
        os.environ.setdefault("HF_HUB_OFFLINE", "1")
    except Exception:
        pass

    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    dtype = (
        torch.bfloat16
        if device.type == "cuda" and torch.cuda.is_bf16_supported()
        else torch.float32
    )

    class_to_idx = json.loads((args.repo_dir / "class_to_idx.json").read_text(encoding="utf-8"))
    prompts, catalog_records = build_species_prompts(
        class_to_idx, args.repo_dir / "species_catalog.csv"
    )

    t0 = time.perf_counter()
    model, _, eval_tf = open_clip.create_model_and_transforms(MODEL_ID)
    tokenizer = open_clip.get_tokenizer(MODEL_ID)
    model = model.to(device=device, dtype=dtype)
    model.eval()
    for p in model.parameters():
        p.requires_grad_(False)

    init_prototypes = compute_text_prototypes(model, tokenizer, prompts, device)
    init_scale = float(model.logit_scale.exp().clamp(max=100.0).item())

    train_ds = AyurvedicSplitDataset(args.repo_dir, "train", class_to_idx, build_train_transform())
    val_ds = AyurvedicSplitDataset(args.repo_dir, "val", class_to_idx, eval_tf)
    test_ds = AyurvedicSplitDataset(args.repo_dir, "test", class_to_idx, eval_tf)

    train_loader = DataLoader(
        train_ds, batch_size=args.batch_size, shuffle=True, num_workers=2, pin_memory=True, persistent_workers=True
    )
    val_loader = DataLoader(
        val_ds, batch_size=args.batch_size, shuffle=False, num_workers=2, pin_memory=True, persistent_workers=True
    )
    test_loader = DataLoader(
        test_ds, batch_size=args.batch_size, shuffle=False, num_workers=2, pin_memory=True, persistent_workers=True
    )

    adapter = AyurvedicAdapterHead(
        resblocks=model.visual.transformer.resblocks[args.split_idx :],
        ln_post=model.visual.ln_post,
        proj=model.visual.proj,
        init_prototypes=init_prototypes,
        init_logit_scale=init_scale,
        split_idx=args.split_idx,
    ).to(device=device, dtype=dtype)
    adapter.class_prototypes.data = adapter.class_prototypes.data.float()
    adapter.logit_scale.data = adapter.logit_scale.data.float()

    # 1. Baseline Zero-Shot Evaluation
    print("Evaluating Zero-Shot Baseline (391 species)...")
    zs_val = evaluate_adapter(model.visual, adapter, val_loader, device, dtype, args.split_idx, val_ds.sources)
    zs_test = evaluate_adapter(model.visual, adapter, test_loader, device, dtype, args.split_idx, test_ds.sources)
    print(f"Zero-Shot Val : Top-1={zs_val['top1_accuracy']*100:.2f}% | Top-5={zs_val['top5_accuracy']*100:.2f}% | F1={zs_val['macro_f1']*100:.2f}%")
    print(f"Zero-Shot Test: Top-1={zs_test['top1_accuracy']*100:.2f}% | Top-5={zs_test['top5_accuracy']*100:.2f}% | F1={zs_test['macro_f1']*100:.2f}%")

    criterion = nn.CrossEntropyLoss(label_smoothing=0.08)
    history = []
    best_val_top1 = zs_val["top1_accuracy"]

    meta_base = {
        "base_model": REPO_ID,
        "dataset_repo": "rishit-sadineni/Ayurvedic",
        "num_classes": len(class_to_idx),
        "class_to_idx": class_to_idx,
        "catalog": catalog_records,
    }
    adapter.save_checkpoint(args.out_model, meta_base)

    # Stage 1: Warmup head only
    for p in adapter.parameters():
        p.requires_grad_(False)
    adapter.class_prototypes.requires_grad_(True)
    adapter.logit_scale.requires_grad_(True)

    opt_head = torch.optim.AdamW(
        [adapter.class_prototypes, adapter.logit_scale], lr=8e-4, weight_decay=0.01
    )

    total_epochs = args.warmup_epochs + args.finetune_epochs
    for ep in range(1, args.warmup_epochs + 1):
        adapter.train()
        ep_t0 = time.perf_counter()
        tr_loss, tr_ok, tr_n = 0.0, 0, 0
        for imgs, labels in train_loader:
            imgs = imgs.to(device=device, dtype=dtype, non_blocking=True)
            labels_dev = labels.to(device=device, non_blocking=True)
            prefix = encode_prefix_tokens(model.visual, imgs, split_idx=args.split_idx)
            opt_head.zero_grad(set_to_none=True)
            with torch.amp.autocast("cuda", dtype=dtype, enabled=(device.type == "cuda")):
                logits = adapter(prefix)
            loss = criterion(logits.float(), labels_dev)
            loss.backward()
            opt_head.step()
            tr_loss += float(loss.item()) * imgs.size(0)
            tr_ok += int((logits.argmax(dim=1) == labels_dev).sum().item())
            tr_n += imgs.size(0)

        val_m = evaluate_adapter(model.visual, adapter, val_loader, device, dtype, args.split_idx)
        ep_sec = round(time.perf_counter() - ep_t0, 1)
        row = {
            "epoch": ep,
            "stage": "head_warmup",
            "train_loss": round(tr_loss / tr_n, 4),
            "train_top1": round(tr_ok / tr_n, 4),
            "val_loss": val_m["loss"],
            "val_top1": val_m["top1_accuracy"],
            "val_top5": val_m["top5_accuracy"],
            "val_macro_f1": val_m["macro_f1"],
            "epoch_sec": ep_sec,
        }
        history.append(row)
        print(f"[Epoch {ep}/{total_epochs} | Warmup | {ep_sec}s] train_acc={row['train_top1']*100:.2f}% | val_top1={row['val_top1']*100:.2f}% | val_top5={row['val_top5']*100:.2f}%")
        if val_m["top1_accuracy"] >= best_val_top1:
            best_val_top1 = val_m["top1_accuracy"]
            adapter.save_checkpoint(args.out_model, meta_base)

    # Stage 2: Fine-tune upper ViT blocks [split_idx..31] + ln_post + proj + prototypes
    backbone_params = (
        list(adapter.resblocks.parameters())
        + list(adapter.ln_post.parameters())
        + [adapter.proj]
    )
    for p in backbone_params:
        p.requires_grad_(True)

    opt_ft = torch.optim.AdamW(
        [
            {"params": backbone_params, "lr": 2e-5, "weight_decay": 0.02},
            {"params": [adapter.class_prototypes, adapter.logit_scale], "lr": 3e-4, "weight_decay": 0.01},
        ]
    )
    scheduler = torch.optim.lr_scheduler.CosineAnnealingLR(
        opt_ft, T_max=max(args.finetune_epochs, 1), eta_min=1e-6
    )

    for step in range(1, args.finetune_epochs + 1):
        ep = args.warmup_epochs + step
        adapter.train()
        ep_t0 = time.perf_counter()
        tr_loss, tr_ok, tr_n = 0.0, 0, 0
        for imgs, labels in train_loader:
            imgs = imgs.to(device=device, dtype=dtype, non_blocking=True)
            labels_dev = labels.to(device=device, non_blocking=True)
            prefix = encode_prefix_tokens(model.visual, imgs, split_idx=args.split_idx)
            opt_ft.zero_grad(set_to_none=True)
            with torch.amp.autocast("cuda", dtype=dtype, enabled=(device.type == "cuda")):
                logits = adapter(prefix)
            loss = criterion(logits.float(), labels_dev)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(adapter.parameters(), 1.0)
            opt_ft.step()
            tr_loss += float(loss.item()) * imgs.size(0)
            tr_ok += int((logits.argmax(dim=1) == labels_dev).sum().item())
            tr_n += imgs.size(0)

        scheduler.step()
        val_m = evaluate_adapter(model.visual, adapter, val_loader, device, dtype, args.split_idx)
        ep_sec = round(time.perf_counter() - ep_t0, 1)
        row = {
            "epoch": ep,
            "stage": "vit_finetune",
            "train_loss": round(tr_loss / tr_n, 4),
            "train_top1": round(tr_ok / tr_n, 4),
            "val_loss": val_m["loss"],
            "val_top1": val_m["top1_accuracy"],
            "val_top5": val_m["top5_accuracy"],
            "val_macro_f1": val_m["macro_f1"],
            "epoch_sec": ep_sec,
        }
        history.append(row)
        print(f"[Epoch {ep}/{total_epochs} | Fine-Tune | {ep_sec}s] train_acc={row['train_top1']*100:.2f}% | val_top1={row['val_top1']*100:.2f}% | val_top5={row['val_top5']*100:.2f}%")
        if val_m["top1_accuracy"] >= best_val_top1:
            best_val_top1 = val_m["top1_accuracy"]
            adapter.save_checkpoint(args.out_model, meta_base)

    # Load best checkpoint and evaluate on test set
    best_adapter, _ = AyurvedicAdapterHead.from_checkpoint(
        args.out_model, model.visual, device, dtype
    )
    ft_val = evaluate_adapter(model.visual, best_adapter, val_loader, device, dtype, args.split_idx, val_ds.sources)
    ft_test = evaluate_adapter(model.visual, best_adapter, test_loader, device, dtype, args.split_idx, test_ds.sources)
    total_train_sec = round(time.perf_counter() - t0, 1)

    report = {
        "model": REPO_ID,
        "dataset_repo": "rishit-sadineni/Ayurvedic",
        "num_classes": len(class_to_idx),
        "splits": {"train": len(train_ds), "val": len(val_ds), "test": len(test_ds)},
        "architecture": f"ViT-H/14 (frozen blocks 0..{args.split_idx-1}, fine-tuned blocks {args.split_idx}..31 + text-initialized cosine head)",
        "trainable_params": sum(p.numel() for p in adapter.parameters()),
        "total_time_sec": total_train_sec,
        "checkpoint_path": str(args.out_model),
        "checkpoint_mb": round(args.out_model.stat().st_size / (1024 ** 2), 2),
        "zero_shot_baseline": {"val": zs_val, "test": zs_test},
        "fine_tuned_best": {"val": ft_val, "test": ft_test},
        "history": history,
    }
    meta_base["training_report"] = report
    best_adapter.save_checkpoint(args.out_model, meta_base)

    args.out_report.parent.mkdir(parents=True, exist_ok=True)
    args.out_report.write_text(json.dumps(report, indent=2), encoding="utf-8")

    # Generate training progress + comparison chart
    fig, (ax1, ax2) = plt.subplots(1, 2, figsize=(14.5, 5.6), dpi=150)
    fig.patch.set_facecolor("#0f1714")

    epochs_x = [h["epoch"] for h in history]
    ax1.set_facecolor("#14201c")
    ax1.plot(epochs_x, [h["train_top1"] * 100 for h in history], marker="o", color="#60a5fa", label="Train Top-1")
    ax1.plot(epochs_x, [h["val_top1"] * 100 for h in history], marker="o", color="#34d399", label="Val Top-1")
    ax1.plot(epochs_x, [h["val_top5"] * 100 for h in history], marker="s", linestyle="--", color="#fbbf24", label="Val Top-5")
    ax1.axhline(zs_val["top1_accuracy"] * 100, color="#93ab9f", linestyle=":", label=f"Zero-Shot Val ({zs_val['top1_accuracy']*100:.1f}%)")
    ax1.set_xlabel("Epoch", color="#e5efe9")
    ax1.set_ylabel("Accuracy (%)", color="#e5efe9")
    ax1.set_title("BioCLIP 2.5 Huge Fine-Tuning (391 Ayurvedic Species)", color="#e5efe9", pad=10)
    ax1.set_ylim(0, 105)
    ax1.legend(loc="lower right", facecolor="#14201c", edgecolor="#294037", labelcolor="#e5efe9", fontsize=8.5)
    ax1.tick_params(colors="#b8ccc1")
    for s in ax1.spines.values():
        s.set_color("#294037")

    # Right panel: Zero-Shot vs Fine-Tuned on Test Set (Overall + by source)
    cats = ["Overall Test\n(506 imgs)", "Indian Med\n(DIMPSAR)", "AI-MedLeafX\n(Raw)", "Pl@ntNet\n(Wild)"]
    src_keys = [None, "Indian_Medicinal_Leaves_DIMPSAR_40", "AI-MedLeafX_Raw", "Pl@ntNet-300K"]
    zs_vals, ft_vals = [], []
    for sk in src_keys:
        if sk is None:
            zs_vals.append(zs_test["top1_accuracy"] * 100)
            ft_vals.append(ft_test["top1_accuracy"] * 100)
        else:
            zs_vals.append(zs_test["by_source"].get(sk, {}).get("top1_accuracy", 0.0) * 100)
            ft_vals.append(ft_test["by_source"].get(sk, {}).get("top1_accuracy", 0.0) * 100)

    x = np.arange(len(cats))
    ax2.set_facecolor("#14201c")
    b1 = ax2.bar(x - 0.18, zs_vals, width=0.35, color="#64748b", label="Zero-Shot Baseline")
    b2 = ax2.bar(x + 0.18, ft_vals, width=0.35, color="#34d399", label="Fine-Tuned BioCLIP 2.5")
    ax2.set_xticks(x)
    ax2.set_xticklabels(cats, color="#e5efe9", fontsize=9)
    ax2.set_ylim(0, 112)
    ax2.set_ylabel("Test Top-1 Accuracy (%)", color="#e5efe9")
    ax2.set_title("Test Accuracy: Zero-Shot vs Fine-Tuned (391 Species)", color="#e5efe9", pad=10)
    ax2.legend(loc="upper right", facecolor="#14201c", edgecolor="#294037", labelcolor="#e5efe9")
    ax2.tick_params(colors="#b8ccc1")
    for s in ax2.spines.values():
        s.set_color("#294037")
    for b, v in zip(b1, zs_vals):
        ax2.text(b.get_x() + b.get_width() / 2, v + 1.5, f"{v:.1f}%", ha="center", color="#cbd5e1", fontsize=8.5)
    for b, v in zip(b2, ft_vals):
        ax2.text(b.get_x() + b.get_width() / 2, v + 1.5, f"{v:.1f}%", ha="center", color="#34d399", fontsize=8.5, fontweight="bold")

    plt.tight_layout()
    args.out_chart.parent.mkdir(parents=True, exist_ok=True)
    plt.savefig(args.out_chart, facecolor=fig.get_facecolor(), bbox_inches="tight")
    plt.close(fig)

    print("=== TRAINING COMPLETE ===")
    print(f"Checkpoint: {args.out_model} ({report['checkpoint_mb']} MB)")
    print(f"Test Zero-Shot : Top-1={zs_test['top1_accuracy']*100:.2f}% | Top-5={zs_test['top5_accuracy']*100:.2f}% | Macro-F1={zs_test['macro_f1']*100:.2f}%")
    print(f"Test Fine-Tuned: Top-1={ft_test['top1_accuracy']*100:.2f}% | Top-5={ft_test['top5_accuracy']*100:.2f}% | Macro-F1={ft_test['macro_f1']*100:.2f}%")
    print("Test By Source (Fine-Tuned):", ft_test["by_source"])


if __name__ == "__main__":
    main()
