"""Tests for real BioCLIP 2.5 plant inference, leaf catalog, and uncertain image handling."""

from __future__ import annotations

import io
from pathlib import Path

from fastapi.testclient import TestClient
from PIL import Image

from backend.agents.a4_a5_adapters import run_a5_adapter
from backend.knowledge.leaf_catalog import (
    get_bioclip_and_dataset_status,
    lookup_leaf_image_details,
    lookup_species_details,
)
from backend.main import app

PROJECT_ROOT = Path(__file__).resolve().parents[2]
NEEM_SAMPLE = PROJECT_ROOT / "medicinal_plant_dataset" / "images" / "test" / "Azadirachta_indica" / "LEAF_03829.jpg"


def test_pulled_leaf_catalog_and_real_a5_bioclip_inference():
    st = get_bioclip_and_dataset_status()
    assert st["dataset_pulled"] is True
    assert st["species_count"] == 391
    assert st["leaf_image_metadata_count"] >= 4900
    assert st["bioclip_live_inference_ready"] is True

    leaf = lookup_leaf_image_details("LEAF_03829.jpg")
    assert leaf is not None
    assert leaf["scientific_name"] == "Azadirachta indica"

    species = lookup_species_details("Aloe vera")
    assert len(species) >= 1
    assert species[0]["scientific_name"] == "Aloe vera"

    # Real BioCLIP 2.5 inference (rename bytes without species hint to prove no filename heuristic is used).
    a5 = run_a5_adapter(
        {
            "plant_image_meta": {"filename": "unknown_upload.jpg", "width": 600, "height": 283},
            "plant_image_bytes": NEEM_SAMPLE.read_bytes(),
        }
    )
    assert a5.is_mock is False
    assert a5.real_model_available is True
    assert a5.predicted_botanical_name == "Azadirachta indica"
    assert a5.confidence_score is not None and a5.confidence_score > 0.7
    assert a5.leaf_details is not None
    assert a5.leaf_details["scientific_name"] == "Azadirachta indica"


def test_a5_flags_uncertain_or_non_plant_image():
    buf = io.BytesIO()
    Image.new("RGB", (224, 224), color=(180, 180, 180)).save(buf, format="PNG")
    a5 = run_a5_adapter(
        {
            "plant_image_meta": {"filename": "blank_wall.png", "width": 224, "height": 224},
            "plant_image_bytes": buf.getvalue(),
        }
    )
    assert a5.is_mock is False
    assert a5.is_uncertain is True


def test_leaf_catalog_endpoints():
    client = TestClient(app)
    r = client.get("/api/v1/knowledge/leaf-catalog?image_id=LEAF_03829.jpg&q=Azadirachta")
    assert r.status_code == 200
    body = r.json()
    assert body["status"]["species_count"] == 391
    assert body["image_match"]["image_id"] == "LEAF_03829"
    assert len(body["species_matches"]) >= 1

    r_img = client.get("/api/v1/knowledge/sample-leaf/LEAF_03829.jpg")
    assert r_img.status_code == 200
    assert len(r_img.content) > 1000
