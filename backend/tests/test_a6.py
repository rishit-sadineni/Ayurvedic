"""Unit tests for A6 Symptom-Plant Mapping using real repository catalogs."""

from __future__ import annotations

from backend.agents.a4_a5_adapters import A4AdapterResult, A5AdapterResult
from backend.agents.a6_symptom_plant_mapping import A6SymptomPlantMapper


def test_a6_maps_real_species_catalog_and_safety_checks():
    mapper = A6SymptomPlantMapper()
    a4 = A4AdapterResult(
        identified_symptoms=["Acne", "itching"],
        confidence_scores={"Acne": 0.91},
        skin_condition_ids=["COND_ACNE", "COND_HERPES"],
        urgency_levels=["Urgent"],
        red_flags=["Rapidly spreading vesicles"],
    )
    a5 = A5AdapterResult(
        predicted_botanical_name="Azadirachta indica",
        predicted_common_name="Neem",
        confidence_score=0.93,
    )
    out = mapper.map_records(a4_result=a4, a5_result=a5)
    assert out.is_placeholder is False
    assert any(r["scientific_name"] == "Azadirachta indica" for r in out.matched_records)
    assert any("Urgent" in n or "SAFETY ALERT" in n for n in out.safety_notices)
    assert any("herpes" in n.lower() for n in out.safety_notices)
    assert any("species_catalog.csv" in ref for ref in out.source_references)
