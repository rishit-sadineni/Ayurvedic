"""Comprehensive accuracy and throughput benchmark for BioCLIP 2.5 Huge on medicinal leaf images."""

from __future__ import annotations

import csv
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
import torch
from huggingface_hub import snapshot_download
from PIL import Image, ImageOps
from sklearn.metrics import (
    accuracy_score,
    classification_report,
    confusion_matrix,
    f1_score,
    precision_score,
    recall_score,
)

REPO_ID = "imageomics/bioclip-2.5-vith14"
MODEL_ID = f"hf-hub:{REPO_ID}"


def load_image_rgb(path: Path) -> Image.Image:
    img = Image.open(path)
    img = ImageOps.exif_transpose(img)
    if img.mode != "RGB":
        img = img.convert("RGB")
    return img


def encode_all_images(
    model,
    preprocess,
    image_paths: list[Path],
    device: torch.device,
    dtype: torch.dtype,
    batch_size: int = 32,
) -> tuple[np.ndarray, float]:
    """Encode images in batches and return (N x 1024 fp32 L2-normalized embeddings, elapsed_sec)."""
    all_embs = []
    if device.type == "cuda":
        torch.cuda.synchronize()
    t0 = time.perf_counter()

    with torch.no_grad():
        for start in range(0, len(image_paths), batch_size):
            batch_paths = image_paths[start : start + batch_size]
            tensors = torch.stack([preprocess(load_image_rgb(p)) for p in batch_paths])
            tensors = tensors.to(device=device, dtype=dtype)
            feats = model.encode_image(tensors).float()
            feats = feats / feats.norm(dim=-1, keepdim=True)
            all_embs.append(feats.cpu().numpy())

    if device.type == "cuda":
        torch.cuda.synchronize()
    elapsed = time.perf_counter() - t0
    return np.vstack(all_embs).astype(np.float32), elapsed


def encode_text_prompts(
    model,
    tokenizer,
    prompts: list[str],
    device: torch.device,
) -> np.ndarray:
    tokens = tokenizer(prompts).to(device)
    with torch.no_grad():
        feats = model.encode_text(tokens).float()
        feats = feats / feats.norm(dim=-1, keepdim=True)
    return feats.cpu().numpy().astype(np.float32)


def compute_metrics(
    y_true: np.ndarray,
    probs: np.ndarray,
    class_names: list[str],
) -> dict:
    y_pred = np.argmax(probs, axis=1)
    top2_hits = sum(
        int(t in np.argsort(p)[-2:]) for t, p in zip(y_true, probs)
    ) / len(y_true)
    top3_hits = sum(
        int(t in np.argsort(p)[-3:]) for t, p in zip(y_true, probs)
    ) / len(y_true)

    acc = float(accuracy_score(y_true, y_pred))
    macro_f1 = float(f1_score(y_true, y_pred, average="macro", zero_division=0))
    weighted_f1 = float(f1_score(y_true, y_pred, average="weighted", zero_division=0))
    macro_prec = float(precision_score(y_true, y_pred, average="macro", zero_division=0))
    macro_rec = float(recall_score(y_true, y_pred, average="macro", zero_division=0))

    cm = confusion_matrix(y_true, y_pred, labels=list(range(len(class_names))))
    report = classification_report(
        y_true,
        y_pred,
        labels=list(range(len(class_names))),
        target_names=class_names,
        output_dict=True,
        zero_division=0,
    )

    per_class = []
    for idx, name in enumerate(class_names):
        row = report[name]
        per_class.append(
            {
                "class_id": idx,
                "class_name": name,
                "precision": round(float(row["precision"]), 4),
                "recall": round(float(row["recall"]), 4),
                "f1_score": round(float(row["f1-score"]), 4),
                "support": int(row["support"]),
                "correct": int(cm[idx, idx]),
            }
        )

    pred_conf = np.max(probs, axis=1)
    correct_mask = y_pred == y_true
    return {
        "top1_accuracy": round(acc, 4),
        "top2_accuracy": round(float(top2_hits), 4),
        "top3_accuracy": round(float(top3_hits), 4),
        "macro_precision": round(macro_prec, 4),
        "macro_recall": round(macro_rec, 4),
        "macro_f1": round(macro_f1, 4),
        "weighted_f1": round(weighted_f1, 4),
        "correct_count": int(correct_mask.sum()),
        "total_count": int(len(y_true)),
        "mean_conf_correct": round(
            float(pred_conf[correct_mask].mean()) if correct_mask.any() else 0.0, 4
        ),
        "mean_conf_incorrect": round(
            float(pred_conf[~correct_mask].mean()) if (~correct_mask).any() else 0.0, 4
        ),
        "per_class": per_class,
        "confusion_matrix": cm.tolist(),
    }


