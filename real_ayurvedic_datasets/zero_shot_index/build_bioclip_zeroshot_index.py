"""
Build BioCLIP 2.5 Huge zero-shot text embedding index (CPU ONNX, NO retraining).
================================================================================
Encodes all 1,357 Ayurveda-listed medicinal plant species from
medicinal_plant_database.sqlite using the existing bioclip25_text.onnx encoder
and the exact prompt style from train_ayurvedic_bioclip.py:
    "a botanical photo of {scientific_name} ({common_name})"

Supports incremental resume (saves checkpoint every 64 species) and optional
--all-plants (4,163 species) or --ensemble (2 prompts averaged per species).
"""

from __future__ import annotations

import argparse
import json
import sqlite3
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

import numpy as np
import onnxruntime as ort
import open_clip

SCRIPT_DIR = Path(__file__).resolve().parent
DB_PATH = SCRIPT_DIR.parent / "medicinal_plant_database.sqlite"
ONNX_DIR = Path(r"c:\Users\Admin\OneDrive\Desktop\Ayurvedic-unified\bioclip_2_5_ayurvedic\models\onnx")
TEXT_ONNX = ONNX_DIR / "bioclip25_text.onnx"
META_391_JSON = ONNX_DIR / "ayurvedic_metadata.json"


def clean_primary_name(val: str | None) -> str:
    if not val:
        return ""
    return val.split("|")[0].split(";")[0].strip()


