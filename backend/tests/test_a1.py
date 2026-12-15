"""Unit tests for A1 Input Processing agent."""

from __future__ import annotations

import io
from PIL import Image

from backend.agents.a1_input_processing import A1InputProcessor


def _make_png_bytes(size: tuple[int, int] = (160, 160), color: tuple[int, int, int] = (34, 139, 34)) -> bytes:
    buf = io.BytesIO()
    Image.new("RGB", size, color=color).save(buf, format="PNG")
    return buf.getvalue()


def test_a1_plant_only_valid():
    a1 = A1InputProcessor()
    out = a1.process(plant_image_bytes=_make_png_bytes(), plant_filename="leaf.png")
    assert out.valid is True
    assert out.is_placeholder is False
    assert out.routing_mode == "plant_only"
    assert out.plant_image is not None
    assert out.plant_image.image_format == "PNG"
    assert out.plant_image.width == 160


def test_a1_symptoms_only_valid():
    a1 = A1InputProcessor()
    out = a1.process(symptoms_text="Mild itching and redness on arm")
    assert out.valid is True
    assert out.routing_mode == "symptoms_only"
    assert "itching" in out.extracted_symptom_tokens
    assert "redness" in out.extracted_symptom_tokens


def test_a1_general_chat_and_external_research_routing():
    a1 = A1InputProcessor()
    math_out = a1.process(symptoms_text="What is 1+1?")
    assert math_out.valid is True
    assert math_out.routing_mode == "general_chat"

    name_out = a1.process(symptoms_text="What is your name?")
    assert name_out.valid is True
    assert name_out.routing_mode == "general_chat"

    java_out = a1.process(symptoms_text="Explain Java constructors.")
    assert java_out.valid is True
    assert java_out.routing_mode == "general_chat"

    botanical_out = a1.process(symptoms_text="What are the medicinal uses of Neem leaves?")
    assert botanical_out.valid is True
    assert botanical_out.routing_mode == "botanical_query"

    url_out = a1.process(symptoms_text="https://example.org/botany")
    assert url_out.valid is True
    assert url_out.routing_mode == "external_research"
    assert url_out.detected_urls == ["https://example.org/botany"]


def test_a1_combined_valid():
    a1 = A1InputProcessor()
    out = a1.process(
        plant_image_bytes=_make_png_bytes(),
        plant_filename="plant.png",
        skin_image_bytes=_make_png_bytes(color=(200, 120, 120)),
        skin_filename="arm_rash.png",
        symptoms_text="redness and swelling",
    )
    assert out.valid is True
    assert out.routing_mode == "combined"
    assert out.plant_image is not None
    assert out.skin_image is not None


def test_a1_rejects_empty_tiny_and_corrupt_image():
    a1 = A1InputProcessor()
    empty = a1.process()
    assert empty.valid is False
    assert empty.routing_mode == "invalid"

    corrupt = a1.process(plant_image_bytes=b"not-an-image", plant_filename="bad.png")
    assert corrupt.valid is False
    assert corrupt.validation_errors

    tiny = a1.process(plant_image_bytes=_make_png_bytes(size=(8, 8)), plant_filename="tiny.png")
    assert tiny.valid is False
    assert tiny.validation_errors
