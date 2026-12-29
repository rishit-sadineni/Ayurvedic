"""
AURVEDHA Backend Integration Query Helpers
==========================================
Sample Python functions for querying medicinal_plant_database.sqlite.
Uses only Python standard library (sqlite3, pathlib, typing).

All traditional uses and treatment descriptions carry source provenance and
must NOT be presented to end-users as scientifically proven cures.
"""

from __future__ import annotations

import sqlite3
from pathlib import Path
from typing import Any

DEFAULT_DB_PATH = Path(__file__).parent / "medicinal_plant_database.sqlite"


def _connect(db_path: str | Path = DEFAULT_DB_PATH) -> sqlite3.Connection:
    conn = sqlite3.connect(str(db_path))
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA foreign_keys = ON;")
    return conn


def search_plants_by_name(
    query: str,
    limit: int = 20,
    ayurveda_only: bool = False,
    db_path: str | Path = DEFAULT_DB_PATH,
) -> list[dict[str, Any]]:
    """
    Search plants by scientific name, Sanskrit name, Telugu name, common name,
    synonyms, or Nighantu slug (case-insensitive substring match).
    """
    q = f"%{query.strip()}%"
    sql = """
        SELECT
            plant_id, scientific_name, accepted_name_gbif, sanskrit_name,
            telugu_name, common_name, botanical_family, system_of_medicine,
            is_ayurveda_listed, iucn_red_list_category, verification_status,
            needs_manual_verification, source_datasets
        FROM medicinal_plant_master
        WHERE (
            scientific_name LIKE ?
            OR COALESCE(accepted_name_gbif, '') LIKE ?
            OR COALESCE(sanskrit_name, '') LIKE ?
            OR COALESCE(telugu_name, '') LIKE ?
            OR COALESCE(common_name, '') LIKE ?
            OR COALESCE(synonyms, '') LIKE ?
            OR COALESCE(nighantu_slugs, '') LIKE ?
        )
    """
    params: list[Any] = [q, q, q, q, q, q, q]
    if ayurveda_only:
        sql += " AND is_ayurveda_listed = 1"
    sql += """
        ORDER BY
            CASE WHEN LOWER(scientific_name) = LOWER(?) THEN 0
                 WHEN LOWER(COALESCE(sanskrit_name, '')) LIKE LOWER(?) THEN 1
                 ELSE 2 END,
            is_ayurveda_listed DESC,
            source_count DESC,
            scientific_name ASC
        LIMIT ?
    """
    params.extend([query.strip(), f"%{query.strip()}%", limit])
    with _connect(db_path) as conn:
        return [dict(r) for r in conn.execute(sql, params).fetchall()]


def get_ayurvedic_properties(
    plant_id: str,
    db_path: str | Path = DEFAULT_DB_PATH,
) -> list[dict[str, Any]]:
    """
    Retrieve Ayurvedic Dravyaguna properties (Rasa, Guna, Virya, Vipaka,
    Prabhava, Dosha effects, Karma, conflict flags, and provenance) for a plant_id.
    Note: NULL indicates the attribute was not documented in the downloaded datasets.
    """
    sql = """
        SELECT
            ap.property_id, ap.plant_id, p.scientific_name, ap.entity_title,
            ap.sanskrit_names, ap.plant_part_context, ap.rasa, ap.guna,
            ap.virya, ap.vipaka, ap.prabhava, ap.amidha_prabhav_raw,
            ap.vata_effect, ap.pitta_effect, ap.kapha_effect, ap.dosha_summary,
            ap.karma, ap.has_conflict_for_species, ap.conflict_details,
            ap.verification_status, ap.needs_manual_verification,
            ap.source_dataset, ap.source_reference
        FROM ayurvedic_properties ap
        LEFT JOIN medicinal_plant_master p ON p.plant_id = ap.plant_id
        WHERE ap.plant_id = ?
        ORDER BY ap.plant_part_context IS NOT NULL, ap.property_id
    """
    with _connect(db_path) as conn:
        return [dict(r) for r in conn.execute(sql, (plant_id,)).fetchall()]


def get_traditional_uses(
    plant_id: str,
    db_path: str | Path = DEFAULT_DB_PATH,
) -> list[dict[str, Any]]:
    """
    Retrieve documented traditional/historical uses for a plant_id.
    Always includes evidence_note clarifying traditional use != scientifically proven cure.
    """
    sql = """
        SELECT
            use_id, plant_id, plant_name_in_source, plant_part_used,
            condition_or_use_standardized, sanskrit_or_classical_term,
            imppat_tpu_id, api_formulation_ref, dosage_or_usage_context,
            use_category, evidence_note, verification_status,
            needs_manual_verification, source_dataset, source_reference
        FROM traditional_uses
        WHERE plant_id = ?
        ORDER BY use_category, condition_or_use_standardized
    """
    with _connect(db_path) as conn:
        return [dict(r) for r in conn.execute(sql, (plant_id,)).fetchall()]


