# Symptom Classification & Symptom Knowledge Mapping (Rishita's Workstream)

Complete documentation for the multilingual symptom classification pipeline, standardized symptom knowledge dataset, SQLite persistence layer, Rust Axum retrieval APIs, six-agent (`A1`/`A2`/`A4`) integration, and the handoff contract for Pranithi's Ayurvedic Knowledge Engine.

---

## 1. Deliverables Overview

| Deliverable | Location | Status |
|---|---|---|
| Standardized multilingual symptom dataset (60 symptoms: EN/TE/HI) | `symptom_text_dataset/multilingual_symptoms.json` | Complete |
| Pranithi Ayurvedic indication handoff contract (60 records, 59 mapped, 1 unmapped) | `symptom_text_dataset/symptom_ayurvedic_indication_mapping.json` | Complete |
| Dataset provenance & verification status guide | `symptom_text_dataset/DATA_SOURCES_AND_PROVENANCE.md` | Complete |
| Symptom catalog & classification Rust module | `rust-backend/src/symptoms/{mod,catalog,classifier}.rs` | Complete |
| SQLite symptom tables & idempotent sync migration | `rust-backend/src/db/mod.rs` | Complete |
| Symptom retrieval & classification HTTP APIs (7 endpoints) | `rust-backend/src/api/symptoms.rs`, `routes.rs` | Complete |
| A1 / A2 / A4 multilingual pipeline integration | `rust-backend/src/agents/{a1,a2,a4,a4_fusion}.rs` | Complete |
| Comprehensive automated tests | `rust-backend/tests/symptom_classification_tests.rs` | Complete |

---

## 2. Dataset Summary

- **`symptom_text_dataset/metadata.csv`** (existing, preserved untouched): 1,700 English symptom-to-triage records across 309 conditions and 15 clinical categories.
- **`symptom_text_dataset/multilingual_symptoms.json`** (new): **60** standardized symptom records:
  - **46 / 46 (100%)** unique `symptom_names` from `metadata.csv` (excluding `unspecified symptom presentation`).
  - **14** complementary dermatological/clinical symptoms aligned with `skin_condition_dataset/condition_catalog.csv` and common patient presentations.
  - Every entry includes `symptom_id` (`SYM_STD_*`), `canonical_name`, `category`, `description`, `languages` (`en`, `te`, `hi` with synonyms, transliterations, spelling variants), `related_condition_categories`, `related_conditions`, `ayurvedic_indications`, `source`, and `verification_status`.
- **Verification honesty:** No unverified record is marked as clinically verified. Terminology carries `dataset_derived_pending_md_and_linguist_review` or `curated_dermatology_pending_md_and_linguist_review`. Classical Ayurvedic symptom concepts carry `traditional_reference_pending_bams_review`.

---

## 3. SQLite Database Schema

Additive tables created automatically on startup (`Database::init_schema`). Kept strictly separate from `conversations`/`conversation_messages` and from other members' plant/skin datasets:

- `symptoms` — standardized symptom core metadata (`symptom_id` PK, `canonical_name`, `dataset_key`, `category`, `description`, `severity_hint`, `is_red_flag_indicator`, `is_ambiguous_when_isolated`, `source`, `verification_status`, `updated_at`)
- `symptom_terms` — normalized multilingual terms (`en`/`te`/`hi`, `term_type`: `primary`/`synonym`/`transliteration`/`spelling_variant`), unique on `(symptom_id, language, normalized_term, term_type)`
- `symptom_condition_mappings` — symptom-to-condition links with category, urgency, relationship type, source, and verification status, unique on `(symptom_id, condition_name)`
- `symptom_ayurvedic_indications` — symptom-to-Ayurvedic-concept handoff records with Sanskrit/IAST term, English concept, dosha associations JSON, source, verification status, and handoff note, unique on `(symptom_id, sanskrit_term)`

Startup sync (`Database::sync_symptom_catalog`) uses `ON CONFLICT ... DO UPDATE` and `INSERT OR IGNORE`, so repeated startups never create duplicate rows and never overwrite existing conversation data.

---

## 4. Symptom Retrieval & Classification APIs

All endpoints return `source` and `verification_status` metadata and non-diagnostic disclaimers. Validation errors return HTTP `400` or `404` using `{"detail": {"error": "...", "message": "..."}}`.

### 4.1 List / Filter Symptoms
`GET /api/v1/symptoms?category=Dermatology&limit=20&offset=0`
- Optional params: `q`, `lang` (`en|te|hi|all`), `category`, `limit` (`1..=100`), `offset`.

### 4.2 Search Symptoms (English / Telugu / Hindi / Transliteration)
`GET /api/v1/symptoms/search?q=దురద&lang=te&limit=20`

Example response:
```json
{
  "query": "దురద",
  "language_filter": "te",
  "count": 1,
  "results": [
    {
      "symptom_id": "SYM_STD_ITCHING",
      "canonical_name": "Itching (Pruritus)",
      "category": "Dermatology",
      "matched_term": "దురద",
      "matched_language": "te",
      "match_type": "exact_primary",
      "score": 1.0,
      "source": "symptom_text_dataset/metadata.csv (176 records); curated EN/TE/HI terminology",
      "verification_status": "dataset_derived_pending_md_and_linguist_review"
    }
  ]
}
```

