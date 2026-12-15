"""External A4 Symptom Identification Agent (Topic 2: Symptom Text Dataset) powered by Antigravity CLI (`agy`).

Uses local Antigravity CLI (`agy -p --output-format json --json-schema ...`) via `AgyLLMService`
as the zero-external-API-cost LLM proxy, grounded with taxonomy and reference examples from
`symptom_text_dataset/` (English & Telugu multilingual support, clinical categories, urgency levels,
uncertainty handling, and medical warning signs).
"""

from __future__ import annotations

import csv
import json
import re
from functools import lru_cache
from pathlib import Path
from typing import Any

from ..llm.agy_service import DEFAULT_AGY_MODEL, AgyLLMService

PROJECT_ROOT = Path(__file__).resolve().parents[2]
SYMPTOM_DATASET_DIR = PROJECT_ROOT / "symptom_text_dataset"
DEFAULT_VERIFICATION_STATUS = "unverified_llm_triage_requires_clinical_confirmation"

TOPIC2_DEFAULT_CATEGORIES = [
    "Cardiology",
    "Dermatology",
    "ENT",
    "Emergency Medicine",
    "Endocrinology",
    "Gastroenterology",
    "Infectious Disease / General Medicine",
    "Mental Health",
    "Neurology",
    "Oncology",
    "Ophthalmology",
    "Orthopedics",
    "Pulmonology",
    "Rheumatology",
    "Urology",
]

TOPIC2_DEFAULT_URGENCIES = [
    "Emergency",
    "Urgent",
    "Observation",
    "Routine",
    "Self-Care / Routine",
]

A4_SYMPTOM_JSON_SCHEMA: dict[str, Any] = {
    "type": "object",
    "properties": {
        "language": {
            "type": "string",
            "description": "Detected input language code: 'en', 'te' (Telugu), 'te-en' (mixed/transliterated), or other ISO code.",
        },
        "normalized_text": {
            "type": "string",
            "description": "Clean normalized English symptom description preserving key clinical details.",
        },
        "identified_symptoms": {
            "type": "array",
            "items": {"type": "string"},
            "description": "Normalized lowercase English symptom names (e.g. 'itching', 'rash', 'redness', 'fever', 'chest pain').",
        },
        "symptom_assessments": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": {
                    "symptom": {"type": "string"},
                    "confidence": {"type": "number"},
                },
                "required": ["symptom", "confidence"],
            },
            "description": "Confidence scores (0.0 to 1.0) for each identified symptom.",
        },
        "body_location": {
            "type": "array",
            "items": {"type": "string"},
            "description": "Affected body parts or ['unspecified'] if not stated.",
        },
        "duration": {
            "type": "string",
            "description": "Duration mentioned by user, or 'unspecified'.",
        },
        "onset": {
            "type": "string",
            "description": "Onset type (e.g., 'acute / sudden', 'gradual', or 'unspecified').",
        },
        "severity": {
            "type": "string",
            "description": "Estimated reported severity: 'mild', 'moderate', 'severe', or 'unspecified'.",
        },
        "frequency": {
            "type": "string",
            "description": "Frequency pattern: 'constant', 'intermittent', 'recurrent', or 'unspecified'.",
        },
        "associated_symptoms": {
            "type": "array",
            "items": {"type": "string"},
            "description": "Secondary or accompanying symptoms reported.",
        },
        "condition_category": {
            "type": "string",
            "description": "Best-matching clinical specialty category from the Symptom Text Dataset 15-category list.",
        },
        "possible_conditions": {
            "type": "array",
            "items": {"type": "string"},
            "description": "Non-diagnostic candidate conditions for educational triage only (never presented as confirmed diagnosis).",
        },
        "urgency_level": {
            "type": "string",
            "description": "One of: Emergency, Urgent, Observation, Routine, Self-Care / Routine.",
        },
        "warning_signs": {
            "type": "array",
            "items": {"type": "string"},
            "description": "Red-flag symptoms detected or warning signs requiring prompt professional medical care.",
        },
        "uncertainty_notes": {
            "type": "array",
            "items": {"type": "string"},
            "description": "Missing context (duration, fever, medications, onset) and clarifying questions.",
        },
        "notes": {
            "type": "string",
            "description": "Concise 1-2 sentence triage summary noting that condition labels require clinical confirmation.",
        },
    },
    "required": [
        "language",
        "normalized_text",
        "identified_symptoms",
        "symptom_assessments",
        "body_location",
        "duration",
        "onset",
        "severity",
        "frequency",
        "associated_symptoms",
        "condition_category",
        "possible_conditions",
        "urgency_level",
        "warning_signs",
        "uncertainty_notes",
        "notes",
    ],
}


