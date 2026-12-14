"""Starter fine-tuning script for Symptom Identification & Triage models.

Examples:
    # Fine-tune DistilBERT on 15 clinical condition categories
    python finetune.py --target condition_category --epochs 5 --batch-size 16

    # Fine-tune on urgency_level (Emergency, Urgent, Observation, Routine)
    python finetune.py --target urgency_level --model distilbert-base-uncased --epochs 5

    # Fine-tune on specific condition labels with >= 5 samples
    python finetune.py --target condition_label --min-samples 5 --epochs 8
"""

import argparse
import json
import os

import torch
from sklearn.metrics import accuracy_score, f1_score
from torch.utils.data import DataLoader
from tqdm import tqdm
from transformers import AutoModelForSequenceClassification, AutoTokenizer, get_cosine_schedule_with_warmup

from dataset_loader import SymptomTextDataset


def make_collate_fn(tokenizer, max_len: int):
    def _collate(batch):
        texts = [b["text"] for b in batch]
        labels = torch.tensor([b["label"] for b in batch], dtype=torch.long)
        enc = tokenizer(texts, padding=True, truncation=True, max_length=max_len, return_tensors="pt")
        enc["labels"] = labels
        return enc
    return _collate


@torch.no_grad()
def evaluate(model, loader, device):
    model.eval()
    preds, trues = [], []
    total_loss = 0.0
    for batch in loader:
        batch = {k: v.to(device) for k, v in batch.items()}
        out = model(**batch)
        total_loss += out.loss.item() * batch["labels"].size(0)
        preds.extend(out.logits.argmax(dim=-1).cpu().tolist())
        trues.extend(batch["labels"].cpu().tolist())
    acc = accuracy_score(trues, preds) if trues else 0.0
    macro_f1 = f1_score(trues, preds, average="macro", zero_division=0) if trues else 0.0
    return total_loss / max(len(trues), 1), acc, macro_f1


def main():
    parser = argparse.ArgumentParser(description="Fine-tune a symptom text classifier")
    parser.add_argument("--data-dir", default=".")
    parser.add_argument("--model", default="distilbert-base-uncased")
    parser.add_argument("--target", default="condition_category", choices=["condition_category", "urgency_level", "condition_label"])
    parser.add_argument("--min-samples", type=int, default=1)
    parser.add_argument("--max-len", type=int, default=256)
    parser.add_argument("--epochs", type=int, default=5)
    parser.add_argument("--batch-size", type=int, default=16)
    parser.add_argument("--lr", type=float, default=3e-5)
    parser.add_argument("--out-dir", default="checkpoints")
    args = parser.parse_args()

    os.makedirs(args.out_dir, exist_ok=True)
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")

    train_ds = SymptomTextDataset(args.data_dir, split="train", target_col=args.target, min_samples_per_class=args.min_samples)
    val_ds = SymptomTextDataset(args.data_dir, split="val", target_col=args.target, min_samples_per_class=args.min_samples)
    test_ds = SymptomTextDataset(args.data_dir, split="test", target_col=args.target, min_samples_per_class=args.min_samples)

    num_labels = len(train_ds.label_to_idx)
    print(f"Device: {device} | Target: {args.target} | Classes: {num_labels} | Train: {len(train_ds)} | Val: {len(val_ds)} | Test: {len(test_ds)}")

    tokenizer = AutoTokenizer.from_pretrained(args.model)
    collate_fn = make_collate_fn(tokenizer, args.max_len)

    train_loader = DataLoader(train_ds, batch_size=args.batch_size, shuffle=True, collate_fn=collate_fn)
    val_loader = DataLoader(val_ds, batch_size=args.batch_size, shuffle=False, collate_fn=collate_fn)
    test_loader = DataLoader(test_ds, batch_size=args.batch_size, shuffle=False, collate_fn=collate_fn)

    model = AutoModelForSequenceClassification.from_pretrained(
        args.model,
        num_labels=num_labels,
        id2label=train_ds.idx_to_label,
        label2id=train_ds.label_to_idx,
    ).to(device)

    optimizer = torch.optim.AdamW(model.parameters(), lr=args.lr, weight_decay=0.01)
    total_steps = max(len(train_loader) * args.epochs, 1)
    scheduler = get_cosine_schedule_with_warmup(optimizer, num_warmup_steps=int(0.1 * total_steps), num_training_steps=total_steps)

    best_f1 = -1.0
    save_dir = os.path.join(args.out_dir, f"{args.target}_model")

    for epoch in range(1, args.epochs + 1):
        model.train()
        for batch in tqdm(train_loader, desc=f"Epoch {epoch}/{args.epochs}"):
            batch = {k: v.to(device) for k, v in batch.items()}
            optimizer.zero_grad()
            out = model(**batch)
            out.loss.backward()
            optimizer.step()
            scheduler.step()

        val_loss, val_acc, val_f1 = evaluate(model, val_loader, device)
        print(f"Epoch {epoch:02d} | val_loss={val_loss:.4f} | val_acc={val_acc:.4f} | val_macro_f1={val_f1:.4f}")

        if val_f1 >= best_f1:
            best_f1 = val_f1
            model.save_pretrained(save_dir)
            tokenizer.save_pretrained(save_dir)

    if len(test_ds) > 0 and os.path.exists(save_dir):
        best_model = AutoModelForSequenceClassification.from_pretrained(save_dir).to(device)
        _, test_acc, test_f1 = evaluate(best_model, test_loader, device)
        print(f"Best Val Macro-F1: {best_f1:.4f} | Test Acc: {test_acc:.4f} | Test Macro-F1: {test_f1:.4f} | Saved: {save_dir}")

    with open(os.path.join(args.out_dir, f"{args.target}_labels.json"), "w", encoding="utf-8") as f:
        json.dump(train_ds.idx_to_label, f, indent=2)


if __name__ == "__main__":
    main()
