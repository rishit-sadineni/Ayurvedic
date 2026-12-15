"""Real dataset-backed knowledge retrieval for symptom triage, skin catalog, and 391 botanical species."""

from __future__ import annotations

import csv
import json
import re
from functools import lru_cache
from pathlib import Path
from typing import Any

from .leaf_catalog import EXTERNAL_AYURVEDIC_DIR, load_species_catalog, lookup_species_details

PROJECT_ROOT = Path(__file__).resolve().parents[2]


def _symptom_dataset_dir() -> Path:
    if (EXTERNAL_AYURVEDIC_DIR / "symptom_text_dataset").is_dir():
        return EXTERNAL_AYURVEDIC_DIR / "symptom_text_dataset"
    return PROJECT_ROOT / "symptom_text_dataset"


def _skin_dataset_dir() -> Path:
    if (EXTERNAL_AYURVEDIC_DIR / "skin_condition_dataset").is_dir():
        return EXTERNAL_AYURVEDIC_DIR / "skin_condition_dataset"
    return PROJECT_ROOT / "skin_condition_dataset"


_STOPWORDS = frozenset({
    "a", "an", "and", "are", "as", "at", "be", "been", "being", "but", "by",
    "can", "did", "do", "does", "for", "from", "had", "has", "have", "having",
    "he", "her", "here", "his", "how", "i", "if", "in", "into", "is", "it",
    "its", "me", "mild", "my", "no", "not", "of", "on", "or", "our", "out",
    "she", "so", "some", "that", "the", "their", "them", "then", "there",
    "these", "they", "this", "to", "very", "was", "we", "were", "what",
    "when", "where", "which", "who", "will", "with", "would", "you", "your",
})


def _tokenize(text: str) -> list[str]:
    cleaned = re.sub(r"[^a-z0-9]+", " ", text.lower())
    return [tok for tok in cleaned.split() if len(tok) >= 3 and tok not in _STOPWORDS]


@lru_cache(maxsize=1)
def load_symptom_records() -> list[dict[str, Any]]:
    """Load the 1,700 structured symptom records from symptom_text_dataset/metadata.csv."""
    csv_path = _symptom_dataset_dir() / "metadata.csv"
    if not csv_path.is_file():
        return []
    records: list[dict[str, Any]] = []
    with csv_path.open("r", encoding="utf-8", newline="") as fh:
        reader = csv.DictReader(fh)
        for row in reader:
            symptom_names = [s.strip() for s in str(row.get("symptom_names", "")).split(";") if s.strip()]
            possible = [s.strip() for s in str(row.get("possible_conditions", "")).split(";") if s.strip()]
            red_flags = [s.strip() for s in str(row.get("red_flags", "")).split(";") if s.strip()]
            search_blob = " ".join([
                str(row.get("normalized_text", "")),
                str(row.get("symptom_names", "")),
                str(row.get("condition_label", "")),
                str(row.get("condition_category", "")),
                str(row.get("body_location", "")),
            ])
            records.append({
                "record_id": row.get("record_id", ""),
                "symptom_names": symptom_names,
                "body_location": row.get("body_location", ""),
                "duration": row.get("duration", ""),
                "severity": row.get("severity", ""),
                "condition_label": row.get("condition_label", ""),
                "condition_category": row.get("condition_category", ""),
                "possible_conditions": possible,
                "urgency_level": row.get("urgency_level", ""),
                "red_flags": red_flags,
                "data_source": row.get("data_source", ""),
                "verification_status": row.get("verification_status", ""),
                "_tokens": set(_tokenize(search_blob)),
                "_symptom_tokens": set(_tokenize(str(row.get("symptom_names", "")))),
            })
    return records


