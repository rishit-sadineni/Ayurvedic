"""Unit tests for A1 Input Processing placeholder agent."""

from __future__ import annotations

import io
from PIL import Image

from backend.agents.a1_input_processing import A1InputProcessor


def _make_png_bytes(color: tuple[int, int, int] = (34, 139, 34)) -> bytes:
    buf = io.BytesIO()
    Image.new("RGB", (64, 64), color=color).save(buf, format="PNG")
    return buf.getvalue()


def test_a1_plant_only_valid():
    a1 = A1InputProcessor()
    out = a1.process(plant_image_bytes=_make_png_bytes(), plant_filename="neem_leaf.png")
    assert out.valid is True
    assert out.is_placeholder is True
    assert out.routing_mode == "plant_only"
    assert out.plant_image is not None
    assert out.plant_image.image_format == "PNG"
    assert out.plant_image.width == 64


def test_a1_symptoms_only_valid():
    a1 = A1InputProcessor()
    out = a1.process(symptoms_text="Mild itching and redness on arm")
    assert out.valid is True
    assert out.routing_mode == "symptoms_only"
    assert "itching" in out.extracted_symptom_tokens
    assert "redness" in out.extracted_symptom_tokens


def test_a1_combined_valid():
    a1 = A1InputProcessor()
    out = a1.process(
        plant_image_bytes=_make_png_bytes(),
        plant_filename="turmeric.png",
        skin_image_bytes=_make_png_bytes((200, 120, 120)),
        skin_filename="arm_rash.png",
        symptoms_text="redness and swelling",
    )
    assert out.valid is True
    assert out.routing_mode == "combined"
    assert out.plant_image is not None
    assert out.skin_image is not None


def test_a1_rejects_empty_and_corrupt_image():
    a1 = A1InputProcessor()
    empty = a1.process()
    assert empty.valid is False
    assert empty.routing_mode == "invalid"

    corrupt = a1.process(plant_image_bytes=b"not-an-image", plant_filename="bad.png")
    assert corrupt.valid is False
    assert corrupt.validation_errors
