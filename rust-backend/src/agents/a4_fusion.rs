//! A4 Evidence Fusion & Optional M2 Interface:
//! - Defines `SymptomEvidenceProvider` (M2 Option A: optional trained/LLM extractor with
//!   1,700-record `symptom_text_dataset` retrieval fallback).
//! - Defines `SkinClassifierProvider` (M3 DenseNet201 adapter trait for testable fusion).
//! - Combines symptom evidence, skin image evidence, OOD checks, and A2 context into
//!   a non-diagnostic `A4FusionReport` with confidence, conflict, and uncertainty flags.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::agents::a2::ExtractedContext;
use crate::knowledge::{KnowledgeBase, SymptomRetrievalResult};
use crate::models::skin::{SkinAnalysisResult, SkinEngine};
use crate::ood_local::SkinOodDecision;
use crate::symptoms::{classify_symptoms, SymptomClassificationResult};

pub const SKIN_HIGH_CONFIDENCE: f32 = 0.70;
pub const SKIN_ACCEPT_CONFIDENCE: f32 = 0.55;
pub const SYMPTOM_HIGH_SIMILARITY: f32 = 0.45;
pub const SYMPTOM_MIN_SIMILARITY: f32 = 0.15;

/// Structured symptom evidence expected from M2 (optional model, LLM extractor, or dataset fallback).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SymptomEvidenceInput {
    pub provider_name: String,
    pub provider_mode: String, // "DATASET_FALLBACK", "LLM_STRUCTURED", "M2_MODEL", "MOCK"
    pub llm_configured: bool,
    pub extracted_symptoms: Vec<String>,
    pub candidate_conditions: Vec<SymptomConditionCandidate>,
    pub candidate_categories: Vec<String>,
    pub urgency_levels: Vec<String>,
    pub red_flags: Vec<String>,
    pub raw_retrieval: Option<SymptomRetrievalResult>,
    #[serde(default)]
    pub structured_classification: Option<SymptomClassificationResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymptomConditionCandidate {
    pub condition_name: String,
    pub category: String,
    pub confidence: f32,
}

/// Optional M2 / LLM symptom-extraction interface (Option A).
pub trait SymptomEvidenceProvider {
    fn extract_symptoms(&self, text: &str) -> Result<SymptomEvidenceInput, String>;
}

/// Default active provider: deterministic token-overlap retrieval over `symptom_text_dataset` (1,700 records).
pub struct DatasetSymptomFallbackProvider<'a> {
    pub kb: &'a KnowledgeBase,
}

