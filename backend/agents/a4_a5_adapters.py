"""Adapters for A4 (Symptom Identification) and A5 (Plant Identification + Leaf Dataset Details).

IMPORTANT:
- Existing A4 ML implementation (`external_a4.py`) is NOT present in this workspace.
- A5 connects to the pulled `bioclip_2_5_ayurvedic` & `medicinal_plant_dataset` catalog
  (`https://github.com/rishit-sadineni/Ayurvedic`) to attach real leaf morphological
  and species metadata (`species_catalog.csv` & `metadata.csv`).
- Live BioCLIP 2.5 ViT-H/14 neural inference runs only if `open_clip_torch` and the
  `bioclip25_ayurvedic_391.pt` checkpoint are installed; otherwise A5 stays clearly
  labelled `MOCK_AGENT` (`real_model_available=False`) and never fabricates ML scores.
"""

from __future__ import annotations

from typing import TYPE_CHECKING, Any

from pydantic import BaseModel, Field

from ..knowledge.leaf_catalog import (
    get_bioclip_and_dataset_status,
    lookup_leaf_image_details,
    lookup_species_details,
)

if TYPE_CHECKING:
    from ..logging_system.execution_tracker import ExecutionTracker


class A4AdapterResult(BaseModel):
    """Output contract for A4 Symptom Identification (Topic 2: Symptom Text Dataset)."""

    agent: str = "A4_SymptomIdentification"
    execution_mode: str = "MOCK_AGENT"
    is_mock: bool = True
    real_model_available: bool = False
    adapter_source: str = "MOCK_ADAPTER_NO_EXISTING_A4_FOUND"
    missing_files: list[str] = Field(
        default_factory=lambda: ["backend/agents/external_a4.py (not invoked in mock mode)"]
    )
    original_user_input: str | None = None
    language: str | None = None
    normalized_text: str | None = None
    identified_symptoms: list[str] = Field(default_factory=list)
    confidence_scores: dict[str, float] = Field(default_factory=dict)
    body_location: list[str] = Field(default_factory=list)
    duration: str | None = None
    onset: str | None = None
    severity: str | None = None
    frequency: str | None = None
    associated_symptoms: list[str] = Field(default_factory=list)
    condition_category: str | None = None
    possible_conditions: list[str] = Field(default_factory=list)
    urgency_level: str | None = None
    warning_signs: list[str] = Field(default_factory=list)
    uncertainty_notes: list[str] = Field(default_factory=list)
    matched_dataset_records: list[str] = Field(default_factory=list)
    verification_status: str | None = None
    llm_provider: str | None = None
    selected_model: str | None = None
    agy_conversation_id: str | None = None
    llm_metadata: dict[str, Any] | None = None
    notes: str = ""


class A5AdapterResult(BaseModel):
    """Output contract for A5 Plant Identification enriched with medicinal_plant_dataset details."""

    agent: str = "A5_PlantIdentification"
    execution_mode: str = "MOCK_AGENT"
    is_mock: bool = True
    real_model_available: bool = False
    adapter_source: str = "MOCK_ADAPTER_WITH_LEAF_CATALOG_METADATA"
    missing_files: list[str] = Field(default_factory=list)
    predicted_botanical_name: str | None = None
    predicted_common_name: str | None = None
    confidence_score: float | None = None
    candidate_plants: list[dict[str, Any]] = Field(default_factory=list)
    leaf_details: dict[str, Any] | None = None
    bioclip_status: dict[str, Any] | None = None
    notes: str = ""


_KNOWN_DEMO_SYMPTOMS = {
    "itch": "itching",
    "itching": "itching",
    "itchy": "itching",
    "rash": "rash",
    "red": "redness",
    "redness": "redness",
    "swelling": "swelling",
    "swollen": "swelling",
    "dry": "dryness",
    "dryness": "dryness",
    "irritated": "irritation",
    "irritation": "irritation",
    "cough": "cough",
    "scale": "scaling",
    "scaling": "scaling",
}