@lru_cache(maxsize=1)
def load_skin_condition_catalog() -> dict[str, dict[str, Any]]:
    """Load skin condition metadata from condition_catalog.csv and skin_metadata.json."""
    skin_dir = _skin_dataset_dir()
    out: dict[str, dict[str, Any]] = {}
    meta_json = skin_dir / "models" / "onnx" / "skin_metadata.json"
    if meta_json.is_file():
        data = json.loads(meta_json.read_text(encoding="utf-8"))
        for item in data.get("classes", []):
            cid = item.get("condition_id")
            if cid:
                out[cid] = dict(item)
    csv_path = skin_dir / "condition_catalog.csv"
    if csv_path.is_file():
        with csv_path.open("r", encoding="utf-8", newline="") as fh:
            for row in csv.DictReader(fh):
                cid = row.get("condition_id", "")
                if not cid:
                    continue
                entry = out.setdefault(cid, {"condition_id": cid})
                entry.setdefault("condition_name", row.get("condition_name", cid))
                entry.setdefault("typical_visible_features", row.get("typical_visible_features", ""))
                entry["sources"] = row.get("sources", "")
                entry["image_count"] = int(row["image_count"]) if str(row.get("image_count", "")).isdigit() else 0
    return out


def search_symptom_records(query_text: str, top_k: int = 5) -> dict[str, Any]:
    """Retrieve matching structured symptom-triage records from symptom_text_dataset without training."""
    tokens = _tokenize(query_text)
    records = load_symptom_records()
    if not tokens or not records:
        return {
            "dataset_available": len(records) > 0,
            "query_tokens": tokens,
            "matched_records": [],
            "extracted_symptoms": [],
            "candidate_categories": [],
            "urgency_levels": [],
            "red_flags": [],
        }

    q_set = set(tokens)
    scored: list[tuple[float, dict[str, Any]]] = []
    for rec in records:
        overlap_all = q_set & rec["_tokens"]
        if not overlap_all:
            continue
        overlap_sym = q_set & rec["_symptom_tokens"]
        # Weight exact symptom-name token overlap higher than general narrative overlap.
        score = (2.0 * len(overlap_sym) + len(overlap_all)) / (len(q_set) + 0.25 * len(rec["_symptom_tokens"]) + 1.0)
        if score > 0.12:
            scored.append((score, rec))

    scored.sort(key=lambda item: item[0], reverse=True)
    top_matches = scored[:top_k]

    extracted_symptoms: list[str] = []
    categories: list[str] = []
    urgencies: list[str] = []
    red_flags: list[str] = []
    formatted_matches: list[dict[str, Any]] = []

    for score, rec in top_matches:
        for sym in rec["symptom_names"]:
            sym_low = sym.lower()
            if any(t in sym_low for t in q_set) and sym not in extracted_symptoms:
                extracted_symptoms.append(sym)
        if rec["condition_category"] and rec["condition_category"] not in categories:
            categories.append(rec["condition_category"])
        if rec["urgency_level"] and rec["urgency_level"] not in urgencies:
            urgencies.append(rec["urgency_level"])
        for rf in rec["red_flags"]:
            if rf and rf.lower() != "none" and rf not in red_flags:
                red_flags.append(rf)
        formatted_matches.append({
            "record_id": rec["record_id"],
            "similarity_score": round(score, 4),
            "condition_label": rec["condition_label"],
            "condition_category": rec["condition_category"],
            "urgency_level": rec["urgency_level"],
            "symptom_names": rec["symptom_names"],
            "possible_conditions": rec["possible_conditions"],
            "red_flags": rec["red_flags"],
            "data_source": rec["data_source"],
            "verification_status": rec["verification_status"],
        })

    # Fallback: include recognized tokens when dataset symptom_names phrasing differs slightly.
    if not extracted_symptoms and top_matches:
        extracted_symptoms = list(tokens[:6])

    return {
        "dataset_available": True,
        "query_tokens": tokens,
        "matched_records": formatted_matches,
        "extracted_symptoms": extracted_symptoms[:10],
        "candidate_categories": categories,
        "urgency_levels": urgencies,
        "red_flags": red_flags[:8],
    }


