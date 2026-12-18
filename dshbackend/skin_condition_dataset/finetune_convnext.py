"""Anti-overfitting ConvNeXt-Small (384x384) training for 12-class Skin Condition Classification.

Designed for genuine real-world generalization ("learn, not by heart"):
- ImageNet-22k pretrained ConvNeXt-Small (384x384) with DropPath (0.25) & Dropout (0.35)
- Smartphone-robust augmentations (RandomResizedCrop, flips, rotation, color jitter,
  autocontrast, blur, JPEG recompression, RandomErasing)
- Mixup + CutMix regularization to prevent background/pixel memorization
- Model EMA (Exponential Moving Average) + differential learning rates + early stopping
- Post-hoc Temperature Scaling calibration on validation set
- Saves best checkpoint to checkpoints/best_densenet201.pt (drop-in for export_onnx.py / skin_tool.py)
"""

from __future__ import annotations

import argparse
import io
import json
import os
import random
import time

import numpy as np
import timm
from timm.utils import ModelEmaV2
import torch
import torch.nn as nn
import torch.nn.functional as F
from PIL import Image
from sklearn.metrics import accuracy_score, classification_report, f1_score
from torch.utils.data import DataLoader
from torchvision import transforms
from tqdm import tqdm

from dataset_loader import SkinConditionDataset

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


class RandomJPEGCompression:
    """Simulate real-world smartphone / web JPEG re-compression artifacts."""

    def __init__(self, min_q: int = 35, max_q: int = 85, p: float = 0.30):
        self.min_q = min_q
        self.max_q = max_q
        self.p = p

    def __call__(self, img: Image.Image) -> Image.Image:
        if random.random() >= self.p:
            return img
        buf = io.BytesIO()
        img.save(buf, format="JPEG", quality=random.randint(self.min_q, self.max_q))
        buf.seek(0)
        return Image.open(buf).convert("RGB")


def build_transforms(img_size: int = 384):
    train_tf = transforms.Compose([
        transforms.RandomResizedCrop(img_size, scale=(0.50, 1.0), interpolation=transforms.InterpolationMode.BICUBIC),
        transforms.RandomHorizontalFlip(p=0.5),
        transforms.RandomVerticalFlip(p=0.25),
        transforms.RandomRotation(degrees=25),
        transforms.ColorJitter(brightness=0.25, contrast=0.25, saturation=0.20, hue=0.04),
        transforms.RandomAutocontrast(p=0.20),
        transforms.RandomApply([transforms.GaussianBlur(kernel_size=5, sigma=(0.3, 1.5))], p=0.25),
        RandomJPEGCompression(min_q=35, max_q=85, p=0.30),
        transforms.ToTensor(),
        transforms.Normalize(mean=(0.485, 0.456, 0.406), std=(0.229, 0.224, 0.225)),
        transforms.RandomErasing(p=0.25, scale=(0.02, 0.16)),
    ])
    eval_tf = transforms.Compose([
        transforms.Resize(int(img_size * 1.12), interpolation=transforms.InterpolationMode.BICUBIC),
        transforms.CenterCrop(img_size),
        transforms.ToTensor(),
        transforms.Normalize(mean=(0.485, 0.456, 0.406), std=(0.229, 0.224, 0.225)),
    ])
    return train_tf, eval_tf


def compute_class_weights(train_ds: SkinConditionDataset, device: torch.device) -> torch.Tensor:
    counts = train_ds.df["condition_id"].value_counts().to_dict()
    total = len(train_ds)
    num_classes = len(train_ds.class_to_idx)
    weights = torch.zeros(num_classes, dtype=torch.float32)
    for cid, idx in train_ds.class_to_idx.items():
        c = max(counts.get(cid, 1), 1)
        weights[idx] = (total / (num_classes * c)) ** 0.5
    weights = weights / weights.mean()
    return weights.to(device)


