"""Evaluate the fine-tuned skin classifier on ~180+ real-world unclean / unseen skin photos.

Combines three genuinely unseen / out-of-distribution pools (zero overlap with train/val/test):
1. Unseen SCIN raw patient smartphone uploads (completely excluded case_ids)
2. External `exper1ment/dermnet` test split (messy web/clinical captures, watermarks, varied crops)
3. External `Neperl/skin-disease-acne-rosacea-normal` test split (real-world Acne captures)

Evaluates:
- Suite A: Raw untouched real-world unclean photos
- Suite B: Heavy mobile-capture degradation (off-center crop, dim warm light, motion blur, JPEG q=38)
"""

import argparse
import io
import json
import os
import random
import sys
import time
import urllib.parse
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor, as_completed
from typing import Any, Dict, List

import numpy as np
import pandas as pd
import requests
import timm
import torch
from PIL import Image, ImageEnhance, ImageFilter, ImageOps
from sklearn.metrics import classification_report, f1_score
from torchvision import transforms

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_CKPT = os.path.join(HERE, "checkpoints", "best_densenet121.pt")
EVAL_DIR = os.path.join(HERE, "_external_unclean_eval")
MANIFEST_PATH = os.path.join(EVAL_DIR, "manifest.json")
REPORT_PATH = os.path.join(HERE, "unclean_external_report.json")

SCIN_META_CSV = r"C:\Users\Home\.gemini\antigravity\scratch\skin-condition-dataset\metadata\scin_raw_metadata.csv"
SCIN_STAGED_JSON = r"C:\Users\Home\.gemini\antigravity\scratch\skin-condition-dataset\metadata\staged_scin.json"

DERMNET_TARGETS = {
    2: ("COND_ECZEMA_ATOPIC_DERMATITIS", "Atopic Dermatitis Photos", 8),
    5: ("COND_ECZEMA_ATOPIC_DERMATITIS", "Eczema Photos", 12),
    13: ("COND_CONTACT_DERMATITIS", "Poison Ivy Photos and other Contact Dermatitis", 12),
    14: ("COND_PSORIASIS", "Psoriasis pictures Lichen Planus and related diseases", 12),
    18: ("COND_FUNGAL_TINEA", "Tinea Ringworm Candidiasis and other Fungal Infections", 12),
    19: ("COND_URTICARIA", "Urticaria Hives", 12),
    4: ("COND_IMPETIGO_BACTERIAL", "Cellulitis Impetigo and other Bacterial Infections", 10),
    6: ("COND_DRUG_RASH", "Exanthems and Drug Eruptions", 10),
    15: ("COND_INSECT_BITE", "Scabies Lyme Disease and other Infestations and Bites", 10),
    9: ("COND_VITILIGO", "Light Diseases and Disorders of Pigmentation", 8),
    8: ("COND_HERPES", "Herpes HPV and other STDs Photos", 8),
}

SCIN_CAT_TO_CID = {
    "Eczema / Atopic Dermatitis": ("COND_ECZEMA_ATOPIC_DERMATITIS", 20),
    "Contact Dermatitis": ("COND_CONTACT_DERMATITIS", 20),
    "Urticaria (Hives)": ("COND_URTICARIA", 12),
    "Insect Bite": ("COND_INSECT_BITE", 8),
}


def map_scin_category(diag: str):
    d = str(diag).strip().lower()
    if any(k in d for k in ("contact dermatitis", "cd - contact", "photocontact", "berloque")):
        return "Contact Dermatitis"
    if any(k in d for k in ("eczema", "acute dermatitis", "chronic dermatitis", "acute and chronic dermatitis",
                            "stasis dermatitis", "seborrheic dermatitis", "perioral dermatitis",
                            "photodermatitis", "phytophotodermatitis", "lichen simplex")):
        return "Eczema / Atopic Dermatitis"
    if "psoriasis" in d and "parapsoriasis" not in d:
        return "Psoriasis"
    if "acne" in d:
        return "Acne"
    if "vitiligo" in d:
        return "Vitiligo"
    if "urticaria" in d:
        return "Urticaria (Hives)"
    if "tinea" in d or "fungal" in d:
        return "Fungal Infection (Tinea)"
    if "folliculitis" in d:
        return "Folliculitis"
    if "impetigo" in d:
        return "Impetigo / Bacterial"
    if "herpes" in d:
        return "Herpes (Simplex / Zoster)"
    if "drug rash" in d or "drug eruption" in d:
        return "Drug Rash / Eruption"
    if "insect bite" in d:
        return "Insect Bite"
    return None


