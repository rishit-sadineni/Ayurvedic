"""Test fine-tuned BioCLIP 2.5 Huge against external online photos and external datasets for overfitting."""

from __future__ import annotations

import io
import json
import os
import random
from pathlib import Path

import numpy as np
import open_clip
import requests
import torch
import torch.nn.functional as F
from huggingface_hub import snapshot_download
from PIL import Image, ImageOps

from ayurvedic_adapter import AyurvedicAdapterHead, encode_prefix_tokens
from train_ayurvedic_bioclip import build_species_prompts, compute_text_prototypes

REPO_ID = "imageomics/bioclip-2.5-vith14"
MODEL_ID = f"hf-hub:{REPO_ID}"

ONLINE_SPECIES = [
    ("Azadirachta_indica", "Azadirachta indica"),
    ("Ocimum_tenuiflorum", "Ocimum tenuiflorum"),
    ("Withania_somnifera", "Withania somnifera"),
    ("Centella_asiatica", "Centella asiatica"),
    ("Aloe_vera", "Aloe vera"),
    ("Moringa_oleifera", "Moringa oleifera"),
    ("Phyllanthus_emblica", "Phyllanthus emblica"),
    ("Tinospora_cordifolia", "Tinospora cordifolia"),
    ("Hibiscus_rosa_sinensis", "Hibiscus rosa-sinensis"),
    ("Murraya_koenigii", "Murraya koenigii"),
]


def fetch_online_images(out_dir: Path, per_species: int = 2) -> list[dict]:
    out_dir.mkdir(parents=True, exist_ok=True)
    records = []
    headers = {"User-Agent": "BioCLIP25-Ayurvedic-Evaluator/1.0"}

    for cls_label, sci_name in ONLINE_SPECIES:
        fetched = 0
        # Try iNaturalist research-grade observations first
        try:
            r = requests.get(
                "https://api.inaturalist.org/v1/observations",
                params={
                    "taxon_name": sci_name,
                    "quality_grade": "research",
                    "photos": "true",
                    "per_page": 10,
                    "order_by": "votes",
                },
                headers=headers,
                timeout=15,
            )
            if r.ok:
                obs_list = r.json().get("results", [])
                random.Random(42).shuffle(obs_list)
                for obs in obs_list:
                    if fetched >= per_species:
                        break
                    photos = obs.get("photos") or []
                    if not photos:
                        continue
                    url = photos[0].get("url", "").replace("square.", "medium.")
                    if not url:
                        continue
                    img_resp = requests.get(url, headers=headers, timeout=15)
                    if not img_resp.ok:
                        continue
                    img = ImageOps.exif_transpose(
                        Image.open(io.BytesIO(img_resp.content))
                    ).convert("RGB")
                    fname = f"{cls_label}_inat_{obs.get('id')}.jpg"
                    fpath = out_dir / fname
                    img.save(fpath, format="JPEG", quality=92)
                    records.append(
                        {
                            "class_label": cls_label,
                            "scientific_name": sci_name,
                            "source": "iNaturalist",
                            "url": url,
                            "path": str(fpath),
                        }
                    )
                    fetched += 1
        except Exception as exc:
            print(f"iNaturalist fetch warning for {sci_name}: {exc}")

        # Fallback to Wikipedia REST summary image if needed
        if fetched == 0:
            try:
                wiki_title = sci_name.replace(" ", "_")
                w = requests.get(
                    f"https://en.wikipedia.org/api/rest_v1/page/summary/{wiki_title}",
                    headers=headers,
                    timeout=15,
                )
                if w.ok:
                    thumb = (w.json().get("originalimage") or w.json().get("thumbnail") or {}).get("source")
                    if thumb:
                        img_resp = requests.get(thumb, headers=headers, timeout=15)
                        if img_resp.ok:
                            img = ImageOps.exif_transpose(
                                Image.open(io.BytesIO(img_resp.content))
                            ).convert("RGB")
                            fname = f"{cls_label}_wiki.jpg"
                            fpath = out_dir / fname
                            img.save(fpath, format="JPEG", quality=92)
                            records.append(
                                {
                                    "class_label": cls_label,
                                    "scientific_name": sci_name,
                                    "source": "Wikipedia",
                                    "url": thumb,
                                    "path": str(fpath),
                                }
                            )
                            fetched += 1
            except Exception as exc:
                print(f"Wiki fetch warning for {sci_name}: {exc}")

    (out_dir / "manifest.json").write_text(json.dumps(records, indent=2), encoding="utf-8")
    return records


