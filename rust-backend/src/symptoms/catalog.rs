//! Standardized multilingual symptom knowledge catalog loader and lookup engine.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::symptoms::classifier::normalize_multilingual_text;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LanguageEntry {
    pub term: String,
    #[serde(default)]
    pub synonyms: Vec<String>,
    #[serde(default)]
    pub transliterations: Vec<String>,
    #[serde(default)]
    pub spelling_variants: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SymptomLanguageBundle {
    pub en: LanguageEntry,
    pub te: LanguageEntry,
    pub hi: LanguageEntry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConditionMapping {
    pub condition_name: String,
    pub condition_category: String,
    pub urgency_level: String,
    pub relationship_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AyurvedicIndication {
    pub sanskrit_term: String,
    pub iast_term: String,
    pub english_concept: String,
    #[serde(default)]
    pub dosha_associations: Vec<String>,
    pub association_type: String,
    pub source: String,
    pub verification_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StandardizedSymptom {
    pub symptom_id: String,
    pub canonical_name: String,
    #[serde(default)]
    pub dataset_key: Option<String>,
    pub category: String,
    pub description: String,
    #[serde(default)]
    pub severity_hint: String,
    #[serde(default)]
    pub is_red_flag_indicator: bool,
    #[serde(default)]
    pub is_ambiguous_when_isolated: bool,
    pub languages: SymptomLanguageBundle,
    #[serde(default)]
    pub related_condition_categories: Vec<String>,
    #[serde(default)]
    pub related_conditions: Vec<ConditionMapping>,
    #[serde(default)]
    pub ayurvedic_indications: Vec<AyurvedicIndication>,
    pub source: String,
    pub verification_status: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RawCatalogFile {
    #[serde(default)]
    schema_version: String,
    #[serde(default)]
    symptoms: Vec<StandardizedSymptom>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexedTerm {
    pub symptom_id: String,
    pub language: String,
    pub term: String,
    pub normalized: String,
    pub term_type: String, // "primary", "synonym", "transliteration", "spelling_variant"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymptomCatalogSearchHit {
    pub symptom_id: String,
    pub canonical_name: String,
    pub category: String,
    pub description: String,
    pub matched_term: String,
    pub matched_language: String,
    pub match_type: String,
    pub score: f32,
    pub is_red_flag_indicator: bool,
    pub languages: SymptomLanguageBundle,
    pub related_condition_categories: Vec<String>,
    pub source: String,
    pub verification_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymptomTranslationsView {
    pub symptom_id: String,
    pub canonical_name: String,
    pub category: String,
    pub languages: SymptomLanguageBundle,
    pub source: String,
    pub verification_status: String,
}

#[derive(Debug, Clone, Default)]
pub struct SymptomCatalog {
    pub schema_version: String,
    pub symptoms: Vec<StandardizedSymptom>,
    by_id: HashMap<String, usize>,
    pub indexed_terms: Vec<IndexedTerm>,
}

impl SymptomCatalog {
    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read symptom catalog '{}': {e}", path.display()))?;
        let parsed: RawCatalogFile = serde_json::from_str(&raw)
            .map_err(|e| format!("Failed to parse symptom catalog '{}': {e}", path.display()))?;
        Ok(Self::from_symptoms(parsed.schema_version, parsed.symptoms))
    }

    pub fn load_or_empty(path: &Path) -> Self {
        match Self::load_from_file(path) {
            Ok(cat) => cat,
            Err(err) => {
                tracing::warn!("Multilingual symptom catalog unavailable: {err}");
                Self::default()
            }
        }
    }

    pub fn from_symptoms(schema_version: String, symptoms: Vec<StandardizedSymptom>) -> Self {
        let mut by_id = HashMap::new();
        let mut indexed_terms = Vec::new();

        for (idx, sym) in symptoms.iter().enumerate() {
            by_id.insert(sym.symptom_id.to_ascii_uppercase(), idx);

            let push_term = |out: &mut Vec<IndexedTerm>, lang: &str, t: &str, ttype: &str| {
                let norm = normalize_multilingual_text(t);
                if !norm.is_empty() {
                    out.push(IndexedTerm {
                        symptom_id: sym.symptom_id.clone(),
                        language: lang.to_string(),
                        term: t.trim().to_string(),
                        normalized: norm,
                        term_type: ttype.to_string(),
                    });
                }
            };

            // English
            push_term(&mut indexed_terms, "en", &sym.languages.en.term, "primary");
            for s in &sym.languages.en.synonyms {
                push_term(&mut indexed_terms, "en", s, "synonym");
            }
            for sv in &sym.languages.en.spelling_variants {
                push_term(&mut indexed_terms, "en", sv, "spelling_variant");
            }

            // Telugu
            push_term(&mut indexed_terms, "te", &sym.languages.te.term, "primary");
            for s in &sym.languages.te.synonyms {
                push_term(&mut indexed_terms, "te", s, "synonym");
            }
            for tr in &sym.languages.te.transliterations {
                push_term(&mut indexed_terms, "te", tr, "transliteration");
            }

            // Hindi
            push_term(&mut indexed_terms, "hi", &sym.languages.hi.term, "primary");
            for s in &sym.languages.hi.synonyms {
                push_term(&mut indexed_terms, "hi", s, "synonym");
            }
            for tr in &sym.languages.hi.transliterations {
                push_term(&mut indexed_terms, "hi", tr, "transliteration");
            }
        }

        // Longest phrase first so multi-word clinical terms take precedence during classification.
        indexed_terms.sort_by(|a, b| {
            b.normalized
                .chars()
                .count()
                .cmp(&a.normalized.chars().count())
                .then_with(|| a.symptom_id.cmp(&b.symptom_id))
        });

        Self {
            schema_version,
            symptoms,
            by_id,
            indexed_terms,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.symptoms.is_empty()
    }

    pub fn len(&self) -> usize {
        self.symptoms.len()
    }

    pub fn get_by_id(&self, symptom_id: &str) -> Option<&StandardizedSymptom> {
        let key = symptom_id.trim().to_ascii_uppercase();
        self.by_id.get(&key).and_then(|&i| self.symptoms.get(i))
    }

    pub fn get_translations(&self, symptom_id: &str) -> Option<SymptomTranslationsView> {
        self.get_by_id(symptom_id).map(|s| SymptomTranslationsView {
            symptom_id: s.symptom_id.clone(),
            canonical_name: s.canonical_name.clone(),
            category: s.category.clone(),
            languages: s.languages.clone(),
            source: s.source.clone(),
            verification_status: s.verification_status.clone(),
        })
    }

    pub fn list_filtered(
        &self,
        category: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> Vec<&StandardizedSymptom> {
        let cat_low = category
            .map(|c| c.trim().to_ascii_lowercase())
            .filter(|c| !c.is_empty());
        self.symptoms
            .iter()
            .filter(|s| match &cat_low {
                Some(c) => s.category.to_ascii_lowercase().contains(c),
                None => true,
            })
            .skip(offset)
            .take(limit)
            .collect()
    }

    /// Search standardized symptoms across English, Telugu, and Hindi terms, synonyms,
    /// transliterations, and spelling variants.
    pub fn search(
        &self,
        query: &str,
        lang_filter: Option<&str>,
        limit: usize,
    ) -> Vec<SymptomCatalogSearchHit> {
        let norm_q = normalize_multilingual_text(query);
        if norm_q.is_empty() || self.symptoms.is_empty() {
            return Vec::new();
        }
        let lang_norm = lang_filter
            .map(|l| l.trim().to_ascii_lowercase())
            .filter(|l| !l.is_empty() && l != "all");

        let mut best_by_id: HashMap<String, SymptomCatalogSearchHit> = HashMap::new();

        for term in &self.indexed_terms {
            if let Some(ref lf) = lang_norm {
                if term.language != *lf {
                    continue;
                }
            }
            let (score, match_type) = if term.normalized == norm_q {
                let bonus = match term.term_type.as_str() {
                    "primary" => 1.0,
                    "synonym" => 0.94,
                    "transliteration" => 0.90,
                    _ => 0.86,
                };
                (bonus, format!("exact_{}", term.term_type))
            } else if term.normalized.contains(&norm_q) {
                let ratio = (norm_q.chars().count() as f32)
                    / (term.normalized.chars().count().max(1) as f32);
                (0.60 + 0.25 * ratio, format!("partial_{}", term.term_type))
            } else if norm_q.contains(&term.normalized) && term.normalized.chars().count() >= 3 {
                (0.72, format!("contains_{}", term.term_type))
            } else {
                continue;
            };

            let Some(sym) = self.get_by_id(&term.symptom_id) else {
                continue;
            };
            let replace = match best_by_id.get(&sym.symptom_id) {
                Some(prev) => score > prev.score,
                None => true,
            };
            if replace {
                best_by_id.insert(
                    sym.symptom_id.clone(),
                    SymptomCatalogSearchHit {
                        symptom_id: sym.symptom_id.clone(),
                        canonical_name: sym.canonical_name.clone(),
                        category: sym.category.clone(),
                        description: sym.description.clone(),
                        matched_term: term.term.clone(),
                        matched_language: term.language.clone(),
                        match_type,
                        score: (score * 10000.0).round() / 10000.0,
                        is_red_flag_indicator: sym.is_red_flag_indicator,
                        languages: sym.languages.clone(),
                        related_condition_categories: sym.related_condition_categories.clone(),
                        source: sym.source.clone(),
                        verification_status: sym.verification_status.clone(),
                    },
                );
            }
        }

        // Also match against canonical_name, symptom_id, category, or description (EN).
        if lang_norm.is_none() || lang_norm.as_deref() == Some("en") {
            for sym in &self.symptoms {
                let id_norm = normalize_multilingual_text(&sym.symptom_id);
                let name_norm = normalize_multilingual_text(&sym.canonical_name);
                let cat_norm = normalize_multilingual_text(&sym.category);
                let desc_norm = normalize_multilingual_text(&sym.description);

                let (score, match_type, matched_term) = if id_norm == norm_q {
                    (1.0, "exact_symptom_id", sym.symptom_id.clone())
                } else if name_norm == norm_q {
                    (0.98, "exact_canonical_name", sym.canonical_name.clone())
                } else if name_norm.contains(&norm_q) {
                    (0.75, "partial_canonical_name", sym.canonical_name.clone())
                } else if cat_norm.contains(&norm_q) {
                    (0.55, "category_match", sym.category.clone())
                } else if norm_q.chars().count() >= 4 && desc_norm.contains(&norm_q) {
                    (0.45, "description_match", sym.canonical_name.clone())
                } else {
                    continue;
                };

                let replace = match best_by_id.get(&sym.symptom_id) {
                    Some(prev) => score > prev.score,
                    None => true,
                };
                if replace {
                    best_by_id.insert(
                        sym.symptom_id.clone(),
                        SymptomCatalogSearchHit {
                            symptom_id: sym.symptom_id.clone(),
                            canonical_name: sym.canonical_name.clone(),
                            category: sym.category.clone(),
                            description: sym.description.clone(),
                            matched_term,
                            matched_language: "en".into(),
                            match_type: match_type.into(),
                            score: (score * 10000.0).round() / 10000.0,
                            is_red_flag_indicator: sym.is_red_flag_indicator,
                            languages: sym.languages.clone(),
                            related_condition_categories: sym.related_condition_categories.clone(),
                            source: sym.source.clone(),
                            verification_status: sym.verification_status.clone(),
                        },
                    );
                }
            }
        }

        // Bounded edit-distance fallback for misspelled Latin/English/transliterated queries.
        if best_by_id.is_empty() && norm_q.is_ascii() && norm_q.len() >= 4 && !norm_q.contains(' ')
        {
            for term in &self.indexed_terms {
                if let Some(ref lf) = lang_norm {
                    if term.language != *lf {
                        continue;
                    }
                }
                if !term.normalized.is_ascii() || term.normalized.contains(' ') {
                    continue;
                }
                let max_d = if norm_q.len() >= 7 { 2 } else { 1 };
                let dist =
                    crate::symptoms::classifier::levenshtein_ascii(&norm_q, &term.normalized);
                if dist <= max_d {
                    let sim = (1.0 - (dist as f32 / term.normalized.len().max(1) as f32))
                        .clamp(0.50, 0.84);
                    let Some(sym) = self.get_by_id(&term.symptom_id) else {
                        continue;
                    };
                    let replace = match best_by_id.get(&sym.symptom_id) {
                        Some(prev) => sim > prev.score,
                        None => true,
                    };
                    if replace {
                        best_by_id.insert(
                            sym.symptom_id.clone(),
                            SymptomCatalogSearchHit {
                                symptom_id: sym.symptom_id.clone(),
                                canonical_name: sym.canonical_name.clone(),
                                category: sym.category.clone(),
                                description: sym.description.clone(),
                                matched_term: term.term.clone(),
                                matched_language: term.language.clone(),
                                match_type: "fuzzy_spelling_variant".into(),
                                score: (sim * 10000.0).round() / 10000.0,
                                is_red_flag_indicator: sym.is_red_flag_indicator,
                                languages: sym.languages.clone(),
                                related_condition_categories: sym
                                    .related_condition_categories
                                    .clone(),
                                source: sym.source.clone(),
                                verification_status: sym.verification_status.clone(),
                            },
                        );
                    }
                }
            }
        }

        let mut hits: Vec<SymptomCatalogSearchHit> = best_by_id.into_values().collect();
        hits.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.symptom_id.cmp(&b.symptom_id))
        });
        hits.truncate(limit);
        hits
    }

    pub fn unique_categories(&self) -> Vec<String> {
        let mut cats = Vec::new();
        for s in &self.symptoms {
            if !cats.contains(&s.category) {
                cats.push(s.category.clone());
            }
        }
        cats.sort();
        cats
    }

    pub fn total_term_count(&self) -> usize {
        self.indexed_terms.len()
    }

    pub fn total_ayurvedic_indication_count(&self) -> usize {
        self.symptoms
            .iter()
            .map(|s| s.ayurvedic_indications.len())
            .sum()
    }

    pub fn total_condition_mapping_count(&self) -> usize {
        self.symptoms
            .iter()
            .map(|s| s.related_conditions.len())
            .sum()
    }
}
