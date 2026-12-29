"""Prepare a leak-free, multi-source dataset manifest for Plant vs Human Skin vs Non-Plant Domain Detection.

Preserves original train/val/test splits of:
  - medicinal_plant_dataset (plant: 3,934 train / 553 val / 506 test across 391 species)
  - skin_condition_dataset (human_skin: 7,357 train / 297 val / 297 test across 12 conditions)

Supplements with:
  1. Disjoint Wikimedia Commons real photography across underrepresented botanical morphologies
     (flowers, cacti, fruits, trees/herbs, multi-plant scenes) and non-plant / hard negative scenes
     (vehicles, coffee mugs, electronics, red non-plant surfaces, indoor objects, healthy skin).
     Excludes `File:Hibiscus_rosa_-sinensis.jpg`, which is kept strictly as an unseen evaluation sample.
  2. Deterministic same-split synthetic UI/screenshot/text cards (`non_plant_other`).
  3. Deterministic same-split composite multi-plant and plant-beside-object scenes (`plant`), along
     with normalized bounding boxes of the plant regions for spatial evaluation.

Outputs:
  - bioclip_2_5_ayurvedic/domain_data/domain_manifest.csv
  - bioclip_2_5_ayurvedic/domain_data/supplementary/... (gitignored)
"""

from __future__ import annotations

import hashlib
import io
import json
import random
import re
import time
import urllib.error
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path
from typing import Any

import pandas as pd
from PIL import Image, ImageDraw, ImageOps

BASE_DIR = Path(__file__).resolve().parent
ROOT_DIR = BASE_DIR.parent
PLANT_DIR = ROOT_DIR / "medicinal_plant_dataset"
SKIN_DIR = ROOT_DIR / "skin_condition_dataset"
DOMAIN_DATA_DIR = BASE_DIR / "domain_data"
SUPPL_DIR = DOMAIN_DATA_DIR / "supplementary"
SYNTH_DIR = DOMAIN_DATA_DIR / "synthetic"

EXCLUDED_TITLES = {
    "File:Hibiscus rosa -sinensis.jpg",
    "File:Hibiscus_rosa_-sinensis.jpg",
}

# (slug, query, domain_label, organ_tags, target_count)
# organ_tags comma-separated among: flower, leaf, herb_foliage, tree_woody, succulent_cactus, fruit, multi_plant, mixed_scene, non_plant, ui_screen, healthy_skin
WIKIMEDIA_QUERIES: list[tuple[str, str, str, str, int]] = [
    # Botanical flowers (including crimson/red blossoms to directly address red-flower vs skin confusion)
    ("flower_hibiscus", "Hibiscus flower petals close up", "plant", "flower,herb_foliage", 18),
    ("flower_rose", "Red rose flower garden", "plant", "flower,herb_foliage", 18),
    ("flower_marigold", "Marigold Tagetes flower blossom", "plant", "flower,herb_foliage", 14),
    ("flower_lotus_jasmine", "Lotus Nelumbo flower water", "plant", "flower", 12),
    # Cacti & succulents
    ("plant_cactus", "Cactus spines desert plant", "plant", "succulent_cactus", 18),
    ("plant_aloe_succulent", "Aloe vera potted plant", "plant", "succulent_cactus,leaf", 14),
    # Trees, medicinal herbs & fruits
    ("plant_tree_neem", "Azadirachta indica neem tree", "plant", "tree_woody,leaf", 14),
    ("plant_herb_tulsi", "Ocimum tenuiflorum basil plant", "plant", "herb_foliage,leaf", 14),
    ("plant_fruits_branch", "Pomegranate mango fruit on tree branch", "plant", "fruit,leaf,tree_woody", 18),
    # Multi-plant & indoor plant-with-object scenes
    ("plant_indoor_pot", "Houseplant ceramic pot table window", "plant", "herb_foliage,mixed_scene", 18),
    ("plant_garden_multi", "Botanical garden flowerbed multiple plants", "plant", "flower,herb_foliage,multi_plant", 18),
    # Healthy skin negatives (normal human skin hands/arms/texture, not diseased lesions)
    ("skin_healthy", "Human hand palm skin texture close up", "human_skin", "healthy_skin", 18),
    ("skin_arm", "Human forearm skin close up", "human_skin", "healthy_skin", 14),
    # Non-plant objects & hard red/pink/textured negatives
    ("obj_red_car", "Red sports car automobile", "non_plant_other", "non_plant", 18),
    ("obj_red_fabric", "Red fabric leather texture close up", "non_plant_other", "non_plant", 16),
    ("obj_coffee_mug", "Coffee mug ceramic cup desk", "non_plant_other", "non_plant", 18),
    ("obj_laptop_desk", "Laptop computer keyboard wooden desk", "non_plant_other", "non_plant", 18),
    ("obj_building_street", "Brick building facade street architecture", "non_plant_other", "non_plant", 16),
    ("obj_animal_pet", "Domestic dog cat animal portrait", "non_plant_other", "non_plant", 18),
    ("obj_rocks_mineral", "Granite rock stone texture geology", "non_plant_other", "non_plant", 14),
]

