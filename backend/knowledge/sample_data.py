"""Clearly labelled DEMO placeholder records for Dataset 4 (no real medical claims)."""

from __future__ import annotations

from pathlib import Path

from .database import get_connection, init_database

DEMO_SAFETY_DISCLAIMER = (
    "DEMO PLACEHOLDER ONLY: Not validated medical advice. "
    "Consult a qualified healthcare professional before any topical or internal use."
)

DEMO_PLANTS: list[dict[str, str]] = [
    {
        "botanical_name": "Azadirachta indica",
        "common_name": "Neem",
        "ayurvedic_name": "Nimba",
        "demo_part_used": "Leaf (demo placeholder)",
        "safety_notice": f"{DEMO_SAFETY_DISCLAIMER} Avoid internal ingestion without supervision; patch-test topical forms.",
        "source_reference": "DEMO_REF: NCCIH / Ayurvedic Pharmacopoeia of India (placeholder pointer)",
    },
    {
        "botanical_name": "Curcuma longa",
        "common_name": "Turmeric",
        "ayurvedic_name": "Haridra",
        "demo_part_used": "Rhizome (demo placeholder)",
        "safety_notice": f"{DEMO_SAFETY_DISCLAIMER} May stain skin or interact with anticoagulants in high doses.",
        "source_reference": "DEMO_REF: NCCIH Herbs at a Glance - Turmeric (placeholder pointer)",
    },
    {
        "botanical_name": "Ocimum tenuiflorum",
        "common_name": "Holy Basil (Tulsi)",
        "ayurvedic_name": "Tulasi",
        "demo_part_used": "Leaf (demo placeholder)",
        "safety_notice": f"{DEMO_SAFETY_DISCLAIMER} Check pregnancy and medication precautions with a clinician.",
        "source_reference": "DEMO_REF: Ministry of AYUSH / PubMed monograph index (placeholder pointer)",
    },
    {
        "botanical_name": "Aloe vera",
        "common_name": "Aloe",
        "ayurvedic_name": "Kumari",
        "demo_part_used": "Leaf gel (demo placeholder)",
        "safety_notice": f"{DEMO_SAFETY_DISCLAIMER} External gel placeholder only; avoid broken/infected skin without evaluation.",
        "source_reference": "DEMO_REF: NCCIH Herbs at a Glance - Aloe Vera (placeholder pointer)",
    },
    {
        "botanical_name": "Centella asiatica",
        "common_name": "Gotu Kola",
        "ayurvedic_name": "Mandukaparni",
        "demo_part_used": "Whole herb / leaf (demo placeholder)",
        "safety_notice": f"{DEMO_SAFETY_DISCLAIMER} Potential liver/sedative precautions require clinical guidance.",
        "source_reference": "DEMO_REF: Ayurvedic Pharmacopoeia of India (placeholder pointer)",
    },
]

