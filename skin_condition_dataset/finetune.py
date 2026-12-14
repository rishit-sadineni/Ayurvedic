"""Anti-overfitting two-stage fine-tuning script for Skin Condition Classification.

Defaults to DenseNet121 (densenet121, 256x256) with Mixup, RandomErasing,
strong dropout (0.45), weight decay (0.05), label smoothing (0.1), early stopping,
and 2-view Test-Time Augmentation (TTA). Exports float16 weights (~14 MB).

Example:
    python finetune.py
"""

import argparse
import io
import json
import os
import random
import time

import numpy as np
import timm
import torch
import torch.nn as nn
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


def build_transforms(img_size: int = 288):
    train_tf = transforms.Compose([
        transforms.RandomResizedCrop(img_size, scale=(0.55, 1.0), interpolation=transforms.InterpolationMode.BICUBIC),
        transforms.RandomHorizontalFlip(),
        transforms.RandomVerticalFlip(p=0.25),
        transforms.RandomRotation(degrees=20),
        transforms.ColorJitter(brightness=0.25, contrast=0.25, saturation=0.20, hue=0.03),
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


def mixup_batch(imgs: torch.Tensor, labels: torch.Tensor, alpha: float = 0.35):
    if alpha <= 0:
        return imgs, labels, labels, 1.0
    lam = float(np.random.beta(alpha, alpha))
    idx = torch.randperm(imgs.size(0), device=imgs.device)
    mixed = lam * imgs + (1.0 - lam) * imgs[idx]
    return mixed, labels, labels[idx], lam


@torch.no_grad()
def evaluate(model, loader, criterion, device, use_amp: bool, amp_dtype: torch.dtype, tta: bool = True):
    model.eval()
    total_loss = 0.0
    all_probs, all_preds, all_trues = [], [], []
    for imgs, labels in loader:
        imgs, labels = imgs.to(device, non_blocking=True), labels.to(device, non_blocking=True)
        with torch.amp.autocast("cuda", dtype=amp_dtype, enabled=use_amp):
            logits = model(imgs)
            if tta:
                logits = 0.5 * (logits + model(torch.flip(imgs, dims=[3])))
            loss = criterion(logits.float(), labels)
        total_loss += loss.item() * imgs.size(0)
        probs = torch.softmax(logits.float(), dim=-1)
        all_probs.append(probs.cpu().numpy())
        all_preds.extend(logits.argmax(dim=1).cpu().tolist())
        all_trues.extend(labels.cpu().tolist())

    n = max(len(all_trues), 1)
    probs_np = np.concatenate(all_probs, axis=0) if all_probs else np.zeros((0, 1))
    trues_np = np.array(all_trues)
    top1 = accuracy_score(trues_np, all_preds) if len(trues_np) else 0.0
    top3_idx = np.argsort(-probs_np, axis=1)[:, :3] if len(trues_np) else np.zeros((0, 3))
    top3 = float(np.mean([trues_np[i] in top3_idx[i] for i in range(len(trues_np))])) if len(trues_np) else 0.0
    macro_f1 = f1_score(trues_np, all_preds, average="macro", zero_division=0) if len(trues_np) else 0.0
    return total_loss / n, top1, top3, macro_f1, np.array(all_preds), trues_np


def set_backbone_trainable(model, trainable: bool):
    for name, param in model.named_parameters():
        if "head" in name or "fc" in name or "classifier" in name:
            param.requires_grad = True
        else:
            param.requires_grad = trainable


def save_compact_checkpoint(model, args, class_to_idx, ckpt_path):
    half_state = {k: v.half().cpu() if v.is_floating_point() else v.cpu() for k, v in model.state_dict().items()}
    torch.save({
        "model_name": args.model,
        "state_dict": half_state,
        "class_to_idx": class_to_idx,
        "img_size": args.img_size,
        "dtype": "float16",
        "tta": True,
    }, ckpt_path)


def main():
    default_workers = 0 if os.name == "nt" else 2
    parser = argparse.ArgumentParser(description="Anti-overfitting fine-tuning for skin condition classifier")
    parser.add_argument("--data-dir", default=".")
    parser.add_argument("--model", default="densenet201")
    parser.add_argument("--img-size", type=int, default=288)
    parser.add_argument("--warmup-epochs", type=int, default=1)
    parser.add_argument("--epochs", type=int, default=18)
    parser.add_argument("--patience", type=int, default=6)
    parser.add_argument("--batch-size", type=int, default=32)
    parser.add_argument("--head-lr", type=float, default=6e-4)
    parser.add_argument("--backbone-lr", type=float, default=1.2e-4)
    parser.add_argument("--mixup-alpha", type=float, default=0.25)
    parser.add_argument("--mixup-prob", type=float, default=0.55)
    parser.add_argument("--num-workers", type=int, default=default_workers)
    parser.add_argument("--out-dir", default="checkpoints")
    args = parser.parse_args()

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
    print(f"Device: {device} | AMP: {use_amp} ({amp_dtype}) | Model: {args.model} | ImgSize: {args.img_size}")
    print(f"Regularization: Dropout=0.45, WeightDecay=0.05, LabelSmooth=0.1, Mixup={args.mixup_alpha}, RandomErasing=0.3, TTA=True")

    train_loader = DataLoader(train_ds, batch_size=args.batch_size, shuffle=True, num_workers=args.num_workers, pin_memory=use_amp)
    val_loader = DataLoader(val_ds, batch_size=args.batch_size, shuffle=False, num_workers=args.num_workers, pin_memory=use_amp)
    test_loader = DataLoader(test_ds, batch_size=args.batch_size, shuffle=False, num_workers=args.num_workers, pin_memory=use_amp)

    create_kwargs = {"pretrained": True, "num_classes": num_classes, "drop_rate": 0.45}
    if "vit" in args.model or "dinov2" in args.model:
        create_kwargs["dynamic_img_size"] = True
        create_kwargs["img_size"] = args.img_size
    model = timm.create_model(args.model, **create_kwargs).to(device)

    class_weights = compute_class_weights(train_ds, device)
    criterion = nn.CrossEntropyLoss(weight=class_weights, label_smoothing=0.1)
    scaler = torch.amp.GradScaler("cuda", enabled=use_scaler)

    best_score = -1.0
    no_improve = 0
    ckpt_path = os.path.join(args.out_dir, f"best_{args.model}.pt")
    history = []
    t0 = time.time()

    # Stage 1: Head warmup
    if args.warmup_epochs > 0:
        print(f"\n--- Stage 1: Head Warmup ({args.warmup_epochs} epochs) ---")
        set_backbone_trainable(model, False)
        head_params = [p for p in model.parameters() if p.requires_grad]
        opt_w = torch.optim.AdamW(head_params, lr=args.head_lr, weight_decay=2e-2)
        for ep in range(1, args.warmup_epochs + 1):
            model.train()
            for imgs, labels in tqdm(train_loader, desc=f"Warmup {ep}/{args.warmup_epochs}"):
                imgs, labels = imgs.to(device, non_blocking=True), labels.to(device, non_blocking=True)
                opt_w.zero_grad(set_to_none=True)
                with torch.amp.autocast("cuda", dtype=amp_dtype, enabled=use_amp):
                    loss = criterion(model(imgs).float(), labels)
                if use_scaler:
                    scaler.scale(loss).backward()
                    scaler.step(opt_w)
                    scaler.update()
                else:
                    loss.backward()
                    opt_w.step()

            v_loss, v_top1, v_top3, v_f1, _, _ = evaluate(model, val_loader, criterion, device, use_amp, amp_dtype, tta=True)
            print(f"Warmup {ep:02d} | val_loss={v_loss:.4f} | val_top1={v_top1:.4f} | val_top3={v_top3:.4f} | val_f1={v_f1:.4f}")
            history.append({"stage": "warmup", "epoch": ep, "val_loss": round(v_loss, 4), "val_top1": round(v_top1, 4), "val_top3": round(v_top3, 4), "val_f1": round(v_f1, 4)})
            if v_f1 > best_score:
                best_score = v_f1
                save_compact_checkpoint(model, args, train_ds.class_to_idx, ckpt_path)

    # Stage 2: Regularized full fine-tuning with Mixup + Early Stopping
    print(f"\n--- Stage 2: Regularized Fine-Tuning (up to {args.epochs} epochs, patience={args.patience}) ---")
    set_backbone_trainable(model, True)
    backbone_params, head_params = [], []
    for name, p in model.named_parameters():
        if "head" in name or "fc" in name or "classifier" in name:
            head_params.append(p)
        else:
            backbone_params.append(p)
    optimizer = torch.optim.AdamW([
        {"params": backbone_params, "lr": args.backbone_lr},
        {"params": head_params, "lr": args.head_lr * 0.5},
    ], weight_decay=5e-2)
    scheduler = torch.optim.lr_scheduler.CosineAnnealingLR(optimizer, T_max=max(args.epochs, 1))

    for ep in range(1, args.epochs + 1):
        model.train()
        tr_correct, tr_total = 0, 0
        for imgs, labels in tqdm(train_loader, desc=f"Epoch {ep}/{args.epochs}"):
            imgs, labels = imgs.to(device, non_blocking=True), labels.to(device, non_blocking=True)
            use_mix = np.random.rand() < args.mixup_prob
            if use_mix:
                m_imgs, y_a, y_b, lam = mixup_batch(imgs, labels, args.mixup_alpha)
            else:
                m_imgs, y_a, y_b, lam = imgs, labels, labels, 1.0

            optimizer.zero_grad(set_to_none=True)
            with torch.amp.autocast("cuda", dtype=amp_dtype, enabled=use_amp):
                logits = model(m_imgs)
                if use_mix:
                    loss = lam * criterion(logits.float(), y_a) + (1.0 - lam) * criterion(logits.float(), y_b)
                else:
                    loss = criterion(logits.float(), labels)
            if use_scaler:
                scaler.scale(loss).backward()
                scaler.unscale_(optimizer)
                torch.nn.utils.clip_grad_norm_(model.parameters(), max_norm=1.0)
                scaler.step(optimizer)
                scaler.update()
            else:
                loss.backward()
                torch.nn.utils.clip_grad_norm_(model.parameters(), max_norm=1.0)
                optimizer.step()

            if not use_mix:
                tr_correct += (logits.argmax(dim=1) == labels).sum().item()
                tr_total += imgs.size(0)

        scheduler.step()
        v_loss, v_top1, v_top3, v_f1, _, _ = evaluate(model, val_loader, criterion, device, use_amp, amp_dtype, tta=True)
        tr_acc = tr_correct / max(tr_total, 1) if tr_total > 0 else 0.0
        gap = tr_acc - v_top1
        print(f"Epoch {ep:02d} | clean_train_acc={tr_acc:.4f} | val_top1={v_top1:.4f} | val_top3={v_top3:.4f} | val_f1={v_f1:.4f} | gap={gap:+.4f}")
        history.append({"stage": "finetune", "epoch": ep, "clean_train_acc": round(tr_acc, 4), "val_loss": round(v_loss, 4), "val_top1": round(v_top1, 4), "val_top3": round(v_top3, 4), "val_f1": round(v_f1, 4), "gap": round(gap, 4)})

        if v_f1 > best_score:
            best_score = v_f1
            no_improve = 0
            save_compact_checkpoint(model, args, train_ds.class_to_idx, ckpt_path)
        else:
            no_improve += 1
            if no_improve >= args.patience:
                print(f"Early stopping triggered after {args.patience} epochs without val_f1 gain.")
                break

    elapsed = time.time() - t0
    print(f"\nTraining finished in {elapsed:.1f}s | Best Val Macro-F1: {best_score:.4f}")

    # Evaluate best checkpoint on held-out test set with 2-view TTA
    ckpt = torch.load(ckpt_path, map_location=device)
    model.load_state_dict({k: v.float() if v.is_floating_point() else v for k, v in ckpt["state_dict"].items()})
    t_loss, t_top1, t_top3, t_f1, t_preds, t_trues = evaluate(model, test_loader, criterion, device, use_amp, amp_dtype, tta=True)
    target_names = [train_ds.idx_to_class[i] for i in range(num_classes)]
    cls_report = classification_report(t_trues, t_preds, target_names=target_names, output_dict=True, zero_division=0)
    cls_report_txt = classification_report(t_trues, t_preds, target_names=target_names, zero_division=0)
    grp_acc = float(np.mean([
        CLINICAL_GROUPS.get(train_ds.idx_to_class[int(p)], "Other") == CLINICAL_GROUPS.get(train_ds.idx_to_class[int(t)], "Other")
        for p, t in zip(t_preds, t_trues)
    ]))

    print(f"\n=== TEST SET EVALUATION ({len(test_ds)} images, TTA=True) ===")
    print(f"Test Top-1 Accuracy: {t_top1:.4f} | Test Top-3 Accuracy: {t_top3:.4f} | Test Macro-F1: {t_f1:.4f} | 6-Group Clinical Acc: {grp_acc:.4f}")
    print(cls_report_txt)

    ckpt_mb = round(os.path.getsize(ckpt_path) / (1024 * 1024), 2)
    report = {
        "model": args.model,
        "img_size": args.img_size,
        "regularization": {
            "dropout": 0.45,
            "weight_decay": 0.05,
            "label_smoothing": 0.1,
            "mixup_alpha": args.mixup_alpha,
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
