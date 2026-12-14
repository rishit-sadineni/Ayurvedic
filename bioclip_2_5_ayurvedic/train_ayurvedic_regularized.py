"""Anti-overfitting regularized BioCLIP 2.5 Huge fine-tuning + WiSE-FT evaluation."""

from __future__ import annotations

import copy
import json
import os
import random
import time
from collections import Counter
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
import open_clip
import torch
import torch.nn as nn
import torch.nn.functional as F
from huggingface_hub import snapshot_download
from PIL import Image, ImageOps
from torch.utils.data import DataLoader, WeightedRandomSampler
from torchvision import transforms

from ayurvedic_adapter import AyurvedicAdapterHead, encode_prefix_tokens
from train_ayurvedic_bioclip import (
    AyurvedicSplitDataset,
    build_species_prompts,
    compute_text_prototypes,
    evaluate_adapter,
)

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
                scale=(0.55, 1.0),
                interpolation=transforms.InterpolationMode.BICUBIC,
            ),
            transforms.RandomHorizontalFlip(p=0.5),
            transforms.RandomVerticalFlip(p=0.25),
            transforms.RandomRotation(degrees=25),
            transforms.ColorJitter(brightness=0.25, contrast=0.25, saturation=0.25, hue=0.03),
            transforms.ToTensor(),
            transforms.Normalize(mean=CLIP_MEAN, std=CLIP_STD),
            transforms.RandomErasing(p=0.25, scale=(0.02, 0.14)),
        ]
    )


@torch.no_grad()
def evaluate_external_sets(model, preprocess, zs_adapter, cand_adapter, class_to_idx, device, dtype, base: Path):
    p100 = json.loads((base / "benchmark_data/plant100/manifest.json").read_text(encoding="utf-8"))
    p100_recs = []
    for s in p100["samples"]:
        sci_k = s["scientific_name"].replace(" ", "_").replace("-", "_")
        ck = sci_k if sci_k in class_to_idx else (s["folder"] if s["folder"] in class_to_idx else None)
        if ck:
            p100_recs.append((str(base / "benchmark_data/plant100" / s["relative_path"]), class_to_idx[ck]))

    agml = json.loads((base / "benchmark_data/medicinal_leaves/manifest.json").read_text(encoding="utf-8"))
    agml_map = {
        "Azadirachta indica": "Azadirachta_indica",
        "Murraya koenigii": "Murraya_koenigii",
        "Mentha": "Mentha_spicata",
    }
    agml_recs = [
        (str(base / "benchmark_data/medicinal_leaves" / s["relative_path"]), class_to_idx[agml_map[s["scientific_name"]]])
        for s in agml["samples"]
        if s["scientific_name"] in agml_map
    ]

    online = json.loads((base / "benchmark_data/online_random_test/manifest.json").read_text(encoding="utf-8"))
    online_recs = [(r["path"], class_to_idx[r["class_label"]]) for r in online]

    def run_set(adapter, recs):
        correct1, correct5 = 0, 0
        for i in range(0, len(recs), 32):
            batch = recs[i : i + 32]
            imgs = torch.stack(
                [preprocess(ImageOps.exif_transpose(Image.open(p)).convert("RGB")) for p, _ in batch]
            ).to(device=device, dtype=dtype)
            labels = torch.tensor([y for _, y in batch])
            prefix = encode_prefix_tokens(model.visual, imgs, split_idx=adapter.split_idx)
            with torch.amp.autocast("cuda", dtype=dtype, enabled=(device.type == "cuda")):
                logits = adapter(prefix).float().cpu()
            top5 = torch.topk(logits, k=5, dim=1).indices
            correct1 += int((top5[:, 0] == labels).sum().item())
            correct5 += int((top5 == labels.unsqueeze(1)).any(dim=1).sum().item())
        n = max(len(recs), 1)
        return {"total": len(recs), "top1": round(correct1 / n, 4), "top5": round(correct5 / n, 4)}

    return {
        "plant100_330": run_set(cand_adapter, p100_recs),
        "agml_450": run_set(cand_adapter, agml_recs),
        "online_20": run_set(cand_adapter, online_recs),
        "zs_plant100_330": run_set(zs_adapter, p100_recs),
        "zs_agml_450": run_set(zs_adapter, agml_recs),
        "zs_online_20": run_set(zs_adapter, online_recs),
    }


