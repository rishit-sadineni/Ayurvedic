"""
Dual-Head BioCLIP 2.5 Identifier (Fine-Tuned 391 + Zero-Shot 1,357 Ayurveda Fallback)
======================================================================================
Runs bioclip25_visual.onnx ONCE per image and outputs:
  1. Primary: Fine-tuned 391-species WiSE-FT head (85.18% Top-1 / 98.02% Top-5 test)
  2. Open-World Fallback: Zero-shot 1,357-species Ayurveda index (NO training required)
  3. Automatic DB enrichment (Telugu name, Sanskrit name, Rasa/Guna/Virya/Vipaka,
     Dosha, Karma, traditional uses, classical formulations) from medicinal_plant_database.sqlite

Usage:
  python identify_plant_zeroshot.py path/to/leaf.jpg --top-k 5
"""

from __future__ import annotations

import argparse
import json
import sqlite3
import sys
import time
from pathlib import Path
from typing import Any

import numpy as np
import onnxruntime as ort
from PIL import Image, ImageOps

SCRIPT_DIR = Path(__file__).resolve().parent
DB_PATH = SCRIPT_DIR.parent / "medicinal_plant_database.sqlite"
ONNX_DIR = Path(r"c:\Users\Admin\OneDrive\Desktop\Ayurvedic-unified\bioclip_2_5_ayurvedic\models\onnx")
VIS_ONNX = ONNX_DIR / "bioclip25_visual.onnx"
META_391_JSON = ONNX_DIR / "ayurvedic_metadata.json"
ZS_EMB_NPY = SCRIPT_DIR / "ayurveda_1357_text_embeddings.npy"
ZS_META_JSON = SCRIPT_DIR / "ayurveda_1357_index_metadata.json"

CLIP_MEAN = np.array([0.48145466, 0.4578275, 0.40821073], dtype=np.float32).reshape(3, 1, 1)
CLIP_STD = np.array([0.26862954, 0.26130258, 0.27577711], dtype=np.float32).reshape(3, 1, 1)


def softmax(logits: np.ndarray) -> np.ndarray:
    x = logits - np.max(logits)
    ex = np.exp(x)
    return ex / np.sum(ex)


def preprocess_image(image_path: Path, size: int = 224) -> np.ndarray:
    with Image.open(image_path) as im:
        img = ImageOps.exif_transpose(im).convert("RGB")
    w, h = img.size
    scale = size / min(w, h)
    nw, nh = max(size, round(w * scale)), max(size, round(h * scale))
    img = img.resize((nw, nh), Image.Resampling.BICUBIC)
    left, top = (nw - size) // 2, (nh - size) // 2
    img = img.crop((left, top, left + size, top + size))
    arr = np.asarray(img, dtype=np.float32) / 255.0
    arr = np.transpose(arr, (2, 0, 1))
    arr = (arr - CLIP_MEAN) / CLIP_STD
    return arr[None, ...]


