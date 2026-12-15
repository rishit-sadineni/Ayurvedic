"""Unit tests for A2 Detail Analysis preprocessing and real byte/path handoff."""

from __future__ import annotations

import io
from pathlib import Path

import pytest
from PIL import Image

from backend.agents.a1_input_processing import A1InputProcessor
from backend.agents.a2_detail_analysis import A2DetailAnalyzer


def _make_png_bytes(size: tuple[int, int] = (320, 240)) -> bytes:
    buf = io.BytesIO()
    Image.new("RGB", size, color=(10, 120, 40)).save(buf, format="PNG")
    return buf.getvalue()


def test_a2_prepares_model_exact_preprocessing_and_real_bytes():
    plant_bytes = _make_png_bytes((400, 300))
    skin_bytes = _make_png_bytes((360, 360))
    a1 = A1InputProcessor().process(
        plant_image_bytes=plant_bytes,
        plant_filename="aloe.png",
        skin_image_bytes=skin_bytes,
        skin_filename="rash.png",
        symptoms_text="dryness and irritation",
    )
    a2_out = A2DetailAnalyzer().analyze(
        a1,
        plant_image_bytes=plant_bytes,
        skin_image_bytes=skin_bytes,
        persist_temp_files=True,
    )
    try:
        assert a2_out.is_placeholder is False
        assert a2_out.preprocessing_metadata["mode"] == "MODEL_EXACT_PREPROCESSING"
        assert a2_out.preprocessing_metadata["plant_image_pipeline"]["target_resolution"] == "224x224"
        assert a2_out.preprocessing_metadata["skin_image_pipeline"]["target_resolution"] == "288x288"

        a4_rt = a2_out.get_a4_runtime_payload()
        a5_rt = a2_out.get_a5_runtime_payload()
        assert a4_rt is not None and a4_rt["skin_image_bytes"] == skin_bytes
        assert a5_rt is not None and a5_rt["plant_image_bytes"] == plant_bytes
        assert Path(a4_rt["skin_image_path"]).is_file()
        assert Path(a5_rt["plant_image_path"]).is_file()
    finally:
        a2_out.cleanup_temp_files()


def test_a2_plant_only_omits_a4_payload():
    plant_bytes = _make_png_bytes()
    a1 = A1InputProcessor().process(plant_image_bytes=plant_bytes, plant_filename="tulsi.png")
    a2_out = A2DetailAnalyzer().analyze(a1, plant_image_bytes=plant_bytes, persist_temp_files=False)
    assert a2_out.a5_payload is not None
    assert a2_out.a4_payload is None


def test_a2_rejects_invalid_a1():
    invalid_a1 = A1InputProcessor().process()
    with pytest.raises(ValueError):
        A2DetailAnalyzer().analyze(invalid_a1)