SUBSET_RE = re.compile(r"[^a-zA-Z0-9._-]+")


def _safe_filename(title: str) -> str:
    stem = SUBSET_RE.sub("_", title.replace("File:", "").strip())
    return stem[:72]


def _urlopen_json(url: str, retries: int = 4) -> dict[str, Any]:
    for attempt in range(retries):
        try:
            req = urllib.request.Request(
                url,
                headers={"User-Agent": "AyurvedicBotanicalResearch/1.0 (https://github.com/rishit-sadineni/Ayurvedic)"},
            )
            with urllib.request.urlopen(req, timeout=20) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except urllib.error.HTTPError as exc:
            if exc.code in {429, 503} and attempt < retries - 1:
                wait_s = 3.0 * (attempt + 1)
                time.sleep(wait_s)
                continue
            raise
    return {}


def _search_wikimedia_urls(query: str, limit: int) -> list[tuple[str, str]]:
    search_url = "https://commons.wikimedia.org/w/api.php?" + urllib.parse.urlencode(
        {
            "action": "query",
            "list": "search",
            "srsearch": query,
            "srnamespace": 6,
            "srlimit": min(max(limit * 2, 12), 40),
            "format": "json",
        }
    )
    payload = _urlopen_json(search_url)
    titles = [
        item["title"]
        for item in payload.get("query", {}).get("search", [])
        if item.get("title")
        and item["title"] not in EXCLUDED_TITLES
        and "hibiscus rosa -sinensis" not in item["title"].lower()
        and not item["title"].lower().endswith((".svg", ".pdf", ".tif", ".tiff", ".webp", ".ogv", ".webm"))
    ]
    if not titles:
        return []

    time.sleep(1.5)
    info_url = "https://commons.wikimedia.org/w/api.php?" + urllib.parse.urlencode(
        {
            "action": "query",
            "titles": "|".join(titles[:28]),
            "prop": "imageinfo",
            "iiprop": "url|mime|size",
            "iiurlwidth": 480,
            "format": "json",
        }
    )
    info_data = _urlopen_json(info_url)

    out: list[tuple[str, str]] = []
    for page in info_data.get("query", {}).get("pages", {}).values():
        title = page.get("title", "")
        ii_list = page.get("imageinfo") or []
        if not ii_list:
            continue
        ii = ii_list[0]
        mime = (ii.get("mime") or "").lower()
        if mime not in {"image/jpeg", "image/png", "image/webp"}:
            continue
        thumb = ii.get("thumburl") or ii.get("url")
        if thumb:
            out.append((title, thumb))
        if len(out) >= limit:
            break
    return out