@lru_cache(maxsize=1)
def load_topic2_taxonomy() -> dict[str, Any]:
    """Load categories, urgency levels, and top condition labels from `symptom_text_dataset/`."""
    cat_file = SYMPTOM_DATASET_DIR / "category_to_idx.json"
    urg_file = SYMPTOM_DATASET_DIR / "urgency_to_idx.json"
    cond_file = SYMPTOM_DATASET_DIR / "condition_catalog.csv"

    categories = TOPIC2_DEFAULT_CATEGORIES
    if cat_file.is_file():
        try:
            categories = list(json.loads(cat_file.read_text(encoding="utf-8")).keys())
        except (OSError, json.JSONDecodeError):
            pass

    urgencies = TOPIC2_DEFAULT_URGENCIES
    if urg_file.is_file():
        try:
            urgencies = list(json.loads(urg_file.read_text(encoding="utf-8")).keys())
        except (OSError, json.JSONDecodeError):
            pass

    catalog_rows: list[dict[str, str]] = []
    if cond_file.is_file():
        with cond_file.open("r", encoding="utf-8", newline="") as fh:
            for row in csv.DictReader(fh):
                catalog_rows.append(
                    {
                        "condition_label": row.get("condition_label", ""),
                        "condition_category": row.get("condition_category", ""),
                        "urgency_levels": row.get("urgency_levels", ""),
                    }
                )

    return {
        "categories": categories,
        "urgencies": urgencies,
        "catalog_rows": catalog_rows,
    }


@lru_cache(maxsize=1)
def _load_topic2_records() -> list[dict[str, str]]:
    meta_file = SYMPTOM_DATASET_DIR / "metadata.csv"
    if not meta_file.is_file():
        return []
    rows: list[dict[str, str]] = []
    with meta_file.open("r", encoding="utf-8", newline="") as fh:
        for row in csv.DictReader(fh):
            rows.append(
                {
                    "record_id": row.get("record_id", ""),
                    "language": row.get("language", "en"),
                    "original_user_input": row.get("original_user_input", ""),
                    "symptom_names": row.get("symptom_names", ""),
                    "body_location": row.get("body_location", ""),
                    "condition_label": row.get("condition_label", ""),
                    "condition_category": row.get("condition_category", ""),
                    "urgency_level": row.get("urgency_level", ""),
                    "red_flags": row.get("red_flags", ""),
                }
            )
    return rows


def _contains_telugu_script(text: str) -> bool:
    return any("\u0c00" <= ch <= "\u0c7f" for ch in text)


def retrieve_topic2_references(text: str, tokens: list[str], limit: int = 4) -> list[dict[str, str]]:
    """Retrieve closest Topic 2 records by token overlap to ground the AGY prompt."""
    records = _load_topic2_records()
    if not records:
        return []

    query_terms = {t.lower() for t in tokens if len(t) >= 3}
    for tok in re.findall(r"[\w\u0c00-\u0c7f]{3,}", text.lower()):
        query_terms.add(tok)
    if not query_terms:
        return []

    is_te = _contains_telugu_script(text)
    scored: list[tuple[int, dict[str, str]]] = []
    for rec in records:
        hay = f"{rec['original_user_input']} {rec['symptom_names']} {rec['condition_label']}".lower()
        hits = sum(1 for term in query_terms if term in hay)
        if hits > 0:
            bonus = 2 if (is_te and rec["language"].startswith("te")) else 0
            scored.append((hits + bonus, rec))

    scored.sort(key=lambda item: item[0], reverse=True)
    return [r for _, r in scored[:limit]]


def _clamp_conf(val: Any) -> float:
    try:
        f = float(val)
    except (TypeError, ValueError):
        return 0.5
    return round(max(0.0, min(1.0, f)), 3)