def http_get_json(url: str, timeout: int = 20, retries: int = 5) -> Dict[str, Any]:
    headers = {"User-Agent": "SkinCondition-UncleanEval/1.0"}
    for attempt in range(retries):
        resp = requests.get(url, headers=headers, timeout=timeout)
        if resp.status_code == 200:
            return resp.json()
        if resp.status_code in (429, 502, 503, 504):
            wait = 2.0 * (attempt + 1)
            print(f"  HTTP {resp.status_code} on {url[:75]}..., sleeping {wait:.1f}s", flush=True)
            time.sleep(wait)
            continue
        resp.raise_for_status()
    raise RuntimeError(f"Failed JSON fetch after retries: {url}")


def download_image(url: str, out_path: str) -> tuple[int, int]:
    headers = {"User-Agent": "SkinCondition-UncleanEval/1.0"}
    for attempt in range(4):
        try:
            resp = requests.get(url, headers=headers, timeout=20)
            if resp.status_code in (429, 502, 503, 504):
                time.sleep(1.5 * (attempt + 1))
                continue
            resp.raise_for_status()
            with Image.open(io.BytesIO(resp.content)) as im:
                im = ImageOps.exif_transpose(im).convert("RGB")
                w, h = im.size
                if max(w, h) > 768:
                    im.thumbnail((768, 768), Image.Resampling.LANCZOS)
                im.save(out_path, format="JPEG", quality=92)
                return w, h
        except Exception:
            if attempt == 3:
                raise
            time.sleep(1.0)
    raise RuntimeError(f"Unreachable image download failure: {url}")


def collect_dermnet_test_items(rng: random.Random) -> List[Dict[str, Any]]:
    print("[DermNet] Scanning test split index (4,002 rows) via HF datasets-server...", flush=True)
    by_label = defaultdict(list)
    total = 4002
    for offset in range(0, total, 100):
        url = (
            "https://datasets-server.huggingface.co/rows?"
            f"dataset=exper1ment/dermnet&config=default&split=test&offset={offset}&length=100"
        )
        data = http_get_json(url)
        for item in data.get("rows", []):
            row = item["row"]
            lbl = int(row["label"])
            if lbl in DERMNET_TARGETS:
                src = (row.get("image") or {}).get("src")
                if src:
                    by_label[lbl].append((offset + len(by_label[lbl]), src))
        time.sleep(0.25)

    picks = []
    for lbl, (cid, raw_name, quota) in DERMNET_TARGETS.items():
        pool = list(by_label.get(lbl, []))
        rng.shuffle(pool)
        chosen = pool[:quota]
        print(f"  [DermNet] {raw_name} -> {cid}: picked {len(chosen)} / {len(pool)}", flush=True)
        for idx, (row_id, img_url) in enumerate(chosen):
            picks.append({
                "source": "DermNet_External_Test",
                "condition_id": cid,
                "raw_label": raw_name,
                "url": img_url,
                "filename": f"dermnet_l{lbl}_{idx:02d}_{row_id}.jpg",
            })
    return picks


def collect_neperl_acne_items(rng: random.Random, quota: int = 15) -> List[Dict[str, Any]]:
    print("[Neperl Acne] Fetching test split rows...", flush=True)
    pool = []
    for offset in (0, 100):
        url = (
            "https://datasets-server.huggingface.co/rows?"
            f"dataset=Neperl/skin-disease-acne-rosacea-normal&config=default&split=test&offset={offset}&length=100"
        )
        data = http_get_json(url)
        for i, item in enumerate(data.get("rows", [])):
            row = item["row"]
            if int(row["label"]) == 0:  # 0 = Acne
                src = (row.get("image") or {}).get("src")
                if src:
                    pool.append((offset + i, src))
        time.sleep(0.2)
    rng.shuffle(pool)
    chosen = pool[:quota]
    print(f"  [Neperl] Acne -> COND_ACNE: picked {len(chosen)} / {len(pool)}", flush=True)
    return [
        {
            "source": "Neperl_Acne_External_Test",
            "condition_id": "COND_ACNE",
            "raw_label": "Acne",
            "url": img_url,
            "filename": f"neperl_acne_{idx:02d}_{row_id}.jpg",
        }
        for idx, (row_id, img_url) in enumerate(chosen)
    ]


