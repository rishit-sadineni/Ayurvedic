"""Unit tests for A2 Detail Analysis placeholder agent."""

from __future__ import annotations

import io
import pytest
from PIL import Image

from backend.agents.a1_input_processing import A1InputProcessor
from backend.agents.a2_detail_analysis import A2DetailAnalyzer


def _make_png_bytes() -> bytes:
    buf = io.BytesIO()
    Image.new("RGB", (32, 32), color=(10, 120, 40)).save(buf, format="PNG")
    return buf.getvalue()


def test_a2_preserves_input_and_prepares_payloads():
    a1 = A1InputProcessor().process(
        plant_image_bytes=_make_png_bytes(),
        plant_filename="aloe.png",
        symptoms_text="dryness and irritation",
    )
    a2_out = A2DetailAnalyzer().analyze(a1)
    assert a2_out.is_placeholder is True
    assert a2_out.original_input_preserved == a1
    assert a2_out.a4_payload is not None
    assert a2_out.a5_payload is not None
    assert a2_out.preprocessing_metadata["mode"] == "PLACEHOLDER_PREPROCESSING"


def test_a2_plant_only_omits_a4_payload():
    a1 = A1InputProcessor().process(plant_image_bytes=_make_png_bytes(), plant_filename="tulsi.png")
    a2_out = A2DetailAnalyzer().analyze(a1)
    assert a2_out.a5_payload is not None
    assert a2_out.a4_payload is None


def test_a2_rejects_invalid_a1():
    invalid_a1 = A1InputProcessor().process()
    with pytest.raises(ValueError):
        A2DetailAnalyzer().analyze(invalid_a1)
