"""100-species plant classification benchmark for BioCLIP 2.5 Huge on Plant100-CLS."""

from __future__ import annotations

import csv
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
from huggingface_hub import snapshot_download
from PIL import Image, ImageOps
from sklearn.metrics import accuracy_score, classification_report, f1_score

REPO_ID = "imageomics/bioclip-2.5-vith14"
MODEL_ID = f"hf-hub:{REPO_ID}"


def load_image_rgb(path: Path) -> Image.Image:
    img = Image.open(path)
    img = ImageOps.exif_transpose(img)
    if img.mode != "RGB":
        img = img.convert("RGB")
    return img


def encode_images(
    model,
    preprocess,
    image_paths: list[Path],
    device: torch.device,
    dtype: torch.dtype,
    batch_size: int = 32,
) -> tuple[np.ndarray, float]:
    all_embs = []
    if device.type == "cuda":
        torch.cuda.synchronize()
    t0 = time.perf_counter()

    with torch.no_grad():
        for start in range(0, len(image_paths), batch_size):
            batch = image_paths[start : start + batch_size]
            tensors = torch.stack([preprocess(load_image_rgb(p)) for p in batch])
            tensors = tensors.to(device=device, dtype=dtype)
            feats = model.encode_image(tensors).float()
            feats = feats / feats.norm(dim=-1, keepdim=True)
            all_embs.append(feats.cpu().numpy())

    if device.type == "cuda":
        torch.cuda.synchronize()
    return np.vstack(all_embs).astype(np.float32), time.perf_counter() - t0


def encode_texts(model, tokenizer, prompts: list[str], device: torch.device) -> np.ndarray:
    all_t = []
    with torch.no_grad():
        for start in range(0, len(prompts), 64):
            tokens = tokenizer(prompts[start : start + 64]).to(device)
            feats = model.encode_text(tokens).float()
            feats = feats / feats.norm(dim=-1, keepdim=True)
            all_t.append(feats.cpu().numpy())
    return np.vstack(all_t).astype(np.float32)


def softmax_logits(logits: np.ndarray, scale: float) -> np.ndarray:
    s = logits * scale
    s = s - np.max(s, axis=1, keepdims=True)
    e = np.exp(s)
    return e / np.sum(e, axis=1, keepdims=True)


def compute_100way_metrics(
    y_true: np.ndarray,
    probs: np.ndarray,
    class_labels: list[str],
) -> dict:
    y_pred = np.argmax(probs, axis=1)
    top1 = float(accuracy_score(y_true, y_pred))
    top3 = sum(int(t in np.argsort(p)[-3:]) for t, p in zip(y_true, probs)) / len(y_true)
    top5 = sum(int(t in np.argsort(p)[-5:]) for t, p in zip(y_true, probs)) / len(y_true)
    macro_f1 = float(f1_score(y_true, y_pred, average="macro", zero_division=0))
    weighted_f1 = float(f1_score(y_true, y_pred, average="weighted", zero_division=0))

    report = classification_report(
        y_true,
        y_pred,
        labels=list(range(len(class_labels))),
        target_names=class_labels,
        output_dict=True,
        zero_division=0,
    )
    per_class = []
    for idx, name in enumerate(class_labels):
        r = report[name]
        mask = y_true == idx
        correct_cnt = int((y_pred[mask] == idx).sum())
        sup = int(mask.sum())
        per_class.append(
            {
                "class_id": idx,
                "species": name,
                "support": sup,
                "correct": correct_cnt,
                "accuracy": round(correct_cnt / sup if sup else 0.0, 4),
                "precision": round(float(r["precision"]), 4),
                "recall": round(float(r["recall"]), 4),
                "f1_score": round(float(r["f1-score"]), 4),
            }
        )

    return {
        "top1_accuracy": round(top1, 4),
        "top3_accuracy": round(float(top3), 4),
        "top5_accuracy": round(float(top5), 4),
        "macro_f1": round(macro_f1, 4),
        "weighted_f1": round(weighted_f1, 4),
        "correct_count": int((y_pred == y_true).sum()),
        "total_count": int(len(y_true)),
        "per_class": per_class,
    }