def collect_unseen_scin_items(rng: random.Random) -> List[Dict[str, Any]]:
    if not (os.path.exists(SCIN_META_CSV) and os.path.exists(SCIN_STAGED_JSON)):
        print("[SCIN Unseen] Local SCIN metadata missing; skipping.", flush=True)
        return []
    df = pd.read_csv(SCIN_META_CSV)
    with open(SCIN_STAGED_JSON, "r", encoding="utf-8") as f:
        staged = json.load(f)
    used_cases = set(str(r["case_id"]) for r in staged)

    df["mapped_cat"] = df["primary_diagnosis"].apply(map_scin_category)
    unseen = df[df["mapped_cat"].notna() & ~df["case_id"].astype(str).isin(used_cases)].copy()

    picks = []
    for cat, (cid, quota) in SCIN_CAT_TO_CID.items():
        sub = unseen[unseen["mapped_cat"] == cat].copy()
        # Keep diversity across unseen case_ids, prioritizing multi-image non-primary shots when available
        sub = sub.sample(frac=1.0, random_state=42)
        chosen = sub.drop_duplicates(subset=["case_id"], keep="last").head(quota)
        if len(chosen) < quota:
            extra = sub.drop(chosen.index).head(quota - len(chosen))
            chosen = pd.concat([chosen, extra])
        print(f"  [SCIN Unseen] {cat} -> {cid}: picked {len(chosen)} / {len(sub)} unseen rows", flush=True)
        for idx, (_, row) in enumerate(chosen.iterrows()):
            rel = str(row["file_name"])
            url = f"https://huggingface.co/datasets/HawkFranklin-Research/SCIN-Dermatology-Raw-Images/resolve/main/{urllib.parse.quote(rel)}"
            picks.append({
                "source": "SCIN_Unseen_Smartphone",
                "condition_id": cid,
                "raw_label": str(row["primary_diagnosis"]),
                "case_id": str(row["case_id"]),
                "url": url,
                "filename": f"scin_unseen_{cid}_{idx:02d}_{abs(int(row['image_id']))}.jpg",
            })
    return picks


def build_or_load_manifest(force_refresh: bool = False) -> List[Dict[str, Any]]:
    os.makedirs(EVAL_DIR, exist_ok=True)
    img_dir = os.path.join(EVAL_DIR, "images")
    os.makedirs(img_dir, exist_ok=True)

    if os.path.exists(MANIFEST_PATH) and not force_refresh:
        with open(MANIFEST_PATH, "r", encoding="utf-8") as f:
            cached = json.load(f)
        valid = [r for r in cached if os.path.exists(r.get("local_path", ""))]
        if len(valid) >= 150:
            print(f"[Manifest] Reusing cached {len(valid)} downloaded unclean images.", flush=True)
            return valid

    rng = random.Random(2026)
    candidates = []
    candidates.extend(collect_dermnet_test_items(rng))
    candidates.extend(collect_neperl_acne_items(rng, quota=15))
    candidates.extend(collect_unseen_scin_items(rng))
    print(f"\nDownloading {len(candidates)} real-world unclean images into {img_dir}...", flush=True)

    def _dl(item: Dict[str, Any]):
        out_path = os.path.join(img_dir, item["filename"])
        if os.path.exists(out_path) and os.path.getsize(out_path) > 0:
            with Image.open(out_path) as im:
                w, h = im.size
        else:
            w, h = download_image(item["url"], out_path)
        res = dict(item)
        res["local_path"] = out_path
        res["orig_width"] = w
        res["orig_height"] = h
        return res

    records = []
    with ThreadPoolExecutor(max_workers=6) as ex:
        futs = [ex.submit(_dl, c) for c in candidates]
        for fut in as_completed(futs):
            try:
                records.append(fut.result())
            except Exception as exc:
                print(f"  [Skip] download error: {exc}", flush=True)

    records.sort(key=lambda r: (r["source"], r["condition_id"], r["filename"]))
    with open(MANIFEST_PATH, "w", encoding="utf-8") as f:
        json.dump(records, f, indent=2)
    print(f"Downloaded & verified {len(records)} real-world unclean images.\n", flush=True)
    return records