def enrich_from_db(conn: sqlite3.Connection, scientific_name: str) -> dict[str, Any] | None:
    row = conn.execute(
        "SELECT plant_id, scientific_name, sanskrit_name, telugu_name, common_name, botanical_family FROM medicinal_plant_master WHERE LOWER(scientific_name) = LOWER(?) LIMIT 1",
        (scientific_name,),
    ).fetchone()
    if not row:
        return None
    pid = row["plant_id"]
    prop_rows = conn.execute(
        """
        SELECT
            property_id, entity_title, plant_part_context,
            rasa, guna, virya, vipaka, prabhava, dosha_summary, karma,
            has_conflict_for_species, conflict_details, source_dataset
        FROM ayurvedic_properties
        WHERE plant_id = ?
        ORDER BY
            (
                CASE WHEN rasa IS NOT NULL AND TRIM(rasa) != '' THEN 2 ELSE 0 END +
                CASE WHEN virya IS NOT NULL AND TRIM(virya) != '' THEN 2 ELSE 0 END +
                CASE WHEN guna IS NOT NULL AND TRIM(guna) != '' THEN 1 ELSE 0 END +
                CASE WHEN vipaka IS NOT NULL AND TRIM(vipaka) != '' THEN 1 ELSE 0 END +
                CASE WHEN dosha_summary IS NOT NULL AND TRIM(dosha_summary) != '' THEN 1 ELSE 0 END +
                CASE WHEN karma IS NOT NULL AND TRIM(karma) != '' THEN 1 ELSE 0 END
            ) DESC,
            CASE WHEN plant_part_context IS NULL OR TRIM(plant_part_context) = '' THEN 0 ELSE 1 END ASC,
            property_id ASC
        """,
        (pid,),
    ).fetchall()
    prop_dicts = [dict(r) for r in prop_rows]
    # Primary row is the most complete documented Dravyaguna record; preserve any distinct
    # part-specific or conflicting rows (e.g. Neem seed Ushna vs Neem leaf Sheeta).
    primary_props = prop_dicts[0] if prop_dicts else None
    seen_profiles: set[tuple[Any, ...]] = set()
    distinct_props: list[dict[str, Any]] = []
    for p in prop_dicts:
        if not any(p.get(k) for k in ("rasa", "guna", "virya", "vipaka", "dosha_summary", "karma")):
            continue
        if distinct_props and not any(p.get(k) for k in ("rasa", "guna", "virya", "vipaka")):
            continue
        sig = (
            (p.get("plant_part_context") or "").strip().lower(),
            p.get("rasa"),
            p.get("guna"),
            p.get("virya"),
            p.get("vipaka"),
        )
        if sig not in seen_profiles:
            seen_profiles.add(sig)
            distinct_props.append(p)
    conflict_notes = sorted({
        p["conflict_details"].strip()
        for p in prop_dicts
        if p.get("has_conflict_for_species") and p.get("conflict_details") and p["conflict_details"].strip()
    })
    uses = [
        r[0] for r in conn.execute(
            "SELECT DISTINCT condition_or_use_standardized FROM traditional_uses WHERE plant_id = ? LIMIT 6",
            (pid,),
        )
    ]
    forms = [
        f"{r[0]} ({r[1]})" for r in conn.execute(
            """
            SELECT DISTINCT cf.formulation_name, cf.formulation_type
            FROM formulation_ingredients fi
            JOIN classical_formulations cf ON cf.formulation_id = fi.formulation_id
            WHERE fi.plant_id = ? AND cf.is_single_herb = 0
            LIMIT 5
            """,
            (pid,),
        )
    ]
    return {
        "plant_id": pid,
        "sanskrit_name": row["sanskrit_name"],
        "telugu_name": row["telugu_name"],
        "botanical_family": row["botanical_family"],
        "dravyaguna": primary_props,
        "dravyaguna_variants": distinct_props,
        "dravyaguna_conflict_notes": conflict_notes,
        "traditional_uses_sample": uses,
        "classical_formulations_sample": forms,
        "evidence_note": "Traditional/historical use only; NOT a scientifically proven cure.",
    }