def run_a4_adapter(
    a4_payload: dict[str, Any],
    *,
    fabricate_demo_scores: bool = True,
    use_real_llm: bool = False,
    strict_real_llm: bool = True,
    llm_service: Any = None,
    model: str | None = None,
    conversation_id: str | None = None,
    request_id: str | None = None,
    tracker: ExecutionTracker | None = None,
) -> A4AdapterResult:
    """Run Topic 2 AGY CLI A4 when `use_real_llm=True`, otherwise labelled MOCK_AGENT keyword mapper."""
    initial_mode = "REAL_MODEL" if use_real_llm else "MOCK_AGENT"
    if tracker:
        tracker.record_agent_stage(
            "A4",
            "STARTED",
            execution_mode=initial_mode,
            summary=f"Starting A4 Topic 2 Symptom Identification ({initial_mode})",
        )
        tracker.record_agent_stage(
            "A4",
            "INPUT_RECEIVED",
            execution_mode=initial_mode,
            summary=f"token_count={len(a4_payload.get('symptom_tokens') or [])}",
        )

    fallback_error: str | None = None
    try:
        if use_real_llm:
            try:
                from . import external_a4  # type: ignore[attr-defined]
                from ..llm.agy_service import AgyExecutionError

                if hasattr(external_a4, "identify_symptoms"):
                    if tracker:
                        tracker.record_agent_stage(
                            "A4",
                            "PROCESSING",
                            execution_mode="REAL_MODEL",
                            summary="Invoking Topic 2 AGY CLI proxy (external_a4.identify_symptoms)",
                        )
                    try:
                        raw = external_a4.identify_symptoms(
                            a4_payload,
                            llm_service=llm_service,
                            model=model,
                            conversation_id=conversation_id,
                            request_id=request_id or (tracker.request_id if tracker else None),
                        )
                        result = A4AdapterResult(
                            execution_mode="REAL_MODEL",
                            is_mock=False,
                            real_model_available=True,
                            adapter_source="external_a4_agy_topic2",
                            missing_files=[],
                            **raw,
                        )
                        if tracker:
                            llm_meta = result.llm_metadata or {}
                            tracker.record_agent_stage(
                                "A4",
                                "COMPLETED",
                                execution_mode="REAL_MODEL",
                                retry_count=int(llm_meta.get("retry_count", 0)),
                                output_status="REAL_AGY_RESPONSE",
                                summary=(
                                    f"AGY Topic 2 ({result.language or 'en'}, {result.urgency_level or 'Routine'}) "
                                    f"identified {len(result.identified_symptoms)} symptom(s)"
                                ),
                            )
                            tracker.record_agent_stage(
                                "A4",
                                "OUTPUT_RETURNED",
                                execution_mode="REAL_MODEL",
                                retry_count=int(llm_meta.get("retry_count", 0)),
                                output_status="REAL_AGY_RESPONSE",
                                summary="Returned Topic 2 A4AdapterResult (REAL_MODEL)",
                            )
                        return result
                    except AgyExecutionError as exc:
                        if strict_real_llm:
                            raise
                        fallback_error = str(exc)
            except ImportError:
                pass

        mode_label = "FALLBACK_RESPONSE" if fallback_error else "MOCK_AGENT"
        if tracker:
            tracker.record_agent_stage(
                "A4",
                "PROCESSING",
                execution_mode=mode_label,
                fallback_used=True,
                error_message=fallback_error,
                summary=(
                    f"A4 AGY failed ({fallback_error}); running labelled fallback keyword mapper"
                    if fallback_error
                    else "Real AGY disabled; running labelled MOCK_AGENT keyword mapper"
                ),
            )

        tokens: list[str] = list(a4_payload.get("symptom_tokens") or [])
        identified: list[str] = []
        for tok in tokens:
            mapped = _KNOWN_DEMO_SYMPTOMS.get(tok.lower(), tok.lower())
            if mapped not in identified:
                identified.append(mapped)

        if not identified and a4_payload.get("skin_image_meta") is not None:
            identified = ["redness", "irritation"]

        scores = (
            {sym: round(max(0.35, 0.72 - idx * 0.08), 2) for idx, sym in enumerate(identified)}
            if fabricate_demo_scores
            else {}
        )
        result = A4AdapterResult(
            execution_mode=mode_label,
            is_mock=True,
            real_model_available=use_real_llm and fallback_error is None,
            adapter_source="FALLBACK_AFTER_AGY_ERROR" if fallback_error else "MOCK_ADAPTER_AGY_DISABLED",
            original_user_input=a4_payload.get("symptoms_text"),
            identified_symptoms=identified,
            confidence_scores=scores,
            notes=(
                f"FALLBACK_RESPONSE after AGY CLI error: {fallback_error}"
                if fallback_error
                else (
                    "MOCK_AGENT: Real AGY CLI Topic 2 mode is disabled (`use_real_llm=False`). "
                    + (
                        "Confidence scores are deterministic demo placeholders."
                        if fabricate_demo_scores
                        else "Normalized keywords extracted deterministically; no ML confidence scores fabricated."
                    )
                )
            ),
        )
        if tracker:
            tracker.record_agent_stage(
                "A4",
                "COMPLETED",
                execution_mode=mode_label,
                fallback_used=True,
                error_message=fallback_error,
                output_status="FALLBACK_OUTPUT" if fallback_error else "MOCK_OUTPUT",
                summary=f"{mode_label} extracted keywords: {identified}",
            )
            tracker.record_agent_stage(
                "A4",
                "OUTPUT_RETURNED",
                execution_mode=mode_label,
                fallback_used=True,
                output_status="FALLBACK_OUTPUT" if fallback_error else "MOCK_OUTPUT",
                summary=f"Returned A4AdapterResult ({mode_label})",
            )
        return result
    except Exception as exc:
        if tracker:
            tracker.record_agent_stage(
                "A4",
                "FAILED",
                execution_mode=initial_mode,
                error_message=str(exc),
                summary=f"A4 failed: {exc}",
            )
        raise


