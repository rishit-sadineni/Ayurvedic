"""Unit tests for A6 Symptom-Plant Mapping and Dataset 4 SQLite retrieval."""

from __future__ import annotations

from pathlib import Path

from backend.agents.a4_a5_adapters import A4AdapterResult, A5AdapterResult
from backend.agents.a6_symptom_plant_mapping import A6SymptomPlantMapper
from backend.knowledge.retrieval import list_demo_plants
from backend.knowledge.sample_data import ensure_demo_data_seeded


def test_dataset4_seeding_and_listing(tmp_path: Path):
    db = tmp_path / "demo.sqlite"
    counts = ensure_demo_data_seeded(db)
    assert counts["plants"] >= 5
    assert counts["mappings"] >= 8
    plants = list_demo_plants(db)
    assert all(p.is_demo and p.record_label == "DEMO_PLACEHOLDER_RECORD" for p in plants)


def test_a6_queries_sqlite_by_plant_and_symptoms(tmp_path: Path):
    db = tmp_path / "demo.sqlite"
    mapper = A6SymptomPlantMapper(db_path=db)
    a4 = A4AdapterResult(identified_symptoms=["itching"], confidence_scores={"itching": 0.7})
    a5 = A5AdapterResult(
        predicted_botanical_name="Azadirachta indica",
        predicted_common_name="Neem",
        confidence_score=0.74,
    )
    out = mapper.map_records(a4_result=a4, a5_result=a5)
    assert out.is_placeholder is True
    assert len(out.matched_records) >= 1
    assert any(r.botanical_name == "Azadirachta indica" for r in out.matched_records)
    assert out.safety_notices
    assert out.source_references