def build_prompt_list(row: sqlite3.Row, ensemble: bool) -> list[str]:
    sci = (row["scientific_name"] or "").strip()
    common = (row["common_name"] or "").strip()
    sanskrit = clean_primary_name(row["sanskrit_name"])
    fam = (row["botanical_family"] or "").strip()

    hint = common or sanskrit
    p1 = f"a botanical photo of {sci} ({hint})" if hint else f"a botanical photo of {sci}"
    if not ensemble:
        return [p1]
    p2 = f"a photo of {sci}, family {fam}" if fam else f"a photo of {sci} plant leaves"
    return [p1, p2]


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser()
    parser.add_argument("--all-plants", action="store_true", help="Encode all 4,163 species instead of 1,357 Ayurveda-listed")
    parser.add_argument("--ensemble", action="store_true", help="Average 2 prompts per species (2x runtime)")
    parser.add_argument("--batch-size", type=int, default=16)
    parser.add_argument("--threads", type=int, default=6)
    parser.add_argument("--db", type=Path, default=DB_PATH)
    parser.add_argument("--text-onnx", type=Path, default=TEXT_ONNX)
    parser.add_argument("--meta-391", type=Path, default=META_391_JSON)
    args = parser.parse_args()

    out_prefix = "all_4163" if args.all_plants else "ayurveda_1357"
    emb_path = SCRIPT_DIR / f"{out_prefix}_text_embeddings.npy"
    meta_path = SCRIPT_DIR / f"{out_prefix}_index_metadata.json"
    ckpt_path = SCRIPT_DIR / f"{out_prefix}_checkpoint.npz"

    meta_391 = json.loads(args.meta_391.read_text(encoding="utf-8"))
    base_logit_scale = float(meta_391.get("base_logit_scale", 98.8644790649414))
    set_391 = {c["scientific_name"].strip().lower() for c in meta_391.get("catalog", [])}

    conn = sqlite3.connect(f"file:{args.db}?mode=ro", uri=True)
    conn.row_factory = sqlite3.Row
    where = "" if args.all_plants else "WHERE is_ayurveda_listed = 1"
    rows = conn.execute(
        f"""
        SELECT plant_id, scientific_name, common_name, sanskrit_name, telugu_name,
               botanical_family, iucn_red_list_category, source_count
        FROM medicinal_plant_master
        {where}
        ORDER BY source_count DESC, plant_id ASC
        """
    ).fetchall()
    conn.close()

    n = len(rows)
    prompts_per = 2 if args.ensemble else 1
    print(f"[INDEX] Target species: {n} | prompts/species: {prompts_per} | batch: {args.batch_size} | threads: {args.threads}", flush=True)

    species_meta = []
    all_prompts: list[str] = []
    for idx, r in enumerate(rows):
        plist = build_prompt_list(r, args.ensemble)
        all_prompts.extend(plist)
        species_meta.append({
            "index": idx,
            "plant_id": r["plant_id"],
            "scientific_name": r["scientific_name"],
            "common_name": r["common_name"] or "",
            "sanskrit_name": r["sanskrit_name"] or "",
            "telugu_name": r["telugu_name"] or "",
            "botanical_family": r["botanical_family"] or "",
            "in_391_finetuned": r["scientific_name"].strip().lower() in set_391,
            "prompts": plist,
        })

    # Resume support
    embeddings = np.zeros((len(all_prompts), 1024), dtype=np.float32)
    done_prompts = 0
    if ckpt_path.exists():
        ck = np.load(ckpt_path)
        if ck["embeddings"].shape == embeddings.shape:
            embeddings[:] = ck["embeddings"]
            done_prompts = int(ck["done_prompts"])
            print(f"[RESUME] Loaded checkpoint at {done_prompts}/{len(all_prompts)} prompts.", flush=True)

    tok = open_clip.get_tokenizer("ViT-H-14")
    opts = ort.SessionOptions()
    opts.intra_op_num_threads = args.threads
    opts.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_ALL
    t_load = time.time()
    sess = ort.InferenceSession(str(args.text_onnx), sess_options=opts, providers=["CPUExecutionProvider"])
    in_name = sess.get_inputs()[0].name
    print(f"[ONNX] Loaded {args.text_onnx.name} in {time.time() - t_load:.2f}s", flush=True)

    t_start = time.time()
    start_prompts = done_prompts
    for start in range(done_prompts, len(all_prompts), args.batch_size):
        end = min(start + args.batch_size, len(all_prompts))
        ids = tok(all_prompts[start:end]).numpy().astype(np.int64)
        out = sess.run(None, {in_name: ids})[0].astype(np.float32)
        embeddings[start:end] = out
        done_prompts = end

        elapsed = time.time() - t_start
        rate = max(1e-6, (done_prompts - start_prompts) / max(elapsed, 1e-6))
        if (done_prompts // args.batch_size) % 4 == 0 or done_prompts == len(all_prompts):
            eta_s = (len(all_prompts) - done_prompts) / max(rate, 1e-6)
            print(f"  [{done_prompts:4d}/{len(all_prompts)}] ({100*done_prompts/len(all_prompts):5.1f}%) elapsed={elapsed:.0f}s ETA={eta_s:.0f}s", flush=True)
            np.savez(ckpt_path, embeddings=embeddings, done_prompts=np.int64(done_prompts))

    # Average per species if ensemble and L2-normalize
    if args.ensemble:
        sp_emb = embeddings.reshape(n, prompts_per, 1024).mean(axis=1)
    else:
        sp_emb = embeddings
    norms = np.linalg.norm(sp_emb, axis=1, keepdims=True)
    sp_emb = (sp_emb / np.clip(norms, 1e-8, None)).astype(np.float32)

    np.save(emb_path, sp_emb)
    meta_out = {
        "model": meta_391.get("base_model", "imageomics/bioclip-2.5-vith14"),
        "index_type": "zero_shot_open_world_text_embeddings",
        "num_species": n,
        "embed_dim": 1024,
        "prompts_per_species": prompts_per,
        "base_logit_scale": base_logit_scale,
        "created_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "note": "Zero-training open-world fallback index. Lower accuracy than the fine-tuned 391-species WiSE-FT head; always use the 391-species head as primary.",
        "species": species_meta,
    }
    meta_path.write_text(json.dumps(meta_out, ensure_ascii=False), encoding="utf-8")
    ckpt_path.unlink(missing_ok=True)
    print(f"[DONE] Saved {emb_path.name} ({emb_path.stat().st_size:,} bytes) and {meta_path.name} ({meta_path.stat().st_size:,} bytes)", flush=True)


if __name__ == "__main__":
    main()