# Clinical skin condition IDs mapped to dermatology/botanical search keywords in species_catalog.csv.
SKIN_CONDITION_TO_KEYWORDS: dict[str, list[str]] = {
    "COND_ACNE": ["acne", "antibacterial", "antimicrobial", "skin"],
    "COND_CONTACT_DERMATITIS": ["dermatitis", "rash", "soothing", "anti-inflammatory", "skin"],
    "COND_DRUG_RASH": ["rash", "skin"],
    "COND_ECZEMA_ATOPIC_DERMATITIS": ["eczema", "skin", "soothing", "anti-inflammatory", "itch"],
    "COND_FOLLICULITIS": ["antibacterial", "antimicrobial", "skin"],
    "COND_FUNGAL_TINEA": ["antifungal", "fungal", "ringworm", "skin"],
    "COND_HERPES": ["antiviral", "herpes", "soothing"],
    "COND_IMPETIGO_BACTERIAL": ["antibacterial", "antimicrobial", "wound"],
    "COND_INSECT_BITE": ["bite", "soothing", "anti-inflammatory", "itching"],
    "COND_PSORIASIS": ["psoriasis", "skin", "anti-inflammatory"],
    "COND_URTICARIA": ["urticaria", "itching", "soothing", "anti-inflammatory"],
    "COND_VITILIGO": ["vitiligo", "leucoderma", "skin"],
}

HIGH_RISK_SKIN_CONDITIONS = {
    "COND_DRUG_RASH": "Drug-induced eruptions can progress rapidly; review recent medications promptly with a physician.",
    "COND_HERPES": "Suspected herpes simplex/zoster vesicles require timely medical evaluation; avoid unverified topical pastes on open blisters.",
    "COND_IMPETIGO_BACTERIAL": "Suspected bacterial skin infection (impetigo) may require prescription antimicrobial therapy; avoid applying unsterile plant pastes to weeping lesions.",
}


