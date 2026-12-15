"""A6 - Symptom-Plant Mapping Agent querying Topic 4 Ayurvedic KB (391 species) + Dataset 4 SQLite."""

from __future__ import annotations

from pathlib import Path
from typing import TYPE_CHECKING, Any

from pydantic import BaseModel, Field

from ..knowledge.ayurvedic_kb import query_topic4_kb
from ..knowledge.retrieval import query_symptom_plant_mappings
from ..knowledge.schema import DemoSymptomMappingRecord
from .a4_a5_adapters import A4AdapterResult, A5AdapterResult

if TYPE_CHECKING:
    from ..logging_system.execution_tracker import ExecutionTracker


class A6Output(BaseModel):
    """Structured mapping output combining Topic 4 Ayurvedic Knowledge Base + Dataset 4 compatibility."""

    agent: str = "A6_SymptomPlantMapping"
    execution_mode: str = "TOPIC4_KNOWLEDGE_BASE"
    is_placeholder: bool = False
    queried_plants: list[str] = Field(default_factory=list)
    queried_symptoms: list[str] = Field(default_factory=list)
    queried_skin_conditions: list[str] = Field(default_factory=list)
    matched_records: list[DemoSymptomMappingRecord] = Field(default_factory=list)
    topic4_records: list[dict[str, Any]] = Field(default_factory=list)
    safety_notices: list[str] = Field(default_factory=list)
    source_references: list[str] = Field(default_factory=list)
    knowledge_gaps: list[str] = Field(default_factory=list)


class A6SymptomPlantMapper:
    """Queries Topic 4 Ayurvedic Knowledge Base (391 species) + Dataset 4 SQLite tables."""

    def __init__(self, db_path: Path | str | None = None) -> None:
        self.db_path = db_path

    def map_records(
        self,
        a4_result: A4AdapterResult | None = None,
        a5_result: A5AdapterResult | None = None,
        skin_conditions: list[str] | None = None,
        use_topic4_kb: bool = False,
        tracker: ExecutionTracker | None = None,
    ) -> A6Output:
        mode_name = "TOPIC4_KNOWLEDGE_BASE" if use_topic4_kb else "DEMO_DATABASE"
        if tracker:
            tracker.record_agent_stage(
                "A6",
                "STARTED",
                execution_mode=mode_name,
                summary=f"Starting {mode_name} retrieval",
            )
            tracker.record_agent_stage(
                "A6",
                "INPUT_RECEIVED",
                execution_mode=mode_name,
                summary=(
                    f"has_a4={a4_result is not None}, has_a5={a5_result is not None}, "
                    f"skin_conds={len(skin_conditions or [])}"
                ),
            )
            tracker.record_agent_stage(
                "A6",
                "PROCESSING",
                execution_mode=mode_name,
                summary="Querying knowledge base across upstream agent outputs",
            )

        try:
            plants: list[str] = []
            if a5_result and a5_result.predicted_botanical_name:
                plants.append(a5_result.predicted_botanical_name)
            if a5_result and a5_result.predicted_common_name:
                plants.append(a5_result.predicted_common_name)

            symptoms = list(a4_result.identified_symptoms) if a4_result else []
            skin_conds = list(skin_conditions or [])
            if a4_result and getattr(a4_result, "possible_conditions", None):
                skin_conds.extend(a4_result.possible_conditions)

            matches = query_symptom_plant_mappings(
                plant_names=plants,
                symptom_keywords=symptoms,
                db_path=self.db_path,
            )
            kb_records = (
                query_topic4_kb(
                    plant_names=plants,
                    symptom_keywords=symptoms,
                    skin_conditions=skin_conds,
                    limit=5,
                )
                if use_topic4_kb
                else []
            )

            safety_notices: list[str] = []
            source_refs: list[str] = []
            knowledge_gaps: list[str] = []

            for rec in kb_records:
                warn = rec.get("safety_warnings")
                if warn and warn not in safety_notices:
                    safety_notices.append(warn)
                src = rec.get("source_details")
                if src and src not in source_refs:
                    source_refs.append(src)
                if rec.get("verification_status") != "verified_reference_monograph":
                    knowledge_gaps.append(
                        f"{rec['scientific_name']} ({rec['common_name']}) has only botanical catalog metadata; preparation/dosage/contraindications are unverified."
                    )

            for rec in matches:
                if rec.safety_precaution not in safety_notices:
                    safety_notices.append(rec.safety_precaution)
                if rec.source_reference not in source_refs:
                    source_refs.append(rec.source_reference)

            if not safety_notices:
                safety_notices.append(
                    "DEMO MODE: No Dataset 4 placeholder match found. Always consult a qualified practitioner."
                    if not use_topic4_kb
                    else "No verified Topic 4 KB entry matched; do not guess herbal remedies or dosages — consult a qualified clinician."
                )

            actual_mode = "TOPIC4_KNOWLEDGE_BASE" if (use_topic4_kb and kb_records) else "DEMO_DATABASE"
            output = A6Output(
                execution_mode=actual_mode,
                is_placeholder=not (use_topic4_kb and bool(kb_records)),
                queried_plants=plants,
                queried_symptoms=symptoms,
                queried_skin_conditions=skin_conds,
                matched_records=matches,
                topic4_records=kb_records,
                safety_notices=safety_notices,
                source_references=source_refs,
                knowledge_gaps=knowledge_gaps,
            )
            if tracker:
                tracker.record_agent_stage(
                    "A6",
                    "COMPLETED",
                    execution_mode=output.execution_mode,
                    output_status="TOPIC4_RECORDS_RETURNED",
                    summary=f"Retrieved {len(kb_records)} Topic 4 KB + {len(matches)} SQLite record(s)",
                )
                tracker.record_agent_stage(
                    "A6",
                    "OUTPUT_RETURNED",
                    execution_mode=output.execution_mode,
                    output_status="TOPIC4_RECORDS_RETURNED",
                    summary=f"Returned A6Output ({output.execution_mode})",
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