def _download_one(url: str, dst: Path) -> bool:
    if dst.exists() and dst.stat().st_size > 2048:
        return True
    dst.parent.mkdir(parents=True, exist_ok=True)
    for attempt in range(2):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "AyurvedicDomainTrainer/1.0"})
            with urllib.request.urlopen(req, timeout=20) as resp:
                raw = resp.read()
            with Image.open(io.BytesIO(raw)) as im:
                rgb = ImageOps.exif_transpose(im).convert("RGB")
                if min(rgb.size) < 64:
                    return False
                rgb.thumbnail((640, 640))
                rgb.save(dst, format="JPEG", quality=90)
            return True
        except Exception:
            time.sleep(0.4 * (attempt + 1))
    return False


# Fallback Wikipedia article photography per underrepresented slug (zero-rate-limit REST summary endpoint)
WIKIPEDIA_TOPIC_FALLBACK: dict[str, list[str]] = {
    "plant_fruits_branch": ["Pomegranate", "Mango", "Phyllanthus_emblica", "Guava", "Apple", "Orange_(fruit)", "Banana", "Lemon", "Fig", "Papaya"],
    "plant_indoor_pot": ["Houseplant", "Monstera_deliciosa", "Ficus_elastica", "Chlorophytum_comosum", "Epipremnum_aureum", "Dracaena_trifasciata", "Peace_lily", "Bonsai"],
    "plant_garden_multi": ["Botanical_garden", "Herb_garden", "Flowerbed", "Perennial_border", "Cottage_garden", "Rose_garden", "Greenhouse"],
    "skin_healthy": ["Human_skin", "Palm_(hand)", "Epidermis", "Dermatology", "Forearm", "Finger", "Elbow", "Wrist"],
    "obj_red_fabric": ["Red", "Velvet", "Brick", "Terracotta", "Crimson", "Silk", "Wool", "Ruby"],
    "obj_coffee_mug": ["Mug", "Coffee_cup", "Teacup", "Ceramic", "Espresso", "Tableware", "Kettle", "Pitcher_(container)"],
    "obj_laptop_desk": ["Laptop", "Computer_keyboard", "Computer_mouse", "Office_chair", "Wooden_table", "Smartphone", "Computer_monitor", "Desk"],
    "obj_animal_pet": ["Cat", "Dog", "Golden_Retriever", "Tabby_cat", "Robin", "Domestic_rabbit", "Butterfly", "Goldfish"],
}


def _fetch_wikipedia_fallback(slug: str) -> list[tuple[int, str, Path]]:
    topics = WIKIPEDIA_TOPIC_FALLBACK.get(slug, [])
    downloaded: list[tuple[int, str, Path]] = []
    for idx, topic in enumerate(topics):
        try:
            url = f"https://en.wikipedia.org/api/rest_v1/page/summary/{urllib.parse.quote(topic)}"
            data = _urlopen_json(url, retries=2)
            thumb = (data.get("thumbnail") or {}).get("source") or (data.get("originalimage") or {}).get("source")
            if not thumb:
                continue
            if thumb.lower().endswith(".svg") or ".svg.png" in thumb.lower():
                continue
            fname = f"wp_{idx:02d}_{_safe_filename(topic)}.jpg"
            dst = SUPPL_DIR / slug / fname
            if _download_one(thumb, dst):
                downloaded.append((idx, topic, dst))
        except Exception:
            continue
        time.sleep(0.15)
    return downloaded


