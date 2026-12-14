"""Tests for AyurvedicOrchestrator routing flows and external research workflow."""

from __future__ import annotations

import io
from pathlib import Path

import pytest
from PIL import Image

from backend.orchestrator import AyurvedicOrchestrator, PipelineValidationError


def _png() -> bytes:
    buf = io.BytesIO()
    Image.new("RGB", (48, 48), color=(0, 128, 0)).save(buf, format="PNG")
    return buf.getvalue()


def test_orchestrator_plant_only_flow(tmp_path: Path):
    orch = AyurvedicOrchestrator(db_path=tmp_path / "db.sqlite", artifacts_dir=tmp_path / "artifacts", logs_dir=tmp_path / "logs")
    res = orch.run_analysis(plant_image_bytes=_png(), plant_filename="turmeric_root.png")
    assert res["routing_mode"] == "plant_only"
    assert res["execution_flow"] == ["A1", "A2", "A5", "A6", "A3"]
    assert res["agents"]["a4_symptom_identification"] is None
    assert res["agents"]["a5_plant_identification"]["predicted_botanical_name"] == "Curcuma longa"
    loaded = orch.get_artifact(res["artifact_id"])
    assert loaded["artifact_id"] == res["artifact_id"]


def test_orchestrator_symptoms_only_flow(tmp_path: Path):
    orch = AyurvedicOrchestrator(db_path=tmp_path / "db.sqlite", artifacts_dir=tmp_path / "artifacts", logs_dir=tmp_path / "logs")
    res = orch.run_analysis(symptoms_text="itching and rash")
    assert res["routing_mode"] == "symptoms_only"
    assert res["execution_flow"] == ["A1", "A2", "A4", "A6", "A3"]
    assert res["agents"]["a5_plant_identification"] is None
    assert res["agents"]["a4_symptom_identification"] is not None
    assert len(res["agents"]["a6_symptom_plant_mapping"]["matched_records"]) >= 1


def test_orchestrator_combined_flow(tmp_path: Path):
    orch = AyurvedicOrchestrator(db_path=tmp_path / "db.sqlite", artifacts_dir=tmp_path / "artifacts", logs_dir=tmp_path / "logs")
    res = orch.run_analysis(
        plant_image_bytes=_png(),
        plant_filename="neem.png",
        skin_image_bytes=_png(),
        skin_filename="skin.png",
        symptoms_text="itching",
    )
    assert res["routing_mode"] == "combined"
    assert res["execution_flow"] == ["A1", "A2", "A4 + A5", "A6", "A3"]
    assert res["agents"]["a4_symptom_identification"] is not None
    assert res["agents"]["a5_plant_identification"] is not None


def test_orchestrator_validation_and_research_separation(tmp_path: Path):
    orch = AyurvedicOrchestrator(db_path=tmp_path / "db.sqlite", artifacts_dir=tmp_path / "artifacts", logs_dir=tmp_path / "logs")
    with pytest.raises(PipelineValidationError):
        orch.run_analysis()

    research = orch.run_external_research(query="Azadirachta indica")
    assert research["verified"] is False
    assert research["kept_separate_from_dataset4"] is True
    assert research["search_result"]["is_mock"] is True