def find_formulations_containing_plant(
    plant_id: str,
    include_single_herb_api: bool = False,
    formulation_type: str | None = None,
    db_path: str | Path = DEFAULT_DB_PATH,
) -> list[dict[str, Any]]:
    """
    Find classical polyherbal formulations (and optionally API single-herb monographs)
    containing a given plant_id, including plant part, quantity, classical treatise ref,
    preparation method (where documented), and verification flags.
    """
    sql = """
        SELECT
            cf.formulation_id, cf.formulation_name, cf.formulation_type,
            cf.dosage_subtype, cf.is_single_herb, cf.afi_part, cf.afi_entry,
            cf.classical_source_reference, cf.preparation_method,
            cf.dosage_and_anupana, cf.traditional_indications,
            fi.ingredient_name_original, fi.plant_part_used,
            fi.quantity_original, fi.substance_class,
            fi.verification_status AS ingredient_verification_status,
            fi.needs_manual_verification AS ingredient_needs_review,
            cf.source_dataset, cf.source_reference
        FROM formulation_ingredients fi
        JOIN classical_formulations cf ON cf.formulation_id = fi.formulation_id
        WHERE fi.plant_id = ?
    """
    params: list[Any] = [plant_id]
    if not include_single_herb_api:
        sql += " AND cf.is_single_herb = 0"
    if formulation_type:
        sql += " AND LOWER(cf.formulation_type) = LOWER(?)"
        params.append(formulation_type)
    sql += " ORDER BY cf.is_single_herb ASC, cf.formulation_type ASC, cf.formulation_name ASC"
    with _connect(db_path) as conn:
        return [dict(r) for r in conn.execute(sql, params).fetchall()]


def get_source_references(
    plant_id: str,
    reference_type: str | None = None,
    limit: int = 100,
    db_path: str | Path = DEFAULT_DB_PATH,
) -> list[dict[str, Any]]:
    """
    Retrieve original dataset names, GBIF/Wikidata/NCBI links, classical treatise
    citations, API ISBNs, CCRAS reports, and PubMed PMIDs for a plant_id.
    """
    sql = """
        SELECT
            source_ref_id, plant_id, entity_name, source_dataset,
            source_record_id, reference_type, citation_text,
            url_or_doi, publication_year, evidence_tier, verification_status
        FROM plant_source_references
        WHERE plant_id = ?
    """
    params: list[Any] = [plant_id]
    if reference_type:
        sql += " AND UPPER(reference_type) = UPPER(?)"
        params.append(reference_type)
    sql += " ORDER BY reference_type, publication_year DESC, source_ref_id LIMIT ?"
    params.append(limit)
    with _connect(db_path) as conn:
        return [dict(r) for r in conn.execute(sql, params).fetchall()]


if __name__ == "__main__":
    import json

    print("=== AURVEDHA Query Helpers Smoke Test ===")
    hits = search_plants_by_name("Ashwagandha", limit=3)
    print(f"1. search_plants_by_name('Ashwagandha'): {len(hits)} hits")
    if hits:
        pid = hits[0]["plant_id"]
        print("   Top hit:", hits[0]["plant_id"], hits[0]["scientific_name"], "| family:", hits[0]["botanical_family"])
        props = get_ayurvedic_properties(pid)
        print(f"2. get_ayurvedic_properties({pid}): {len(props)} profiles ->",
              [{k: p[k] for k in ("rasa", "guna", "virya", "vipaka", "dosha_summary")} for p in props])
        uses = get_traditional_uses(pid)
        print(f"3. get_traditional_uses({pid}): {len(uses)} uses | sample:",
              [u["condition_or_use_standardized"] for u in uses[:6]])
        forms = find_formulations_containing_plant(pid, include_single_herb_api=False)
        print(f"4. find_formulations_containing_plant({pid}, polyherbal): {len(forms)} formulations | sample:",
              [f"{f['formulation_name']} ({f['formulation_type']}, {f['quantity_original']})" for f in forms[:6]])
        refs = get_source_references(pid, limit=5)
        print(f"5. get_source_references({pid}): {len(refs)} sample refs ->",
              [(r["reference_type"], r["source_dataset"], r["source_record_id"]) for r in refs])