def fetch_supplementary_wikimedia() -> list[dict[str, Any]]:
    records: list[dict[str, Any]] = []
    for slug, query, domain, tags, count in WIKIMEDIA_QUERIES:
        existing_dir = SUPPL_DIR / slug
        existing_files = sorted(existing_dir.glob("*.jpg")) if existing_dir.is_dir() else []
        if len(existing_files) >= 6:
            downloaded = [(i, p.name, p) for i, p in enumerate(existing_files)]
        elif slug in WIKIPEDIA_TOPIC_FALLBACK:
            downloaded = _fetch_wikipedia_fallback(slug)
            print(f"  [wp-fallback] {slug:20s} -> {len(downloaded)} images")
        else:
            time.sleep(2.5)
            try:
                candidates = _search_wikimedia_urls(query, count)
            except Exception as exc:
                print(f"[WARN] Wikimedia search failed for {slug}: {exc}")
                candidates = []

            tasks = []
            for idx, (title, url) in enumerate(candidates):
                fname = f"{idx:02d}_{_safe_filename(title)}.jpg"
                dst = SUPPL_DIR / slug / fname
                tasks.append((idx, title, url, dst))

            downloaded = []
            for idx, title, url, dst in tasks:
                time.sleep(0.25)
                if _download_one(url, dst):
                    downloaded.append((idx, title, dst))
            downloaded.sort(key=lambda x: x[0])

        # Deterministic 70 / 15 / 15 split sorted by content hash so val/test are strictly disjoint
        downloaded_sorted = sorted(
            downloaded,
            key=lambda x: hashlib.sha256(f"{slug}:{x[2].name}".encode()).hexdigest(),
        )
        n = len(downloaded_sorted)
        for pos, (_idx, _title, dst) in enumerate(downloaded_sorted):
            if pos < int(round(n * 0.70)):
                split = "train"
            elif pos < int(round(n * 0.85)):
                split = "val"
            else:
                split = "test"
            records.append(
                {
                    "image_path": str(dst.relative_to(ROOT_DIR)).replace("\\", "/"),
                    "domain": domain,
                    "split": split,
                    "source": f"wikimedia_{slug}",
                    "organ_tags": tags,
                    "species": "",
                    "plant_bboxes_json": "[]",
                }
            )
        print(f"  {slug:24s} -> {n} images ({domain})")
    return records


def generate_synthetic_ui_negatives(seed: int = 42) -> list[dict[str, Any]]:
    """Generate clean deterministic UI / chat / chart / flat screens per split (`non_plant_other`)."""
    rng = random.Random(seed)
    counts = {"train": 180, "val": 36, "test": 36}
    rows: list[dict[str, Any]] = []
    ui_dir = SYNTH_DIR / "ui_screens"
    ui_dir.mkdir(parents=True, exist_ok=True)

    for split, cnt in counts.items():
        for i in range(cnt):
            fname = ui_dir / f"{split}_ui_{i:03d}.png"
            if not fname.exists():
                w, h = 320, 320
                kind = i % 4
                if kind == 0:
                    # Dark/Light chat screen mockup
                    bg = (18, 28, 24) if i % 2 == 0 else (244, 246, 242)
                    img = Image.new("RGB", (w, h), bg)
                    draw = ImageDraw.Draw(img)
                    draw.rectangle([0, 0, w, 42], fill=(24, 61, 50))
                    y = 56
                    for b in range(5):
                        left = 18 if b % 2 == 0 else 96
                        right = 216 if b % 2 == 0 else 302
                        bubble_col = (42, 92, 70) if b % 2 == 0 else (225, 232, 224)
                        bh = rng.randint(24, 40)
                        draw.rounded_rectangle([left, y, right, y + bh], radius=10, fill=bubble_col)
                        draw.line([left + 10, y + 10, right - 14, y + 10], fill=(200, 210, 200), width=3)
                        y += bh + 12
                elif kind == 1:
                    # Chart / diagnostic dashboard grid
                    img = Image.new("RGB", (w, h), (250, 250, 248))
                    draw = ImageDraw.Draw(img)
                    for gx in range(30, w, 40):
                        draw.line([gx, 30, gx, h - 30], fill=(220, 224, 220), width=1)
                    for gy in range(30, h, 40):
                        draw.line([30, gy, w - 30, gy], fill=(220, 224, 220), width=1)
                    pts = [(30 + k * 25, rng.randint(60, 260)) for k in range(11)]
                    draw.line(pts, fill=(40, 120, 210), width=4)
                    for bx in range(45, 280, 35):
                        bh = rng.randint(40, 160)
                        draw.rectangle([bx, 280 - bh, bx + 20, 280], fill=(180, 60, 70))
                elif kind == 2:
                    # Solid or gradient block (hard negative incl. crimson/tan/blue)
                    c1 = (rng.randint(15, 245), rng.randint(15, 245), rng.randint(15, 245))
                    c2 = (max(0, c1[0] - 45), max(0, c1[1] - 45), max(0, c1[2] - 45))
                    img = Image.new("RGB", (w, h), c1)
                    draw = ImageDraw.Draw(img)
                    for row in range(h):
                        r = int(c1[0] + (c2[0] - c1[0]) * row / h)
                        g = int(c1[1] + (c2[1] - c1[1]) * row / h)
                        b = int(c1[2] + (c2[2] - c1[2]) * row / h)
                        draw.line([0, row, w, row], fill=(r, g, b))
                else:
                    # Table / document card
                    img = Image.new("RGB", (w, h), (255, 255, 255))
                    draw = ImageDraw.Draw(img)
                    for row in range(10):
                        y = 20 + row * 28
                        col = (240, 244, 242) if row % 2 == 0 else (255, 255, 255)
                        draw.rectangle([16, y, 304, y + 24], fill=col, outline=(210, 214, 212))
                        draw.line([24, y + 12, 160, y + 12], fill=(60, 70, 65), width=3)
                        draw.line([185, y + 12, 290, y + 12], fill=(110, 120, 115), width=2)
                img.save(fname, format="PNG")
            rows.append(
                {
                    "image_path": str(fname.relative_to(ROOT_DIR)).replace("\\", "/"),
                    "domain": "non_plant_other",
                    "split": split,
                    "source": "synthetic_ui",
                    "organ_tags": "non_plant,ui_screen",
                    "species": "",
                    "plant_bboxes_json": "[]",
                }
            )
    return rows