def softmax_logits(logits: np.ndarray, scale: float) -> np.ndarray:
    scaled = logits * scale
    scaled = scaled - np.max(scaled, axis=1, keepdims=True)
    exp = np.exp(scaled)
    return exp / np.sum(exp, axis=1, keepdims=True)


def run_all_benchmarks(dataset_dir: Path, out_dir: Path, batch_size: int = 32) -> dict:
    manifest = json.loads((dataset_dir / "manifest.json").read_text(encoding="utf-8"))
    samples = manifest["samples"]
    class_meta = manifest["classes"]
    num_classes = len(class_meta)
    class_ids = sorted(int(k) for k in class_meta.keys())
    class_names = [class_meta[str(i)]["name"] for i in class_ids]
    sci_names = [class_meta[str(i)]["scientific"] for i in class_ids]

    image_paths = [dataset_dir / s["relative_path"] for s in samples]
    y_true = np.array([int(s["label_id"]) for s in samples], dtype=np.int64)

    # Load BioCLIP 2.5 Huge from local cache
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

    if device.type == "cuda":
        torch.cuda.reset_peak_memory_stats(0)

    t_load0 = time.perf_counter()
    model, _, preprocess = open_clip.create_model_and_transforms(MODEL_ID)
    tokenizer = open_clip.get_tokenizer(MODEL_ID)
    model = model.to(device=device, dtype=dtype)
    model.eval()
    load_sec = round(time.perf_counter() - t_load0, 2)
    logit_scale = float(model.logit_scale.exp().clamp(max=100.0).item())

    # Encode all 900 images
    img_embs, encode_sec = encode_all_images(
        model, preprocess, image_paths, device, dtype, batch_size=batch_size
    )
    peak_vram_mb = (
        round(torch.cuda.max_memory_allocated(0) / (1024 ** 2), 1)
        if device.type == "cuda"
        else 0.0
    )

    # Define Zero-Shot Prompt Strategies
    strategies = {
        "common_names": {
            "title": "Zero-Shot: Common Names",
            "prompts": [f"{c}" for c in class_names],
        },
        "scientific_names": {
            "title": "Zero-Shot: Scientific Names",
            "prompts": [f"{s}" for s in sci_names],
        },
        "combined_names": {
            "title": "Zero-Shot: Scientific + Common",
            "prompts": [f"{s} ({c})" for s, c in zip(sci_names, class_names)],
        },
        "botanical_template": {
            "title": "Zero-Shot: Botanical Template",
            "prompts": [
                f"a botanical photo of {s} ({c})" for s, c in zip(sci_names, class_names)
            ],
        },
        "leaf_specimen_template": {
            "title": "Zero-Shot: Specimen Template",
            "prompts": [
                f"a close-up leaf specimen of {s}, {c}"
                for s, c in zip(sci_names, class_names)
            ],
        },
    }

    zero_shot_results = {}
    best_zs_key = None
    best_zs_acc = -1.0
    best_zs_probs = None

    for key, cfg in strategies.items():
        text_embs = encode_text_prompts(model, tokenizer, cfg["prompts"], device)
        logits = img_embs @ text_embs.T
        probs = softmax_logits(logits, logit_scale)
        metrics = compute_metrics(y_true, probs, class_names)
        metrics["title"] = cfg["title"]
        metrics["prompts"] = cfg["prompts"]
        zero_shot_results[key] = metrics
        if metrics["top1_accuracy"] > best_zs_acc:
            best_zs_acc = metrics["top1_accuracy"]
            best_zs_key = key
            best_zs_probs = probs

    # Held-out split for Zero-Shot vs Few-Shot comparison
    # First 20 samples per class = support pool (120 images), remaining 130 per class = test set (780 images)
    support_pool_idx: dict[int, list[int]] = {c: [] for c in class_ids}
    test_idx: list[int] = []
    per_cls_counter: dict[int, int] = {c: 0 for c in class_ids}
    for i, lbl in enumerate(y_true.tolist()):
        if per_cls_counter[lbl] < 20:
            support_pool_idx[lbl].append(i)
        else:
            test_idx.append(i)
        per_cls_counter[lbl] += 1

    test_idx_arr = np.array(test_idx, dtype=np.int64)
    y_test = y_true[test_idx_arr]
    test_embs = img_embs[test_idx_arr]

    # Zero-shot on exact same 780-image test split
    best_zs_test_metrics = compute_metrics(
        y_test, best_zs_probs[test_idx_arr], class_names
    )

    few_shot_results = {}
    for k_shot in [1, 5, 10, 20]:
        seeds = [42] if k_shot == 20 else [11, 22, 33, 44, 55]
        run_accs = []
        run_f1s = []
        last_metrics = None
        for seed in seeds:
            rng = random.Random(seed)
            prototypes = []
            for c in class_ids:
                pool = list(support_pool_idx[c])
                rng.shuffle(pool)
                chosen = pool[:k_shot]
                proto = img_embs[chosen].mean(axis=0)
                proto = proto / np.linalg.norm(proto)
                prototypes.append(proto)
            proto_mat = np.vstack(prototypes)
            logits = test_embs @ proto_mat.T
            probs = softmax_logits(logits, scale=25.0)
            m = compute_metrics(y_test, probs, class_names)
            run_accs.append(m["top1_accuracy"])
            run_f1s.append(m["macro_f1"])
            last_metrics = m

        few_shot_results[f"{k_shot}_shot"] = {
            "k_shot": k_shot,
            "trials": len(seeds),
            "mean_top1_accuracy": round(float(np.mean(run_accs)), 4),
            "std_top1_accuracy": round(float(np.std(run_accs)), 4),
            "mean_macro_f1": round(float(np.mean(run_f1s)), 4),
            "representative_metrics": last_metrics,
        }

    # Detailed error & prediction export for best Zero-Shot strategy
    out_dir.mkdir(parents=True, exist_ok=True)
    best_preds = np.argmax(best_zs_probs, axis=1)
    best_confs = np.max(best_zs_probs, axis=1)
    misclassified = []
    with (out_dir / "predictions_900.csv").open("w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f)
        writer.writerow(
            [
                "id",
                "relative_path",
                "true_label",
                "scientific_name",
                "predicted_label",
                "confidence",
                "correct",
            ]
        )
        for idx, s in enumerate(samples):
            pred_lbl = class_names[int(best_preds[idx])]
            conf = round(float(best_confs[idx]), 4)
            is_ok = int(best_preds[idx]) == int(y_true[idx])
            writer.writerow(
                [
                    s["id"],
                    s["relative_path"],
                    s["label_name"],
                    s["scientific_name"],
                    pred_lbl,
                    conf,
                    is_ok,
                ]
            )
            if not is_ok:
                misclassified.append(
                    {
                        "relative_path": s["relative_path"],
                        "true_label": s["label_name"],
                        "predicted_label": pred_lbl,
                        "confidence": conf,
                    }
                )

    misclassified.sort(key=lambda x: x["confidence"], reverse=True)

    # Save summary comparison CSV
    with (out_dir / "summary_comparison.csv").open("w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f)
        writer.writerow(
            [
                "method",
                "eval_split",
                "samples",
                "top1_accuracy",
                "top2_accuracy",
                "macro_f1",
                "macro_precision",
                "macro_recall",
            ]
        )
        for key, m in zero_shot_results.items():
            writer.writerow(
                [
                    m["title"],
                    "full_900",
                    m["total_count"],
                    m["top1_accuracy"],
                    m["top2_accuracy"],
                    m["macro_f1"],
                    m["macro_precision"],
                    m["macro_recall"],
                ]
            )
        writer.writerow(
            [
                f"Best Zero-Shot ({zero_shot_results[best_zs_key]['title']})",
                "heldout_780",
                best_zs_test_metrics["total_count"],
                best_zs_test_metrics["top1_accuracy"],
                best_zs_test_metrics["top2_accuracy"],
                best_zs_test_metrics["macro_f1"],
                best_zs_test_metrics["macro_precision"],
                best_zs_test_metrics["macro_recall"],
            ]
        )
        for key, fs in few_shot_results.items():
            rm = fs["representative_metrics"]
            writer.writerow(
                [
                    f"Few-Shot Prototype ({fs['k_shot']}-shot)",
                    "heldout_780",
                    rm["total_count"],
                    fs["mean_top1_accuracy"],
                    rm["top2_accuracy"],
                    fs["mean_macro_f1"],
                    rm["macro_precision"],
                    rm["macro_recall"],
                ]
            )

    # Save per-class CSV for best Zero-Shot
    with (out_dir / "per_class_metrics.csv").open("w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f)
        writer.writerow(["class_id", "class_name", "support", "correct", "precision", "recall", "f1_score"])
        for row in zero_shot_results[best_zs_key]["per_class"]:
            writer.writerow(
                [
                    row["class_id"],
                    row["class_name"],
                    row["support"],
                    row["correct"],
                    row["precision"],
                    row["recall"],
                    row["f1_score"],
                ]
            )

    # Save confusion matrix CSV
    cm = zero_shot_results[best_zs_key]["confusion_matrix"]
    with (out_dir / "confusion_matrix.csv").open("w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f)
        writer.writerow(["true \\ pred"] + class_names)
        for name, row in zip(class_names, cm):
            writer.writerow([name] + row)

    # Generate visualization chart
    fig, (ax1, ax2) = plt.subplots(1, 2, figsize=(15, 6.2), dpi=150)
    fig.patch.set_facecolor("#0f1714")

    labels_bar = [
        "ZS Common",
        "ZS Scientific",
        "ZS Combined",
        "ZS Botanical",
        "ZS Specimen",
        "1-Shot",
        "5-Shot",
        "10-Shot",
        "20-Shot",
    ]
    vals_bar = [
        zero_shot_results["common_names"]["top1_accuracy"] * 100,
        zero_shot_results["scientific_names"]["top1_accuracy"] * 100,
        zero_shot_results["combined_names"]["top1_accuracy"] * 100,
        zero_shot_results["botanical_template"]["top1_accuracy"] * 100,
        zero_shot_results["leaf_specimen_template"]["top1_accuracy"] * 100,
        few_shot_results["1_shot"]["mean_top1_accuracy"] * 100,
        few_shot_results["5_shot"]["mean_top1_accuracy"] * 100,
        few_shot_results["10_shot"]["mean_top1_accuracy"] * 100,
        few_shot_results["20_shot"]["mean_top1_accuracy"] * 100,
    ]
    colors_bar = ["#34d399"] * 5 + ["#60a5fa"] * 4
    ax1.set_facecolor("#14201c")
    bars = ax1.barh(labels_bar[::-1], vals_bar[::-1], color=colors_bar[::-1], height=0.62)
    ax1.set_xlim(0, 108)
    ax1.set_xlabel("Top-1 Accuracy (%)", color="#e5efe9")
    ax1.set_title("BioCLIP 2.5 Huge: Zero-Shot vs Few-Shot Accuracy", color="#e5efe9", pad=12)
    ax1.tick_params(colors="#b8ccc1")
    for spine in ax1.spines.values():
        spine.set_color("#294037")
    for bar, val in zip(bars, vals_bar[::-1]):
        ax1.text(
            min(val + 1.2, 102),
            bar.get_y() + bar.get_height() / 2,
            f"{val:.1f}%",
            va="center",
            color="#e5efe9",
            fontsize=9,
            fontweight="bold",
        )

    cm_arr = np.array(cm, dtype=np.float32)
    cm_norm = cm_arr / cm_arr.sum(axis=1, keepdims=True)
    ax2.set_facecolor("#14201c")
    im = ax2.imshow(cm_norm, cmap="YlGn", vmin=0, vmax=1)
    short_names = [n.replace(" Leaf", "") for n in class_names]
    ax2.set_xticks(range(num_classes))
    ax2.set_yticks(range(num_classes))
    ax2.set_xticklabels(short_names, rotation=32, ha="right", color="#b8ccc1", fontsize=8.5)
    ax2.set_yticklabels(short_names, color="#b8ccc1", fontsize=8.5)
    ax2.set_xlabel("Predicted Species", color="#e5efe9")
    ax2.set_ylabel("True Species", color="#e5efe9")
    ax2.set_title(
        f"Confusion Matrix ({zero_shot_results[best_zs_key]['title']})",
        color="#e5efe9",
        pad=12,
    )
    for i in range(num_classes):
        for j in range(num_classes):
            cnt = int(cm_arr[i, j])
            pct = cm_norm[i, j] * 100
            txt_col = "#ffffff" if cm_norm[i, j] >= 0.52 else "#0b1210"
            ax2.text(
                j,
                i,
                f"{cnt}\n({pct:.0f}%)",
                ha="center",
                va="center",
                color=txt_col,
                fontsize=7.5,
            )
    cbar = fig.colorbar(im, ax=ax2, fraction=0.046, pad=0.04)
    cbar.ax.yaxis.set_tick_params(color="#b8ccc1")
    plt.setp(plt.getp(cbar.ax.axes, "yticklabels"), color="#b8ccc1")

    plt.tight_layout()
    chart_path = out_dir / "benchmark_charts.png"
    plt.savefig(chart_path, facecolor=fig.get_facecolor(), bbox_inches="tight")
    plt.close(fig)

    summary = {
        "dataset": {
            "id": manifest["dataset_id"],
            "total_images": len(samples),
            "num_classes": num_classes,
            "per_class_count": manifest["per_class"],
            "classes": [class_meta[str(i)] for i in class_ids],
        },
        "hardware_and_throughput": {
            "model": REPO_ID,
            "device": str(device),
            "gpu_name": torch.cuda.get_device_name(0) if device.type == "cuda" else "CPU",
            "dtype": str(dtype).replace("torch.", ""),
            "model_load_sec": load_sec,
            "peak_vram_mb": peak_vram_mb,
            "batch_size": batch_size,
            "encode_total_sec": round(encode_sec, 3),
            "ms_per_image": round((encode_sec / len(samples)) * 1000, 2),
            "images_per_sec": round(len(samples) / encode_sec, 2),
            "logit_scale": round(logit_scale, 2),
        },
        "best_zero_shot_strategy": best_zs_key,
        "zero_shot": zero_shot_results,
        "best_zero_shot_on_heldout_780": best_zs_test_metrics,
        "few_shot_on_heldout_780": few_shot_results,
        "top_misclassified_examples": misclassified[:20],
    }

    (out_dir / "benchmark_results.json").write_text(
        json.dumps(summary, indent=2), encoding="utf-8"
    )
    return summary


if __name__ == "__main__":
    base = Path(__file__).resolve().parent
    res = run_all_benchmarks(
        dataset_dir=base / "benchmark_data" / "medicinal_leaves",
        out_dir=base / "benchmarks",
        batch_size=32,
    )
    hw = res["hardware_and_throughput"]
    best_k = res["best_zero_shot_strategy"]
    best_m = res["zero_shot"][best_k]
    print("=== BENCHMARK COMPLETE ===")
    print(f"Images evaluated: {res['dataset']['total_images']} across {res['dataset']['num_classes']} classes")
    print(f"Throughput: {hw['images_per_sec']} img/s ({hw['ms_per_image']} ms/img), Peak VRAM: {hw['peak_vram_mb']} MB")
    for k, m in res["zero_shot"].items():
        print(f"  {m['title']:<36} Top-1: {m['top1_accuracy']*100:6.2f}%  Macro-F1: {m['macro_f1']*100:6.2f}%")
    print(f"Best Zero-Shot ({best_k}) on heldout 780: {res['best_zero_shot_on_heldout_780']['top1_accuracy']*100:.2f}%")
    for k, fs in res["few_shot_on_heldout_780"].items():
        print(f"  Few-Shot {fs['k_shot']:>2}-shot (780 heldout):       Top-1: {fs['mean_top1_accuracy']*100:6.2f}% (+/- {fs['std_top1_accuracy']*100:.2f}%)  Macro-F1: {fs['mean_macro_f1']*100:6.2f}%")