### 4.3 Classify Natural-Language Symptoms
`POST /api/v1/symptoms/classify`

Request:
```json
{
  "text": "నాకు జ్వరం మరియు దురద ఉంది",
  "language_hint": "auto",
  "include_conditions": true,
  "include_ayurvedic_indications": true
}
```
Response includes: `original_text`, `normalized_text`, `detected_language`, `explicit_symptoms`, `negated_symptoms`, `ambiguous_symptoms`, `unrecognized_terms`, `inferred_associations`, `canonical_english_query_terms`, `categories`, `red_flag_symptoms`, `related_conditions`, `ayurvedic_indications`, `dataset_retrieval`, `overall_confidence`, `uncertainty_flags`, `needs_clarification`, `clarification_prompts`, and `disclaimer`.

### 4.4 Retrieve Symptom by Standardized ID
`GET /api/v1/symptoms/SYM_STD_FEVER`

### 4.5 Retrieve Translations & Synonyms
`GET /api/v1/symptoms/SYM_STD_FEVER/translations`

### 4.6 Retrieve Condition Mappings
`GET /api/v1/symptoms/SYM_STD_CHEST_PAIN/conditions`
- Returns both curated `related_conditions` and matching `dataset_triage_matches` from `symptom_text_dataset/metadata.csv`.

### 4.7 Retrieve Documented Ayurvedic Indication Mappings
`GET /api/v1/symptoms/SYM_STD_ITCHING/ayurvedic-indications`

Example response:
```json
{
  "symptom_id": "SYM_STD_ITCHING",
  "canonical_name": "Itching (Pruritus)",
  "category": "Dermatology",
  "mapping_status": "mapped_traditional_concept_pending_bams_review",
  "ayurvedic_indications": [
    {
      "sanskrit_term": "कण्डू",
      "iast_term": "Kandu",
      "english_concept": "Itching / pruritus",
      "dosha_associations": ["Kapha", "Pitta"],
      "association_type": "traditional_symptom_concept",
      "source": "WHO International Standard Terminologies on Ayurveda (2022); NAMASTE Portal",
      "verification_status": "traditional_reference_pending_bams_review"
    }
  ],
  "handoff_note": "Symptom-level traditional association only. Pass symptom_id to Pranithi's Ayurvedic Knowledge Engine for formulation, dosage, and safety evaluation.",
  "scope_boundary": "Excludes formulations, dosages, prescriptions, and adverse-effect predictions (owned by Pranithi's Ayurvedic Knowledge Engine)."
}
```

---

## 5. Six-Agent Integration (`A1`, `A2`, `A4`)

- **A1 (`src/agents/a1.rs`)**: Detects input language (`en`, `te`, `hi`, `mixed`, `unknown`) via Unicode script checks, routes Telugu/Hindi/transliterated symptom queries to `symptoms_only` (or `combined` with plant image), and preserves Telugu/Devanagari tokens alongside existing ASCII tokens.
- **A2 (`src/agents/a2.rs`)**: Preserves Telugu and Devanagari scripts in `prepare_model_text` (no longer stripped by ASCII-only filter) and forwards `detected_language` in `DerivedInformationLayer` and `A4PayloadMeta`.
- **A4 (`src/agents/a4.rs`, `src/agents/a4_fusion.rs`)**: `DatasetSymptomFallbackProvider` classifies input using `SymptomClassifier`, maps Telugu/Hindi/transliterated symptoms to canonical English query terms to retrieve matching records from the 1,700-record English `symptom_text_dataset`, merges red-flag symptom alerts, and attaches `structured_symptom_classification` (`#[serde(default)]`) to `A4Result`. All existing A3/A6/orchestrator contracts remain backward compatible.

---

## 6. Integration Contract for Pranithi's Knowledge Engine

Pranithi's Ayurvedic Knowledge Engine can integrate using either:
1. **Static dataset file:** `symptom_text_dataset/symptom_ayurvedic_indication_mapping.json`
2. **HTTP API:** `GET /api/v1/symptoms/{symptom_id}/ayurvedic-indications`
3. **SQLite table:** `symptom_ayurvedic_indications` joined on `symptom_id`

Key guarantee: This module intentionally contains **no** formulations, dosages, drug-herb interaction logic, adverse-effect predictions, or treatment prescriptions.

---

## 7. Team Boundaries Preserved

No changes were made to:
- `medicinal_plant_dataset/` or `bioclip_2_5_ayurvedic/` (Layankith)
- `skin_condition_dataset/` (Rishit)
- `ayurvedic_kb/plants_kb.json` or `rust-backend/src/agents/a6.rs` (Pranithi)
- `frontend/`, `appfrontend/`, `java-frontend/`, `dshbackend/` (Sathwik / UI)
- `rust-backend/src/agents/a5.rs`, `a3.rs`, `models/*`, `multi_plant.rs`, `ood_local.rs`