def map_plants_and_symptoms(
    *,
    plant_names: list[str] | None = None,
    symptom_keywords: list[str] | None = None,
    skin_condition_ids: list[str] | None = None,
    urgency_levels: list[str] | None = None,
    red_flags: list[str] | None = None,
    limit: int = 6,
) -> dict[str, Any]:
    """Map identified plants, skin conditions, and symptoms against real repository catalogs with safety checks."""
    species_catalog = load_species_catalog()
    skin_catalog = load_skin_condition_catalog()

    clean_plants = [p.strip() for p in (plant_names or []) if p and p.strip()]
    clean_symptoms = [s.strip().lower() for s in (symptom_keywords or []) if s and s.strip()]
    clean_skin_ids = [c.strip() for c in (skin_condition_ids or []) if c and c.strip()]

    search_terms: list[str] = []
    for s in clean_symptoms:
        for tok in _tokenize(s):
            if tok not in search_terms:
                search_terms.append(tok)
    for cid in clean_skin_ids:
        for kw in SKIN_CONDITION_TO_KEYWORDS.get(cid, []):
            if kw not in search_terms:
                search_terms.append(kw)

    matched_species: list[dict[str, Any]] = []
    seen_scientific: set[str] = set()

    # 1. Direct lookup for any plant identified by A5 or mentioned by the user.
    for pname in clean_plants:
        for sp in lookup_species_details(pname):
            sci = sp["scientific_name"]
            if sci in seen_scientific:
                continue
            seen_scientific.add(sci)
            matched_species.append({
                "scientific_name": sci,
                "common_name": sp["common_name"],
                "botanical_family": sp["botanical_family"],
                "genus": sp["genus"],
                "leaf_shape": sp["leaf_shape"],
                "leaf_margin": sp["leaf_margin"],
                "leaf_texture": sp["leaf_texture"],
                "medicinal_uses": sp["medicinal_uses"],
                "health_conditions": sp["health_conditions"],
                "sources": sp["sources"],
                "matched_by": [f"identified_plant:{pname}"],
                "knowledge_source": "medicinal_plant_dataset/species_catalog.csv",
            })

    # 2. If symptoms or skin conditions are present, score species_catalog entries by traditional medicinal_uses relevance.
    if search_terms and species_catalog:
        scored_species: list[tuple[int, dict[str, Any], list[str]]] = []
        for sp in species_catalog:
            sci = sp["scientific_name"]
            if sci in seen_scientific:
                continue
            uses_lower = f"{sp.get('medicinal_uses', '')} {sp.get('health_conditions', '')}".lower()
            hits = [term for term in search_terms if term in uses_lower]
            if hits:
                # Prefer species with multiple term matches and non-generic botanical notes.
                score = len(hits) * 2 + (1 if "wild flora" not in uses_lower else 0)
                scored_species.append((score, sp, hits))

        scored_species.sort(key=lambda item: item[0], reverse=True)
        for _, sp, hits in scored_species[: max(1, limit - len(matched_species))]:
            sci = sp["scientific_name"]
            seen_scientific.add(sci)
            matched_species.append({
                "scientific_name": sci,
                "common_name": sp["common_name"],
                "botanical_family": sp["botanical_family"],
                "genus": sp["genus"],
                "leaf_shape": sp["leaf_shape"],
                "leaf_margin": sp["leaf_margin"],
                "leaf_texture": sp["leaf_texture"],
                "medicinal_uses": sp["medicinal_uses"],
                "health_conditions": sp["health_conditions"],
                "sources": sp["sources"],
                "matched_by": [f"use_keyword:{h}" for h in hits[:4]],
                "knowledge_source": "medicinal_plant_dataset/species_catalog.csv",
            })

    # 3. Safety checks and clinical guidance flags.
    safety_notices: list[str] = []
    urg_upper = {u.upper() for u in (urgency_levels or []) if u}
    if "EMERGENCY" in urg_upper:
        safety_notices.append(
            "URGENT SAFETY ALERT: Matched symptom triage records include 'Emergency' urgency. "
            "Seek immediate emergency medical care rather than relying on herbal remedies."
        )
    elif "URGENT" in urg_upper:
        safety_notices.append(
            "SAFETY ALERT: Matched symptom triage records include 'Urgent' urgency. "
            "Consult a qualified physician promptly."
        )
    if red_flags:
        safety_notices.append(f"Reported or matched clinical red flags: {'; '.join(red_flags[:4])}.")

    for cid in clean_skin_ids:
        if cid in HIGH_RISK_SKIN_CONDITIONS:
            safety_notices.append(HIGH_RISK_SKIN_CONDITIONS[cid])

    if clean_skin_ids:
        cond_names = [
            skin_catalog.get(cid, {}).get("condition_name", cid)
            for cid in clean_skin_ids
        ]
        safety_notices.append(
            f"Skin image classification ({', '.join(cond_names)}) is a visual decision-support signal only, "
            "not a confirmed dermatological diagnosis."
        )

    safety_notices.append(
        "Botanical medicinal-use notes from medicinal_plant_dataset reflect traditional/literature catalog entries "
        "for educational research and are not medical prescriptions. Consult a qualified clinician before use."
    )

    source_references: list[str] = []
    for sp in matched_species:
        ref = f"medicinal_plant_dataset/species_catalog.csv ({sp['scientific_name']}; sources: {sp.get('sources') or 'catalog'})"
        if ref not in source_references:
            source_references.append(ref)
    if clean_skin_ids:
        source_references.append("skin_condition_dataset/condition_catalog.csv (DenseNet201 12-class catalog)")
    if clean_symptoms:
        source_references.append("symptom_text_dataset/metadata.csv (1,700 structured triage records)")

    return {
        "matched_species": matched_species[:limit],
        "safety_notices": safety_notices,
        "source_references": source_references,
        "search_terms_used": search_terms,
    }