def degrade_smartphone(im: Image.Image, idx: int) -> Image.Image:
    """Apply realistic poor smartphone capture artifacts (off-center crop, dim warm tint, motion blur, JPEG compression)."""
    rng = random.Random(1000 + idx)
    w, h = im.size
    # 1. Off-center crop (~78% frame)
    cw, ch = max(64, int(w * 0.78)), max(64, int(h * 0.78))
    x0 = rng.randint(0, max(0, w - cw))
    y0 = rng.randint(0, max(0, h - ch))
    out = im.crop((x0, y0, x0 + cw, y0 + ch))

    # 2. Dim indoor exposure + warm tungsten shift
    out = ImageEnhance.Brightness(out).enhance(rng.uniform(0.72, 0.90))
    arr = np.asarray(out, dtype=np.float32)
    arr[..., 0] = np.clip(arr[..., 0] * 1.07, 0, 255)
    arr[..., 2] = np.clip(arr[..., 2] * 0.90, 0, 255)
    out = Image.fromarray(arr.astype(np.uint8))

    # 3. Hand-shake blur + heavy mobile JPEG artifacts
    out = out.filter(ImageFilter.GaussianBlur(radius=rng.uniform(0.8, 1.3)))
    buf = io.BytesIO()
    out.save(buf, format="JPEG", quality=38)
    buf.seek(0)
    return Image.open(buf).convert("RGB")


def run_evaluation(records: List[Dict[str, Any]], ckpt_path: str, degrade: bool = False):
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    ckpt = torch.load(ckpt_path, map_location=device)
    class_to_idx = ckpt["class_to_idx"]
    idx_to_class = {int(i): c for c, i in class_to_idx.items()}
    img_size = int(ckpt.get("img_size", 256))
    use_tta = bool(ckpt.get("tta", True))

    model = timm.create_model(ckpt["model_name"], pretrained=False, num_classes=len(class_to_idx)).to(device)
    state = {k: v.float() if v.is_floating_point() else v for k, v in ckpt["state_dict"].items()}
    model.load_state_dict(state)
    model.eval()

    tf = transforms.Compose([
        transforms.Resize(int(img_size * 1.12), interpolation=transforms.InterpolationMode.BICUBIC),
        transforms.CenterCrop(img_size),
        transforms.ToTensor(),
        transforms.Normalize(mean=(0.485, 0.456, 0.406), std=(0.229, 0.224, 0.225)),
    ])

    y_true, y_pred, top3_hits, confs = [], [], [], []
    by_source = defaultdict(lambda: {"n": 0, "top1": 0, "top3": 0})
    failures = []

    with torch.no_grad():
        for i, rec in enumerate(records):
            cid = rec["condition_id"]
            true_idx = class_to_idx[cid]
            with Image.open(rec["local_path"]) as im:
                rgb = im.convert("RGB")
                if degrade:
                    rgb = degrade_smartphone(rgb, i)
                tensor = tf(rgb).unsqueeze(0).to(device)

            logits = model(tensor)
            if use_tta:
                logits = 0.5 * (logits + model(torch.flip(tensor, dims=[3])))
            probs = torch.softmax(logits, dim=-1)[0].cpu()
            top3 = torch.topk(probs, k=3).indices.tolist()
            pred_idx = top3[0]
            top_conf = float(probs[pred_idx].item())

            hit1 = int(pred_idx == true_idx)
            hit3 = int(true_idx in top3)
            y_true.append(true_idx)
            y_pred.append(pred_idx)
            top3_hits.append(hit3)
            confs.append(top_conf)

            src = rec["source"]
            by_source[src]["n"] += 1
            by_source[src]["top1"] += hit1
            by_source[src]["top3"] += hit3

            if not hit1 and len(failures) < 15:
                failures.append({
                    "source": src,
                    "true_cid": cid,
                    "raw_label": rec["raw_label"],
                    "pred_cid": idx_to_class[pred_idx],
                    "pred_conf": round(top_conf, 4),
                    "in_top3": bool(hit3),
                    "file": rec["filename"],
                })

    n = len(y_true)
    top1_acc = float(np.mean(np.array(y_true) == np.array(y_pred)))
    top3_acc = float(np.mean(top3_hits))
    macro_f1 = float(f1_score(y_true, y_pred, average="macro", zero_division=0))

    corr_confs = [c for c, t, p in zip(confs, y_true, y_pred) if t == p]
    wrong_confs = [c for c, t, p in zip(confs, y_true, y_pred) if t != p]

    source_summary = {}
    for src, st in by_source.items():
        source_summary[src] = {
            "count": st["n"],
            "top1_accuracy": round(st["top1"] / st["n"], 4),
            "top3_accuracy": round(st["top3"] / st["n"], 4),
        }

    labels_present = sorted(set(y_true))
    target_names = [idx_to_class[i] for i in labels_present]
    cls_rep = classification_report(
        y_true, y_pred, labels=labels_present, target_names=target_names, zero_division=0, output_dict=True
    )

    return {
        "total_images": n,
        "top1_accuracy": round(top1_acc, 4),
        "top3_accuracy": round(top3_acc, 4),
        "macro_f1": round(macro_f1, 4),
        "mean_conf_correct": round(float(np.mean(corr_confs)) if corr_confs else 0.0, 4),
        "mean_conf_wrong": round(float(np.mean(wrong_confs)) if wrong_confs else 0.0, 4),
        "by_source": source_summary,
        "per_class_report": cls_rep,
        "sample_failures": failures,
    }