impl<'a> SymptomEvidenceProvider for DatasetSymptomFallbackProvider<'a> {
    fn extract_symptoms(&self, text: &str) -> Result<SymptomEvidenceInput, String> {
        let classification = if !self.kb.symptom_catalog.is_empty() {
            Some(classify_symptoms(&self.kb.symptom_catalog, text, None))
        } else {
            None
        };

        // Enrich English dataset retrieval when multilingual (TE/HI/transliterated) symptoms are matched
        // so non-English symptom descriptions still retrieve relevant records from symptom_text_dataset.
        let retrieval_query = match classification.as_ref() {
            Some(cls) if !cls.canonical_english_query_terms.is_empty() => {
                if cls.detected_language == "en" {
                    format!("{} {}", text, cls.canonical_english_query_terms.join(" "))
                } else {
                    cls.canonical_english_query_terms.join(" ")
                }
            }
            _ => text.to_string(),
        };

        let tr = self.kb.search_symptom_records(&retrieval_query, 5);
        let mut candidates = Vec::new();
        for rec in &tr.matched_records {
            let sim = (rec.similarity_score as f32).clamp(0.0, 1.0);
            if !rec.condition_label.is_empty()
                && !candidates.iter().any(|c: &SymptomConditionCandidate| {
                    c.condition_name.eq_ignore_ascii_case(&rec.condition_label)
                })
            {
                candidates.push(SymptomConditionCandidate {
                    condition_name: rec.condition_label.clone(),
                    category: rec.condition_category.clone(),
                    confidence: (sim * 10000.0).round() / 10000.0,
                });
            }
        }

        let mut syms: Vec<String> = Vec::new();
        let mut categories = tr.candidate_categories.clone();
        let mut urgency_levels = tr.urgency_levels.clone();
        let mut red_flags = tr.red_flags.clone();

        if let Some(ref cls) = classification {
            for term in &cls.canonical_english_query_terms {
                if !syms.iter().any(|s| s.eq_ignore_ascii_case(term)) {
                    syms.push(term.clone());
                }
            }
            for cat in &cls.categories {
                if !categories.iter().any(|c| c.eq_ignore_ascii_case(cat)) {
                    categories.push(cat.clone());
                }
            }
            for rf_id in &cls.red_flag_symptoms {
                let label = self
                    .kb
                    .symptom_catalog
                    .get_by_id(rf_id)
                    .map(|s| format!("Red-flag symptom reported: {}", s.canonical_name))
                    .unwrap_or_else(|| format!("Red-flag symptom reported: {rf_id}"));
                if !red_flags.contains(&label) {
                    red_flags.push(label);
                }
                if !urgency_levels.iter().any(|u| {
                    u.eq_ignore_ascii_case("Urgent") || u.eq_ignore_ascii_case("Emergency")
                }) {
                    urgency_levels.push("Urgent".into());
                }
            }
        }

        if syms.is_empty() {
            syms = if !tr.extracted_symptoms.is_empty() {
                tr.extracted_symptoms.clone()
            } else {
                tr.query_tokens.iter().take(6).cloned().collect()
            };
        }

        let provider_name = if classification.is_some() {
            "multilingual_symptom_classifier + symptom_text_dataset_retrieval".into()
        } else {
            "symptom_text_dataset_retrieval".into()
        };

        Ok(SymptomEvidenceInput {
            provider_name,
            provider_mode: "DATASET_FALLBACK".into(),
            llm_configured: false,
            extracted_symptoms: syms,
            candidate_conditions: candidates,
            candidate_categories: categories,
            urgency_levels,
            red_flags,
            raw_retrieval: Some(tr),
            structured_classification: classification,
        })
    }
}

/// Future-ready adapter allowing an external/local LLM extractor to pass pre-extracted structured symptoms into A4.
pub struct PreExtractedLlmSymptomProvider {
    pub structured: SymptomEvidenceInput,
}

impl SymptomEvidenceProvider for PreExtractedLlmSymptomProvider {
    fn extract_symptoms(&self, _text: &str) -> Result<SymptomEvidenceInput, String> {
        Ok(self.structured.clone())
    }
}

/// Trait abstracting M3 skin classifier (`predict_skin`) so A4 stays decoupled and testable with mocks.
pub trait SkinClassifierProvider {
    fn predict_skin_bytes(&self, bytes: &[u8], top_k: usize) -> Result<SkinAnalysisResult, String>;
    fn predict_skin_file(&self, path: &Path, top_k: usize) -> Result<SkinAnalysisResult, String>;
}

impl SkinClassifierProvider for SkinEngine {
    fn predict_skin_bytes(&self, bytes: &[u8], top_k: usize) -> Result<SkinAnalysisResult, String> {
        self.predict_bytes(bytes, top_k).map_err(|e| e.to_string())
    }

