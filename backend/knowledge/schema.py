"""SQLite schema and Pydantic models for Dataset 4 (DEMO TEST RECORDS ONLY)."""

from __future__ import annotations

from pydantic import BaseModel, Field

PLANTS_TABLE_SQL = """
CREATE TABLE IF NOT EXISTS demo_plants (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    botanical_name TEXT NOT NULL UNIQUE,
    common_name TEXT NOT NULL,
    ayurvedic_name TEXT NOT NULL,
    demo_part_used TEXT NOT NULL,
    safety_notice TEXT NOT NULL,
    source_reference TEXT NOT NULL,
    record_label TEXT NOT NULL DEFAULT 'DEMO_PLACEHOLDER_RECORD',
    is_demo INTEGER NOT NULL DEFAULT 1
);
"""

SYMPTOM_MAPPINGS_TABLE_SQL = """
CREATE TABLE IF NOT EXISTS demo_symptom_mappings (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    plant_id INTEGER NOT NULL,
    symptom_keyword TEXT NOT NULL,
    traditional_context_note TEXT NOT NULL,
    safety_precaution TEXT NOT NULL,
    source_reference TEXT NOT NULL,
    record_label TEXT NOT NULL DEFAULT 'DEMO_PLACEHOLDER_RECORD',
    is_demo INTEGER NOT NULL DEFAULT 1,
    FOREIGN KEY (plant_id) REFERENCES demo_plants(id) ON DELETE CASCADE,
    UNIQUE (plant_id, symptom_keyword)
);
"""


class DemoPlantRecord(BaseModel):
    """Structured Dataset 4 plant record (demo only, not validated clinical guidance)."""

    id: int
    botanical_name: str
    common_name: str
    ayurvedic_name: str
    demo_part_used: str
    safety_notice: str
    source_reference: str
    record_label: str = "DEMO_PLACEHOLDER_RECORD"
    is_demo: bool = True


class DemoSymptomMappingRecord(BaseModel):
    """Structured Dataset 4 symptom-to-plant mapping record (demo only)."""

    mapping_id: int
    botanical_name: str
    common_name: str
    ayurvedic_name: str
    symptom_keyword: str
    traditional_context_note: str
    safety_precaution: str
    source_reference: str
    record_label: str = "DEMO_PLACEHOLDER_RECORD"
    is_demo: bool = True
    matched_by: list[str] = Field(default_factory=list)
