"""Tests for AyurvedicOrchestrator routing across A1-A6, Web Research, and General Chat."""

from __future__ import annotations

from pathlib import Path

import pytest

from backend.llm.llm_service import ConversationStore, LLMUnavailableError
from backend.orchestrator import AyurvedicOrchestrator, PipelineValidationError

PROJECT_ROOT = Path(__file__).resolve().parents[2]
NEEM_SAMPLE = PROJECT_ROOT / "medicinal_plant_dataset" / "images" / "test" / "Azadirachta_indica" / "LEAF_03829.jpg"
ACNE_SAMPLE = PROJECT_ROOT / "skin_condition_dataset" / "images" / "test" / "COND_ACNE" / "SKIN_00527.jpg"


def test_orchestrator_plant_only_real_flow(tmp_path: Path):
    orch = AyurvedicOrchestrator(
        artifacts_dir=tmp_path / "artifacts",
        conversation_store=ConversationStore(),
        logs_dir=tmp_path / "logs",
    )
    res = orch.run_analysis(plant_image_bytes=NEEM_SAMPLE.read_bytes(), plant_filename="sample.jpg")
    assert res["routing_mode"] == "plant_only"
    assert res["execution_flow"] == ["A1", "A2", "A5", "A6", "A3"]
    assert res["agents"]["a4_symptom_identification"] is None
    assert res["plant_identification"]["predicted_botanical_name"] == "Azadirachta indica"
    assert res["plant_identification"]["confidence_score"] > 0.7


def test_orchestrator_symptoms_and_skin_real_flow(tmp_path: Path):
    orch = AyurvedicOrchestrator(
        artifacts_dir=tmp_path / "artifacts",
        conversation_store=ConversationStore(),
        logs_dir=tmp_path / "logs",
    )
    res = orch.run_analysis(
        skin_image_bytes=ACNE_SAMPLE.read_bytes(),
        skin_filename="face.jpg",
        symptoms_text="itching and acne pimples",
    )
    assert res["routing_mode"] == "symptoms_only"
    assert res["execution_flow"] == ["A1", "A2", "A4", "A6", "A3"]
    assert res["agents"]["a5_plant_identification"] is None
    assert res["symptom_analysis"]["skin_analysis"]["top_prediction"] == "Acne"
    assert len(res["knowledge_mapping"]["matched_records"]) >= 1


def test_orchestrator_combined_real_flow(tmp_path: Path):
    orch = AyurvedicOrchestrator(
        artifacts_dir=tmp_path / "artifacts",
        conversation_store=ConversationStore(),
        logs_dir=tmp_path / "logs",
    )
    res = orch.run_analysis(
        plant_image_bytes=NEEM_SAMPLE.read_bytes(),
        plant_filename="leaf.jpg",
        skin_image_bytes=ACNE_SAMPLE.read_bytes(),
        skin_filename="skin.jpg",
        symptoms_text="redness and acne",
    )
    assert res["routing_mode"] == "combined"
    assert res["execution_flow"] == ["A1", "A2", "A4 + A5", "A6", "A3"]
    assert res["plant_identification"]["predicted_botanical_name"] == "Azadirachta indica"
    assert res["symptom_analysis"]["skin_analysis"]["top_prediction"] == "Acne"


def test_orchestrator_botanical_query_and_honest_general_chat_block(tmp_path: Path):
    orch = AyurvedicOrchestrator(
        artifacts_dir=tmp_path / "artifacts",
        conversation_store=ConversationStore(),
        logs_dir=tmp_path / "logs",
    )

    bot = orch.run_analysis(symptoms_text="What are the Ayurvedic medicinal uses of Neem?")
    assert bot["routing_mode"] == "botanical_query"
    assert bot["execution_flow"] == ["A1", "A6", "A3"]
    assert any(r["scientific_name"] == "Azadirachta indica" for r in bot["knowledge_mapping"]["matched_records"])

    with pytest.raises(LLMUnavailableError):
        orch.run_analysis(symptoms_text="Explain Java constructors.")

    with pytest.raises(PipelineValidationError):
        orch.run_analysis()
