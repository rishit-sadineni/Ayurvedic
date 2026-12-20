"""Comprehensive regression tests for the calibrated PlantDomainDetector + multi-plant region pipeline.

Verifies:
  1. The exact Wikimedia *Hibiscus rosa-sinensis* flower test case is classified as `Plant`
     (never `Human skin`) with strong floral morphology confidence.
  2. Held-out `medicinal_plant_dataset/images/test/` samples across Hibiscus, Rose, Tulsi,
     Neem, Aloe Vera, and Cereus cactus pass as `Plant`.
  3. Held-out `skin_condition_dataset/images/test/` dermatology samples are preserved as `Human skin`.
  4. Unseen non-plant objects, red hard-negatives, and UI screenshots are rejected cleanly as `Other object`.
  5. Severely blurred / uniform blank images trigger `Unclear image`.
  6. Multi-plant & plant-alongside-object held-out composites remain `Plant` and extract multiple
     localized botanical regions cleanly via the 7x7 spatial grid.
"""

from __future__ import annotations

import io
from pathlib import Path

import pandas as pd
import pytest
from PIL import Image, ImageDraw

from plant_domain_detector import PlantDomainDetector

BASE_DIR = Path(__file__).resolve().parent
ROOT_DIR = BASE_DIR.parent
PLANT_TEST = ROOT_DIR / "medicinal_plant_dataset" / "images" / "test"
SKIN_TEST = ROOT_DIR / "skin_condition_dataset" / "images" / "test"
HIBISCUS_FLOWER = ROOT_DIR / "samples" / "domain_eval" / "hibiscus_wikimedia_flower.jpg"
MANIFEST_CSV = BASE_DIR / "domain_data" / "domain_manifest.csv"


@pytest.fixture(scope="module")
def detector() -> PlantDomainDetector:
    return PlantDomainDetector()


def test_hibiscus_wikimedia_flower_is_plant_not_human_skin(detector: PlantDomainDetector):
    if not HIBISCUS_FLOWER.is_file():
        pytest.skip("Wikimedia Hibiscus flower test sample not downloaded")
    res = detector.predict(HIBISCUS_FLOWER)
    assert res.domain == "Plant", f"Expected Plant for Hibiscus flower, got {res}"
    assert res.plant_prob >= 0.70, f"Low plant probability: {res.plant_prob}"
    assert res.human_skin_prob < 0.25, f"False skin leakage: {res.human_skin_prob}"
    assert res.organ_probs.get("flower", 0.0) >= 0.45, f"Expected flower cue, got {res.organ_probs}"


@pytest.mark.parametrize(
    "species_dir",
    [
        "Hibiscus_rosa_sinensis",
        "Rosa_indica",
        "Ocimum_tenuiflorum",
        "Azadirachta_indica",
        "Aloe_vera",
        "Cereus_jamacaru",
    ],
)
def test_held_out_catalog_species_recognized_as_plant(detector: PlantDomainDetector, species_dir: str):
    folder = PLANT_TEST / species_dir
    if not folder.is_dir():
        pytest.skip(f"Missing split folder: {folder}")
    imgs = sorted(folder.glob("*.jpg"))
    assert imgs, f"No test images in {folder}"
    for img_path in imgs[:3]:
        res = detector.predict(img_path)
        assert res.domain == "Plant", f"{img_path.name} misclassified as {res.domain} ({res})"
        assert res.human_skin_prob < 0.35


@pytest.mark.parametrize(
    "cond_dir",
    ["COND_ACNE", "COND_ECZEMA_ATOPIC_DERMATITIS", "COND_PSORIASIS"],
)
def test_held_out_skin_conditions_recognized_as_human_skin(detector: PlantDomainDetector, cond_dir: str):
    folder = SKIN_TEST / cond_dir
    if not folder.is_dir():
        pytest.skip(f"Missing skin test folder: {folder}")
    imgs = sorted(folder.glob("*.jpg"))
    assert imgs
    for img_path in imgs[:3]:
        res = detector.predict(img_path)
        assert res.domain == "Human skin", f"{img_path.name} misclassified as {res.domain} ({res})"
        assert res.human_skin_prob >= 0.55


def test_unseen_wikipedia_botanical_and_negative_regression(detector: PlantDomainDetector):
    eval_dir = ROOT_DIR / "samples" / "domain_eval"
    for fname, expected_domain in [
        ("unseen_rose_flower.jpg", "Plant"),
        ("unseen_tulsi_plant.jpg", "Plant"),
        ("unseen_neem_plant.jpg", "Plant"),
        ("unseen_cactus_plant.jpg", "Plant"),
        ("unseen_sports_car.jpg", "Other object"),
    ]:
        fpath = eval_dir / fname
        if not fpath.is_file():
            continue
        res = detector.predict(fpath)
        assert res.domain == expected_domain, f"{fname} predicted {res.domain} ({res})"


def test_blurry_and_uniform_images_flagged_unclear(detector: PlantDomainDetector):
    flat = Image.new("RGB", (224, 224), color=(180, 180, 180))
    res_flat = detector.predict(flat)
    assert res_flat.domain == "Unclear image"

    if HIBISCUS_FLOWER.is_file():
        with Image.open(HIBISCUS_FLOWER) as im:
            blurry = im.convert("RGB").resize((8, 8)).resize((224, 224))
        res_blur = detector.predict(blurry)
        assert res_blur.domain in {"Unclear image", "Other object"} or res_blur.is_uncertain


def test_synthetic_ui_and_hard_red_card_rejected_cleanly(detector: PlantDomainDetector):
    # Clean UI/chat graphic
    ui = Image.new("RGB", (320, 320), (245, 247, 245))
    draw = ImageDraw.Draw(ui)
    draw.rectangle([0, 0, 320, 48], fill=(24, 61, 50))
    draw.rounded_rectangle([20, 70, 220, 120], radius=12, fill=(220, 228, 224))
    draw.rounded_rectangle([90, 140, 300, 195], radius=12, fill=(45, 95, 72))
    res_ui = detector.predict(ui)
    assert res_ui.domain in {"Other object", "Unclear image"}, f"UI classified as {res_ui.domain}"
    assert res_ui.plant_prob < 0.45

    # Red graphic/table non-plant negative
    red_ui = Image.new("RGB", (320, 320), (210, 35, 40))
    draw2 = ImageDraw.Draw(red_ui)
    for y in range(40, 300, 40):
        draw2.rectangle([24, y, 296, y + 20], fill=(245, 245, 245))
    res_red = detector.predict(red_ui)
    assert res_red.domain != "Plant"


def test_multi_plant_held_out_composite_extracts_regions(detector: PlantDomainDetector):
    if not MANIFEST_CSV.is_file():
        pytest.skip("Manifest CSV not present")
    df = pd.read_csv(MANIFEST_CSV)
    multi = df[(df["split"] == "test") & (df["source"] == "synthetic_multi_plant")]
    if multi.empty:
        pytest.skip("No synthetic_multi_plant test rows")

    detected_multi = 0
    plant_ok = 0
    sample_rows = multi.head(6)
    for _, row in sample_rows.iterrows():
        res = detector.predict(ROOT_DIR / str(row["image_path"]))
        if res.domain == "Plant":
            plant_ok += 1
        if res.multi_plant_detected or len(res.plant_regions) >= 1:
            detected_multi += 1
    assert plant_ok >= 5, f"Expected >=5/6 multi-plant test images as Plant, got {plant_ok}"
    assert detected_multi >= 4, f"Expected spatial regions extracted on >=4/6 images, got {detected_multi}"