def mixup_or_cutmix(imgs: torch.Tensor, labels: torch.Tensor, mixup_alpha: float = 0.25, cutmix_alpha: float = 1.0):
    b, _, h, w = imgs.shape
    idx = torch.randperm(b, device=imgs.device)
    if random.random() < 0.5:
        lam = float(np.random.beta(mixup_alpha, mixup_alpha))
        mixed = lam * imgs + (1.0 - lam) * imgs[idx]
        return mixed, labels, labels[idx], lam
    lam = float(np.random.beta(cutmix_alpha, cutmix_alpha))
    cut_rat = np.sqrt(1.0 - lam)
    cut_w = int(w * cut_rat)
    cut_h = int(h * cut_rat)
    cx = random.randint(0, w - 1)
    cy = random.randint(0, h - 1)
    x1 = max(0, cx - cut_w // 2)
    y1 = max(0, cy - cut_h // 2)
    x2 = min(w, cx + cut_w // 2)
    y2 = min(h, cy + cut_h // 2)
    mixed = imgs.clone()
    mixed[:, :, y1:y2, x1:x2] = imgs[idx, :, y1:y2, x1:x2]
    lam_adj = 1.0 - ((x2 - x1) * (y2 - y1) / float(w * h))
    return mixed, labels, labels[idx], lam_adj


@torch.no_grad()
def evaluate(model, loader, criterion, device, use_amp: bool, amp_dtype: torch.dtype, tta: bool = True, temperature: float = 1.0):
    model.eval()
    total_loss = 0.0
    all_logits, all_probs, all_preds, all_trues = [], [], [], []
    for imgs, labels in loader:
        imgs, labels = imgs.to(device, non_blocking=True), labels.to(device, non_blocking=True)
        with torch.amp.autocast("cuda", dtype=amp_dtype, enabled=use_amp):
            logits = model(imgs)
            if tta:
                logits = 0.5 * (logits + model(torch.flip(imgs, dims=[3])))
            scaled = logits.float() / temperature
            loss = criterion(scaled, labels)
        total_loss += loss.item() * imgs.size(0)
        probs = torch.softmax(scaled, dim=-1)
        all_logits.append(logits.float().cpu())
        all_probs.append(probs.cpu().numpy())
        all_preds.extend(scaled.argmax(dim=1).cpu().tolist())
        all_trues.extend(labels.cpu().tolist())

    n = max(len(all_trues), 1)
    probs_np = np.concatenate(all_probs, axis=0) if all_probs else np.zeros((0, 1))
    logits_t = torch.cat(all_logits, dim=0) if all_logits else torch.zeros((0, 1))
    trues_np = np.array(all_trues)
    top1 = accuracy_score(trues_np, all_preds) if len(trues_np) else 0.0
    top3_idx = np.argsort(-probs_np, axis=1)[:, :3] if len(trues_np) else np.zeros((0, 3))
    top3 = float(np.mean([trues_np[i] in top3_idx[i] for i in range(len(trues_np))])) if len(trues_np) else 0.0
    macro_f1 = f1_score(trues_np, all_preds, average="macro", zero_division=0) if len(trues_np) else 0.0
    return total_loss / n, top1, top3, macro_f1, np.array(all_preds), trues_np, logits_t


def fit_temperature(val_logits: torch.Tensor, val_trues: np.ndarray) -> float:
    targets = torch.tensor(val_trues, dtype=torch.long)
    log_temp = nn.Parameter(torch.zeros(1))
    opt = torch.optim.LBFGS([log_temp], lr=0.05, max_iter=50)

    def closure():
        opt.zero_grad()
        t = torch.exp(log_temp).clamp(0.5, 5.0)
        loss = F.cross_entropy(val_logits / t, targets)
        loss.backward()
        return loss

    opt.step(closure)
    return round(float(torch.exp(log_temp).clamp(0.5, 5.0).item()), 4)


def is_head_param(name: str) -> bool:
    return any(k in name for k in ("head.", ".fc.", "classifier."))


def set_backbone_trainable(model, trainable: bool):
    for name, param in model.named_parameters():
        param.requires_grad = True if is_head_param(name) else trainable


def save_compact_checkpoint(model, args, class_to_idx, ckpt_path, temperature: float = 1.0):
    half_state = {k: v.half().cpu() if v.is_floating_point() else v.cpu() for k, v in model.state_dict().items()}
    torch.save({
        "model_name": args.model,
        "state_dict": half_state,
        "class_to_idx": class_to_idx,
        "img_size": args.img_size,
        "dtype": "float16",
        "tta": True,
        "temperature": temperature,
    }, ckpt_path)


def main():
    default_workers = 4
    parser = argparse.ArgumentParser(description="Anti-overfitting ConvNeXt fine-tuning for skin classifier")
    parser.add_argument("--data-dir", default=".")
    parser.add_argument("--model", default="convnext_small.fb_in22k_ft_in1k_384")
    parser.add_argument("--img-size", type=int, default=384)
    parser.add_argument("--warmup-epochs", type=int, default=1)
    parser.add_argument("--epochs", type=int, default=14)
    parser.add_argument("--patience", type=int, default=5)
    parser.add_argument("--batch-size", type=int, default=16)
    parser.add_argument("--grad-accum", type=int, default=2)
    parser.add_argument("--head-lr", type=float, default=5e-4)
    parser.add_argument("--backbone-lr", type=float, default=8e-5)
    parser.add_argument("--mix-prob", type=float, default=0.50)
    parser.add_argument("--num-workers", type=int, default=default_workers)
    parser.add_argument("--out-dir", default="checkpoints")
    parser.add_argument("--resume", action="store_true", help="Resume weights from existing checkpoint in out-dir")
    args = parser.parse_args()

    random.seed(42)
    np.random.seed(42)
    torch.manual_seed(42)
    if torch.cuda.is_available():
        torch.cuda.manual_seed_all(42)

    os.makedirs(args.out_dir, exist_ok=True)
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    use_amp = device.type == "cuda"
    amp_dtype = torch.bfloat16 if (use_amp and torch.cuda.is_bf16_supported()) else torch.float16
    use_scaler = use_amp and (amp_dtype == torch.float16)

    train_tf, eval_tf = build_transforms(args.img_size)
    train_ds = SkinConditionDataset(args.data_dir, split="train", transform=train_tf)
    val_ds = SkinConditionDataset(args.data_dir, split="val", transform=eval_tf)
    test_ds = SkinConditionDataset(args.data_dir, split="test", transform=eval_tf)

    num_classes = len(train_ds.class_to_idx)
    print(f"Device: {device} | AMP: {use_amp} ({amp_dtype}) | Model: {args.model} | ImgSize: {args.img_size} | Workers: {args.num_workers}")

    pw = args.num_workers > 0
    train_loader = DataLoader(train_ds, batch_size=args.batch_size, shuffle=True, num_workers=args.num_workers, pin_memory=use_amp, drop_last=True, persistent_workers=pw)
    val_loader = DataLoader(val_ds, batch_size=args.batch_size, shuffle=False, num_workers=args.num_workers, pin_memory=use_amp, persistent_workers=pw)
    test_loader = DataLoader(test_ds, batch_size=args.batch_size, shuffle=False, num_workers=args.num_workers, pin_memory=use_amp, persistent_workers=pw)

    model = timm.create_model(
        args.model,
        pretrained=True,
        num_classes=num_classes,
        drop_rate=0.35,
        drop_path_rate=0.25,
    ).to(device)

    class_weights = compute_class_weights(train_ds, device)
    criterion = nn.CrossEntropyLoss(weight=class_weights, label_smoothing=0.1)
    scaler = torch.amp.GradScaler("cuda", enabled=use_scaler)

    best_score = -1.0
    no_improve = 0
    ckpt_path = os.path.join(args.out_dir, "best_densenet201.pt")
    ckpt_named = os.path.join(args.out_dir, "best_convnext_small_384.pt")
    history = []
    t0 = time.time()

    if args.resume and os.path.exists(ckpt_named):
        ckpt = torch.load(ckpt_named, map_location=device, weights_only=False)
        raw_sd = ckpt.get("state_dict") or ckpt.get("model_state_dict")
        model.load_state_dict({k: (v.float() if v.is_floating_point() else v) for k, v in raw_sd.items()})
        _, r_top1, r_top3, r_f1, _, _, _ = evaluate(model, val_loader, criterion, device, use_amp, amp_dtype, tta=True)
        best_score = r_f1
        args.warmup_epochs = 0
        print(f"[Resume] Loaded {ckpt_named} | val_top1={r_top1:.4f} | val_top3={r_top3:.4f} | val_f1={r_f1:.4f}")

    # Stage 1: Head warmup
    if args.warmup_epochs > 0:
        print(f"\n--- Stage 1: Head Warmup ({args.warmup_epochs} epochs) ---")
        set_backbone_trainable(model, False)
        head_params = [p for p in model.parameters() if p.requires_grad]
        opt_w = torch.optim.AdamW(head_params, lr=args.head_lr, weight_decay=2e-2)
        for ep in range(1, args.warmup_epochs + 1):
            model.train()
            opt_w.zero_grad(set_to_none=True)
            for step, (imgs, labels) in enumerate(tqdm(train_loader, desc=f"Warmup {ep}/{args.warmup_epochs}"), start=1):
                imgs, labels = imgs.to(device, non_blocking=True), labels.to(device, non_blocking=True)
                with torch.amp.autocast("cuda", dtype=amp_dtype, enabled=use_amp):
                    loss = criterion(model(imgs).float(), labels) / args.grad_accum
                if use_scaler:
                    scaler.scale(loss).backward()
                else:
                    loss.backward()
                if step % args.grad_accum == 0 or step == len(train_loader):
                    if use_scaler:
                        scaler.step(opt_w)
                        scaler.update()
                    else:
                        opt_w.step()
                    opt_w.zero_grad(set_to_none=True)

            v_loss, v_top1, v_top3, v_f1, _, _, _ = evaluate(model, val_loader, criterion, device, use_amp, amp_dtype, tta=True)
            print(f"Warmup {ep:02d} | val_loss={v_loss:.4f} | val_top1={v_top1:.4f} | val_top3={v_top3:.4f} | val_f1={v_f1:.4f}")
            history.append({"stage": "warmup", "epoch": ep, "val_loss": round(v_loss, 4), "val_top1": round(v_top1, 4), "val_top3": round(v_top3, 4), "val_f1": round(v_f1, 4)})
            if v_f1 > best_score:
                best_score = v_f1
                save_compact_checkpoint(model, args, train_ds.class_to_idx, ckpt_path)
                save_compact_checkpoint(model, args, train_ds.class_to_idx, ckpt_named)

    # Stage 2: Full Regularized Fine-Tuning with EMA + Mixup/CutMix
    print(f"\n--- Stage 2: Regularized Fine-Tuning + EMA (up to {args.epochs} epochs, patience={args.patience}) ---")
    set_backbone_trainable(model, True)
    backbone_params, head_params = [], []
    for name, p in model.named_parameters():
        if is_head_param(name):
            head_params.append(p)
        else:
            backbone_params.append(p)
    optimizer = torch.optim.AdamW([
        {"params": backbone_params, "lr": args.backbone_lr},
        {"params": head_params, "lr": args.head_lr * 0.5},
    ], weight_decay=5e-2)
    scheduler = torch.optim.lr_scheduler.CosineAnnealingLR(optimizer, T_max=max(args.epochs, 1), eta_min=1e-6)
    ema = ModelEmaV2(model, decay=0.999)

    for ep in range(1, args.epochs + 1):
        model.train()
        tr_correct, tr_total = 0, 0
        optimizer.zero_grad(set_to_none=True)
        for step, (imgs, labels) in enumerate(tqdm(train_loader, desc=f"Epoch {ep}/{args.epochs}"), start=1):
            imgs, labels = imgs.to(device, non_blocking=True), labels.to(device, non_blocking=True)
            use_mix = random.random() < args.mix_prob
            if use_mix:
                m_imgs, y_a, y_b, lam = mixup_or_cutmix(imgs, labels)
            else:
                m_imgs, y_a, y_b, lam = imgs, labels, labels, 1.0

            with torch.amp.autocast("cuda", dtype=amp_dtype, enabled=use_amp):
                logits = model(m_imgs)
                if use_mix:
                    loss = (lam * criterion(logits.float(), y_a) + (1.0 - lam) * criterion(logits.float(), y_b)) / args.grad_accum
                else:
                    loss = criterion(logits.float(), labels) / args.grad_accum

            if use_scaler:
                scaler.scale(loss).backward()
            else:
                loss.backward()

            if step % args.grad_accum == 0 or step == len(train_loader):
                if use_scaler:
                    scaler.unscale_(optimizer)
                    torch.nn.utils.clip_grad_norm_(model.parameters(), max_norm=1.0)
                    scaler.step(optimizer)
                    scaler.update()
                else:
                    torch.nn.utils.clip_grad_norm_(model.parameters(), max_norm=1.0)
                    optimizer.step()
                optimizer.zero_grad(set_to_none=True)
                ema.update(model)

            if not use_mix:
                tr_correct += (logits.argmax(dim=1) == labels).sum().item()
                tr_total += imgs.size(0)

        scheduler.step()
        v_loss, v_top1, v_top3, v_f1, _, _, _ = evaluate(model, val_loader, criterion, device, use_amp, amp_dtype, tta=True)
        ev_loss, ev_top1, ev_top3, ev_f1, _, _, _ = evaluate(ema.module, val_loader, criterion, device, use_amp, amp_dtype, tta=True)

        chosen_model = ema.module if ev_f1 >= v_f1 else model
        chosen_f1 = max(v_f1, ev_f1)
        chosen_top1 = ev_top1 if ev_f1 >= v_f1 else v_top1
        chosen_top3 = ev_top3 if ev_f1 >= v_f1 else v_top3
        chosen_loss = ev_loss if ev_f1 >= v_f1 else v_loss
        used_ema = ev_f1 >= v_f1

        tr_acc = tr_correct / max(tr_total, 1) if tr_total > 0 else 0.0
        print(
            f"Epoch {ep:02d} | train_acc={tr_acc:.4f} | val_top1={v_top1:.4f} (ema={ev_top1:.4f}) | "
            f"val_f1={v_f1:.4f} (ema={ev_f1:.4f}) | val_top3={chosen_top3:.4f}"
        )
        history.append({
            "stage": "finetune",
            "epoch": ep,
            "clean_train_acc": round(tr_acc, 4),
            "val_loss": round(chosen_loss, 4),
            "val_top1": round(chosen_top1, 4),
            "val_top3": round(chosen_top3, 4),
            "val_f1": round(chosen_f1, 4),
            "used_ema": used_ema,
        })

        if chosen_f1 > best_score:
            best_score = chosen_f1
            no_improve = 0
            save_compact_checkpoint(chosen_model, args, train_ds.class_to_idx, ckpt_path)
            save_compact_checkpoint(chosen_model, args, train_ds.class_to_idx, ckpt_named)
        else:
            no_improve += 1
            if no_improve >= args.patience:
                print(f"Early stopping triggered after {args.patience} epochs without val_f1 gain.")
                break

    elapsed = time.time() - t0
    print(f"\nTraining finished in {elapsed:.1f}s | Best Val Macro-F1: {best_score:.4f}")

    # Load best checkpoint, fit Temperature Scaling on Val, and evaluate Test
    ckpt = torch.load(ckpt_path, map_location=device)
    model.load_state_dict({k: v.float() if v.is_floating_point() else v for k, v in ckpt["state_dict"].items()})
    _, _, _, _, _, v_trues, v_logits = evaluate(model, val_loader, criterion, device, use_amp, amp_dtype, tta=True)
    temperature = fit_temperature(v_logits, v_trues)
    print(f"Calibrated validation temperature: T={temperature}")

    save_compact_checkpoint(model, args, train_ds.class_to_idx, ckpt_path, temperature=temperature)
    save_compact_checkpoint(model, args, train_ds.class_to_idx, ckpt_named, temperature=temperature)

    t_loss, t_top1, t_top3, t_f1, t_preds, t_trues, _ = evaluate(
        model, test_loader, criterion, device, use_amp, amp_dtype, tta=True, temperature=temperature
    )
    target_names = [train_ds.idx_to_class[i] for i in range(num_classes)]
    cls_report = classification_report(t_trues, t_preds, target_names=target_names, output_dict=True, zero_division=0)
    cls_report_txt = classification_report(t_trues, t_preds, target_names=target_names, zero_division=0)
    grp_acc = float(np.mean([
        CLINICAL_GROUPS.get(train_ds.idx_to_class[int(p)], "Other") == CLINICAL_GROUPS.get(train_ds.idx_to_class[int(t)], "Other")
        for p, t in zip(t_preds, t_trues)
    ]))

    print(f"\n=== TEST SET EVALUATION ({len(test_ds)} images, TTA=True, T={temperature}) ===")
    print(f"Test Top-1 Accuracy: {t_top1:.4f} | Test Top-3 Accuracy: {t_top3:.4f} | Test Macro-F1: {t_f1:.4f} | 6-Group Clinical Acc: {grp_acc:.4f}")
    print(cls_report_txt)

    ckpt_mb = round(os.path.getsize(ckpt_path) / (1024 * 1024), 2)
    report = {
        "model": args.model,
        "img_size": args.img_size,
        "temperature": temperature,
        "regularization": {
            "drop_rate": 0.35,
            "drop_path_rate": 0.25,
            "weight_decay": 0.05,
            "label_smoothing": 0.1,
            "mixup_cutmix_p": args.mix_prob,
            "ema_decay": 0.999,
            "random_erasing_p": 0.25,
            "blur_jpeg_aug": True,
            "tta": True,
        },
        "checkpoint_file": os.path.relpath(ckpt_path, os.path.dirname(os.path.abspath(__file__))),
        "checkpoint_size_mb": ckpt_mb,
        "device": str(device),
        "train_samples": len(train_ds),
        "val_samples": len(val_ds),
        "test_samples": len(test_ds),
        "training_seconds": round(elapsed, 1),
        "best_val_macro_f1": round(best_score, 4),
        "test_top1_accuracy": round(t_top1, 4),
        "test_top3_accuracy": round(t_top3, 4),
        "test_macro_f1": round(t_f1, 4),
        "test_clinical_group_accuracy": round(grp_acc, 4),
        "per_class_report": cls_report,
        "history": history,
    }
    report_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "evaluation_report.json")
    with open(report_path, "w", encoding="utf-8") as f:
        json.dump(report, f, indent=2)
    with open(os.path.join(args.out_dir, "label_mapping.json"), "w", encoding="utf-8") as f:
        json.dump(train_ds.idx_to_class, f, indent=2)
    print(f"Saved report -> {report_path}")
    print(f"Saved checkpoint ({ckpt_mb} MB) -> {ckpt_path}")


if __name__ == "__main__":
    main()