def run_benchmark_100(dataset_dir: Path, out_dir: Path, batch_size: int = 32) -> dict:
    manifest = json.loads((dataset_dir / "manifest.json").read_text(encoding="utf-8"))
    classes = manifest["classes"]
    samples = manifest["samples"]
    num_classes = len(classes)

    sci_names = [c["scientific"] for c in classes]
    common_names = [c["common"] for c in classes]
    display_names = [f"{c['scientific']} ({c['common']})" for c in classes]

    image_paths = [dataset_dir / s["relative_path"] for s in samples]
    y_all = np.array([int(s["class_id"]) for s in samples], dtype=np.int64)
    support_mask = np.array([s["split"] == "support" for s in samples], dtype=bool)
    test_mask = ~support_mask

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

    all_embs, encode_sec = encode_images(
        model, preprocess, image_paths, device, dtype, batch_size=batch_size
    )
    peak_vram_mb = (
        round(torch.cuda.max_memory_allocated(0) / (1024 ** 2), 1)
        if device.type == "cuda"
        else 0.0
    )

    test_embs = all_embs[test_mask]
    y_test = y_all[test_mask]
    test_samples = [s for s, m in zip(samples, test_mask) if m]

    strategies = {
        "common_names": {
            "title": "Zero-Shot: Common Names",
            "prompts": [f"{c}" for c in common_names],
        },
        "scientific_names": {
            "title": "Zero-Shot: Scientific Names",
            "prompts": [f"{s}" for s in sci_names],
        },
        "combined_names": {
            "title": "Zero-Shot: Scientific + Common",
            "prompts": [f"{s} ({c})" for s, c in zip(sci_names, common_names)],
        },
        "botanical_template": {
            "title": "Zero-Shot: Botanical Template",
            "prompts": [
                f"a botanical photo of {s} ({c})"
                for s, c in zip(sci_names, common_names)
            ],
        },
        "specimen_template": {
            "title": "Zero-Shot: Specimen Template",
            "prompts": [
                f"a close-up botanical photo of {s}, {c}"
                for s, c in zip(sci_names, common_names)
            ],
        },
    }

    zs_test_results = {}
    zs_full_results = {}
    best_key = None
    best_acc = -1.0
    best_test_probs = None

    for key, cfg in strategies.items():
        text_embs = encode_texts(model, tokenizer, cfg["prompts"], device)
        probs_all = softmax_logits(all_embs @ text_embs.T, logit_scale)
        probs_test = probs_all[test_mask]

        m_test = compute_100way_metrics(y_test, probs_test, display_names)
        m_test["title"] = cfg["title"]
        zs_test_results[key] = m_test

        m_full = compute_100way_metrics(y_all, probs_all, display_names)
        m_full["title"] = cfg["title"]
        zs_full_results[key] = {
            "title": cfg["title"],
            "top1_accuracy": m_full["top1_accuracy"],
            "top3_accuracy": m_full["top3_accuracy"],
            "top5_accuracy": m_full["top5_accuracy"],
            "macro_f1": m_full["macro_f1"],
            "correct_count": m_full["correct_count"],
            "total_count": m_full["total_count"],
        }

        if m_test["top1_accuracy"] > best_acc:
            best_acc = m_test["top1_accuracy"]
            best_key = key
            best_test_probs = probs_test

    # Few-shot prototypes on the exact 1,000 test images using the 500 support pool
    support_by_class: dict[int, list[int]] = {i: [] for i in range(num_classes)}
    for idx, (s, is_sup) in enumerate(zip(samples, support_mask)):
        if is_sup:
            support_by_class[int(s["class_id"])].append(idx)

    few_shot_results = {}
    for k_shot in [1, 3, 5]:
        seeds = [42] if k_shot == 5 else [11, 22, 33, 44, 55]
        t1_list, t3_list, t5_list, f1_list = [], [], [], []
        last_m = None
        for seed in seeds:
            rng = random.Random(seed)
            protos = []
            for c_id in range(num_classes):
                pool = list(support_by_class[c_id])
                rng.shuffle(pool)
                chosen = pool[:k_shot]
                p = all_embs[chosen].mean(axis=0)
                p = p / np.linalg.norm(p)
                protos.append(p)
            proto_mat = np.vstack(protos)
            probs = softmax_logits(test_embs @ proto_mat.T, scale=25.0)
            m = compute_100way_metrics(y_test, probs, display_names)
            t1_list.append(m["top1_accuracy"])
            t3_list.append(m["top3_accuracy"])
            t5_list.append(m["top5_accuracy"])
            f1_list.append(m["macro_f1"])
            last_m = m

        few_shot_results[f"{k_shot}_shot"] = {
            "k_shot": k_shot,
            "support_images_total": k_shot * num_classes,
            "trials": len(seeds),
            "mean_top1_accuracy": round(float(np.mean(t1_list)), 4),
            "std_top1_accuracy": round(float(np.std(t1_list)), 4),
            "mean_top3_accuracy": round(float(np.mean(t3_list)), 4),
            "mean_top5_accuracy": round(float(np.mean(t5_list)), 4),
            "mean_macro_f1": round(float(np.mean(f1_list)), 4),
            "per_class": last_m["per_class"],
        }

    # Top confusion pairs for best zero-shot
    best_preds = np.argmax(best_test_probs, axis=1)
    pair_counts: Counter[tuple[str, str]] = Counter()
    for t_id, p_id in zip(y_test.tolist(), best_preds.tolist()):
        if t_id != p_id:
            pair_counts[(display_names[t_id], display_names[p_id])] += 1

    top_confusions = [
        {"true_species": a, "predicted_species": b, "count": cnt}
        for (a, b), cnt in pair_counts.most_common(15)
    ]

    # Save CSVs
    out_dir.mkdir(parents=True, exist_ok=True)
    with (out_dir / "plant100_summary.csv").open("w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["method", "eval_images", "classes", "top1_acc", "top3_acc", "top5_acc", "macro_f1"])
        for k, m in zs_test_results.items():
            w.writerow([m["title"], m["total_count"], num_classes, m["top1_accuracy"], m["top3_accuracy"], m["top5_accuracy"], m["macro_f1"]])
        for k, fs in few_shot_results.items():
            w.writerow([f"Few-Shot {fs['k_shot']}-shot ({fs['support_images_total']} refs)", len(y_test), num_classes, fs["mean_top1_accuracy"], fs["mean_top3_accuracy"], fs["mean_top5_accuracy"], fs["mean_macro_f1"]])

    best_per_class = sorted(
        zs_test_results[best_key]["per_class"], key=lambda x: (x["accuracy"], x["f1_score"]), reverse=True
    )
    with (out_dir / "plant100_per_class.csv").open("w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["class_id", "species", "support", "correct", "accuracy", "precision", "recall", "f1_score"])
        for row in zs_test_results[best_key]["per_class"]:
            w.writerow([row["class_id"], row["species"], row["support"], row["correct"], row["accuracy"], row["precision"], row["recall"], row["f1_score"]])

    with (out_dir / "plant100_predictions_1000.csv").open("w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["relative_path", "true_species", "predicted_species", "top1_prob", "in_top5", "correct"])
        for i, s in enumerate(test_samples):
            p_idx = int(best_preds[i])
            t_idx = int(y_test[i])
            in_top5 = t_idx in np.argsort(best_test_probs[i])[-5:]
            w.writerow([
                s["relative_path"],
                display_names[t_idx],
                display_names[p_idx],
                round(float(best_test_probs[i, p_idx]), 4),
                bool(in_top5),
                bool(p_idx == t_idx),
            ])

    # Generate 2-panel visualization
    fig, (ax1, ax2) = plt.subplots(1, 2, figsize=(15, 6.4), dpi=150)
    fig.patch.set_facecolor("#0f1714")

    labels_bar = [
        "ZS Common",
        "ZS Scientific",
        "ZS Combined",
        "ZS Botanical",
        "ZS Specimen",
        "1-Shot (100 ref)",
        "3-Shot (300 ref)",
        "5-Shot (500 ref)",
    ]
    top1_vals = [
        zs_test_results["common_names"]["top1_accuracy"] * 100,
        zs_test_results["scientific_names"]["top1_accuracy"] * 100,
        zs_test_results["combined_names"]["top1_accuracy"] * 100,
        zs_test_results["botanical_template"]["top1_accuracy"] * 100,
        zs_test_results["specimen_template"]["top1_accuracy"] * 100,
        few_shot_results["1_shot"]["mean_top1_accuracy"] * 100,
        few_shot_results["3_shot"]["mean_top1_accuracy"] * 100,
        few_shot_results["5_shot"]["mean_top1_accuracy"] * 100,
    ]
    top5_vals = [
        zs_test_results["common_names"]["top5_accuracy"] * 100,
        zs_test_results["scientific_names"]["top5_accuracy"] * 100,
        zs_test_results["combined_names"]["top5_accuracy"] * 100,
        zs_test_results["botanical_template"]["top5_accuracy"] * 100,
        zs_test_results["specimen_template"]["top5_accuracy"] * 100,
        few_shot_results["1_shot"]["mean_top5_accuracy"] * 100,
        few_shot_results["3_shot"]["mean_top5_accuracy"] * 100,
        few_shot_results["5_shot"]["mean_top5_accuracy"] * 100,
    ]

    y_pos = np.arange(len(labels_bar))
    ax1.set_facecolor("#14201c")
    b_top5 = ax1.barh(y_pos - 0.18, top5_vals[::-1], height=0.34, color="#3b82f6", label="Top-5 Accuracy")
    b_top1 = ax1.barh(y_pos + 0.18, top1_vals[::-1], height=0.34, color="#34d399", label="Top-1 Accuracy")
    ax1.set_yticks(y_pos)
    ax1.set_yticklabels(labels_bar[::-1], color="#e5efe9", fontsize=9)
    ax1.set_xlim(0, 112)
    ax1.set_xlabel("Accuracy (%) — 100 Species (Random = 1.0%)", color="#e5efe9")
    ax1.set_title("BioCLIP 2.5 Huge: 100-Species Plant Classification", color="#e5efe9", pad=12)
    ax1.legend(loc="upper right", facecolor="#14201c", edgecolor="#294037", labelcolor="#e5efe9")
    for spine in ax1.spines.values():
        spine.set_color("#294037")
    ax1.tick_params(colors="#b8ccc1")
    for bar, v in zip(b_top1, top1_vals[::-1]):
        ax1.text(v + 1.0, bar.get_y() + bar.get_height() / 2, f"{v:.1f}%", va="center", color="#34d399", fontsize=8, fontweight="bold")
    for bar, v in zip(b_top5, top5_vals[::-1]):
        ax1.text(v + 1.0, bar.get_y() + bar.get_height() / 2, f"{v:.1f}%", va="center", color="#93c5fd", fontsize=8)

    # Panel 2: Distribution of per-species Top-1 accuracy across the 100 species (best Zero-Shot vs 5-Shot)
    zs_accs = [r["accuracy"] * 100 for r in zs_test_results[best_key]["per_class"]]
    fs5_accs = [r["accuracy"] * 100 for r in few_shot_results["5_shot"]["per_class"]]
    bins = np.arange(0, 111, 10)
    ax2.set_facecolor("#14201c")
    ax2.hist([zs_accs, fs5_accs], bins=bins, color=["#34d399", "#60a5fa"], label=[f"Best Zero-Shot ({zs_test_results[best_key]['title'].replace('Zero-Shot: ', '')})", "Few-Shot 5-Shot"], edgecolor="#0f1714")
    ax2.set_xlabel("Per-Species Top-1 Accuracy Bin (%)", color="#e5efe9")
    ax2.set_ylabel("Number of Species (out of 100)", color="#e5efe9")
    ax2.set_title("Accuracy Distribution Across All 100 Species", color="#e5efe9", pad=12)
    ax2.legend(loc="upper left", facecolor="#14201c", edgecolor="#294037", labelcolor="#e5efe9")
    for spine in ax2.spines.values():
        spine.set_color("#294037")
    ax2.tick_params(colors="#b8ccc1")

    plt.tight_layout()
    plt.savefig(out_dir / "plant100_charts.png", facecolor=fig.get_facecolor(), bbox_inches="tight")
    plt.close(fig)

    perfect_zs_species = sum(1 for r in zs_test_results[best_key]["per_class"] if r["accuracy"] == 1.0)
    perfect_5shot_species = sum(1 for r in few_shot_results["5_shot"]["per_class"] if r["accuracy"] == 1.0)

    results = {
        "dataset": {
            "id": manifest["dataset_id"],
            "num_classes": num_classes,
            "total_extracted_images": len(samples),
            "test_images": int(test_mask.sum()),
            "support_pool_images": int(support_mask.sum()),
            "random_chance_top1": round(1.0 / num_classes, 4),
        },
        "hardware_and_throughput": {
            "model": REPO_ID,
            "device": str(device),
            "gpu_name": torch.cuda.get_device_name(0) if device.type == "cuda" else "CPU",
            "dtype": str(dtype).replace("torch.", ""),
            "model_load_sec": load_sec,
            "peak_vram_mb": peak_vram_mb,
            "encode_total_sec": round(encode_sec, 3),
            "ms_per_image": round((encode_sec / len(samples)) * 1000, 2),
            "images_per_sec": round(len(samples) / encode_sec, 2),
        },
        "best_zero_shot_strategy": best_key,
        "zero_shot_on_test_1000": zs_test_results,
        "zero_shot_on_full_1500": zs_full_results,
        "few_shot_on_test_1000": few_shot_results,
        "summary_highlights": {
            "perfect_100pct_species_best_zs": perfect_zs_species,
            "perfect_100pct_species_5shot": perfect_5shot_species,
            "top_10_species_best_zs": best_per_class[:10],
            "bottom_15_species_best_zs": best_per_class[-15:][::-1],
            "top_confusion_pairs": top_confusions,
        },
    }

    (out_dir / "plant100_results.json").write_text(
        json.dumps(results, indent=2), encoding="utf-8"
    )
    return results


if __name__ == "__main__":
    base = Path(__file__).resolve().parent
    res = run_benchmark_100(
        dataset_dir=base / "benchmark_data" / "plant100",
        out_dir=base / "benchmarks",
        batch_size=32,
    )
    hw = res["hardware_and_throughput"]
    print("=== 100-SPECIES BENCHMARK COMPLETE ===")
    print(f"Dataset: {res['dataset']['num_classes']} species, {res['dataset']['test_images']} test + {res['dataset']['support_pool_images']} support")
    print(f"Throughput: {hw['images_per_sec']} img/s ({hw['ms_per_image']} ms/img), Peak VRAM: {hw['peak_vram_mb']} MB")
    for k, m in res["zero_shot_on_test_1000"].items():
        print(f"  {m['title']:<34} Top-1: {m['top1_accuracy']*100:6.2f}%  Top-5: {m['top5_accuracy']*100:6.2f}%  F1: {m['macro_f1']*100:6.2f}%")
    for k, fs in res["few_shot_on_test_1000"].items():
        print(f"  Few-Shot {fs['k_shot']}-shot ({fs['support_images_total']} refs):       Top-1: {fs['mean_top1_accuracy']*100:6.2f}% (+/- {fs['std_top1_accuracy']*100:.2f}%)  Top-5: {fs['mean_top5_accuracy']*100:6.2f}%  F1: {fs['mean_macro_f1']*100:6.2f}%")