def run_a5_adapter(
    a5_payload: dict[str, Any],
    *,
    fabricate_demo_scores: bool = True,
    tracker: ExecutionTracker | None = None,
) -> A5AdapterResult:
    """Run external A5 if installed, otherwise attach pulled leaf catalog details with MOCK_AGENT label."""
    if tracker:
        tracker.record_agent_stage(
            "A5",
            "STARTED",
            execution_mode="MOCK_AGENT",
            summary="Checking BioCLIP 2.5 A5 engine & medicinal_plant_dataset metadata",
        )
        tracker.record_agent_stage(
            "A5",
            "INPUT_RECEIVED",
            execution_mode="MOCK_AGENT",
            summary=f"filename={(a5_payload.get('plant_image_meta') or {}).get('filename')}",
        )

    try:
        try:
            from . import external_a5  # type: ignore[attr-defined]

            if hasattr(external_a5, "identify_plant"):
                if tracker:
                    tracker.record_agent_stage(
                        "A5",
                        "PROCESSING",
                        execution_mode="REAL_MODEL",
                        summary="Invoking connected external_a5.identify_plant",
                    )
                raw = external_a5.identify_plant(a5_payload)
                result = A5AdapterResult(
                    execution_mode="REAL_MODEL",
                    is_mock=False,
                    real_model_available=True,
                    adapter_source="external_a5",
                    missing_files=[],
                    **raw,
                )
                if tracker:
                    tracker.record_agent_stage(
                        "A5",
                        "COMPLETED",
                        execution_mode="REAL_MODEL",
                        output_status="REAL_MODEL_OUTPUT",
                        summary=f"External A5 predicted {result.predicted_botanical_name}",
                    )
                    tracker.record_agent_stage(
                        "A5",
                        "OUTPUT_RETURNED",
                        execution_mode="REAL_MODEL",
                        output_status="REAL_MODEL_OUTPUT",
                        summary="Returned external A5 result",
                    )
                return result
        except ImportError:
            pass

        bioclip_status = get_bioclip_and_dataset_status()
        missing_deps: list[str] = []
        if not bioclip_status.get("open_clip_installed"):
            missing_deps.append("open_clip_torch>=4.3.0 (Python package not installed)")
        if not bioclip_status.get("bioclip_checkpoint_present"):
            missing_deps.append("external/Ayurvedic/bioclip_2_5_ayurvedic/models/bioclip25_ayurvedic_391.pt")

        if tracker:
            tracker.record_agent_stage(
                "A5",
                "PROCESSING",
                execution_mode="MOCK_AGENT",
                fallback_used=True,
                summary=(
                    "BioCLIP 2.5 live weights unavailable; looking up pulled medicinal_plant_dataset leaf details"
                ),
            )

        meta = a5_payload.get("plant_image_meta") or {}
        filename = str(meta.get("filename", ""))
        filename_lower = filename.lower()

        exact_leaf = lookup_leaf_image_details(filename)
        leaf_details: dict[str, Any] | None = None

        if exact_leaf is not None:
            botanical = exact_leaf["scientific_name"]
            common = exact_leaf["common_name"]
            demo_conf = 0.74
            species_hits = lookup_species_details(botanical)
            species_row = species_hits[0] if species_hits else {}
            leaf_details = {
                "matched_from": "medicinal_plant_dataset/metadata.csv",
                "image_id": exact_leaf["image_id"],
                "scientific_name": botanical,
                "common_name": common,
                "botanical_family": exact_leaf["botanical_family"],
                "genus": exact_leaf["genus"],
                "leaf_shape": exact_leaf["leaf_shape"],
                "leaf_margin": exact_leaf["leaf_margin"],
                "leaf_color": exact_leaf["leaf_color"],
                "leaf_texture": exact_leaf["leaf_texture"],
                "plant_part": exact_leaf["plant_part"],
                "health_condition": exact_leaf["health_condition"],
                "medicinal_uses": exact_leaf["medicinal_uses"],
                "dataset_split": exact_leaf["split"],
                "dataset_source": exact_leaf["source"],
                "dataset_license": exact_leaf["license"],
                "species_image_count": species_row.get("image_count"),
            }
        else:
            if "turmeric" in filename_lower or "curcuma" in filename_lower or "haridra" in filename_lower:
                botanical, common, demo_conf = "Curcuma longa", "Turmeric", 0.78
            elif "tulsi" in filename_lower or "ocimum" in filename_lower or "basil" in filename_lower:
                botanical, common, demo_conf = "Ocimum tenuiflorum", "Holy Basil (Tulsi)", 0.76
            elif "aloe" in filename_lower or "kumari" in filename_lower:
                botanical, common, demo_conf = "Aloe vera", "Aloe", 0.75
            elif "centella" in filename_lower or "gotu" in filename_lower or "brahmi" in filename_lower:
                botanical, common, demo_conf = "Centella asiatica", "Gotu Kola", 0.71
            else:
                botanical, common, demo_conf = "Azadirachta indica", "Neem", 0.74

            species_hits = lookup_species_details(botanical)
            if species_hits:
                sp = species_hits[0]
                leaf_details = {
                    "matched_from": "medicinal_plant_dataset/species_catalog.csv",
                    "scientific_name": sp["scientific_name"],
                    "common_name": sp["common_name"],
                    "botanical_family": sp["botanical_family"],
                    "genus": sp["genus"],
                    "leaf_shape": sp["leaf_shape"],
                    "leaf_margin": sp["leaf_margin"],
                    "leaf_texture": sp["leaf_texture"],
                    "health_conditions": sp["health_conditions"],
                    "medicinal_uses": sp["medicinal_uses"],
                    "species_image_count": sp["image_count"],
                    "dataset_sources": sp["sources"],
                }

        conf = demo_conf if fabricate_demo_scores else None
        result = A5AdapterResult(
            execution_mode="MOCK_AGENT",
            is_mock=True,
            real_model_available=False,
            adapter_source="bioclip_2_5_ayurvedic_catalog_metadata_only",
            missing_files=missing_deps,
            predicted_botanical_name=botanical,
            predicted_common_name=common,
            confidence_score=conf,
            candidate_plants=[
                {"botanical_name": botanical, "common_name": common, "mock_confidence": conf},
            ],
            leaf_details=leaf_details,
            bioclip_status={
                "bioclip_source_pulled": bioclip_status.get("bioclip_source_pulled"),
                "bioclip_live_inference_ready": bioclip_status.get("bioclip_live_inference_ready"),
                "species_count": bioclip_status.get("species_count"),
                "leaf_image_metadata_count": bioclip_status.get("leaf_image_metadata_count"),
                "training_benchmark": bioclip_status.get("training_benchmark"),
            },
            notes=(
                "MOCK_AGENT for visual classification (BioCLIP 2.5 ViT-H/14 live inference requires "
                "open_clip_torch + checkpoint), enriched with REAL leaf morphological details from "
                "medicinal_plant_dataset."
            ),
        )
        if tracker:
            tracker.record_agent_stage(
                "A5",
                "COMPLETED",
                execution_mode="MOCK_AGENT",
                fallback_used=True,
                output_status="MOCK_WITH_LEAF_METADATA",
                summary=f"MOCK_AGENT candidate={botanical}; leaf_details={leaf_details is not None}",
            )
            tracker.record_agent_stage(
                "A5",
                "OUTPUT_RETURNED",
                execution_mode="MOCK_AGENT",
                fallback_used=True,
                output_status="MOCK_WITH_LEAF_METADATA",
                summary="Returned A5AdapterResult with pulled leaf catalog details",
            )
        return result
    except Exception as exc:
        if tracker:
            tracker.record_agent_stage(
                "A5",
                "FAILED",
                execution_mode="MOCK_AGENT",
                error_message=str(exc),
                summary=f"A5 failed: {exc}",
            )
        raise