@torch.no_grad()
def evaluate_records(
    records: list[dict],
    class_to_idx: dict[str, int],
    idx_to_class: dict[int, str],
    model,
    preprocess,
    zs_prototypes: torch.Tensor,
    zs_scale: float,
    adapter: AyurvedicAdapterHead,
    device: torch.device,
    dtype: torch.dtype,
    batch_size: int = 32,
) -> dict:
    zs_top1, zs_top5 = 0, 0
    ft_top1, ft_top5 = 0, 0
    detailed = []

    for start in range(0, len(records), batch_size):
        batch = records[start : start + batch_size]
        tensors = []
        for rec in batch:
            with Image.open(rec["path"]) as im:
                img = ImageOps.exif_transpose(im).convert("RGB")
            tensors.append(preprocess(img))
        x_img = torch.stack(tensors).to(device=device, dtype=dtype)

        # Base zero-shot features
        zs_feats = model.encode_image(x_img).float()
        zs_feats = F.normalize(zs_feats, dim=-1)
        zs_logits = zs_scale * (zs_feats @ zs_prototypes.T)
        zs_probs = zs_logits.softmax(dim=-1).cpu().numpy()

        # Fine-tuned adapter logits
        prefix = encode_prefix_tokens(model.visual, x_img, split_idx=adapter.split_idx)
        with torch.amp.autocast("cuda", dtype=dtype, enabled=(device.type == "cuda")):
            ft_logits = adapter(prefix).float()
        ft_probs = ft_logits.softmax(dim=-1).cpu().numpy()

        for i, rec in enumerate(batch):
            true_cls = rec["class_label"]
            true_id = class_to_idx[true_cls]

            zs_order = np.argsort(zs_probs[i])[::-1]
            ft_order = np.argsort(ft_probs[i])[::-1]

            zs_pred = idx_to_class[int(zs_order[0])]
            ft_pred = idx_to_class[int(ft_order[0])]

            zs_ok1 = int(zs_order[0]) == true_id
            zs_ok5 = true_id in zs_order[:5]
            ft_ok1 = int(ft_order[0]) == true_id
            ft_ok5 = true_id in ft_order[:5]

            zs_top1 += int(zs_ok1)
            zs_top5 += int(zs_ok5)
            ft_top1 += int(ft_ok1)
            ft_top5 += int(ft_ok5)

            detailed.append(
                {
                    "true_class": true_cls,
                    "source": rec.get("source", "external"),
                    "path": rec["path"],
                    "zs_pred": zs_pred,
                    "zs_conf": round(float(zs_probs[i, zs_order[0]]), 4),
                    "zs_correct": bool(zs_ok1),
                    "zs_top5": bool(zs_ok5),
                    "ft_pred": ft_pred,
                    "ft_conf": round(float(ft_probs[i, ft_order[0]]), 4),
                    "ft_correct": bool(ft_ok1),
                    "ft_top5": bool(ft_ok5),
                }
            )

    n = max(len(records), 1)
    return {
        "total": len(records),
        "zero_shot": {
            "correct_top1": zs_top1,
            "top1_accuracy": round(zs_top1 / n, 4),
            "top5_accuracy": round(zs_top5 / n, 4),
        },
        "fine_tuned": {
            "correct_top1": ft_top1,
            "top1_accuracy": round(ft_top1 / n, 4),
            "top5_accuracy": round(ft_top5 / n, 4),
        },
        "details": detailed,
    }