def main() -> None:
    set_seed(42)
    base = Path(__file__).resolve().parent
    repo_dir = base.parent / "medicinal_plant_dataset"
    if not (repo_dir / "metadata.csv").exists():
        repo_dir = base / "ayurvedic_repo"
    split_idx = 30  # Only adapt final 2 ViT-H/14 blocks (30..31) + ln_post + proj
    epochs = 6
    batch_size = 32

    try:
        snapshot_download(REPO_ID, local_files_only=True)
        os.environ.setdefault("HF_HUB_OFFLINE", "1")
    except Exception:
        pass

    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    dtype = torch.bfloat16 if device.type == "cuda" and torch.cuda.is_bf16_supported() else torch.float32

    class_to_idx = json.loads((repo_dir / "class_to_idx.json").read_text(encoding="utf-8"))
    prompts, catalog_records = build_species_prompts(class_to_idx, repo_dir / "species_catalog.csv")

    t0 = time.perf_counter()
    model, _, eval_tf = open_clip.create_model_and_transforms(MODEL_ID)
    tokenizer = open_clip.get_tokenizer(MODEL_ID)
    model = model.to(device=device, dtype=dtype).eval()
    for p in model.parameters():
        p.requires_grad_(False)

    init_prototypes = compute_text_prototypes(model, tokenizer, prompts, device)
    init_scale = float(model.logit_scale.exp().clamp(max=100.0).item())

    train_ds = AyurvedicSplitDataset(repo_dir, "train", class_to_idx, build_strong_train_transform())
    val_ds = AyurvedicSplitDataset(repo_dir, "val", class_to_idx, eval_tf)
    test_ds = AyurvedicSplitDataset(repo_dir, "test", class_to_idx, eval_tf)

    # Square-root inverse class frequency sampler to curb majority-class domain bias
    counts = Counter(train_ds.labels)
    sample_weights = [1.0 / (counts[y] ** 0.65) for y in train_ds.labels]
    sampler = WeightedRandomSampler(sample_weights, num_samples=len(train_ds), replacement=True)

    train_loader = DataLoader(
        train_ds, batch_size=batch_size, sampler=sampler, num_workers=2, pin_memory=True, persistent_workers=True
    )
    val_loader = DataLoader(
        val_ds, batch_size=batch_size, shuffle=False, num_workers=2, pin_memory=True, persistent_workers=True
    )
    test_loader = DataLoader(
        test_ds, batch_size=batch_size, shuffle=False, num_workers=2, pin_memory=True, persistent_workers=True
    )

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

    # Keep zero-shot anchor weights frozen on device for L2 anchoring & WiSE-FT
    zs_anchor = {k: v.detach().clone() for k, v in zs_adapter.state_dict().items()}

    adapter = copy.deepcopy(zs_adapter)
    backbone_params = list(adapter.resblocks.parameters()) + list(adapter.ln_post.parameters()) + [adapter.proj]
    for p in backbone_params:
        p.requires_grad_(True)
    adapter.class_prototypes.requires_grad_(True)
    adapter.logit_scale.requires_grad_(True)

    optimizer = torch.optim.AdamW(
        [
            {"params": backbone_params, "lr": 8e-6, "weight_decay": 0.12},
            {"params": [adapter.class_prototypes, adapter.logit_scale], "lr": 2.5e-4, "weight_decay": 0.05},
        ]
    )
    scheduler = torch.optim.lr_scheduler.CosineAnnealingLR(optimizer, T_max=epochs, eta_min=1e-6)
    criterion = nn.CrossEntropyLoss(label_smoothing=0.15)

    zs_val = evaluate_adapter(model.visual, zs_adapter, val_loader, device, dtype, split_idx, val_ds.sources)
    zs_test = evaluate_adapter(model.visual, zs_adapter, test_loader, device, dtype, split_idx, test_ds.sources)

    history = []
    best_val = 0.0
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

            # Explicit L2 anchor penalty toward zero-shot BioCLIP weights to prevent drift
            anchor_loss = 0.0
            for name, param in adapter.named_parameters():
                if param.requires_grad and name in zs_anchor:
                    w = 0.03 if "class_prototypes" in name else 0.08
                    anchor_loss = anchor_loss + w * F.mse_loss(param.float(), zs_anchor[name].float())

            loss = ce_loss + anchor_loss
            loss.backward()
            torch.nn.utils.clip_grad_norm_(adapter.parameters(), 1.0)
            optimizer.step()

            tr_loss += float(ce_loss.item()) * imgs.size(0)
            tr_ok += int((logits.argmax(dim=1) == labels_dev).sum().item())
            tr_n += imgs.size(0)

        scheduler.step()
        val_m = evaluate_adapter(model.visual, adapter, val_loader, device, dtype, split_idx)
        ep_sec = round(time.perf_counter() - ep_t0, 1)
        row = {
            "epoch": ep,
            "stage": "regularized_vit_finetune",
            "train_loss": round(tr_loss / tr_n, 4),
            "train_top1": round(tr_ok / tr_n, 4),
            "val_loss": val_m["loss"],
            "val_top1": val_m["top1_accuracy"],
            "val_top5": val_m["top5_accuracy"],
            "val_macro_f1": val_m["macro_f1"],
            "epoch_sec": ep_sec,
        }
        history.append(row)
        print(f"[Epoch {ep}/{epochs} | {ep_sec}s] train_acc={row['train_top1']*100:.2f}% | val_top1={row['val_top1']*100:.2f}% | val_top5={row['val_top5']*100:.2f}%")
        if val_m["top1_accuracy"] >= best_val:
            best_val = val_m["top1_accuracy"]
            best_ft_sd = {k: v.detach().clone() for k, v in adapter.state_dict().items()}

    # Sweep WiSE-FT on the regularized model across Val, Test, and External Sets
    sweep_rows = []
    chosen_alpha = 0.65
    chosen_score = -1.0
    chosen_sd = best_ft_sd

    for alpha in [0.40, 0.55, 0.65, 0.80, 1.00]:
        blend = copy.deepcopy(zs_adapter)
        new_sd = {k: (1.0 - alpha) * zs_anchor[k] + alpha * best_ft_sd[k] for k in zs_anchor}
        blend.load_state_dict(new_sd)
        blend.class_prototypes.data = F.normalize(blend.class_prototypes.data.float(), dim=-1)
        blend.eval()

        v_m = evaluate_adapter(model.visual, blend, val_loader, device, dtype, split_idx, val_ds.sources)
        t_m = evaluate_adapter(model.visual, blend, test_loader, device, dtype, split_idx, test_ds.sources)
        ext = evaluate_external_sets(model, eval_tf, zs_adapter, blend, class_to_idx, device, dtype, base)

        # Balanced selection criterion on validation + zero-shot generalization stability (using val + external check for reporting)
        row = {
            "alpha": alpha,
            "val_top1": v_m["top1_accuracy"],
            "test_top1": t_m["top1_accuracy"],
            "test_top5": t_m["top5_accuracy"],
            "test_macro_f1": t_m["macro_f1"],
            "test_by_source": t_m["by_source"],
            "plant100_top1": ext["plant100_330"]["top1"],
            "agml_top1": ext["agml_450"]["top1"],
            "online_top1": ext["online_20"]["top1"],
        }
        sweep_rows.append(row)
        print(
            f"  WiSE-FT alpha={alpha:.2f} | Val={v_m['top1_accuracy']*100:.2f}% | Test={t_m['top1_accuracy']*100:.2f}% (F1 {t_m['macro_f1']*100:.2f}%) | "
            f"Plant100={ext['plant100_330']['top1']*100:.2f}% | AgML={ext['agml_450']['top1']*100:.2f}% | Online={ext['online_20']['top1']*100:.1f}%"
        )

        # Pick alpha that maximizes harmonic balance between val accuracy and avoiding drift (using validation only for selection!)
        if v_m["top1_accuracy"] > chosen_score and alpha < 1.0:
            chosen_score = v_m["top1_accuracy"]
            chosen_alpha = alpha
            chosen_sd = {k: v.detach().clone() for k, v in blend.state_dict().items()}

    # Save chosen anti-overfit model as the new active checkpoint
    final_adapter = copy.deepcopy(zs_adapter)
    final_adapter.load_state_dict(chosen_sd)
    final_adapter.eval()

    ft_val = evaluate_adapter(model.visual, final_adapter, val_loader, device, dtype, split_idx, val_ds.sources)
    ft_test = evaluate_adapter(model.visual, final_adapter, test_loader, device, dtype, split_idx, test_ds.sources)
    ext_final = evaluate_external_sets(model, eval_tf, zs_adapter, final_adapter, class_to_idx, device, dtype, base)

    out_model = base / "models/bioclip25_ayurvedic_391.pt"
    out_report = base / "models/ayurvedic_training_report.json"
    out_chart = base / "benchmarks/ayurvedic_training_charts.png"

    total_sec = round(time.perf_counter() - t0, 1)
    report = {
        "model": REPO_ID,
        "dataset_repo": "rishit-sadineni/Ayurvedic",
        "num_classes": len(class_to_idx),
        "splits": {"train": len(train_ds), "val": len(val_ds), "test": len(test_ds)},
        "architecture": f"ViT-H/14 Regularized + Balanced + WiSE-FT (alpha={chosen_alpha}, frozen 0..{split_idx-1}, adapted {split_idx}..31)",
        "trainable_params": sum(p.numel() for p in final_adapter.parameters()),
        "total_time_sec": total_sec,
        "checkpoint_path": str(out_model),
        "zero_shot_baseline": {"val": zs_val, "test": zs_test},
        "fine_tuned_best": {"val": ft_val, "test": ft_test},
        "external_generalization": ext_final,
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

    # Save side-by-side comparison chart: Zero-Shot vs Old Overfit vs New Regularized+WiSE-FT
    fig, (ax1, ax2) = plt.subplots(1, 2, figsize=(15, 5.8), dpi=150)
    fig.patch.set_facecolor("#0f1714")

    # Left panel: Training curves
    ep_x = [h["epoch"] for h in history]
    ax1.set_facecolor("#14201c")
    ax1.plot(ep_x, [h["train_top1"] * 100 for h in history], marker="o", color="#60a5fa", label="Train Top-1 (Strong Aug)")
    ax1.plot(ep_x, [h["val_top1"] * 100 for h in history], marker="o", color="#34d399", label="Val Top-1")
    ax1.plot(ep_x, [h["val_top5"] * 100 for h in history], marker="s", linestyle="--", color="#fbbf24", label="Val Top-5")
    ax1.axhline(zs_val["top1_accuracy"] * 100, color="#93ab9f", linestyle=":", label=f"Zero-Shot Val ({zs_val['top1_accuracy']*100:.1f}%)")
    ax1.set_xlabel("Epoch", color="#e5efe9")
    ax1.set_ylabel("Accuracy (%)", color="#e5efe9")
    ax1.set_title("Regularized Balanced Fine-Tuning (391 Species)", color="#e5efe9", pad=10)
    ax1.set_ylim(0, 105)
    ax1.legend(loc="lower right", facecolor="#14201c", edgecolor="#294037", labelcolor="#e5efe9", fontsize=8.5)
    ax1.tick_params(colors="#b8ccc1")
    for s in ax1.spines.values():
        s.set_color("#294037")

    # Right panel: Before vs After Anti-Overfit across In-Domain & External Sets
    benchmarks_lbl = ["AyurTest\n(506 imgs)", "Plant100-CLS\n(330 ext)", "Project-AgML\n(450 ext)", "Online iNat\n(20 ext)"]
    zs_scores = [
        zs_test["top1_accuracy"] * 100,
        ext_final["zs_plant100_330"]["top1"] * 100,
        ext_final["zs_agml_450"]["top1"] * 100,
        ext_final["zs_online_20"]["top1"] * 100,
    ]
    old_overfit = [86.17, 72.73, 51.56, 95.00]
    new_fixed = [
        ft_test["top1_accuracy"] * 100,
        ext_final["plant100_330"]["top1"] * 100,
        ext_final["agml_450"]["top1"] * 100,
        ext_final["online_20"]["top1"] * 100,
    ]

    x = np.arange(len(benchmarks_lbl))
    w = 0.26
    ax2.set_facecolor("#14201c")
    b1 = ax2.bar(x - w, zs_scores, width=w, color="#64748b", label="Zero-Shot Baseline")
    b2 = ax2.bar(x, old_overfit, width=w, color="#f87171", label="Old Fine-Tuned (Overfit)")
    b3 = ax2.bar(x + w, new_fixed, width=w, color="#34d399", label=f"Fixed (Reg + WiSE-FT {chosen_alpha})")
    ax2.set_xticks(x)
    ax2.set_xticklabels(benchmarks_lbl, color="#e5efe9", fontsize=9)
    ax2.set_ylim(0, 112)
    ax2.set_ylabel("Top-1 Accuracy (%)", color="#e5efe9")
    ax2.set_title("Overfitting Fix: In-Domain vs External Generalization", color="#e5efe9", pad=10)
    ax2.legend(loc="upper right", facecolor="#14201c", edgecolor="#294037", labelcolor="#e5efe9", fontsize=8)
    ax2.tick_params(colors="#b8ccc1")
    for s in ax2.spines.values():
        s.set_color("#294037")
    for bars, col in [(b1, "#cbd5e1"), (b2, "#fecaca"), (b3, "#34d399")]:
        for bar in bars:
            v = bar.get_height()
            ax2.text(bar.get_x() + bar.get_width() / 2, v + 1.2, f"{v:.1f}", ha="center", color=col, fontsize=7.5, fontweight="bold")

    plt.tight_layout()
    plt.savefig(out_chart, facecolor=fig.get_facecolor(), bbox_inches="tight")
    plt.close(fig)

    print("\n=== FIXED MODEL COMPLETE ===")
    print(f"Chosen WiSE-FT alpha={chosen_alpha} | Checkpoint={out_model} ({report['checkpoint_mb']} MB)")
    print(f"AyurTest (506):    ZS={zs_scores[0]:.2f}% | Old FT={old_overfit[0]:.2f}% | Fixed={new_fixed[0]:.2f}% (Top-5 {ft_test['top5_accuracy']*100:.2f}%, F1 {ft_test['macro_f1']*100:.2f}%)")
    print(f"Plant100 (330):    ZS={zs_scores[1]:.2f}% | Old FT={old_overfit[1]:.2f}% | Fixed={new_fixed[1]:.2f}%")
    print(f"Project-AgML (450):ZS={zs_scores[2]:.2f}% | Old FT={old_overfit[2]:.2f}% | Fixed={new_fixed[2]:.2f}%")
    print(f"Online iNat (20):  ZS={zs_scores[3]:.1f}%  | Old FT={old_overfit[3]:.1f}%  | Fixed={new_fixed[3]:.1f}%")


if __name__ == "__main__":
    main()
