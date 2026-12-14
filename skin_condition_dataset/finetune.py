"""Starter fine-tuning script for Skin Condition Image classification.

Example:
    python finetune.py --model convnext_tiny --epochs 12 --batch-size 32
"""

import argparse
import json
import os

import timm
import torch
import torch.nn as nn
from sklearn.metrics import accuracy_score, f1_score
from torch.utils.data import DataLoader
from torchvision import transforms
from tqdm import tqdm

from dataset_loader import SkinConditionDataset


def build_transforms(img_size: int = 224):
    train_tf = transforms.Compose([
        transforms.RandomResizedCrop(img_size, scale=(0.75, 1.0)),
        transforms.RandomHorizontalFlip(),
        transforms.RandomVerticalFlip(p=0.2),
        transforms.ColorJitter(brightness=0.15, contrast=0.15),
        transforms.ToTensor(),
        transforms.Normalize(mean=(0.485, 0.456, 0.406), std=(0.229, 0.224, 0.225)),
    ])
    eval_tf = transforms.Compose([
        transforms.Resize(int(img_size * 1.14)),
        transforms.CenterCrop(img_size),
        transforms.ToTensor(),
        transforms.Normalize(mean=(0.485, 0.456, 0.406), std=(0.229, 0.224, 0.225)),
    ])
    return train_tf, eval_tf


@torch.no_grad()
def evaluate(model, loader, criterion, device):
    model.eval()
    total_loss, preds, trues = 0.0, [], []
    for imgs, labels in loader:
        imgs, labels = imgs.to(device), labels.to(device)
        logits = model(imgs)
        loss = criterion(logits, labels)
        total_loss += loss.item() * imgs.size(0)
        preds.extend(logits.argmax(dim=1).cpu().tolist())
        trues.extend(labels.cpu().tolist())
    acc = accuracy_score(trues, preds) if trues else 0.0
    macro_f1 = f1_score(trues, preds, average="macro", zero_division=0) if trues else 0.0
    return total_loss / max(len(trues), 1), acc, macro_f1


def main():
    parser = argparse.ArgumentParser(description="Fine-tune a skin condition classifier")
    parser.add_argument("--data-dir", default=".")
    parser.add_argument("--model", default="convnext_tiny")
    parser.add_argument("--img-size", type=int, default=224)
    parser.add_argument("--epochs", type=int, default=12)
    parser.add_argument("--batch-size", type=int, default=32)
    parser.add_argument("--lr", type=float, default=3e-4)
    parser.add_argument("--out-dir", default="checkpoints")
    args = parser.parse_args()

    os.makedirs(args.out_dir, exist_ok=True)
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    train_tf, eval_tf = build_transforms(args.img_size)

    train_ds = SkinConditionDataset(args.data_dir, split="train", transform=train_tf)
    val_ds = SkinConditionDataset(args.data_dir, split="val", transform=eval_tf)
    test_ds = SkinConditionDataset(args.data_dir, split="test", transform=eval_tf)

    num_classes = len(train_ds.class_to_idx)
    print(f"Device: {device} | Classes: {num_classes} | Train: {len(train_ds)} | Val: {len(val_ds)} | Test: {len(test_ds)}")

    train_loader = DataLoader(train_ds, batch_size=args.batch_size, shuffle=True, num_workers=2, pin_memory=True)
    val_loader = DataLoader(val_ds, batch_size=args.batch_size, shuffle=False, num_workers=2, pin_memory=True)
    test_loader = DataLoader(test_ds, batch_size=args.batch_size, shuffle=False, num_workers=2, pin_memory=True)

    model = timm.create_model(args.model, pretrained=True, num_classes=num_classes).to(device)
    criterion = nn.CrossEntropyLoss(label_smoothing=0.1)
    optimizer = torch.optim.AdamW(model.parameters(), lr=args.lr, weight_decay=1e-2)
    scheduler = torch.optim.lr_scheduler.CosineAnnealingLR(optimizer, T_max=args.epochs)

    best_f1 = -1.0
    ckpt_path = os.path.join(args.out_dir, f"best_{args.model}.pt")

    for epoch in range(1, args.epochs + 1):
        model.train()
        for imgs, labels in tqdm(train_loader, desc=f"Epoch {epoch}/{args.epochs}"):
            imgs, labels = imgs.to(device), labels.to(device)
            optimizer.zero_grad()
            logits = model(imgs)
            loss = criterion(logits, labels)
            loss.backward()
            optimizer.step()

        scheduler.step()
        val_loss, val_acc, val_f1 = evaluate(model, val_loader, criterion, device)
        print(f"Epoch {epoch:02d} | val_loss={val_loss:.4f} | val_acc={val_acc:.4f} | val_macro_f1={val_f1:.4f}")

        if val_f1 >= best_f1:
            best_f1 = val_f1
            torch.save({
                "model_name": args.model,
                "state_dict": model.state_dict(),
                "class_to_idx": train_ds.class_to_idx,
                "img_size": args.img_size,
            }, ckpt_path)

    if len(test_ds) > 0 and os.path.exists(ckpt_path):
        ckpt = torch.load(ckpt_path, map_location=device)
        model.load_state_dict(ckpt["state_dict"])
        _, test_acc, test_f1 = evaluate(model, test_loader, criterion, device)
        print(f"Best Val Macro-F1: {best_f1:.4f} | Test Acc: {test_acc:.4f} | Test Macro-F1: {test_f1:.4f} | Saved: {ckpt_path}")

    with open(os.path.join(args.out_dir, "label_mapping.json"), "w", encoding="utf-8") as f:
        json.dump(train_ds.idx_to_class, f, indent=2)


if __name__ == "__main__":
    main()
