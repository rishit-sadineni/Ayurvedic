"""Unit tests for A3 Explainable AI grounded factual explanation."""

from __future__ import annotations

from backend.agents.a1_input_processing import A1InputProcessor
from backend.agents.a3_explainable_ai import A3ExplainableAI
from backend.agents.a4_a5_adapters import run_a4_adapter
from backend.agents.a6_symptom_plant_mapping import A6SymptomPlantMapper


def test_a3_factual_summary_from_real_a4_and_a6_outputs():
    a1 = A1InputProcessor().process(symptoms_text="severe itching and scaly rash on elbows")
    a4 = run_a4_adapter({"symptoms_text": a1.symptoms_text, "symptom_tokens": a1.extracted_symptom_tokens})
    a6 = A6SymptomPlantMapper().map_records(a4_result=a4, a5_result=None)

    a3_out = A3ExplainableAI().explain(a1_output=a1, a4_result=a4, a5_result=None, a6_output=a6)
    assert a3_out.is_placeholder is False
    assert a3_out.llm_provider == "none"
    assert "ollama" not in a3_out.explanation_summary.lower()
    assert "Symptom Assessment" in a3_out.explanation_summary
    assert a3_out.source_references
