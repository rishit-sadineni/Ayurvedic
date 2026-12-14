"""Basic parameterized SQLite retrieval for Dataset 4 demo records."""

from __future__ import annotations

from pathlib import Path

from .database import get_connection
from .sample_data import ensure_demo_data_seeded
from .schema import DemoPlantRecord, DemoSymptomMappingRecord


def list_demo_plants(db_path: Path | str | None = None) -> list[DemoPlantRecord]:
    """Return all demo plant records from Dataset 4."""
    ensure_demo_data_seeded(db_path)
    with get_connection(db_path) as conn:
        rows = conn.execute(
            """
            SELECT id, botanical_name, common_name, ayurvedic_name,
                   demo_part_used, safety_notice, source_reference,
                   record_label, is_demo
            FROM demo_plants
            ORDER BY id ASC
            """
        ).fetchall()
    return [
        DemoPlantRecord(
            id=int(r["id"]),
            botanical_name=r["botanical_name"],
            common_name=r["common_name"],
            ayurvedic_name=r["ayurvedic_name"],
            demo_part_used=r["demo_part_used"],
            safety_notice=r["safety_notice"],
            source_reference=r["source_reference"],
            record_label=r["record_label"],
            is_demo=bool(r["is_demo"]),
        )
        for r in rows
    ]


def query_symptom_plant_mappings(
    plant_names: list[str] | None = None,
    symptom_keywords: list[str] | None = None,
    db_path: Path | str | None = None,
    limit: int = 10,
) -> list[DemoSymptomMappingRecord]:
    """Retrieve matching Dataset 4 demo mapping rows by plant name and/or symptom keywords."""
    ensure_demo_data_seeded(db_path)
    normalized_plants = [p.strip().lower() for p in (plant_names or []) if p.strip()]
    normalized_symptoms = [s.strip().lower() for s in (symptom_keywords or []) if s.strip()]

    if not normalized_plants and not normalized_symptoms:
        return []

    clauses: list[str] = []
    params: list[str] = []

    for p in normalized_plants:
        clauses.append(
            "(LOWER(p.botanical_name) LIKE ? OR LOWER(p.common_name) LIKE ? OR LOWER(p.ayurvedic_name) LIKE ?)"
        )
        like_p = f"%{p}%"
        params.extend([like_p, like_p, like_p])

    for s in normalized_symptoms:
        clauses.append("LOWER(m.symptom_keyword) LIKE ?")
        params.append(f"%{s}%")

    sql = f"""
        SELECT
            m.id AS mapping_id,
            p.botanical_name,
            p.common_name,
            p.ayurvedic_name,
            m.symptom_keyword,
            m.traditional_context_note,
            m.safety_precaution,
            m.source_reference,
            m.record_label,
            m.is_demo
        FROM demo_symptom_mappings m
        JOIN demo_plants p ON p.id = m.plant_id
        WHERE {" OR ".join(clauses)}
        ORDER BY m.id ASC
        LIMIT ?
    """
    with get_connection(db_path) as conn:
        rows = conn.execute(sql, [*params, limit]).fetchall()

    results: list[DemoSymptomMappingRecord] = []
    for r in rows:
        matched_by: list[str] = []
        b_lower = r["botanical_name"].lower()
        c_lower = r["common_name"].lower()
        a_lower = r["ayurvedic_name"].lower()
        s_lower = r["symptom_keyword"].lower()
        for p in normalized_plants:
            if p in b_lower or p in c_lower or p in a_lower:
                matched_by.append(f"plant:{p}")
        for s in normalized_symptoms:
            if s in s_lower:
                matched_by.append(f"symptom:{s}")
        results.append(
            DemoSymptomMappingRecord(
                mapping_id=int(r["mapping_id"]),
                botanical_name=r["botanical_name"],
                common_name=r["common_name"],
                ayurvedic_name=r["ayurvedic_name"],
                symptom_keyword=r["symptom_keyword"],
                traditional_context_note=r["traditional_context_note"],
                safety_precaution=r["safety_precaution"],
                source_reference=r["source_reference"],
                record_label=r["record_label"],
                is_demo=bool(r["is_demo"]),
                matched_by=matched_by,
            )
        )
    return results