def generate_same_split_composites(base_rows: list[dict[str, Any]], seed: int = 123) -> list[dict[str, Any]]:
    """Build same-split multi-plant and plant-alongside-object composites strictly within train/val/test."""
    rng = random.Random(seed)
    comp_dir = SYNTH_DIR / "composites"
    comp_dir.mkdir(parents=True, exist_ok=True)
    out: list[dict[str, Any]] = []
    counts = {"train": 140, "val": 28, "test": 28}

    for split, total in counts.items():
        plants = [r for r in base_rows if r["split"] == split and r["domain"] == "plant"]
        objs = [
            r
            for r in base_rows
            if r["split"] == split and r["domain"] == "non_plant_other" and "ui_screen" not in r["organ_tags"]
        ]
        if len(plants) < 4 or not objs:
            continue

        for i in range(total):
            is_multi_plant = i % 2 == 0
            fname = comp_dir / f"{split}_{'multi' if is_multi_plant else 'mixed'}_{i:03d}.jpg"
            meta_json = comp_dir / f"{split}_{'multi' if is_multi_plant else 'mixed'}_{i:03d}.json"

            if fname.exists() and meta_json.exists():
                bboxes = json.loads(meta_json.read_text(encoding="utf-8"))
            else:
                canvas = Image.new("RGB", (384, 384), (236, 238, 234))
                bboxes = []
                if is_multi_plant:
                    # 2 distinct plant species side-by-side (or top/bottom) with neutral gap
                    p1, p2 = rng.sample(plants, 2)
                    with Image.open(ROOT_DIR / p1["image_path"]) as im1, Image.open(ROOT_DIR / p2["image_path"]) as im2:
                        im1_r = ImageOps.fit(ImageOps.exif_transpose(im1).convert("RGB"), (174, 340))
                        im2_r = ImageOps.fit(ImageOps.exif_transpose(im2).convert("RGB"), (174, 340))
                        canvas.paste(im1_r, (12, 22))
                        canvas.paste(im2_r, (198, 22))
                        bboxes = [
                            [round(12 / 384, 4), round(22 / 384, 4), round(186 / 384, 4), round(362 / 384, 4)],
                            [round(198 / 384, 4), round(22 / 384, 4), round(372 / 384, 4), round(362 / 384, 4)],
                        ]
                else:
                    # Plant occupying ~55% alongside an unrelated non-plant object
                    p1 = rng.choice(plants)
                    o1 = rng.choice(objs)
                    with Image.open(ROOT_DIR / p1["image_path"]) as imp, Image.open(ROOT_DIR / o1["image_path"]) as imo:
                        imo_r = ImageOps.fit(ImageOps.exif_transpose(imo).convert("RGB"), (384, 384))
                        canvas.paste(imo_r, (0, 0))
                        pw, ph = 220, 260
                        px = 16 if i % 4 == 1 else 148
                        py = 62
                        imp_r = ImageOps.fit(ImageOps.exif_transpose(imp).convert("RGB"), (pw, ph))
                        canvas.paste(imp_r, (px, py))
                        bboxes = [[round(px / 384, 4), round(py / 384, 4), round((px + pw) / 384, 4), round((py + ph) / 384, 4)]]
                canvas.save(fname, format="JPEG", quality=90)
                meta_json.write_text(json.dumps(bboxes), encoding="utf-8")

            out.append(
                {
                    "image_path": str(fname.relative_to(ROOT_DIR)).replace("\\", "/"),
                    "domain": "plant",
                    "split": split,
                    "source": f"synthetic_{'multi_plant' if is_multi_plant else 'mixed_plant_object'}",
                    "organ_tags": "multi_plant" if is_multi_plant else "mixed_scene",
                    "species": "",
                    "plant_bboxes_json": json.dumps(bboxes),
                }
            )
    return out