class DualBioCLIPIdentifier:
    def __init__(
        self,
        vis_onnx: Path = VIS_ONNX,
        meta_391: Path = META_391_JSON,
        zs_emb: Path = ZS_EMB_NPY,
        zs_meta: Path = ZS_META_JSON,
        db_path: Path = DB_PATH,
        threads: int = 6,
    ) -> None:
        self.meta_391 = json.loads(meta_391.read_text(encoding="utf-8"))
        self.catalog_391 = self.meta_391["catalog"]
        self.zs_meta = json.loads(zs_meta.read_text(encoding="utf-8"))
        self.zs_species = self.zs_meta["species"]
        self.zs_emb = np.load(zs_emb).astype(np.float32)
        self.logit_scale = float(self.zs_meta.get("base_logit_scale", 98.8644790649414))
        self.db_path = db_path

        opts = ort.SessionOptions()
        opts.intra_op_num_threads = threads
        opts.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_ALL
        self.sess = ort.InferenceSession(str(vis_onnx), sess_options=opts, providers=["CPUExecutionProvider"])
        self.in_name = self.sess.get_inputs()[0].name

    def identify(self, image_path: str | Path, top_k: int = 5) -> dict[str, Any]:
        t0 = time.time()
        px = preprocess_image(Path(image_path))
        base_emb, _ayur_emb, logits_391 = self.sess.run(None, {self.in_name: px})
        dt_ms = (time.time() - t0) * 1000.0

        base_vec = base_emb[0].astype(np.float32)
        base_vec = base_vec / max(float(np.linalg.norm(base_vec)), 1e-8)

        # Primary 391 fine-tuned head
        probs_391 = softmax(logits_391[0])
        top_391_idx = np.argsort(-probs_391)[:top_k]

        # Open-world 1,357 Ayurveda zero-shot fallback
        zs_sims = base_vec @ self.zs_emb.T
        zs_probs = softmax(zs_sims * self.logit_scale)
        top_zs_idx = np.argsort(-zs_sims)[:top_k]

        conn = sqlite3.connect(f"file:{self.db_path}?mode=ro", uri=True)
        conn.row_factory = sqlite3.Row
        primary_hits = []
        for idx in top_391_idx:
            c = self.catalog_391[int(idx)]
            primary_hits.append({
                "mode": "FINE_TUNED_391_PRIMARY",
                "scientific_name": c["scientific_name"],
                "common_name": c["common_name"],
                "confidence": round(float(probs_391[int(idx)]), 4),
                "knowledge_db": enrich_from_db(conn, c["scientific_name"]),
            })
        zs_hits = []
        for idx in top_zs_idx:
            s = self.zs_species[int(idx)]
            zs_hits.append({
                "mode": "OPEN_WORLD_ZERO_SHOT_1357_CANDIDATE",
                "plant_id": s["plant_id"],
                "scientific_name": s["scientific_name"],
                "common_name": s["common_name"],
                "telugu_name": s["telugu_name"] or None,
                "cosine_similarity": round(float(zs_sims[int(idx)]), 4),
                "relative_softmax_prob": round(float(zs_probs[int(idx)]), 4),
                "in_391_finetuned": s["in_391_finetuned"],
                "knowledge_db": enrich_from_db(conn, s["scientific_name"]),
            })
        conn.close()

        return {
            "image": str(image_path),
            "inference_ms": round(dt_ms, 1),
            "primary_391_finetuned": primary_hits,
            "open_world_1357_zero_shot": zs_hits,
            "disclaimer": "Zero-shot 1,357 predictions are unverified open-world candidates (lower certainty than the fine-tuned 391-species head). Verify with a qualified botanist.",
        }


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser()
    parser.add_argument("image", type=Path, help="Path to plant/leaf image")
    parser.add_argument("--top-k", type=int, default=5)
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()

    ident = DualBioCLIPIdentifier()
    res = ident.identify(args.image, top_k=args.top_k)
    if args.json:
        print(json.dumps(res, indent=2, ensure_ascii=False))
        return

    print(f"=== Image: {res['image']} ({res['inference_ms']} ms CPU) ===")
    print("\n[PRIMARY — Fine-tuned 391-species head]")
    for i, h in enumerate(res["primary_391_finetuned"], 1):
        kb = h["knowledge_db"]
        tel = f" | Telugu: {kb['telugu_name']}" if kb and kb.get("telugu_name") else ""
        print(f"  {i}. {h['scientific_name']} ({h['common_name']}) — conf={h['confidence']:.3f}{tel}")

    print("\n[OPEN-WORLD FALLBACK — Zero-shot 1,357 Ayurveda species (NO training)]")
    for i, h in enumerate(res["open_world_1357_zero_shot"], 1):
        tel = f" | Telugu: {h['telugu_name']}" if h.get("telugu_name") else ""
        tag = "[in 391]" if h["in_391_finetuned"] else "[NEW beyond 391]"
        print(f"  {i}. {h['scientific_name']} ({h['common_name'] or h['plant_id']}) {tag} — cos={h['cosine_similarity']:.4f}, prob={h['relative_softmax_prob']:.3f}{tel}")
        kb = h["knowledge_db"]
        if kb and kb.get("dravyaguna"):
            dg = kb["dravyaguna"]
            part_tag = f" [part: {dg['plant_part_context']}]" if dg.get("plant_part_context") else ""
            print(
                f"     Dravyaguna{part_tag}: Rasa={dg['rasa']} | Guna={dg['guna']} | "
                f"Virya={dg['virya']} | Vipaka={dg['vipaka']} | Dosha={dg['dosha_summary']}"
            )
            variants = kb.get("dravyaguna_variants") or []
            if len(variants) > 1:
                for v in variants[1:]:
                    v_part = v.get("plant_part_context") or v.get("entity_title") or "variant"
                    print(
                        f"       Alt ({v_part}): Rasa={v['rasa']} | Guna={v['guna']} | "
                        f"Virya={v['virya']} | Vipaka={v['vipaka']}"
                    )
            for note in kb.get("dravyaguna_conflict_notes") or []:
                print(f"       Part/source note: {note}")
    print(f"\nNote: {res['disclaimer']}")


if __name__ == "__main__":
    main()
