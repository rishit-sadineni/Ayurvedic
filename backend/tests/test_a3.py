"""Unit tests for A3 Explainable AI placeholder agent."""

from __future__ import annotations

from pathlib import Path

from backend.agents.a1_input_processing import A1InputProcessor
from backend.agents.a3_explainable_ai import A3ExplainableAI
from backend.agents.a4_a5_adapters import run_a4_adapter
from backend.agents.a6_symptom_plant_mapping import A6SymptomPlantMapper


def test_a3_reports_only_available_confidences_and_missing_info(tmp_path: Path):
    a1 = A1InputProcessor().process(symptoms_text="itching")
    a4 = run_a4_adapter({"symptom_tokens": a1.extracted_symptom_tokens})
    a6 = A6SymptomPlantMapper(db_path=tmp_path / "demo.sqlite").map_records(a4_result=a4, a5_result=None)

    a3_out = A3ExplainableAI().explain(a1_output=a1, a4_result=a4, a5_result=None, a6_output=a6)
    assert a3_out.is_placeholder is True
    assert "DEMO MODE" in a3_out.demo_mode_banner
    assert "a4_symptom_confidences" in a3_out.available_confidence_scores
    assert "a5_plant_confidence" not in a3_out.available_confidence_scores
    assert any("Plant image" in item for item in a3_out.missing_information)
    assert any("Skin image" in item for item in a3_out.missing_information)
    assert a3_out.source_references
