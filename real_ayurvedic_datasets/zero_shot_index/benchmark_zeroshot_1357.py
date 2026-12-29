"""
Quick CPU evaluation of the 1,357-species zero-shot BioCLIP 2.5 index on:
  1. Sample leaf photos in Ayurvedic-unified/samples/
  2. Held-out test-split images from medicinal_plant_dataset/ whose species
     appear inside the 1,357-species Ayurveda index (measures real Top-1 & Top-5).
"""

from __future__ import annotations

import csv
import json
import sys
import time
from pathlib import Path

from identify_plant_zeroshot import DualBioCLIPIdentifier

REPO_DIR = Path(r"c:\Users\Admin\OneDrive\Desktop\Ayurvedic-unified\medicinal_plant_dataset")
SAMPLES_DIR = Path(r"c:\Users\Admin\OneDrive\Desktop\Ayurvedic-unified\samples")
OUT_REPORT = Path(__file__).resolve().parent / "zeroshot_1357_eval_report.json"


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    ident = DualBioCLIPIdentifier()
    zs_set = {s["scientific_name"].strip().lower() for s in ident.zs_species}

    # 1. Sample images
    sample_results = []
    for fname in ("neem_leaf_LEAF_03829.jpg", "aloe_leaf_LEAF_02501.jpg", "ricinus_leaf_LEAF_03051.jpg"):
        fp = SAMPLES_DIR / fname
        if fp.exists():
            res = ident.identify(fp, top_k=5)
            sample_results.append(res)
            print(f"\n[SAMPLE] {fname} ({res['inference_ms']} ms)")
            print("  391-FT Top-1:", res["primary_391_finetuned"][0]["scientific_name"], f"({res['primary_391_finetuned'][0]['confidence']:.3f})")
            print("  1357-ZS Top-3:", [(h["scientific_name"], round(h["cosine_similarity"], 4)) for h in res["open_world_1357_zero_shot"][:3]])

    # 2. Pick up to 24 test-split images across distinct overlapping Ayurveda species
    seen_sp = set()
    test_rows = []
    with open(REPO_DIR / "metadata.csv", encoding="utf-8-sig", newline="") as f:
        for r in csv.DictReader(f):
            if r.get("split") != "test":
                continue
            sci = (r.get("scientific_name") or "").strip()
            if sci.lower() in zs_set and sci.lower() not in seen_sp:
                img_p = REPO_DIR / r["image_path"]
                if img_p.exists():
                    seen_sp.add(sci.lower())
                    test_rows.append((sci, img_p))
            if len(test_rows) >= 24:
                break

    print(f"\n[BENCHMARK] Evaluating {len(test_rows)} held-out test images (1 per species) against 1,357 zero-shot classes...")
    c1_zs = c5_zs = c1_ft = c5_ft = 0
    times_ms = []
    details = []
    t_all = time.time()
    for sci, img_p in test_rows:
        res = ident.identify(img_p, top_k=5)
        times_ms.append(res["inference_ms"])
        zs_names = [h["scientific_name"].lower() for h in res["open_world_1357_zero_shot"]]
        ft_names = [h["scientific_name"].lower() for h in res["primary_391_finetuned"]]
        hit1_zs = zs_names[0] == sci.lower()
        hit5_zs = sci.lower() in zs_names
        hit1_ft = ft_names[0] == sci.lower()
        hit5_ft = sci.lower() in ft_names
        c1_zs += int(hit1_zs)
        c5_zs += int(hit5_zs)
        c1_ft += int(hit1_ft)
        c5_ft += int(hit5_ft)
        details.append({
            "true_species": sci,
            "zs_top1": zs_names[0],
            "zs_top1_hit": hit1_zs,
            "zs_top5_hit": hit5_zs,
            "ft_top1": ft_names[0],
            "ft_top1_hit": hit1_ft,
            "inference_ms": res["inference_ms"],
        })
        print(f"  {sci:28s} | ZS#1={res['open_world_1357_zero_shot'][0]['scientific_name']:28s} ({'OK' if hit1_zs else ('TOP5' if hit5_zs else 'MISS')}) | FT#1={'OK' if hit1_ft else 'MISS'} | {res['inference_ms']:.0f}ms")

    n = max(len(test_rows), 1)
    summary = {
        "n_test_species": len(test_rows),
        "num_zs_classes": len(ident.zs_species),
        "zs_1357_top1_accuracy": round(c1_zs / n, 4),
        "zs_1357_top5_accuracy": round(c5_zs / n, 4),
        "ft_391_top1_accuracy": round(c1_ft / n, 4),
        "ft_391_top5_accuracy": round(c5_ft / n, 4),
        "avg_inference_ms_cpu": round(sum(times_ms) / max(len(times_ms), 1), 1),
        "total_eval_sec": round(time.time() - t_all, 1),
        "sample_results_summary": [
            {
                "image": Path(sr["image"]).name,
                "ft_top1": sr["primary_391_finetuned"][0]["scientific_name"],
                "zs_top3": [(h["scientific_name"], h["cosine_similarity"]) for h in sr["open_world_1357_zero_shot"][:3]],
            }
            for sr in sample_results
        ],
        "details": details,
    }
    OUT_REPORT.write_text(json.dumps(summary, indent=2, ensure_ascii=False), encoding="utf-8")
    print(f"\n=== SUMMARY ({len(test_rows)} distinct Ayurveda test species) ===")
    print(f"  Fine-tuned 391 head  : Top-1 = {c1_ft}/{n} ({100*c1_ft/n:.1f}%) | Top-5 = {c5_ft}/{n} ({100*c5_ft/n:.1f}%)")
    print(f"  Zero-shot 1,357 head : Top-1 = {c1_zs}/{n} ({100*c1_zs/n:.1f}%) | Top-5 = {c5_zs}/{n} ({100*c5_zs/n:.1f}%)")
    print(f"  Avg CPU inference    : {summary['avg_inference_ms_cpu']:.0f} ms / image (single pass runs BOTH heads)")
    print(f"  Saved report         : {OUT_REPORT}")


if __name__ == "__main__":
    main()