DEMO_MAPPINGS: list[dict[str, str]] = [
    {
        "botanical_name": "Azadirachta indica",
        "symptom_keyword": "itching",
        "traditional_context_note": "DEMO_PLACEHOLDER: Traditionally cataloged in Ayurvedic texts for skin-soothing topical study.",
        "safety_precaution": "Do not apply to deep wounds; discontinue on irritation.",
        "source_reference": "DEMO_REF: Dataset 4 Placeholder Record #101",
    },
    {
        "botanical_name": "Azadirachta indica",
        "symptom_keyword": "rash",
        "traditional_context_note": "DEMO_PLACEHOLDER: Placeholder association for non-validated test pipeline routing.",
        "safety_precaution": "Seek dermatological evaluation for spreading or febrile rashes.",
        "source_reference": "DEMO_REF: Dataset 4 Placeholder Record #102",
    },
    {
        "botanical_name": "Curcuma longa",
        "symptom_keyword": "redness",
        "traditional_context_note": "DEMO_PLACEHOLDER: Cataloged placeholder for inflammatory skin-redness test queries.",
        "safety_precaution": "Topical sensitivity possible; demo test entry only.",
        "source_reference": "DEMO_REF: Dataset 4 Placeholder Record #103",
    },
    {
        "botanical_name": "Curcuma longa",
        "symptom_keyword": "swelling",
        "traditional_context_note": "DEMO_PLACEHOLDER: Placeholder entry for swelling keyword matching.",
        "safety_precaution": "Acute or severe swelling requires medical assessment.",
        "source_reference": "DEMO_REF: Dataset 4 Placeholder Record #104",
    },
    {
        "botanical_name": "Aloe vera",
        "symptom_keyword": "dryness",
        "traditional_context_note": "DEMO_PLACEHOLDER: Placeholder association for dry/scaly skin test inputs.",
        "safety_precaution": "Verify absence of secondary infection before topical moisturizers.",
        "source_reference": "DEMO_REF: Dataset 4 Placeholder Record #105",
    },
    {
        "botanical_name": "Aloe vera",
        "symptom_keyword": "irritation",
        "traditional_context_note": "DEMO_PLACEHOLDER: Placeholder entry for mild surface irritation test inputs.",
        "safety_precaution": "Patch test first; demo test entry only.",
        "source_reference": "DEMO_REF: Dataset 4 Placeholder Record #106",
    },
    {
        "botanical_name": "Ocimum tenuiflorum",
        "symptom_keyword": "cough",
        "traditional_context_note": "DEMO_PLACEHOLDER: Placeholder association for respiratory keyword routing.",
        "safety_precaution": "Persistent cough or fever requires clinical diagnosis.",
        "source_reference": "DEMO_REF: Dataset 4 Placeholder Record #107",
    },
    {
        "botanical_name": "Centella asiatica",
        "symptom_keyword": "scaling",
        "traditional_context_note": "DEMO_PLACEHOLDER: Placeholder association for skin-scaling keyword matching.",
        "safety_precaution": "Chronic scaling lesions require professional evaluation.",
        "source_reference": "DEMO_REF: Dataset 4 Placeholder Record #108",
    },
]


def ensure_demo_data_seeded(db_path: Path | str | None = None) -> dict[str, int]:
    """Initialize Dataset 4 schema and insert idempotent demo records."""
    target = init_database(db_path)
    with get_connection(target) as conn:
        for plant in DEMO_PLANTS:
            conn.execute(
                """
                INSERT OR IGNORE INTO demo_plants (
                    botanical_name, common_name, ayurvedic_name,
                    demo_part_used, safety_notice, source_reference,
                    record_label, is_demo
                ) VALUES (?, ?, ?, ?, ?, ?, 'DEMO_PLACEHOLDER_RECORD', 1)
                """,
                (
                    plant["botanical_name"],
                    plant["common_name"],
                    plant["ayurvedic_name"],
                    plant["demo_part_used"],
                    plant["safety_notice"],
                    plant["source_reference"],
                ),
            )

        for mapping in DEMO_MAPPINGS:
            row = conn.execute(
                "SELECT id FROM demo_plants WHERE botanical_name = ?",
                (mapping["botanical_name"],),
            ).fetchone()
            if row is None:
                continue
            conn.execute(
                """
                INSERT OR IGNORE INTO demo_symptom_mappings (
                    plant_id, symptom_keyword, traditional_context_note,
                    safety_precaution, source_reference, record_label, is_demo
                ) VALUES (?, ?, ?, ?, ?, 'DEMO_PLACEHOLDER_RECORD', 1)
                """,
                (
                    row["id"],
                    mapping["symptom_keyword"].lower(),
                    mapping["traditional_context_note"],
                    mapping["safety_precaution"],
                    mapping["source_reference"],
                ),
            )
        conn.commit()
        plant_count = conn.execute("SELECT COUNT(*) FROM demo_plants").fetchone()[0]
        mapping_count = conn.execute("SELECT COUNT(*) FROM demo_symptom_mappings").fetchone()[0]
    return {"plants": int(plant_count), "mappings": int(mapping_count)}