def main():
    parser = argparse.ArgumentParser(description="Benchmark on 180+ real-world unclean/unseen skin images")
    parser.add_argument("--checkpoint", default=DEFAULT_CKPT)
    parser.add_argument("--refresh", action="store_true")
    args = parser.parse_args()

    records = build_or_load_manifest(force_refresh=args.refresh)
    print(f"=== SUITE A: RAW UNCLEAN REAL-WORLD PHOTOS ({len(records)} images) ===")
    suite_a = run_evaluation(records, args.checkpoint, degrade=False)
    print(f"Top-1 Accuracy: {suite_a['top1_accuracy']:.2%} | Top-3 Accuracy: {suite_a['top3_accuracy']:.2%} | Macro-F1: {suite_a['macro_f1']:.4f}")
    print(f"Mean Conf (Correct vs Wrong): {suite_a['mean_conf_correct']:.3f} vs {suite_a['mean_conf_wrong']:.3f}")
    for src, st in suite_a["by_source"].items():
        print(f"  - {src} ({st['count']} imgs): Top-1 {st['top1_accuracy']:.2%} | Top-3 {st['top3_accuracy']:.2%}")

    print(f"\n=== SUITE B: DEGRADED SMARTPHONE CAPTURE STRESS TEST ({len(records)} images) ===")
    suite_b = run_evaluation(records, args.checkpoint, degrade=True)
    print(f"Top-1 Accuracy: {suite_b['top1_accuracy']:.2%} | Top-3 Accuracy: {suite_b['top3_accuracy']:.2%} | Macro-F1: {suite_b['macro_f1']:.4f}")
    for src, st in suite_b["by_source"].items():
        print(f"  - {src} ({st['count']} imgs): Top-1 {st['top1_accuracy']:.2%} | Top-3 {st['top3_accuracy']:.2%}")

    report = {
        "checkpoint": os.path.basename(args.checkpoint),
        "suite_a_raw_unclean": suite_a,
        "suite_b_degraded_smartphone": suite_b,
    }
    with open(REPORT_PATH, "w", encoding="utf-8") as f:
        json.dump(report, f, indent=2)
    print(f"\nSaved full report -> {REPORT_PATH}")


if __name__ == "__main__":
    main()