def identify_symptoms(
    a4_payload: dict[str, Any],
    *,
    llm_service: AgyLLMService | None = None,
    model: str | None = None,
    conversation_id: str | None = None,
    request_id: str | None = None,
) -> dict[str, Any]:
    """Analyze user-reported symptoms (English / Telugu) using Antigravity CLI (`agy`) as proxy LLM."""
    svc = llm_service or AgyLLMService()
    chosen_model = model or DEFAULT_AGY_MODEL

    raw_text = str(a4_payload.get("symptoms_text") or "").strip()
    tokens: list[str] = list(a4_payload.get("symptom_tokens") or [])
    skin_meta = a4_payload.get("skin_image_meta")

    if not raw_text and skin_meta is not None:
        raw_text = (
            f"Skin image uploaded ({skin_meta.get('filename', 'skin_image')}, "
            f"{skin_meta.get('width')}x{skin_meta.get('height')}); no symptom text provided."
        )

    taxonomy = load_topic2_taxonomy()
    refs = retrieve_topic2_references(raw_text, tokens, limit=4)

    prompt_context = {
        "original_user_input": raw_text,
        "extracted_tokens": tokens,
        "has_skin_image": skin_meta is not None,
        "skin_image_filename": skin_meta.get("filename") if isinstance(skin_meta, dict) else None,
        "valid_condition_categories": taxonomy["categories"],
        "valid_urgency_levels": taxonomy["urgencies"],
        "reference_dataset_examples": refs,
    }

    prompt = (
        "You are Agent A4 (Symptom Identification Agent for Topic 2: Symptom Text Dataset). "
        "Do NOT scan workspace files or run shell tools. Analyze ONLY the JSON input below.\n"
        "Requirements:\n"
        "1. Support English and Telugu (Telugu Unicode script or transliterated Telugu/Tanglish); translate/normalize Telugu symptoms into clean English `normalized_text` and lowercase English `identified_symptoms`.\n"
        "2. Extract all Topic 2 attributes (`body_location`, `duration`, `onset`, `severity`, `frequency`, `associated_symptoms`). Use 'unspecified' when not stated rather than inventing clinical facts.\n"
        "3. Choose `condition_category` from `valid_condition_categories` and `urgency_level` from `valid_urgency_levels`.\n"
        "4. Populate `warning_signs` (red flags if applicable) and `uncertainty_notes` (missing details + clarifying questions). Never claim a confirmed medical diagnosis.\n\n"
        f"INPUT:\n{json.dumps(prompt_context, ensure_ascii=False)}"
    )

    res = svc.invoke(
        prompt,
        json_schema=A4_SYMPTOM_JSON_SCHEMA,
        model=chosen_model,
        conversation_id=conversation_id,
        request_id=request_id,
        agent_name="A4_SymptomIdentification",
    )

    parsed = res.structured_output if isinstance(res.structured_output, dict) else {}
    if not parsed and res.response.strip().startswith("{"):
        try:
            parsed = json.loads(res.response)
        except json.JSONDecodeError:
            parsed = {}

    identified_symptoms = [
        str(s).strip().lower()
        for s in (parsed.get("identified_symptoms") or [])
        if str(s).strip()
    ]
    if not identified_symptoms:
        identified_symptoms = [t.lower() for t in tokens[:8]]
    if not identified_symptoms and skin_meta is not None:
        identified_symptoms = ["visible skin lesion"]

    confidence_scores: dict[str, float] = {}
    for item in parsed.get("symptom_assessments") or []:
        if isinstance(item, dict) and str(item.get("symptom", "")).strip():
            confidence_scores[str(item["symptom"]).strip().lower()] = _clamp_conf(item.get("confidence", 0.6))
    for sym in identified_symptoms:
        confidence_scores.setdefault(sym, 0.7 if parsed else 0.5)

    default_lang = "te" if _contains_telugu_script(raw_text) else "en"
    body_locs = [str(x).strip() for x in (parsed.get("body_location") or []) if str(x).strip()] or ["unspecified"]
    assoc = [str(x).strip().lower() for x in (parsed.get("associated_symptoms") or []) if str(x).strip()]
    possible_conds = [str(x).strip() for x in (parsed.get("possible_conditions") or []) if str(x).strip()]
    warnings = [str(x).strip() for x in (parsed.get("warning_signs") or []) if str(x).strip()]
    uncertainties = [str(x).strip() for x in (parsed.get("uncertainty_notes") or []) if str(x).strip()]

    if not uncertainties:
        uncertainties.append("Symptom onset, duration, and severity require verification by a qualified clinician.")

    category = str(parsed.get("condition_category") or "").strip()
    if category not in taxonomy["categories"]:
        category = "Dermatology" if skin_meta is not None else "Infectious Disease / General Medicine"

    urgency = str(parsed.get("urgency_level") or "").strip()
    if urgency not in taxonomy["urgencies"]:
        urgency = "Routine"

    return {
        "original_user_input": raw_text,
        "language": str(parsed.get("language") or default_lang),
        "normalized_text": str(parsed.get("normalized_text") or raw_text),
        "identified_symptoms": identified_symptoms,
        "confidence_scores": confidence_scores,
        "body_location": body_locs,
        "duration": str(parsed.get("duration") or "unspecified"),
        "onset": str(parsed.get("onset") or "unspecified"),
        "severity": str(parsed.get("severity") or "unspecified"),
        "frequency": str(parsed.get("frequency") or "unspecified"),
        "associated_symptoms": assoc,
        "condition_category": category,
        "possible_conditions": possible_conds,
        "urgency_level": urgency,
        "warning_signs": warnings,
        "uncertainty_notes": uncertainties,
        "matched_dataset_records": [r["record_id"] for r in refs if r.get("record_id")],
        "verification_status": DEFAULT_VERIFICATION_STATUS,
        "llm_provider": "agy_cli_headless",
        "selected_model": res.model or chosen_model,
        "agy_conversation_id": res.conversation_id,
        "llm_metadata": {
            "conversation_id": res.conversation_id,
            "status": res.status,
            "exit_code": res.exit_code,
            "retry_count": res.retry_count,
            "duration_seconds": res.duration_seconds,
            "duration_ms": res.duration_ms,
            "usage": res.usage,
        },
        "notes": str(
            parsed.get("notes")
            or "Analyzed via Antigravity CLI (agy) proxy LLM grounded on Symptom Text Dataset; requires clinical verification."
        ),
    }