    fn predict_skin_file(&self, path: &Path, top_k: usize) -> Result<SkinAnalysisResult, String> {
        self.predict_file(path, top_k).map_err(|e| e.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FusedConditionCandidate {
    pub condition_name: String,
    pub condition_id: Option<String>,
    pub source_modalities: Vec<String>,
    pub skin_confidence: Option<f32>,
    pub symptom_confidence: Option<f32>,
    pub fused_confidence: f32,
    pub support_level: String, // "corroborated", "single_modality", "weak_or_uncertain"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModalityEvidenceSummary {
    pub symptom_text_used: bool,
    pub skin_image_used: bool,
    pub symptom_provider_mode: Option<String>,
    pub symptom_terms: Vec<String>,
    pub symptom_categories: Vec<String>,
    pub skin_top_prediction: Option<String>,
    pub skin_top_confidence: Option<f32>,
    pub skin_domain_status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A4FusionReport {
    pub status: String,
    pub possible_conditions: Vec<FusedConditionCandidate>,
    pub modality_evidence: ModalityEvidenceSummary,
    pub overall_confidence: f32,
    pub uncertainty_flags: Vec<String>,
    pub conflicting_evidence_warnings: Vec<String>,
    pub missing_modalities: Vec<String>,
    pub context_applied: ExtractedContext,
    pub m2_status_note: String,
    pub disclaimer: String,
}

fn round4(v: f32) -> f32 {
    (v * 10000.0).round() / 10000.0
}

fn skin_condition_keywords(condition_name: &str) -> &'static [&'static str] {
    let low = condition_name.to_ascii_lowercase();
    if low.contains("acne") {
        &[
            "acne",
            "pimple",
            "pimples",
            "pustule",
            "comedone",
            "blackhead",
            "whitehead",
            "follicul",
        ]
    } else if low.contains("eczema") || low.contains("atopic") {
        &[
            "eczema",
            "atopic",
            "dermatitis",
            "itch",
            "itchy",
            "itching",
            "dry",
            "scaly",
            "rash",
            "redness",
        ]
    } else if low.contains("contact") {
        &[
            "contact",
            "dermatitis",
            "allergy",
            "allergic",
            "itch",
            "rash",
            "redness",
        ]
    } else if low.contains("psoriasis") {
        &[
            "psoriasis",
            "plaque",
            "scaly",
            "scales",
            "silver",
            "elbow",
            "knee",
        ]
    } else if low.contains("tinea") || low.contains("fungal") {
        &[
            "tinea", "fungal", "fungus", "ringworm", "itch", "circular", "scaly",
        ]
    } else if low.contains("urticaria") || low.contains("hive") {
        &[
            "urticaria",
            "hives",
            "wheal",
            "welts",
            "allergy",
            "itch",
            "swelling",
        ]
    } else if low.contains("herpes") {
        &[
            "herpes", "blister", "blisters", "vesicle", "burning", "tingling", "crust",
        ]
    } else if low.contains("impetigo") {
        &[
            "impetigo",
            "bacterial",
            "crust",
            "crusting",
            "honey",
            "oozing",
            "blister",
        ]
    } else if low.contains("folliculitis") {
        &[
            "folliculitis",
            "follicle",
            "bump",
            "bumps",
            "pustule",
            "hair",
        ]
    } else if low.contains("vitiligo") {
        &[
            "vitiligo",
            "pigment",
            "depigmentation",
            "white",
            "patch",
            "patches",
        ]
    } else if low.contains("drug") {
        &[
            "drug",
            "medication",
            "medicine",
            "rash",
            "allergy",
            "reaction",
        ]
    } else if low.contains("insect") || low.contains("bite") {
        &["insect", "bite", "bites", "sting", "bump", "itch"]
    } else {
        &["skin", "rash", "lesion"]
    }
}

fn is_non_dermatologic_category(cat: &str) -> bool {
    let low = cat.to_ascii_lowercase();
    low.contains("respiratory")
        || low.contains("cardiovascular")
        || low.contains("gastrointestinal")
        || low.contains("neurolog")
        || low.contains("musculoskeletal")
        || low.contains("endocrine")
        || low.contains("urinary")
        || low.contains("psychiatric")
}

/// Fuse available evidence from symptom extraction (M2/LLM/dataset), skin classification (M3),
/// OOD domain assessment, and A2 contextual extraction.
pub fn fuse_symptom_and_skin_evidence(
    symptom_ev: Option<&SymptomEvidenceInput>,
    skin_res: Option<&SkinAnalysisResult>,
    skin_ood: Option<&SkinOodDecision>,
    context: &ExtractedContext,
) -> A4FusionReport {
    let has_sym = symptom_ev.is_some();
    let has_skin = skin_res.is_some();

    let mut missing_modalities = Vec::new();
    if !has_skin {
        missing_modalities.push("skin_image".into());
    }
    if !has_sym {
        missing_modalities.push("symptom_text".into());
    }

    let disclaimer = "Educational Ayurvedic & botanical decision-support only — NOT a medical diagnosis or prescription. Consult a qualified clinician.".to_string();
    let m2_status_note = match symptom_ev {
        Some(ev) => format!(
            "M2 optional interface active via '{}' (mode={}, llm_configured={}).",
            ev.provider_name, ev.provider_mode, ev.llm_configured
        ),
        None => "M2 symptom interface not invoked (no symptom text provided).".into(),
    };

    if !has_sym && !has_skin {
        return A4FusionReport {
            status: "INVALID_NO_MODALITY".into(),
            possible_conditions: Vec::new(),
            modality_evidence: ModalityEvidenceSummary {
                symptom_text_used: false,
                skin_image_used: false,
                symptom_provider_mode: None,
                symptom_terms: Vec::new(),
                symptom_categories: Vec::new(),
                skin_top_prediction: None,
                skin_top_confidence: None,
                skin_domain_status: None,
            },
            overall_confidence: 0.0,
            uncertainty_flags: vec!["NO_EVIDENCE_MODALITIES_SUPPLIED".into()],
            conflicting_evidence_warnings: Vec::new(),
            missing_modalities,
            context_applied: context.clone(),
            m2_status_note,
            disclaimer,
        };
    }

    let mut uncertainty_flags = Vec::new();
    let mut conflicts = Vec::new();

    if !has_sym || !has_skin {
        uncertainty_flags.push("SINGLE_MODALITY_ONLY".into());
    }

    let skin_suppressed = skin_ood
        .map(|d| d.suppress_class_diagnosis)
        .unwrap_or(false);
    if let Some(ood) = skin_ood {
        if ood.suppress_class_diagnosis {
            uncertainty_flags.push(format!(
                "SKIN_DIAGNOSIS_SUPPRESSED:{}",
                ood.assessment.dataset_status
            ));
        }
        if ood.urgent_warning {
            uncertainty_flags.push("VISUAL_RED_FLAG_FEATURES".into());
        }
    }

    // Collect skin candidates (if not suppressed by OOD/blur/normal-skin guard)
    let mut by_name: HashMap<String, FusedConditionCandidate> = HashMap::new();
    if let Some(sa) = skin_res {
        if !skin_suppressed {
            if sa.top_confidence < SKIN_ACCEPT_CONFIDENCE {
                uncertainty_flags.push("LOW_SKIN_CONFIDENCE".into());
            }
            for pred in &sa.differential_predictions {
                let key = pred.condition_name.to_ascii_lowercase();
                let support = if pred.confidence >= SKIN_ACCEPT_CONFIDENCE {
                    "single_modality"
                } else {
                    "weak_or_uncertain"
                };
                by_name.insert(
                    key,
                    FusedConditionCandidate {
                        condition_name: pred.condition_name.clone(),
                        condition_id: Some(pred.condition_id.clone()),
                        source_modalities: vec!["skin_image_m3".into()],
                        skin_confidence: Some(round4(pred.confidence)),
                        symptom_confidence: None,
                        fused_confidence: round4(pred.confidence),
                        support_level: support.into(),
                    },
                );
            }
        }
    }

    // Build symptom vocabulary blob for cross-modal corroboration & conflict detection
    let mut sym_blob_parts = Vec::new();
    if let Some(ev) = symptom_ev {
        sym_blob_parts.extend(ev.extracted_symptoms.iter().cloned());
        sym_blob_parts.extend(ev.candidate_categories.iter().cloned());
        for c in &ev.candidate_conditions {
            sym_blob_parts.push(c.condition_name.clone());
        }
        if ev.candidate_conditions.is_empty() {
            uncertainty_flags.push("NO_CLOSE_SYMPTOM_DATASET_MATCH".into());
        } else if ev.candidate_conditions[0].confidence < SYMPTOM_MIN_SIMILARITY {
            uncertainty_flags.push("LOW_SYMPTOM_CONFIDENCE".into());
        }
        if !ev.red_flags.is_empty()
            || ev.urgency_levels.iter().any(|u| {
                let ul = u.to_ascii_lowercase();
                ul.contains("emergency") || ul.contains("urgent") || ul.contains("high")
            })
        {
            uncertainty_flags.push("URGENT_SYMPTOM_RED_FLAGS".into());
        }
    }
    sym_blob_parts.extend(context.associated_cues.iter().cloned());
    sym_blob_parts.extend(context.body_locations.iter().cloned());
    let sym_blob = sym_blob_parts.join(" ").to_ascii_lowercase();

    // Merge M2/symptom condition candidates with M3 skin candidates
    if let Some(ev) = symptom_ev {
        for cand in &ev.candidate_conditions {
            let key = cand.condition_name.to_ascii_lowercase();
            // Try direct name match or semantic skin-class overlap
            let matched_skin_key = if by_name.contains_key(&key) {
                Some(key.clone())
            } else {
                by_name
                    .keys()
                    .find(|sk| {
                        let kws = skin_condition_keywords(sk);
                        kws.iter().any(|kw| key.contains(kw))
                    })
                    .cloned()
            };

            if let Some(sk) = matched_skin_key {
                if let Some(existing) = by_name.get_mut(&sk) {
                    if !existing
                        .source_modalities
                        .contains(&"symptom_text_m2".to_string())
                    {
                        existing.source_modalities.push("symptom_text_m2".into());
                    }
                    let prev_sym = existing.symptom_confidence.unwrap_or(0.0);
                    let sym_c = prev_sym.max(cand.confidence);
                    existing.symptom_confidence = Some(round4(sym_c));
                    let skin_c = existing.skin_confidence.unwrap_or(0.0);
                    let weighted = 0.65 * skin_c + 0.35 * sym_c;
                    let fused = (skin_c.max(sym_c).max(weighted) + 0.05).min(0.95);
                    existing.fused_confidence = round4(fused);
                    existing.support_level = "corroborated".into();
                }
            } else {
                let support = if cand.confidence >= SYMPTOM_HIGH_SIMILARITY {
                    "single_modality"
                } else {
                    "weak_or_uncertain"
                };
                by_name.insert(
                    key,
                    FusedConditionCandidate {
                        condition_name: cand.condition_name.clone(),
                        condition_id: None,
                        source_modalities: vec!["symptom_text_m2".into()],
                        skin_confidence: None,
                        symptom_confidence: Some(round4(cand.confidence)),
                        fused_confidence: round4(cand.confidence),
                        support_level: support.into(),
                    },
                );
            }
        }
    }

    // Check semantic agreement between top skin prediction and symptom text keywords
    if let (Some(sa), Some(ev)) = (skin_res, symptom_ev) {
        if !skin_suppressed {
            if let Some(top_skin) = sa.top_prediction.as_deref() {
                let top_key = top_skin.to_ascii_lowercase();
                let top_kws = skin_condition_keywords(top_skin);
                let text_supports_top_skin = top_kws.iter().any(|kw| sym_blob.contains(kw));
                if text_supports_top_skin {
                    if let Some(entry) = by_name.get_mut(&top_key) {
                        if !entry
                            .source_modalities
                            .contains(&"symptom_text_cues".to_string())
                            && !entry
                                .source_modalities
                                .contains(&"symptom_text_m2".to_string())
                        {
                            entry.source_modalities.push("symptom_text_cues".into());
                            entry.support_level = "corroborated".into();
                            entry.fused_confidence =
                                round4((entry.fused_confidence + 0.06).min(0.95));
                        }
                    }
                } else {
                    // Check for explicit conflict:
                    // 1) Symptom text is strongly non-dermatological
                    let non_derm = !ev.candidate_categories.is_empty()
                        && ev
                            .candidate_categories
                            .iter()
                            .all(|c| is_non_dermatologic_category(c));
                    // 2) Or symptom text explicitly names a different skin condition
                    let other_explicit_skin = [
                        "acne",
                        "eczema",
                        "psoriasis",
                        "vitiligo",
                        "tinea",
                        "ringworm",
                        "urticaria",
                        "hives",
                        "herpes",
                        "impetigo",
                        "folliculitis",
                        "insect bite",
                    ]
                    .into_iter()
                    .filter(|term| !top_kws.contains(term) && sym_blob.contains(term))
                    .collect::<Vec<_>>();

                    if non_derm {
                        conflicts.push(format!(
                            "Conflicting modalities: written symptoms align with non-dermatological category ({}) while skin image suggests '{}'.",
                            ev.candidate_categories.join(", "),
                            top_skin
                        ));
                    } else if !other_explicit_skin.is_empty() {
                        conflicts.push(format!(
                            "Conflicting predictions: symptom text references '{}' whereas DenseNet201 visual classifier's top match is '{}'.",
                            other_explicit_skin.join(", "),
                            top_skin
                        ));
                    }
                }

                // Severity / red-flag mismatch check (e.g. fever/blistering text vs mild non-febrile class)
                let systemic_or_acute = sym_blob.contains("fever")
                    || sym_blob.contains("bleeding")
                    || sym_blob.contains("blister");
                if systemic_or_acute && matches!(top_key.as_str(), "acne" | "vitiligo") {
                    conflicts.push(format!(
                        "Severity conflict: reported systemic/acute symptoms (fever/bleeding/blistering) are atypical for '{}' alone; clinical assessment is advised.",
                        top_skin
                    ));
                }
            }
        } else if let Some(ood) = skin_ood {
            // Skin diagnosis suppressed (e.g., normal skin or non-skin object) while user reported severe symptoms
            let severe_text = context
                .reported_severity
                .as_deref()
                .map(|s| matches!(s, "severe" | "intense" | "extreme" | "painful"))
                .unwrap_or(false)
                || !ev.red_flags.is_empty();
            if severe_text {
                conflicts.push(format!(
                    "Evidence mismatch: written description reports notable/severe symptoms, but the uploaded image was classified as '{}' ({}).",
                    ood.assessment.dataset_status,
                    ood.assessment.image_domain
                ));
            }
        }
    }

    if !conflicts.is_empty() {
        uncertainty_flags.push("CONFLICTING_EVIDENCE".into());
    }

    let mut candidates: Vec<FusedConditionCandidate> = by_name.into_values().collect();
    candidates.sort_by(|a, b| b.fused_confidence.total_cmp(&a.fused_confidence));

    // Apply conservative penalty when modalities conflict
    if !conflicts.is_empty() {
        for c in &mut candidates {
            c.fused_confidence = round4((c.fused_confidence * 0.80).max(0.05));
            if c.support_level == "corroborated" {
                c.support_level = "conflicting_modalities".into();
            }
        }
    }

    let overall_confidence = candidates
        .first()
        .map(|c| c.fused_confidence)
        .unwrap_or(0.0);
    if overall_confidence < 0.45 && !uncertainty_flags.iter().any(|f| f.contains("LOW_")) {
        uncertainty_flags.push("LOW_OVERALL_CONFIDENCE".into());
    }

    let status = if !conflicts.is_empty()
        || overall_confidence < SKIN_ACCEPT_CONFIDENCE
        || skin_suppressed
    {
        "COMPLETED_UNCERTAIN"
    } else if has_sym && has_skin {
        "COMPLETED_FUSED"
    } else {
        "COMPLETED_SINGLE_MODALITY"
    };

    A4FusionReport {
        status: status.into(),
        possible_conditions: candidates,
        modality_evidence: ModalityEvidenceSummary {
            symptom_text_used: has_sym,
            skin_image_used: has_skin,
            symptom_provider_mode: symptom_ev.map(|e| e.provider_mode.clone()),
            symptom_terms: symptom_ev
                .map(|e| e.extracted_symptoms.clone())
                .unwrap_or_default(),
            symptom_categories: symptom_ev
                .map(|e| e.candidate_categories.clone())
                .unwrap_or_default(),
            skin_top_prediction: skin_res.and_then(|s| s.top_prediction.clone()),
            skin_top_confidence: skin_res.map(|s| round4(s.top_confidence)),
            skin_domain_status: skin_ood.map(|o| o.assessment.dataset_status.clone()),
        },
        overall_confidence,
        uncertainty_flags,
        conflicting_evidence_warnings: conflicts,
        missing_modalities,
        context_applied: context.clone(),
        m2_status_note,
        disclaimer,
    }
}
