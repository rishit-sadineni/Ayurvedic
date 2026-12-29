//! Multilingual Symptom Classification & Knowledge Mapping module (Rishita's workstream).
//!
//! Provides:
//! - Standardized multilingual symptom catalog (`en`, `te`, `hi`) loaded from
//!   `symptom_text_dataset/multilingual_symptoms.json`.
//! - Unicode-safe text normalization and language detection.
//! - Multi-symptom extraction with synonym, transliteration, spelling-variant,
//!   bounded edit-distance fuzzy matching, and negation handling.
//! - Explicit separation between patient-reported (explicit) symptoms,
//!   inferred dataset/condition associations, and traditional Ayurvedic symptom concepts.
//! - Honest handling of ambiguous, unknown, and unsupported symptoms.

pub mod catalog;
pub mod classifier;

pub use catalog::{
    AyurvedicIndication, ConditionMapping, LanguageEntry, StandardizedSymptom, SymptomCatalog,
    SymptomCatalogSearchHit, SymptomLanguageBundle, SymptomTranslationsView,
};
pub use classifier::{
    classify_symptoms, detect_language, is_multilingual_symptom_text, normalize_multilingual_text,
    tokenize_multilingual, AmbiguousSymptomMatch, ClassifiedSymptom, InferredAssociation,
    SymptomClassificationResult, SymptomClassifier,
};