def main() -> None:
    base = Path(__file__).resolve().parent
    repo_dir = base.parent / "medicinal_plant_dataset"
    if not (repo_dir / "metadata.csv").exists():
        repo_dir = base / "ayurvedic_repo"
    class_to_idx = json.loads((repo_dir / "class_to_idx.json").read_text(encoding="utf-8"))
    idx_to_class = {v: k for k, v in class_to_idx.items()}

    # 1. Fetch fresh random online images
    online_records = fetch_online_images(base / "benchmark_data" / "online_random_test", per_species=2)
    print(f"Fetched {len(online_records)} fresh random online photos.")

    # 2. Gather overlapping Plant100-CLS external samples (330 images across 22 species)
    p100_manifest = json.loads((base / "benchmark_data" / "plant100" / "manifest.json").read_text(encoding="utf-8"))
    p100_records = []
    for s in p100_manifest["samples"]:
        sci_key = s["scientific_name"].replace(" ", "_").replace("-", "_")
        cls_key = sci_key if sci_key in class_to_idx else (s["folder"] if s["folder"] in class_to_idx else None)
        if cls_key:
            p100_records.append(
                {
                    "class_label": cls_key,
                    "source": "Plant100-CLS",
                    "path": str(base / "benchmark_data" / "plant100" / s["relative_path"]),
                }
            )

    # 3. Gather overlapping Project-AgML external samples (450 images across 3 species)
    agml_manifest = json.loads((base / "benchmark_data" / "medicinal_leaves" / "manifest.json").read_text(encoding="utf-8"))
    agml_map = {
        "Azadirachta indica": "Azadirachta_indica",
        "Murraya koenigii": "Murraya_koenigii",
        "Mentha": "Mentha_spicata",
    }
    agml_records = []
    for s in agml_manifest["samples"]:
        cls_key = agml_map.get(s["scientific_name"])
        if cls_key and cls_key in class_to_idx:
            agml_records.append(
                {
                    "class_label": cls_key,
                    "source": "Project-AgML",
                    "path": str(base / "benchmark_data" / "medicinal_leaves" / s["relative_path"]),
                }
            )

    # Load BioCLIP 2.5 Huge & Fine-Tuned Ayurvedic Adapter
    try:
        snapshot_download(REPO_ID, local_files_only=True)
        os.environ.setdefault("HF_HUB_OFFLINE", "1")
    except Exception:
        pass

    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    dtype = torch.bfloat16 if device.type == "cuda" and torch.cuda.is_bf16_supported() else torch.float32

    model, _, preprocess = open_clip.create_model_and_transforms(MODEL_ID)
    tokenizer = open_clip.get_tokenizer(MODEL_ID)
    model = model.to(device=device, dtype=dtype)
    model.eval()

    prompts, _ = build_species_prompts(class_to_idx, repo_dir / "species_catalog.csv")
    zs_prototypes = compute_text_prototypes(model, tokenizer, prompts, device).to(device)
    zs_scale = float(model.logit_scale.exp().clamp(max=100.0).item())

    adapter, _ = AyurvedicAdapterHead.from_checkpoint(
        base / "models" / "bioclip25_ayurvedic_391.pt", model.visual, device, dtype
    )

    res_online = evaluate_records(
        online_records, class_to_idx, idx_to_class, model, preprocess, zs_prototypes, zs_scale, adapter, device, dtype
    )
    res_p100 = evaluate_records(
        p100_records, class_to_idx, idx_to_class, model, preprocess, zs_prototypes, zs_scale, adapter, device, dtype
    )
    res_agml = evaluate_records(
        agml_records, class_to_idx, idx_to_class, model, preprocess, zs_prototypes, zs_scale, adapter, device, dtype
    )

    summary = {
        "num_candidate_classes": len(class_to_idx),
        "fresh_online_inaturalist": res_online,
        "external_plant100_22species": {
            "total": res_p100["total"],
            "zero_shot": res_p100["zero_shot"],
            "fine_tuned": res_p100["fine_tuned"],
        },
        "external_agml_3species": {
            "total": res_agml["total"],
            "zero_shot": res_agml["zero_shot"],
            "fine_tuned": res_agml["fine_tuned"],
        },
    }
    (base / "benchmarks" / "overfit_external_results.json").write_text(
        json.dumps(summary, indent=2), encoding="utf-8"
    )

    print("\n=== EXTERNAL GENERALIZATION TEST (391-CLASS MODEL) ===")
    print(f"1. Fresh Online Photos ({res_online['total']} imgs): ZS Top-1={res_online['zero_shot']['top1_accuracy']*100:.1f}% (Top-5 {res_online['zero_shot']['top5_accuracy']*100:.1f}%)  |  FT Top-1={res_online['fine_tuned']['top1_accuracy']*100:.1f}% (Top-5 {res_online['fine_tuned']['top5_accuracy']*100:.1f}%)")
    print(f"2. External Plant100-CLS ({res_p100['total']} imgs, 22 spp): ZS Top-1={res_p100['zero_shot']['top1_accuracy']*100:.2f}% (Top-5 {res_p100['zero_shot']['top5_accuracy']*100:.2f}%)  |  FT Top-1={res_p100['fine_tuned']['top1_accuracy']*100:.2f}% (Top-5 {res_p100['fine_tuned']['top5_accuracy']*100:.2f}%)")
    print(f"3. External Project-AgML ({res_agml['total']} imgs, 3 spp): ZS Top-1={res_agml['zero_shot']['top1_accuracy']*100:.2f}% (Top-5 {res_agml['zero_shot']['top5_accuracy']*100:.2f}%)  |  FT Top-1={res_agml['fine_tuned']['top1_accuracy']*100:.2f}% (Top-5 {res_agml['fine_tuned']['top5_accuracy']*100:.2f}%)")
    print("\n--- Fresh Online Photos Breakdown ---")
    for d in res_online["details"]:
        print(f"  True: {d['true_class']:<24} | ZS: {d['zs_pred']:<24} ({d['zs_conf']*100:5.1f}%, {'OK' if d['zs_correct'] else 'MISS'}) | FT: {d['ft_pred']:<24} ({d['ft_conf']*100:5.1f}%, {'OK' if d['ft_correct'] else 'MISS'})")


if __name__ == "__main__":
    main()
