"""A6 - Symptom-Plant Mapping Agent querying real repository botanical & clinical catalogs."""

from __future__ import annotations

from pathlib import Path
from typing import TYPE_CHECKING, Any

from pydantic import BaseModel, Field

from ..knowledge.ayurvedic_knowledge import map_plants_and_symptoms
from .a4_a5_adapters import A4AdapterResult, A5AdapterResult

if TYPE_CHECKING:
    from ..logging_system.execution_tracker import ExecutionTracker


class A6Output(BaseModel):
    """Structured symptom-plant mapping output backed by real dataset catalogs."""

    agent: str = "A6_SymptomPlantMapping"
    execution_mode: str = "REAL_AGENT"
    is_placeholder: bool = False
    queried_plants: list[str] = Field(default_factory=list)
    queried_symptoms: list[str] = Field(default_factory=list)
    queried_skin_conditions: list[str] = Field(default_factory=list)
    matched_records: list[dict[str, Any]] = Field(default_factory=list)
    safety_notices: list[str] = Field(default_factory=list)
    source_references: list[str] = Field(default_factory=list)


class A6SymptomPlantMapper:
    """Maps A4 symptom/skin findings and A5 plant predictions using real repository catalogs."""

    def __init__(self, db_path: Path | str | None = None) -> None:
        # Kept optional db_path parameter for backwards API signature compatibility.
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
                execution_mode="REAL_AGENT",
                summary="Starting sourced symptom-plant knowledge retrieval",
            )
            tracker.record_agent_stage(
                "A6",
                "INPUT_RECEIVED",
                execution_mode="REAL_AGENT",
                summary=f"has_a4={a4_result is not None}, has_a5={a5_result is not None}",
            )
            tracker.record_agent_stage(
                "A6",
                "PROCESSING",
                execution_mode="REAL_AGENT",
                summary="Querying medicinal_plant_dataset/species_catalog.csv and applying safety rules",
            )

        try:
            plants: list[str] = []
            if a5_result and not a5_result.is_unsupported_image:
                if a5_result.predicted_botanical_name:
                    plants.append(a5_result.predicted_botanical_name)
                if a5_result.predicted_common_name:
                    plants.append(a5_result.predicted_common_name)

            symptoms = list(a4_result.identified_symptoms) if a4_result else []
            skin_ids = list(a4_result.skin_condition_ids) if a4_result else []
            urgencies = list(a4_result.urgency_levels) if a4_result else []
            red_flags = list(a4_result.red_flags) if a4_result else []

            mapped = map_plants_and_symptoms(
                plant_names=plants,
                symptom_keywords=symptoms,
                skin_condition_ids=skin_ids,
                urgency_levels=urgencies,
                red_flags=red_flags,
                limit=6,
            )

            output = A6Output(
                queried_plants=plants,
                queried_symptoms=symptoms,
                queried_skin_conditions=skin_ids,
                matched_records=mapped["matched_species"],
                safety_notices=mapped["safety_notices"],
                source_references=mapped["source_references"],
            )
            if tracker:
                tracker.record_agent_stage(
                    "A6",
                    "COMPLETED",
                    execution_mode="REAL_AGENT",
                    output_status="KNOWLEDGE_RECORDS_RETURNED",
                    summary=f"Retrieved {len(output.matched_records)} botanical catalog record(s)",
                )
                tracker.record_agent_stage(
                    "A6",
                    "OUTPUT_RETURNED",
                    execution_mode="REAL_AGENT",
                    output_status="KNOWLEDGE_RECORDS_RETURNED",
                    summary="Returned A6Output",
                )
            return output
        except Exception as exc:
            if tracker:
                tracker.record_agent_stage(
                    "A6",
                    "FAILED",
                    execution_mode="REAL_AGENT",
                    error_message=str(exc),
                    summary=f"A6 mapping failed: {exc}",
                )
            raise
