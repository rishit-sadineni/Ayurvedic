# Symptom Knowledge Dataset — Sources, Provenance & Verification Status

This document records the provenance, licensing, verification status, and team boundaries for the symptom knowledge datasets maintained in `symptom_text_dataset/`.

## 1. Datasets in This Directory

| File | Records | Owner | Purpose |
|---|---:|---|---|
| `metadata.csv` / `metadata.jsonl` | 1,700 | Rishita (existing) | Structured English symptom-to-triage NLP records (`train`: 1,354, `val`: 173, `test`: 173) |
| `condition_catalog.csv` | 309 | Rishita (existing) | Unique conditions, categories, urgency levels, and source provenance |
| `category_to_idx.json` | 15 | Rishita (existing) | Deterministic clinical category label index |
| `urgency_to_idx.json` | 5 | Rishita (existing) | Deterministic triage urgency label index |
| `multilingual_symptoms.json` | 60 | Rishita (new) | Standardized multilingual (English, Telugu, Hindi) symptom terminology, synonyms, transliterations, spelling variants, condition mappings, and documented Ayurvedic indication mappings |
| `symptom_ayurvedic_indication_mapping.json` | 60 | Rishita (new) | Clean symptom-to-Ayurvedic-indication handoff contract for **Pranithi's Ayurvedic Knowledge Engine** (no formulations, dosages, or treatment prescriptions) |

## 2. Source Provenance

### Primary Clinical/Triage Symptom Data (existing `metadata.csv`)
- `sweatSmile/medical-symptom-triage-structured` — **1,360 records (80.0%)** — structured triage records with duration, severity, urgency, red flags, and differential conditions. Status: `synthetic_clinical_triage_pending_md_review`.
- `gretelai/symptom_to_diagnosis` — **170 records (10.0%)** — conversational patient symptom complaints across 22 conditions. Status: `community_benchmark_pending_md_review`.
- `NeuronZero/Symptom2Disease` — **170 records (10.0%)** — natural symptom narratives across 24 conditions (overlap-filtered against `gretelai`). Status: `community_benchmark_pending_md_review`.

### Dermatological Condition Alignment
- `skin_condition_dataset/condition_catalog.csv` — 12 visual skin-condition classes (`COND_ACNE`, `COND_CONTACT_DERMATITIS`, `COND_DRUG_RASH`, `COND_ECZEMA_ATOPIC_DERMATITIS`, `COND_FOLLICULITIS`, `COND_FUNGAL_TINEA`, `COND_HERPES`, `COND_IMPETIGO_BACTERIAL`, `COND_INSECT_BITE`, `COND_PSORIASIS`, `COND_URTICARIA`, `COND_VITILIGO`). Read-only reference; not modified by this workstream.

### Multilingual Terminology (English / Telugu / Hindi)
- Standardized IDs: **46** directly derived from `symptom_text_dataset/metadata.csv` (`symptom_names` column, excluding `unspecified symptom presentation`) + **14** complementary clinical/dermatological symptom entries aligned with `skin_condition_dataset/condition_catalog.csv` and common patient presentations.
- Telugu (`te`) & Hindi (`hi`) terms, synonyms, and Romanized transliterations (Tenglish/Hinglish): curated directly for medical-domain consistency (not blind machine translation).
- **Verification status:** `pending_md_and_native_linguist_review` — **not** marked as clinically verified. Qualified medical and native Telugu/Hindi clinical reviewers should validate phrasing and regional dialects before clinical deployment.

### Traditional Ayurvedic Indication Mapping (Symptom-Concept Level Only)
- Reference frameworks cited:
  - **WHO International Standard Terminologies on Ayurveda (2022)** — standard Sanskrit/IAST symptom and morbidity terminology reference.
  - **National AYUSH Morbidity and Standardized Terminologies Electronic (NAMASTE) Portal**, Ministry of AYUSH, Government of India — standard Ayurveda morbidity terminology reference.
- **Verification status:** `traditional_reference_pending_bams_review` — conceptual mappings only. They represent **traditional Ayurvedic symptom associations** and are **strictly separated** from patient-reported symptoms and modern medical diagnoses.
- **Unmapped or uncertain terms:** Where a single unambiguous classical term is not confirmed locally, the `ayurvedic_indications` array is left empty or explicitly tagged `pending_bams_review` rather than fabricating citations.

## 3. Team Boundary — Handoff to Pranithi's Knowledge Engine

This dataset intentionally **excludes**:
- Medicinal formulations and recipe compositions
- Dosage recommendations or administration schedules
- Drug-herb interaction tables and adverse-effect prediction logic
- Clinical treatment prescriptions

To connect with Pranithi's Ayurvedic knowledge engine, consume `symptom_ayurvedic_indication_mapping.json` (or `GET /api/v1/symptoms/{symptom_id}/ayurvedic-indications`) using `symptom_id` as the stable join key.

## 4. Verification Status Legend

| Status | Meaning |
|---|---|
| `dataset_derived_pending_md_and_linguist_review` | Standardized ID and condition links derived from `symptom_text_dataset/metadata.csv`; EN/TE/HI terms require native clinical linguist & MD review |
| `curated_dermatology_pending_md_and_linguist_review` | Added for alignment with the 12-class skin pipeline and common patient descriptions; requires MD & native linguist review |
| `traditional_reference_pending_bams_review` | Classical Ayurvedic symptom/nidana concept aligned with WHO/NAMASTE terminology frameworks; requires BAMS practitioner review |
| `unverified_external_reference` | Reserved for external items not yet validated in local dataset |

> **Medical Disclaimer:** All records in this directory are for educational, NLP research, and decision-support prototyping only. They do **not** constitute confirmed medical diagnoses, Ayurvedic prescriptions, or clinical advice.
