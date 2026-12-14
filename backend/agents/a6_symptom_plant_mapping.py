"""A6 - Symptom-Plant Mapping Agent querying Dataset 4 SQLite (DEMO_DATABASE)."""

from __future__ import annotations

from pathlib import Path
from typing import TYPE_CHECKING

from pydantic import BaseModel, Field

from ..knowledge.retrieval import query_symptom_plant_mappings
from ..knowledge.schema import DemoSymptomMappingRecord
from .a4_a5_adapters import A4AdapterResult, A5AdapterResult

if TYPE_CHECKING:
    from ..logging_system.execution_tracker import ExecutionTracker


class A6Output(BaseModel):
    """Structured mapping output from Dataset 4 demo SQLite database."""

    agent: str = "A6_SymptomPlantMapping"
    execution_mode: str = "DEMO_DATABASE"
    is_placeholder: bool = True
    queried_plants: list[str] = Field(default_factory=list)
    queried_symptoms: list[str] = Field(default_factory=list)
    matched_records: list[DemoSymptomMappingRecord] = Field(default_factory=list)
    safety_notices: list[str] = Field(default_factory=list)
    source_references: list[str] = Field(default_factory=list)


class A6SymptomPlantMapper:
    """Queries Dataset 4 SQLite demo tables using A4/A5 outputs."""

    def __init__(self, db_path: Path | str | None = None) -> None:
        self.db_path = db_path

    def map_records(
        self,
        a4_result: A4AdapterResult | None = None,
        a5_result: A5AdapterResult | None = None,
        tracker: ExecutionTracker | None = None,
    ) -> A6Output:
        if tracker:
            tracker.record_agent_stage(
                "A6",
                "STARTED",
                execution_mode="DEMO_DATABASE",
                summary="Starting Dataset 4 SQLite knowledge retrieval",
            )
            tracker.record_agent_stage(
                "A6",
                "INPUT_RECEIVED",
                execution_mode="DEMO_DATABASE",
                summary=(
                    f"has_a4={a4_result is not None}, has_a5={a5_result is not None}"
                ),
            )
            tracker.record_agent_stage(
                "A6",
                "PROCESSING",
                execution_mode="DEMO_DATABASE",
                summary="Querying demo_plants and demo_symptom_mappings tables",
            )

        try:
            plants: list[str] = []
            if a5_result and a5_result.predicted_botanical_name:
                plants.append(a5_result.predicted_botanical_name)
            if a5_result and a5_result.predicted_common_name:
                plants.append(a5_result.predicted_common_name)

            symptoms = list(a4_result.identified_symptoms) if a4_result else []

            matches = query_symptom_plant_mappings(
                plant_names=plants,
                symptom_keywords=symptoms,
                db_path=self.db_path,
            )

            safety_notices: list[str] = []
            source_refs: list[str] = []
            for rec in matches:
                if rec.safety_precaution not in safety_notices:
                    safety_notices.append(rec.safety_precaution)
                if rec.source_reference not in source_refs:
                    source_refs.append(rec.source_reference)

            if not safety_notices:
                safety_notices.append(
                    "DEMO MODE: No Dataset 4 placeholder match found. Always consult a qualified practitioner."
                )

            output = A6Output(
                queried_plants=plants,
                queried_symptoms=symptoms,
                matched_records=matches,
                safety_notices=safety_notices,
                source_references=source_refs,
            )
            if tracker:
                tracker.record_agent_stage(
                    "A6",
                    "COMPLETED",
                    execution_mode="DEMO_DATABASE",
                    output_status="DEMO_RECORDS_RETURNED",
                    summary=f"Retrieved {len(matches)} Dataset 4 demo record(s)",
                )
                tracker.record_agent_stage(
                    "A6",
                    "OUTPUT_RETURNED",
                    execution_mode="DEMO_DATABASE",
                    output_status="DEMO_RECORDS_RETURNED",
                    summary="Returned A6Output (DEMO_DATABASE)",
                )
            return output
        except Exception as exc:
            if tracker:
                tracker.record_agent_stage(
                    "A6",
                    "FAILED",
                    execution_mode="DEMO_DATABASE",
                    error_message=str(exc),
                    summary=f"A6 SQLite query failed: {exc}",
                )
            raise