def main() -> None:
    DOMAIN_DATA_DIR.mkdir(parents=True, exist_ok=True)
    rows: list[dict[str, Any]] = []

    # 1. Existing medicinal_plant_dataset
    cat_df = pd.read_csv(PLANT_DIR / "species_catalog.csv")
    fam_by_cls = dict(zip(cat_df["class_label"], cat_df["botanical_family"]))
    plant_df = pd.read_csv(PLANT_DIR / "metadata.csv")
    for _, r in plant_df.iterrows():
        src = str(r["source"])
        cls = str(r["class_label"])
        fam = str(fam_by_cls.get(cls, r.get("botanical_family", "")))
        tags = []
        if src in {"Indian_Medicinal_Leaves_DIMPSAR_40", "AI-MedLeafX_Raw"}:
            tags.append("leaf")
        else:
            tags.append("herb_foliage")
        if fam in {"Cactaceae", "Crassulaceae", "Asphodelaceae"} or cls == "Aloe_vera":
            tags.append("succulent_cactus")
        rows.append(
            {
                "image_path": f"medicinal_plant_dataset/{r['image_path']}".replace("\\", "/"),
                "domain": "plant",
                "split": str(r["split"]),
                "source": src,
                "organ_tags": ",".join(tags),
                "species": cls,
                "plant_bboxes_json": "[[0.0,0.0,1.0,1.0]]",
            }
        )

    # 2. Existing skin_condition_dataset
    skin_df = pd.read_csv(SKIN_DIR / "metadata.csv")
    for _, r in skin_df.iterrows():
        rows.append(
            {
                "image_path": f"skin_condition_dataset/{r['image_path']}".replace("\\", "/"),
                "domain": "human_skin",
                "split": str(r["split"]),
                "source": str(r.get("source", "skin_condition_dataset")),
                "organ_tags": "lesion_skin",
                "species": str(r["condition_id"]),
                "plant_bboxes_json": "[]",
            }
        )

    print("Fetching supplementary Wikimedia images (disjoint splits)...")
    suppl_rows = fetch_supplementary_wikimedia()
    ui_rows = generate_synthetic_ui_negatives()
    comp_rows = generate_same_split_composites(rows + suppl_rows)

    all_rows = rows + suppl_rows + ui_rows + comp_rows
    df = pd.DataFrame(all_rows)
    manifest_path = DOMAIN_DATA_DIR / "domain_manifest.csv"
    df.to_csv(manifest_path, index=False)

    print(f"\nSaved {len(df)} total rows -> {manifest_path}")
    print(df.groupby(["split", "domain"]).size())


if __name__ == "__main__":
    main()
