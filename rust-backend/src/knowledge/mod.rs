//! Real dataset-backed knowledge base: 391 botanical species, 4,993 leaf rows, 1,700 symptom records, 12 skin classes.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::AppConfig;
use crate::symptoms::SymptomCatalog;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeciesRecord {
    pub plant_id: String,
    pub class_label: String,
    pub common_name: String,
    pub scientific_name: String,
    pub botanical_family: String,
    pub genus: String,
    pub image_count: usize,
    pub sources: String,
    pub health_conditions: String,
    pub leaf_shape: String,
    pub leaf_margin: String,
    pub leaf_texture: String,
    pub medicinal_uses: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeafImageRecord {
    pub image_id: String,
    pub common_name: String,
    pub scientific_name: String,
    pub plant_id: String,
    pub botanical_family: String,
    pub genus: String,
    pub leaf_shape: String,
    pub leaf_margin: String,
    pub leaf_color: String,
    pub leaf_texture: String,
    pub plant_part: String,
    pub health_condition: String,
    pub medicinal_uses: String,
    pub image_path: String,
    pub split: String,
    pub source: String,
    pub license: String,
    pub class_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymptomRecord {
    pub record_id: String,
    pub symptom_names: Vec<String>,
    pub body_location: String,
    pub duration: String,
    pub severity: String,
    pub condition_label: String,
    pub condition_category: String,
    pub possible_conditions: Vec<String>,
    pub urgency_level: String,
    pub red_flags: Vec<String>,
    pub data_source: String,
    pub verification_status: String,
    #[serde(skip)]
    pub tokens: HashSet<String>,
    #[serde(skip)]
    pub symptom_tokens: HashSet<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchedSymptomRecord {
    pub record_id: String,
    pub similarity_score: f64,
    pub condition_label: String,
    pub condition_category: String,
    pub urgency_level: String,
    pub symptom_names: Vec<String>,
    pub possible_conditions: Vec<String>,
    pub red_flags: Vec<String>,
    pub data_source: String,
    pub verification_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymptomRetrievalResult {
    pub dataset_available: bool,
    pub query_tokens: Vec<String>,
    pub matched_records: Vec<MatchedSymptomRecord>,
    pub extracted_symptoms: Vec<String>,
    pub candidate_categories: Vec<String>,
    pub urgency_levels: Vec<String>,
    pub red_flags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LeafMorphologyRecord {
    #[serde(default)]
    pub leaf_shape: String,
    #[serde(default)]
    pub leaf_margin: String,
    #[serde(default)]
    pub leaf_texture: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AyurvedicProperties {
    #[serde(default)]
    pub rasa: String,
    #[serde(default)]
    pub guna: String,
    #[serde(default)]
    pub virya: String,
    #[serde(default)]
    pub vipaka: String,
    #[serde(default)]
    pub dosha_karma: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlantMonographRecord {
    #[serde(default)]
    pub plant_id: String,
    #[serde(default)]
    pub common_name: String,
    #[serde(default)]
    pub scientific_name: String,
    #[serde(default)]
    pub ayurvedic_name: String,
    #[serde(default)]
    pub telugu_name: String,
    #[serde(default)]
    pub sanskrit_name: String,
    #[serde(default)]
    pub botanical_family: String,
    #[serde(default)]
    pub plant_parts_used: Vec<String>,
    #[serde(default)]
    pub associated_symptoms: Vec<String>,
    #[serde(default)]
    pub traditional_uses: String,
    #[serde(default)]
    pub skin_applications: String,
    #[serde(default)]
    pub preparation_methods: String,
    #[serde(default)]
    pub administration_route: String,
    #[serde(default)]
    pub contraindications: String,
    #[serde(default)]
    pub side_effects: String,
    #[serde(default)]
    pub drug_interactions: String,
    #[serde(default)]
    pub safety_warnings: String,
    #[serde(default)]
    pub dosage_information: String,
    #[serde(default)]
    pub source_details: String,
    #[serde(default)]
    pub verification_status: String,
    #[serde(default)]
    pub leaf_morphology: LeafMorphologyRecord,
    #[serde(default)]
    pub ayurvedic_properties: AyurvedicProperties,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FormulationRecord {
    #[serde(default)]
    pub formulation_id: String,
    #[serde(default)]
    pub formulation_name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub classification: String,
    #[serde(default)]
    pub ingredients: Vec<String>,
    #[serde(default)]
    pub ingredient_scientific_names: Vec<String>,
    #[serde(default)]
    pub plant_parts_used: Vec<String>,
    #[serde(default)]
    pub traditional_preparation_method: String,
    #[serde(default)]
    pub traditional_indication: String,
    #[serde(default)]
    pub administration_route: String,
    #[serde(default)]
    pub relevant_skin_conditions: Vec<String>,
    #[serde(default)]
    pub contraindications_and_precautions: String,
    #[serde(default)]
    pub reference_dosage: String,
    #[serde(default)]
    pub intended_population: String,
    #[serde(default)]
    pub dosage_established: bool,
    #[serde(default)]
    pub source_references: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub search_aliases: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DosageReferenceEntry {
    pub entity_name: String,
    pub entity_kind: String, // "plant" | "formulation"
    pub dosage_value_and_unit: String,
    pub administration_route: String,
    pub intended_population: String,
    pub source: String,
    pub precautions: String,
    pub is_established: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TreatmentMethodRecord {
    pub treatment_id: String,
    pub treatment_name: String,
    pub sanskrit_iast: String,
    pub category: String,
    pub disease_condition: String,
    pub description_or_protocol: String,
    pub duration_or_schedule: String,
    pub associated_formulations: String,
    pub safety_or_qualification_note: String,
    pub evidence_note: String,
    pub verification_status: String,
    pub source_reference: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct KnowledgeSearchResult {
    pub query: String,
    pub matched_plants: Vec<PlantMonographRecord>,
    pub matched_catalog_species: Vec<SpeciesRecord>,
    pub matched_formulations: Vec<FormulationRecord>,
    pub matched_skin_concepts: Vec<AyurvedicSkinConcept>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matched_treatment_methods: Vec<TreatmentMethodRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AyurvedicSkinConcept {
    pub condition_id: String,
    pub clinical_name: String,
    pub ayurvedic_concept: String,
    pub traditional_dosha_lens: String,
    pub dataset4_query_terms: String,
    pub self_treatment_appropriate: bool,
    pub botanical_guidance_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MappedSpeciesEntry {
    pub scientific_name: String,
    pub common_name: String,
    pub botanical_family: String,
    pub genus: String,
    pub leaf_shape: String,
    pub leaf_margin: String,
    pub leaf_texture: String,
    pub medicinal_uses: String,
    pub health_conditions: String,
    pub sources: String,
    pub matched_by: Vec<String>,
    pub knowledge_source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlantSymptomMappingOutput {
    pub matched_species: Vec<MappedSpeciesEntry>,
    pub safety_notices: Vec<String>,
    pub source_references: Vec<String>,
    pub search_terms_used: Vec<String>,
}

pub fn tokenize_text(text: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "a", "an", "and", "are", "as", "at", "be", "been", "being", "but", "by", "can", "did",
        "do", "does", "for", "from", "had", "has", "have", "having", "he", "her", "here", "his",
        "how", "i", "if", "in", "into", "is", "it", "its", "me", "mild", "my", "no", "not", "of",
        "on", "or", "our", "out", "she", "so", "some", "that", "the", "their", "them", "then",
        "there", "these", "they", "this", "to", "very", "was", "we", "were", "what", "when",
        "where", "which", "who", "will", "with", "would", "you", "your",
    ];
    let stop_set: HashSet<&str> = STOP.iter().copied().collect();
    let cleaned: String = text
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect();
    let mut out = Vec::new();
    for tok in cleaned.split_whitespace() {
        if tok.len() >= 3 && !stop_set.contains(tok) && !out.iter().any(|x| x == tok) {
            out.push(tok.to_string());
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HerbSafetyInteraction {
    pub safety_id: String,
    pub plant_id: String,
    pub entity_name: String,
    pub botanical_raw: String,
    pub severity: String,
    pub safety_category: String,
    pub improper_usage_and_risks: String,
    pub contraindications: String,
    pub drug_interactions: String,
    pub evidence_note: String,
    pub source_dataset: String,
    pub source_page: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VernacularNamesEntry {
    pub plant_id: String,
    pub scientific_name: String,
    pub english: String,
    pub sanskrit: String,
    pub hindi: String,
    pub bengali: String,
    pub malayalam: String,
    pub tamil: String,
    pub kannada: String,
    pub telugu: String,
    pub gujarati: String,
    pub assamese: String,
    pub punjabi: String,
}

pub struct KnowledgeBase {
    pub species: Vec<SpeciesRecord>,
    pub monographs: HashMap<String, PlantMonographRecord>,
    pub supplemental_monographs: HashMap<String, PlantMonographRecord>,
    pub aurvedha_plants: HashMap<String, PlantMonographRecord>,
    pub formulations: Vec<FormulationRecord>,
    pub treatment_methods: Vec<TreatmentMethodRecord>,
    pub herb_safety_interactions: Vec<HerbSafetyInteraction>,
    pub vernacular_names: HashMap<String, VernacularNamesEntry>,
    pub chemical_markers: HashMap<String, Vec<String>>,
    pub conservation_statuses: HashMap<String, String>,
    pub literature_refs: HashMap<String, Vec<String>>,
    pub aurvedha_reference_count: usize,
    pub leaf_index: HashMap<String, LeafImageRecord>,
    pub unique_leaf_count: usize,
    pub symptoms: Vec<SymptomRecord>,
    pub symptom_catalog: SymptomCatalog,
    pub skin_condition_names: HashMap<String, String>,
    pub sample_test_dir: PathBuf,
}

impl KnowledgeBase {
    pub fn load(cfg: &AppConfig) -> Self {
        let species = load_species_csv(&cfg.plant_dataset_dir.join("species_catalog.csv"));
        let kb_dir = cfg.project_root.join("ayurvedic_kb");
        let mut monographs = load_plants_kb_json(&kb_dir.join("plants_kb.json"));
        let mut supplemental_monographs =
            load_plants_kb_json(&kb_dir.join("supplemental_monographs.json"));
        let mut formulations = load_formulations_kb_json(&kb_dir.join("formulations_kb.json"));
        let (aurvedha_plants, aurvedha_formulations, treatment_methods, aurvedha_reference_count, enriched) =
            load_aurvedha_datasets(
                &cfg.real_ayurvedic_datasets_dir.join("processed_database"),
                &mut monographs,
                &mut supplemental_monographs,
                &formulations,
            );
        formulations.extend(aurvedha_formulations);
        let (leaf_index, unique_leaf_count) =
            load_leaf_metadata_csv(&cfg.plant_dataset_dir.join("metadata.csv"));
        let symptoms = load_symptom_csv(&cfg.symptom_dataset_dir.join("metadata.csv"));
        let symptom_catalog = SymptomCatalog::load_or_empty(
            &cfg.symptom_dataset_dir.join("multilingual_symptoms.json"),
        );
        let skin_condition_names =
            load_skin_catalog_names(&cfg.skin_dataset_dir.join("condition_catalog.csv"));
        Self {
            species,
            monographs,
            supplemental_monographs,
            aurvedha_plants,
            formulations,
            treatment_methods,
            herb_safety_interactions: enriched.safety_interactions,
            vernacular_names: enriched.vernacular_names,
            chemical_markers: enriched.chemical_markers,
            conservation_statuses: enriched.conservation_statuses,
            literature_refs: enriched.literature_refs,
            aurvedha_reference_count,
            leaf_index,
            unique_leaf_count,
            symptoms,
            symptom_catalog,
            skin_condition_names,
            sample_test_dir: cfg.plant_dataset_dir.join("images").join("test"),
        }
    }

    pub fn lookup_monograph(&self, name_or_ayurvedic: &str) -> Option<&PlantMonographRecord> {
        let key = name_or_ayurvedic.trim().to_ascii_lowercase();
        if key.is_empty() {
            return None;
        }
        if let Some(m) = self.monographs.get(&key) {
            return Some(m);
        }
        if let Some(m) = self.supplemental_monographs.get(&key) {
            return Some(m);
        }
        if let Some(m) = self
            .monographs
            .values()
            .chain(self.supplemental_monographs.values())
            .find(|m| {
                m.verification_status == "verified_reference_monograph"
                    && (m.common_name.eq_ignore_ascii_case(&key)
                        || m.ayurvedic_name
                            .split(['/', ','])
                            .any(|a| a.trim().eq_ignore_ascii_case(&key))
                        || m.sanskrit_name
                            .split(['/', ','])
                            .any(|a| a.trim().eq_ignore_ascii_case(&key)))
            })
        {
            return Some(m);
        }
        if let Some(m) = self.aurvedha_plants.get(&key) {
            return Some(m);
        }
        self.aurvedha_plants.values().find(|m| {
            m.plant_id.eq_ignore_ascii_case(&key)
                || m.common_name
                    .split([';', ',', '|'])
                    .any(|a| a.trim().eq_ignore_ascii_case(&key))
                || m.telugu_name
                    .split([';', ',', '|'])
                    .any(|a| a.trim().eq_ignore_ascii_case(&key))
                || m.sanskrit_name
                    .split([';', ',', '|'])
                    .any(|a| a.trim().eq_ignore_ascii_case(&key))
                || m.ayurvedic_name
                    .split(['/', ',', ';', '|'])
                    .any(|a| a.trim().eq_ignore_ascii_case(&key))
        })
    }

    /// Find classical formulations explicitly named in user text (handling slug/spellings like
    /// "Abhayarishta" -> "ABHAYARISTA", "Ashwagandharishta" -> "ASVAGANDHADYARISTA",
    /// and canonical "Triphala" -> "TRIPHALA CURNA").
    pub fn find_named_formulations(&self, text: &str) -> Vec<FormulationRecord> {
        let q_low = text.trim().to_ascii_lowercase();
        if q_low.is_empty() || self.formulations.is_empty() {
            return Vec::new();
        }
        let q_tokens: Vec<String> = q_low
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|s| s.len() >= 4)
            .map(String::from)
            .collect();

        let mut scored: Vec<(i32, &FormulationRecord)> = Vec::new();
        for f in &self.formulations {
            let name_low = f.formulation_name.trim().to_ascii_lowercase();
            let full_slug = f.search_aliases.join(" ").to_ascii_lowercase();
            let mut s = 0i32;

            // Suppress secondary Triphala variants (e.g. Triphala Guggulu / Ghrita) unless explicitly requested
            let name_clean = name_low.replace("churna", "curna");
            if name_low.contains("triphala") && !name_clean.contains("triphala curna") {
                if !["guggulu", "ghrita", "ghrta", "taila", "kwatha", "kvatha", "varti"]
                    .iter()
                    .any(|v| q_low.contains(v))
                {
                    continue;
                }
            }

            if q_low.contains(&f.formulation_id.to_ascii_lowercase()) && f.formulation_id.len() >= 6 {
                s = 130;
            }
            if s == 0 && name_low.len() >= 5 && q_low.contains(&name_low) {
                s = 120;
            }
            let base_name = name_low.split('(').next().unwrap_or(&name_low).trim();
            if s == 0 && base_name.len() >= 5 {
                if q_low.contains(base_name) {
                    s = 118;
                } else {
                    for seg in base_name.split('/') {
                        let seg_t = seg.trim();
                        if seg_t.len() >= 6 && q_low.contains(seg_t) {
                            s = 116;
                            break;
                        }
                    }
                }
            }
            for alias in &f.search_aliases {
                let a = alias.trim().to_ascii_lowercase();
                if a.len() >= 6 && q_low.contains(&a) {
                    s = s.max(115);
                }
            }
            if !full_slug.is_empty() && full_slug.len() >= 5 && q_low.contains(&full_slug) {
                s = s.max(110);
            }

            // Canonical compound match (e.g. user says "Triphala" -> prioritize "Triphala Churna")
            if s == 0 && q_tokens.iter().any(|t| t == "triphala") && name_clean.contains("triphala curna") {
                s = 95;
            }
            // Exact token match against single-word names like "abhayarishta", "ashwagandharishta"
            if s == 0 {
                for tok in &q_tokens {
                    if tok.len() >= 7
                        && (name_low.split_whitespace().next() == Some(tok.as_str())
                            || f.search_aliases.iter().any(|a| a.eq_ignore_ascii_case(tok)))
                    {
                        s = 95;
                        break;
                    }
                }
            }

            if s > 0 {
                scored.push((s, f));
            }
        }

        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.formulation_id.starts_with("FORM_0").cmp(&b.1.formulation_id.starts_with("FORM_0")))
                .then_with(|| a.1.formulation_name.cmp(&b.1.formulation_name))
        });
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for (_, f) in scored {
            let key = f
                .formulation_name
                .to_ascii_lowercase()
                .replace("churna", "curna")
                .replace("arishta", "arista")
                .replace("ghrita", "ghrta")
                .replace("sh", "s")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if seen.insert(key) {
                out.push(f.clone());
                if out.len() >= 5 {
                    break;
                }
            }
        }
        out
    }

    /// Match classical Ayurvedic formulations by plant names, skin condition IDs, or free-text query
    /// (formulation name, category like Churna/Kwatha/Taila/Ghrita/Lepa/Swarasa, or preparation/indication).
    /// Suppresses formulation suggestions for high-risk acute conditions (`COND_DRUG_RASH`, `COND_HERPES`, `COND_IMPETIGO_BACTERIAL`)
    /// unless the user explicitly queried a specific formulation name/category in text.
    pub fn lookup_formulations(
        &self,
        plant_names: &[String],
        skin_condition_ids: &[String],
        query_text: Option<&str>,
        limit: usize,
    ) -> Vec<FormulationRecord> {
        if self.formulations.is_empty() {
            return Vec::new();
        }
        let high_risk_skin = skin_condition_ids.iter().any(|cid| {
            matches!(
                cid.as_str(),
                "COND_DRUG_RASH" | "COND_HERPES" | "COND_IMPETIGO_BACTERIAL"
            )
        });
        let q_low = query_text.unwrap_or("").trim().to_ascii_lowercase();
        let explicit_form_q = ["churna", "kwatha", "taila", "ghrita", "lepa", "swarasa", "khanda", "triphala", "manjisthadi", "khadiradi", "karanja", "mahatiktaka", "dashanga", "jatyadi", "marichyadi", "nimbadi", "arishta", "asava", "guggulu", "formulation", "preparation", "decoction"]
            .iter()
            .any(|kw| q_low.contains(kw));
        if high_risk_skin && !explicit_form_q {
            return Vec::new();
        }

        // If specific formulations were directly named in the query (e.g. "Abhayarishta and Ashwagandharishta"),
        // return ONLY those matched formulations rather than unrelated catalog noise.
        if let Some(qt) = query_text {
            let direct_named = self.find_named_formulations(qt);
            if !direct_named.is_empty() {
                return direct_named.into_iter().take(limit).collect();
            }
        }

        const META_STOP: &[&str] = &[
            "tell", "about", "compare", "difference", "between", "versus", "formulation",
            "formulations", "type", "types", "ingredient", "ingredients", "dosage", "dose",
            "doses", "traditional", "indication", "indications", "used", "uses", "precaution",
            "precautions", "safety", "explain", "what", "when", "should", "key", "benefits",
        ];
        let q_tokens: Vec<String> = tokenize_text(&q_low)
            .into_iter()
            .filter(|t| !META_STOP.contains(&t.as_str()))
            .collect();
        let p_lows: Vec<String> = plant_names
            .iter()
            .map(|p| p.trim().to_ascii_lowercase())
            .filter(|s| s.len() >= 3)
            .collect();

        let mut scored: Vec<(i32, &FormulationRecord)> = Vec::new();
        for f in &self.formulations {
            let mut score = 0i32;
            let name_low = f.formulation_name.to_ascii_lowercase();
            let cat_low = f.category.to_ascii_lowercase();
            let hay = format!(
                "{} {} {} {} {} {} {} {} {}",
                f.formulation_name,
                f.search_aliases.join(" "),
                f.category,
                f.ingredients.join(" "),
                f.ingredient_scientific_names.join(" "),
                f.plant_parts_used.join(" "),
                f.traditional_preparation_method,
                f.traditional_indication,
                f.contraindications_and_precautions
            )
            .to_ascii_lowercase();

            if !q_low.is_empty()
                && (name_low.contains(&q_low)
                    || f.search_aliases
                        .iter()
                        .any(|a| a.to_ascii_lowercase().contains(&q_low)))
            {
                score += 12;
            }
            for cid in skin_condition_ids {
                if f.relevant_skin_conditions.iter().any(|c| c == cid) {
                    score += 12;
                }
            }
            if !skin_condition_ids.is_empty() && !f.relevant_skin_conditions.is_empty() {
                score += 2;
            }
            for p in &p_lows {
                if f.ingredient_scientific_names
                    .iter()
                    .any(|s| s.to_ascii_lowercase().contains(p.as_str()))
                    || f.ingredients
                        .iter()
                        .any(|i| i.to_ascii_lowercase().contains(p.as_str()))
                {
                    score += 6;
                }
            }
            for qt in &q_tokens {
                if cat_low.contains(qt.as_str()) {
                    score += 5;
                } else if name_low.contains(qt.as_str()) {
                    score += 4;
                } else if hay.contains(qt.as_str()) {
                    score += 2;
                }
            }
            // Also check skin condition synonym matches in free text when no skin_condition_ids are supplied
            if skin_condition_ids.is_empty() && !q_low.is_empty() {
                for (cid, kw_list) in [
                    ("COND_URTICARIA", &["urticaria", "hives", "sheetapitta"][..]),
                    (
                        "COND_ECZEMA_ATOPIC_DERMATITIS",
                        &["eczema", "atopic", "vicharchika"],
                    ),
                    ("COND_ACNE", &["acne", "pimples", "mukhadushika"]),
                    ("COND_PSORIASIS", &["psoriasis", "ekakushtha"]),
                    (
                        "COND_FUNGAL_TINEA",
                        &["fungal", "tinea", "ringworm", "dadru"],
                    ),
                    ("COND_INSECT_BITE", &["insect bite"]),
                ] {
                    if kw_list.iter().any(|k| q_low.contains(k))
                        && f.relevant_skin_conditions.iter().any(|c| c == cid)
                    {
                        score += 6;
                    }
                }
            }

            if score > 0 {
                scored.push((score, f));
            }
        }
        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.formulation_name.cmp(&b.1.formulation_name))
        });
        scored
            .into_iter()
            .take(limit)
            .map(|(_, f)| f.clone())
            .collect()
    }

    /// Build traceable dosage reference records from verified monographs and classical formulations.
    /// Never invents dosage figures: marks missing references with `is_established = false`.
    pub fn extract_dosage_references(
        &self,
        plant_names: &[String],
        formulations: &[FormulationRecord],
    ) -> Vec<DosageReferenceEntry> {
        let mut entries = Vec::new();
        let mut seen = HashSet::new();

        for pname in plant_names {
            let Some(m) = self.lookup_monograph(pname) else {
                if !pname.trim().is_empty() && seen.insert(pname.to_ascii_lowercase()) {
                    entries.push(DosageReferenceEntry {
                        entity_name: pname.clone(),
                        entity_kind: "plant".into(),
                        dosage_value_and_unit: "Not established in available sources — do not generate an assumed dosage.".into(),
                        administration_route: "Unverified in local Knowledge Base".into(),
                        intended_population: "Not established (consult qualified clinician)".into(),
                        source: "Not available in local pharmacopoeial monographs".into(),
                        precautions: "Do not self-dose an unverified medicinal species.".into(),
                        is_established: false,
                    });
                }
                continue;
            };
            if !seen.insert(m.scientific_name.to_ascii_lowercase()) {
                continue;
            }
            let raw = m.dosage_information.trim();
            let unverified = raw.is_empty()
                || raw.contains("Unknown / Not verified")
                || raw.contains("not standardized")
                || raw.contains("not established")
                || raw.contains("NO SAFE HOME");
            entries.push(DosageReferenceEntry {
                entity_name: format!("{} ({})", m.scientific_name, m.ayurvedic_name),
                entity_kind: "plant".into(),
                dosage_value_and_unit: if raw.is_empty() || (unverified && !raw.contains("NO SAFE HOME")) {
                    "Not established in available sources — do not generate an assumed dosage.".into()
                } else {
                    raw.to_string()
                },
                administration_route: if m.administration_route.is_empty() {
                    "Not specified".into()
                } else {
                    m.administration_route.clone()
                },
                intended_population: if raw.contains("NO SAFE HOME") {
                    "NOT SAFE FOR SELF-USE (Schedule E-1 / Toxic flora)".into()
                } else {
                    "General adult reference only (avoid unverified self-dosing in children/pregnancy)".into()
                },
                source: if m.source_details.is_empty() {
                    "Ayurvedic Knowledge Base".into()
                } else {
                    m.source_details.clone()
                },
                precautions: m.safety_warnings.clone(),
                is_established: !unverified,
            });
        }

        for f in formulations {
            if !seen.insert(f.formulation_id.clone()) {
                continue;
            }
            entries.push(DosageReferenceEntry {
                entity_name: format!("{} ({})", f.formulation_name, f.category),
                entity_kind: "formulation".into(),
                dosage_value_and_unit: if f.reference_dosage.trim().is_empty() {
                    "Not established in available sources — do not generate an assumed dosage."
                        .into()
                } else {
                    f.reference_dosage.clone()
                },
                administration_route: f.administration_route.clone(),
                intended_population: f.intended_population.clone(),
                source: f.source_references.join("; "),
                precautions: f.contraindications_and_precautions.clone(),
                is_established: f.dosage_established,
            });
        }
        entries
    }

    /// Unified multi-axis search across plants (common/scientific/Ayurvedic/Sanskrit/Telugu/parts/uses/contraindications),
    /// classical formulations, and Ayurvedic skin concepts.
    pub fn search_knowledge(&self, query: &str, limit: usize) -> KnowledgeSearchResult {
        let q = query.trim().to_ascii_lowercase();
        let tokens = tokenize_text(&q);
        if q.is_empty() {
            return KnowledgeSearchResult {
                query: String::new(),
                ..Default::default()
            };
        }

        let mut scored_plants: Vec<(i32, &PlantMonographRecord)> = Vec::new();
        for m in self
            .monographs
            .values()
            .chain(self.supplemental_monographs.values())
            .chain(self.aurvedha_plants.values())
        {
            let hay = format!(
                "{} {} {} {} {} {} {} {} {} {} {} {} {}",
                m.plant_id,
                m.common_name,
                m.scientific_name,
                m.ayurvedic_name,
                m.sanskrit_name,
                m.telugu_name,
                m.botanical_family,
                m.plant_parts_used.join(" "),
                m.associated_symptoms.join(" "),
                m.traditional_uses,
                m.skin_applications,
                m.preparation_methods,
                m.contraindications
            )
            .to_ascii_lowercase();
            let mut score = 0i32;
            if m.scientific_name.eq_ignore_ascii_case(&q)
                || m.common_name.eq_ignore_ascii_case(&q)
                || m.ayurvedic_name.to_ascii_lowercase().contains(&q)
                || m.telugu_name.to_ascii_lowercase().contains(&q)
                || m.sanskrit_name.to_ascii_lowercase().contains(&q)
            {
                score += if m.verification_status == "verified_reference_monograph" {
                    18
                } else {
                    12
                };
            }
            for t in &tokens {
                if hay.contains(t.as_str()) {
                    score += if m.verification_status == "verified_reference_monograph" {
                        4
                    } else {
                        1
                    };
                }
            }
            if score > 0 {
                scored_plants.push((score, m));
            }
        }
        scored_plants.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.scientific_name.cmp(&b.1.scientific_name)));
        let mut seen_sci = HashSet::new();
        let mut matched_plants: Vec<PlantMonographRecord> = Vec::new();
        for (_, m) in scored_plants {
            if seen_sci.insert(m.scientific_name.to_ascii_lowercase()) {
                matched_plants.push(m.clone());
                if matched_plants.len() >= limit {
                    break;
                }
            }
        }

        let matched_catalog_species = self.lookup_species(query);
        let matched_formulations = self.lookup_formulations(&[], &[], Some(query), limit);

        let all_skin_cids = [
            "COND_ACNE",
            "COND_CONTACT_DERMATITIS",
            "COND_DRUG_RASH",
            "COND_ECZEMA_ATOPIC_DERMATITIS",
            "COND_FOLLICULITIS",
            "COND_FUNGAL_TINEA",
            "COND_HERPES",
            "COND_IMPETIGO_BACTERIAL",
            "COND_INSECT_BITE",
            "COND_PSORIASIS",
            "COND_URTICARIA",
            "COND_VITILIGO",
        ];
        let mut matched_skin_concepts = Vec::new();
        for cid in all_skin_cids {
            if let Some(c) = lookup_ayurvedic_skin_concept(cid) {
                let c_hay = format!(
                    "{} {} {} {}",
                    c.clinical_name,
                    c.ayurvedic_concept,
                    c.traditional_dosha_lens,
                    c.botanical_guidance_note
                )
                .to_ascii_lowercase();
                if c_hay.contains(&q) || tokens.iter().any(|t| c_hay.contains(t.as_str())) {
                    matched_skin_concepts.push(c);
                }
            }
        }

        let matched_treatment_methods: Vec<TreatmentMethodRecord> = self
            .treatment_methods
            .iter()
            .filter(|tm| {
                let th = format!(
                    "{} {} {} {} {}",
                    tm.treatment_name,
                    tm.sanskrit_iast,
                    tm.category,
                    tm.disease_condition,
                    tm.description_or_protocol
                )
                .to_ascii_lowercase();
                th.contains(&q) || tokens.iter().any(|t| th.contains(t.as_str()))
            })
            .take(limit)
            .cloned()
            .collect();

        KnowledgeSearchResult {
            query: query.trim().to_string(),
            matched_plants,
            matched_catalog_species,
            matched_formulations,
            matched_skin_concepts,
            matched_treatment_methods,
        }
    }

    pub fn lookup_species(&self, query: &str) -> Vec<SpeciesRecord> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        self.species
            .iter()
            .filter(|sp| {
                let mut hay = format!(
                    "{} {} {} {} {} {}",
                    sp.scientific_name,
                    sp.common_name,
                    sp.class_label,
                    sp.botanical_family,
                    sp.leaf_shape,
                    sp.medicinal_uses
                );
                if let Some(mono) = self
                    .monographs
                    .get(&sp.scientific_name.trim().to_ascii_lowercase())
                {
                    if mono.verification_status == "verified_reference_monograph" {
                        hay.push_str(&format!(
                            " {} {} {} {}",
                            mono.ayurvedic_name,
                            mono.sanskrit_name,
                            mono.telugu_name,
                            mono.skin_applications
                        ));
                    }
                }
                hay.to_ascii_lowercase().contains(&q)
            })
            .take(15)
            .cloned()
            .collect()
    }

    pub fn lookup_leaf_image(&self, filename_or_id: &str) -> Option<&LeafImageRecord> {
        let base = Path::new(filename_or_id)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(filename_or_id)
            .to_ascii_lowercase();
        let stem = Path::new(filename_or_id)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(filename_or_id)
            .to_ascii_uppercase();
        self.leaf_index
            .get(&base)
            .or_else(|| self.leaf_index.get(&stem))
    }

    pub fn lookup_leaf_by_species(&self, scientific_name: &str) -> Option<&LeafImageRecord> {
        let target = scientific_name.trim().to_ascii_lowercase();
        if target.is_empty() {
            return None;
        }
        self.leaf_index
            .values()
            .find(|r| r.scientific_name.trim().to_ascii_lowercase() == target)
    }

    pub fn find_sample_leaf_file(&self, filename: &str) -> Option<PathBuf> {
        let safe = Path::new(filename).file_name()?.to_str()?;
        if !self.sample_test_dir.is_dir() {
            return None;
        }
        if let Ok(entries) = fs::read_dir(&self.sample_test_dir) {
            for entry in entries.flatten() {
                let sub = entry.path();
                if sub.is_dir() {
                    let cand = sub.join(safe);
                    if cand.is_file() {
                        return Some(cand);
                    }
                } else if sub.file_name().and_then(|n| n.to_str()) == Some(safe) {
                    return Some(sub);
                }
            }
        }
        None
    }

    pub fn find_species_image_file(&self, species: &str) -> Option<PathBuf> {
        let clean = species.trim();
        if clean.is_empty()
            || clean.contains('/')
            || clean.contains('\\')
            || clean.contains("..")
        {
            return None;
        }
        let norm_underscore = clean
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("_")
            .to_ascii_lowercase();
        let mut candidate_folders = vec![norm_underscore.clone()];
        if norm_underscore == "emblica_officinalis" {
            candidate_folders.push("phyllanthus_emblica".into());
        } else if norm_underscore == "phyllanthus_emblica" {
            candidate_folders.push("emblica_officinalis".into());
        }
        if let Some(sp) = self.species.iter().find(|s| {
            s.scientific_name.eq_ignore_ascii_case(clean)
                || s.class_label.eq_ignore_ascii_case(clean)
                || s.common_name.eq_ignore_ascii_case(clean)
        }) {
            let lbl = sp.class_label.trim().to_ascii_lowercase();
            if !lbl.is_empty() && !candidate_folders.contains(&lbl) {
                candidate_folders.push(lbl);
            }
            let sci = sp
                .scientific_name
                .split_whitespace()
                .collect::<Vec<_>>()
                .join("_")
                .to_ascii_lowercase();
            if !sci.is_empty() && !candidate_folders.contains(&sci) {
                candidate_folders.push(sci);
            }
        }

        let mut split_dirs = vec![self.sample_test_dir.clone()];
        if let Some(images_root) = self.sample_test_dir.parent() {
            split_dirs.push(images_root.join("val"));
            split_dirs.push(images_root.join("train"));
        }

        for dir in split_dirs {
            if !dir.is_dir() {
                continue;
            }
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let sub = entry.path();
                if !sub.is_dir() {
                    continue;
                }
                let Some(folder_name) = sub.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let folder_low = folder_name.to_ascii_lowercase();
                if !candidate_folders.iter().any(|c| c == &folder_low) {
                    continue;
                }
                if let Ok(files) = fs::read_dir(&sub) {
                    let mut imgs: Vec<PathBuf> = files
                        .flatten()
                        .map(|f| f.path())
                        .filter(|p| {
                            p.is_file()
                                && matches!(
                                    p.extension()
                                        .and_then(|e| e.to_str())
                                        .map(|e| e.to_ascii_lowercase())
                                        .as_deref(),
                                    Some("jpg" | "jpeg" | "png" | "webp")
                                )
                        })
                        .collect();
                    imgs.sort();
                    if let Some(first) = imgs.into_iter().next() {
                        return Some(first);
                    }
                }
            }
        }
        None
    }

    pub fn search_symptom_records(&self, query_text: &str, top_k: usize) -> SymptomRetrievalResult {
        let tokens = tokenize_text(query_text);
        if tokens.is_empty() || self.symptoms.is_empty() {
            return SymptomRetrievalResult {
                dataset_available: !self.symptoms.is_empty(),
                query_tokens: tokens,
                matched_records: Vec::new(),
                extracted_symptoms: Vec::new(),
                candidate_categories: Vec::new(),
                urgency_levels: Vec::new(),
                red_flags: Vec::new(),
            };
        }

        let q_set: HashSet<String> = tokens.iter().cloned().collect();
        let mut scored: Vec<(f64, &SymptomRecord)> = Vec::new();

        for rec in &self.symptoms {
            let overlap_all = q_set.intersection(&rec.tokens).count();
            if overlap_all == 0 {
                continue;
            }
            let overlap_sym = q_set.intersection(&rec.symptom_tokens).count();
            let score = (2.0 * overlap_sym as f64 + overlap_all as f64)
                / (q_set.len() as f64 + 0.25 * rec.symptom_tokens.len() as f64 + 1.0);
            if score > 0.12 {
                scored.push((score, rec));
            }
        }

        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        scored.truncate(top_k);

        let mut extracted_symptoms = Vec::new();
        let mut categories = Vec::new();
        let mut urgencies = Vec::new();
        let mut red_flags = Vec::new();
        let mut matched_records = Vec::new();

        for (score, rec) in &scored {
            for sym in &rec.symptom_names {
                let low = sym.to_ascii_lowercase();
                if q_set.iter().any(|t| low.contains(t)) && !extracted_symptoms.contains(sym) {
                    extracted_symptoms.push(sym.clone());
                }
            }
            if !rec.condition_category.is_empty() && !categories.contains(&rec.condition_category) {
                categories.push(rec.condition_category.clone());
            }
            if !rec.urgency_level.is_empty() && !urgencies.contains(&rec.urgency_level) {
                urgencies.push(rec.urgency_level.clone());
            }
            for rf in &rec.red_flags {
                if !rf.is_empty() && !rf.eq_ignore_ascii_case("none") && !red_flags.contains(rf) {
                    red_flags.push(rf.clone());
                }
            }
            matched_records.push(MatchedSymptomRecord {
                record_id: rec.record_id.clone(),
                similarity_score: (*score * 10000.0).round() / 10000.0,
                condition_label: rec.condition_label.clone(),
                condition_category: rec.condition_category.clone(),
                urgency_level: rec.urgency_level.clone(),
                symptom_names: rec.symptom_names.clone(),
                possible_conditions: rec.possible_conditions.clone(),
                red_flags: rec.red_flags.clone(),
                data_source: rec.data_source.clone(),
                verification_status: rec.verification_status.clone(),
            });
        }

        if extracted_symptoms.is_empty() && !scored.is_empty() {
            extracted_symptoms = tokens.iter().take(6).cloned().collect();
        }
        extracted_symptoms.truncate(10);
        red_flags.truncate(8);

        SymptomRetrievalResult {
            dataset_available: true,
            query_tokens: tokens,
            matched_records,
            extracted_symptoms,
            candidate_categories: categories,
            urgency_levels: urgencies,
            red_flags,
        }
    }

    pub fn map_plants_and_symptoms(
        &self,
        plant_names: &[String],
        symptom_keywords: &[String],
        skin_condition_ids: &[String],
        urgency_levels: &[String],
        red_flags: &[String],
        limit: usize,
    ) -> PlantSymptomMappingOutput {
        let mut search_terms: Vec<String> = Vec::new();
        for s in symptom_keywords {
            for tok in tokenize_text(s) {
                if !search_terms.contains(&tok) {
                    search_terms.push(tok.clone());
                }
                for alias in symptom_botanical_aliases(&tok) {
                    let a = alias.to_string();
                    if !search_terms.contains(&a) {
                        search_terms.push(a);
                    }
                }
            }
        }
        for cid in skin_condition_ids {
            for kw in skin_condition_keywords(cid) {
                let k = kw.to_string();
                if !search_terms.contains(&k) {
                    search_terms.push(k);
                }
            }
        }

        let mut matched_species: Vec<MappedSpeciesEntry> = Vec::new();
        let mut seen_sci: HashSet<String> = HashSet::new();

        let allow_condition_plant_suggestions = !skin_condition_ids.iter().any(|cid| {
            matches!(
                cid.as_str(),
                "COND_DRUG_RASH" | "COND_HERPES" | "COND_IMPETIGO_BACTERIAL"
            )
        });

        // 1. Always map plants explicitly uploaded or requested by name
        for pname in plant_names {
            if pname.trim().is_empty() {
                continue;
            }
            let hits = self.lookup_species(pname);
            if !hits.is_empty() {
                for sp in hits {
                    if !seen_sci.insert(sp.scientific_name.clone()) {
                        continue;
                    }
                    matched_species.push(to_mapped_entry(
                        &sp,
                        vec![format!("identified_plant:{pname}")],
                    ));
                }
            } else if let Some(m) = self.lookup_monograph(pname) {
                if seen_sci.insert(m.scientific_name.clone()) {
                    matched_species.push(MappedSpeciesEntry {
                        scientific_name: m.scientific_name.clone(),
                        common_name: m.common_name.clone(),
                        botanical_family: m.botanical_family.clone(),
                        genus: m
                            .scientific_name
                            .split_whitespace()
                            .next()
                            .unwrap_or("")
                            .to_string(),
                        leaf_shape: m.leaf_morphology.leaf_shape.clone(),
                        leaf_margin: m.leaf_morphology.leaf_margin.clone(),
                        leaf_texture: m.leaf_morphology.leaf_texture.clone(),
                        medicinal_uses: m.traditional_uses.clone(),
                        health_conditions: m.associated_symptoms.join(", "),
                        sources: m.source_details.clone(),
                        matched_by: vec![format!("identified_plant:{pname}")],
                        knowledge_source: "ayurvedic_kb/supplemental_monographs.json".into(),
                    });
                }
            }
        }

        // 2. When self-care educational botanical mapping is appropriate, prioritize verified
        //    Ayurvedic monographs (`ayurvedic_kb/plants_kb.json`) whose `associated_symptoms` match.
        if allow_condition_plant_suggestions && !search_terms.is_empty() && !self.species.is_empty()
        {
            let mut mono_scored: Vec<(usize, &PlantMonographRecord, Vec<String>)> = Vec::new();
            for mono in self.monographs.values() {
                if seen_sci.contains(&mono.scientific_name)
                    || mono.verification_status != "verified_reference_monograph"
                {
                    continue;
                }
                let syms_low = mono.associated_symptoms.join(" ").to_ascii_lowercase();
                let uses_low = format!("{syms_low} {}", mono.traditional_uses).to_ascii_lowercase();
                let hits: Vec<String> = search_terms
                    .iter()
                    .filter(|term| {
                        syms_low.contains(term.as_str()) || uses_low.contains(term.as_str())
                    })
                    .cloned()
                    .collect();
                if !hits.is_empty() {
                    let sym_bonus = if search_terms.iter().any(|t| syms_low.contains(t.as_str())) {
                        3
                    } else {
                        0
                    };
                    mono_scored.push((hits.len() * 2 + sym_bonus, mono, hits));
                }
            }
            mono_scored.sort_by(|a, b| {
                b.0.cmp(&a.0)
                    .then_with(|| a.1.scientific_name.cmp(&b.1.scientific_name))
            });

            for (_, mono, hits) in mono_scored {
                if matched_species.len() >= limit {
                    break;
                }
                if let Some(sp) = self.species.iter().find(|s| {
                    s.scientific_name
                        .eq_ignore_ascii_case(&mono.scientific_name)
                }) {
                    if seen_sci.insert(sp.scientific_name.clone()) {
                        let tags = hits
                            .into_iter()
                            .take(4)
                            .map(|h| format!("monograph_symptom:{h}"))
                            .collect();
                        let mut entry = to_mapped_entry(sp, tags);
                        entry.knowledge_source =
                            "ayurvedic_kb/plants_kb.json + species_catalog.csv".into();
                        matched_species.push(entry);
                    }
                }
            }

            // Fill remaining slots from curated non-generic species_catalog.csv entries ONLY when no
            // explicit skin_condition_ids are driving verified monograph selection.
            if skin_condition_ids.is_empty() && matched_species.len() < limit {
                let mut scored: Vec<(usize, &SpeciesRecord, Vec<String>)> = Vec::new();
                for sp in &self.species {
                    if seen_sci.contains(&sp.scientific_name) {
                        continue;
                    }
                    let uses_low = format!("{} {}", sp.medicinal_uses, sp.health_conditions)
                        .to_ascii_lowercase();
                    if uses_low.contains("wild flora") {
                        continue;
                    }
                    let hits: Vec<String> = search_terms
                        .iter()
                        .filter(|term| uses_low.contains(term.as_str()))
                        .cloned()
                        .collect();
                    if !hits.is_empty() {
                        scored.push((hits.len() * 2, sp, hits));
                    }
                }
                scored.sort_by(|a, b| b.0.cmp(&a.0));
                let remaining = limit.saturating_sub(matched_species.len());
                for (_, sp, hits) in scored.into_iter().take(remaining) {
                    seen_sci.insert(sp.scientific_name.clone());
                    let tags = hits
                        .into_iter()
                        .take(4)
                        .map(|h| format!("use_keyword:{h}"))
                        .collect();
                    matched_species.push(to_mapped_entry(sp, tags));
                }
            }
        }

        matched_species.truncate(limit);

        let mut safety_notices = Vec::new();
        let urg_upper: HashSet<String> = urgency_levels
            .iter()
            .map(|u| u.to_ascii_uppercase())
            .collect();
        if urg_upper.contains("EMERGENCY") {
            safety_notices.push(
                "URGENT SAFETY ALERT: Matched symptom triage records include 'Emergency' urgency. Seek immediate emergency medical care rather than relying on herbal remedies.".into(),
            );
        } else if urg_upper.contains("URGENT") {
            safety_notices.push(
                "SAFETY ALERT: Matched symptom triage records include 'Urgent' urgency. Consult a qualified physician promptly.".into(),
            );
        }
        if !red_flags.is_empty() {
            let rf_slice: Vec<String> = red_flags.iter().take(4).cloned().collect();
            safety_notices.push(format!(
                "Reported or matched clinical red flags: {}.",
                rf_slice.join("; ")
            ));
        }
        for cid in skin_condition_ids {
            if let Some(msg) = high_risk_skin_warning(cid) {
                safety_notices.push(msg.to_string());
            }
        }
        if !skin_condition_ids.is_empty() {
            let names: Vec<String> = skin_condition_ids
                .iter()
                .map(|cid| {
                    self.skin_condition_names
                        .get(cid)
                        .cloned()
                        .unwrap_or_else(|| cid.clone())
                })
                .collect();
            safety_notices.push(format!(
                "Skin image classification ({}) is a visual decision-support signal only, not a confirmed dermatological diagnosis.",
                names.join(", ")
            ));
        }
        safety_notices.push(
            "Botanical medicinal-use notes reflect traditional/literature catalog entries for educational research and are not medical prescriptions. Consult a qualified clinician before use.".into(),
        );

        let mut source_references = Vec::new();
        for sp in &matched_species {
            let r = format!(
                "medicinal_plant_dataset/species_catalog.csv ({}; sources: {})",
                sp.scientific_name,
                if sp.sources.is_empty() {
                    "catalog"
                } else {
                    &sp.sources
                }
            );
            if !source_references.contains(&r) {
                source_references.push(r);
            }
        }
        if !skin_condition_ids.is_empty() {
            source_references.push(
                "skin_condition_dataset/condition_catalog.csv (DenseNet201 12-class catalog)"
                    .into(),
            );
        }
        if !symptom_keywords.is_empty() {
            source_references
                .push("symptom_text_dataset/metadata.csv (1,700 structured triage records)".into());
        }

        PlantSymptomMappingOutput {
            matched_species,
            safety_notices,
            source_references,
            search_terms_used: search_terms,
        }
    }
}

fn to_mapped_entry(sp: &SpeciesRecord, matched_by: Vec<String>) -> MappedSpeciesEntry {
    MappedSpeciesEntry {
        scientific_name: sp.scientific_name.clone(),
        common_name: sp.common_name.clone(),
        botanical_family: sp.botanical_family.clone(),
        genus: sp.genus.clone(),
        leaf_shape: sp.leaf_shape.clone(),
        leaf_margin: sp.leaf_margin.clone(),
        leaf_texture: sp.leaf_texture.clone(),
        medicinal_uses: sp.medicinal_uses.clone(),
        health_conditions: sp.health_conditions.clone(),
        sources: sp.sources.clone(),
        matched_by,
        knowledge_source: "medicinal_plant_dataset/species_catalog.csv".into(),
    }
}

fn symptom_botanical_aliases(token: &str) -> &'static [&'static str] {
    match token {
        "itching" | "itch" | "pruritus" | "hives" => &["itching", "urticaria", "dermatitis"],
        "rash" | "redness" | "erythema" | "irritation" => {
            &["skin irritation", "rash", "redness", "dermatitis"]
        }
        "swelling" | "inflammation" | "pain" | "ache" => {
            &["inflammation", "anti-inflammatory", "analgesic"]
        }
        "dry" | "dryness" | "scaling" | "flaking" | "peeling" => {
            &["dryness", "scaling", "eczema", "psoriasis"]
        }
        "blister" | "blisters" | "wound" | "cut" | "burn" => &["wound", "minor burn", "burning"],
        "cough" | "cold" | "wheezing" | "breathlessness" | "phlegm" => {
            &["respiratory", "cough", "expectorant"]
        }
        "fever" | "chills" => &["fever", "antipyretic"],
        "nausea" | "bloating" | "indigestion" | "digestive" | "stomach" | "diarrhea" => {
            &["digestive", "indigestion", "bloating", "stomach"]
        }
        "acidity" | "heartburn" | "hyperacidity" => &["acidity", "digestive", "cooling"],
        "fatigue" | "tiredness" | "weakness" | "exhaustion" => {
            &["fatigue", "weakness", "adaptogen"]
        }
        "sleep" | "insomnia" | "sleeplessness" => &["sleep", "stress", "adaptogen"],
        "headache" | "headaches" | "migraine" => &["headache", "stress"],
        "fungal" | "ringworm" => &["fungal infection", "antifungal"],
        _ => &[],
    }
}

pub(crate) fn skin_condition_keywords(cid: &str) -> &'static [&'static str] {
    match cid {
        "COND_ACNE" => &["acne", "boils", "antimicrobial", "antibacterial"],
        "COND_CONTACT_DERMATITIS" => &["burning", "redness", "irritation", "dryness"],
        "COND_DRUG_RASH" => &["drug_rash_suppressed"],
        "COND_ECZEMA_ATOPIC_DERMATITIS" => &["eczema", "dryness", "scaling", "skin irritation"],
        "COND_FOLLICULITIS" => &["boils", "acne", "antimicrobial", "antibacterial"],
        "COND_FUNGAL_TINEA" => &["fungal infection", "antifungal", "fungal", "ringworm"],
        "COND_HERPES" => &["herpes_suppressed"],
        "COND_IMPETIGO_BACTERIAL" => &["impetigo_suppressed"],
        "COND_INSECT_BITE" => &["insect bite", "burning", "itching"],
        "COND_PSORIASIS" => &["psoriasis", "scaling", "dryness"],
        "COND_URTICARIA" => &["urticaria", "itching", "rash", "redness"],
        "COND_VITILIGO" => &["vitiligo", "leucoderma"],
        _ => &["skin irritation"],
    }
}

fn high_risk_skin_warning(cid: &str) -> Option<&'static str> {
    match cid {
        "COND_DRUG_RASH" => Some("Drug-induced eruptions can progress rapidly; stop self-treating with herbal pastes or oils, avoid changing medications on your own, and seek prompt medical review for any rash starting after a medicine (especially with fever, mucosal sores, or blisters)."),
        "COND_HERPES" => Some("Suspected herpes simplex/zoster vesicles require timely medical evaluation; avoid unverified topical pastes on open blisters."),
        "COND_IMPETIGO_BACTERIAL" => Some("Suspected bacterial skin infection (impetigo) may require prescription antimicrobial therapy; avoid applying unsterile plant pastes to weeping lesions."),
        _ => None,
    }
}

/// Traditional Ayurvedic conceptual mapping for the 12 DenseNet201 skin categories.
/// Always framed as traditional educational perspective — NEVER as a clinical or photo-based Dosha diagnosis.
pub fn lookup_ayurvedic_skin_concept(condition_id_or_name: &str) -> Option<AyurvedicSkinConcept> {
    let key = condition_id_or_name.trim().to_ascii_uppercase();
    let concept = match key.as_str() {
        "COND_ACNE" | "ACNE" => AyurvedicSkinConcept {
            condition_id: "COND_ACNE".into(),
            clinical_name: "Acne".into(),
            ayurvedic_concept: "Traditional texts describe similar facial comedonal/pustular presentations under Mukhadushika / Yauvanapidika (Kshudra Kushtha group).".into(),
            traditional_dosha_lens: "Classically discussed through Kapha (excess sebum/congestion), Pitta (redness/heat), and Vata (scarring) concepts with Rakta (blood-tissue) heat — used educationally, never diagnosed from a photo.".into(),
            dataset4_query_terms: "Acne Vulgaris acne pimples skin rash".into(),
            self_treatment_appropriate: true,
            botanical_guidance_note: "Traditional external hygiene/soothing herbs (such as Nimba/Neem or Kumari/Aloe in curated monographs) are studied alongside gentle skincare; persistent, cystic, or scarring acne warrants dermatologist care.".into(),
        },
        "COND_CONTACT_DERMATITIS" | "CONTACT DERMATITIS" => AyurvedicSkinConcept {
            condition_id: "COND_CONTACT_DERMATITIS".into(),
            clinical_name: "Contact Dermatitis".into(),
            ayurvedic_concept: "Comparable to Agantuja Twak Vikara (external contact-triggered skin irritation) showing Kandu (itching), Raga (redness), or Shotha (swelling).".into(),
            traditional_dosha_lens: "Traditionally viewed through Pitta (heat/erythema) and Kapha (pruritus/oozing) reactivity following external trigger exposure, without diagnosing Dosha imbalance from an image.".into(),
            dataset4_query_terms: "Allergy dermatitis rash itching redness".into(),
            self_treatment_appropriate: false,
            botanical_guidance_note: "Primary step is identifying and removing the offending allergen/irritant. Even natural plant pastes or essential oils can worsen sensitized contact dermatitis unless patch-tested or clinician-approved.".into(),
        },
        "COND_DRUG_RASH" | "DRUG RASH / ERUPTION" => AyurvedicSkinConcept {
            condition_id: "COND_DRUG_RASH".into(),
            clinical_name: "Drug Rash / Eruption".into(),
            ayurvedic_concept: "An acute medication-triggered skin reaction has NO benign traditional herbal cure; in classical framing, exogenous chemical/iatrogenic triggers resemble Agantuja Rakta-Pitta / Visha-like systemic reactivity requiring immediate trigger review.".into(),
            traditional_dosha_lens: "Conceptual Pitta-Rakta heat/systemic hypersensitivity lens only — strictly NOT a standalone Dosha diagnosis and NEVER treatable by self-prescribed Dosha balancing from a photograph.".into(),
            dataset4_query_terms: "Adverse Drug Reaction Stevens-Johnson Syndrome rash allergy".into(),
            self_treatment_appropriate: false,
            botanical_guidance_note: "Self-treatment with Ayurvedic pastes, oils, or oral herbs is INAPPROPRIATE for a suspected drug eruption: herbs can obscure evolving signs, irritate inflamed skin, or interact with medications. Seek urgent physician evaluation.".into(),
        },
        "COND_ECZEMA_ATOPIC_DERMATITIS" | "ECZEMA / ATOPIC DERMATITIS" => AyurvedicSkinConcept {
            condition_id: "COND_ECZEMA_ATOPIC_DERMATITIS".into(),
            clinical_name: "Eczema / Atopic Dermatitis".into(),
            ayurvedic_concept: "Often compared in classical Ayurveda with Vicharchika (under Kshudra Kushtha), marked by Kandu (itching), Pidika (papules), Shyava (discoloration), or Srava/Rukshata (oozing or dryness).".into(),
            traditional_dosha_lens: "Traditionally discussed as a Kapha-Pitta-Vata interplay depending on weeping vs. dry scaling — presented conceptually only, never diagnosed from a photograph.".into(),
            dataset4_query_terms: "Eczema itching dry rash skin dermatitis".into(),
            self_treatment_appropriate: true,
            botanical_guidance_note: "Focus on fragrance-free barrier hydration and trigger avoidance; documented soothing herbs are secondary educational references only and require patch-testing before use on broken skin.".into(),
        },
        "COND_FOLLICULITIS" | "FOLLICULITIS" => AyurvedicSkinConcept {
            condition_id: "COND_FOLLICULITIS".into(),
            clinical_name: "Folliculitis".into(),
            ayurvedic_concept: "Conceptually parallels localized Romakoopa Shotha / small Pitika (follicular inflammation around hair shafts).".into(),
            traditional_dosha_lens: "Traditional Pitta-Kapha heat and localized pore congestion lens (educational framing, not an image-based Dosha diagnosis).".into(),
            dataset4_query_terms: "Folliculitis skin pustules infection rash".into(),
            self_treatment_appropriate: true,
            botanical_guidance_note: "Avoid heavy oils or occlusive herbal pastes that can plug follicles further; gentle cleansing and medical review for spreading/recurrent lesions are advised.".into(),
        },
        "COND_FUNGAL_TINEA" | "FUNGAL INFECTION (TINEA)" => AyurvedicSkinConcept {
            condition_id: "COND_FUNGAL_TINEA".into(),
            clinical_name: "Fungal Infection (Tinea)".into(),
            ayurvedic_concept: "Closely resembles Dadru Mandala (classified under Kushtha / Kshudra Kushtha) characterized by raised circular erythematous patches (Mandala), Kandu (itching), and scaling.".into(),
            traditional_dosha_lens: "Classically framed around Kapha-Pitta predominance and superficial Twak-Rakta involvement — educational framework only.".into(),
            dataset4_query_terms: "Fungal Skin Infection Tinea corporis Tinea versicolor itching".into(),
            self_treatment_appropriate: true,
            botanical_guidance_note: "While Nimba (Neem) and Haridra (Turmeric) appear in traditional external cleansing literature, confirmed tinea typically requires targeted clinical antifungal therapy and keeping skin dry to prevent recurrence.".into(),
        },
        "COND_HERPES" | "HERPES (SIMPLEX / ZOSTER)" => AyurvedicSkinConcept {
            condition_id: "COND_HERPES".into(),
            clinical_name: "Herpes (Simplex / Zoster)".into(),
            ayurvedic_concept: "Grouped painful/burning fluid blisters resemble classical descriptions of Visarpa (acute spreading vesicular eruption) or Pittaja Kaksha (especially dermatomal zoster).".into(),
            traditional_dosha_lens: "Traditional Pitta-Rakta acute heat and Vata neural burning lens — strictly educational context, never an image diagnosis.".into(),
            dataset4_query_terms: "Herpes Zoster (Shingles) vesicles burning rash".into(),
            self_treatment_appropriate: false,
            botanical_guidance_note: "Do NOT apply herbal pastes onto open vesicles; timely prescription antiviral evaluation (within 72 hours for shingles) is critical to reduce pain and complications.".into(),
        },
        "COND_IMPETIGO_BACTERIAL" | "IMPETIGO / BACTERIAL" => AyurvedicSkinConcept {
            condition_id: "COND_IMPETIGO_BACTERIAL".into(),
            clinical_name: "Impetigo / Bacterial".into(),
            ayurvedic_concept: "Superficial weeping/crusted bacterial lesions correspond in traditional discussion to Vrana-upadrava / Puya-yukta Twak Vikara (exudative infected skin lesions).".into(),
            traditional_dosha_lens: "Traditional Pitta-Kapha (exudation and warmth) conceptual framing — educational only.".into(),
            dataset4_query_terms: "Impetigo skin infection crusting urgent".into(),
            self_treatment_appropriate: false,
            botanical_guidance_note: "Bacterial impetigo is contagious and commonly requires prescribed topical/oral antibiotics. Do not cover weeping or crusted sores with unsterile herbal pastes.".into(),
        },
        "COND_INSECT_BITE" | "INSECT BITE" => AyurvedicSkinConcept {
            condition_id: "COND_INSECT_BITE".into(),
            clinical_name: "Insect Bite".into(),
            ayurvedic_concept: "Discussed classically under Kita Damsha (localized bite/sting skin reaction with swelling, warmth, or itching).".into(),
            traditional_dosha_lens: "Traditional Pitta-Vata localized reactive heat and swelling concept — educational only.".into(),
            dataset4_query_terms: "Allergy insect bite swelling itching rash".into(),
            self_treatment_appropriate: true,
            botanical_guidance_note: "Cool compresses and clean intact skin care are supportive; monitor closely for spreading warmth/pus or systemic allergy signs (hives, breathing trouble).".into(),
        },
        "COND_PSORIASIS" | "PSORIASIS" => AyurvedicSkinConcept {
            condition_id: "COND_PSORIASIS".into(),
            clinical_name: "Psoriasis".into(),
            ayurvedic_concept: "Well-demarcated dry silvery plaques align classically with Ekakushtha and Kitibha (Kshudra Kushtha), noted for matsyashakalopama (fish-scale-like) flaking and Aswedana (reduced sweating).".into(),
            traditional_dosha_lens: "Traditionally framed around Vata-Kapha predominance affecting Twak and Rakta — strictly conceptual, not diagnosed from an image.".into(),
            dataset4_query_terms: "Plaque Psoriasis Psoriasis scaling skin".into(),
            self_treatment_appropriate: true,
            botanical_guidance_note: "Psoriasis is an immune-mediated chronic condition; moisturizing oils/barrier support and dermatologist-supervised care remain primary, with documented herbs discussed only as supportive literature.".into(),
        },
        "COND_URTICARIA" | "URTICARIA (HIVES)" => AyurvedicSkinConcept {
            condition_id: "COND_URTICARIA".into(),
            clinical_name: "Urticaria (Hives)".into(),
            ayurvedic_concept: "Transient raised itchy wheals closely parallel classical Sheetapitta, Udarda, and Kotha in Ayurveda.".into(),
            traditional_dosha_lens: "Traditionally described through Vata-Kapha provocation plus Pitta/Rakta warmth (especially after cold/food/medication triggers) — educational only.".into(),
            dataset4_query_terms: "Allergy urticaria hives itching swelling".into(),
            self_treatment_appropriate: true,
            botanical_guidance_note: "Identify triggers cleanly; seek emergency care immediately if hives accompany lip/tongue swelling, throat tightness, dizziness, or difficulty breathing.".into(),
        },
        "COND_VITILIGO" | "VITILIGO" => AyurvedicSkinConcept {
            condition_id: "COND_VITILIGO".into(),
            clinical_name: "Vitiligo".into(),
            ayurvedic_concept: "Smooth depigmented patches are described in classical texts as Shvitra / Kilasa involving localized pigment tissue variation.".into(),
            traditional_dosha_lens: "Classically discussed via Bhrajaka Pitta (skin pigmentation function) alongside Vata/Kapha/Pitta subtypes — conceptual only, never diagnosed from a photo.".into(),
            dataset4_query_terms: "Vitiligo pigment skin depigmentation".into(),
            self_treatment_appropriate: false,
            botanical_guidance_note: "Consult a dermatologist for confirmation and photoprotection guidance; avoid unverified irritating herbal applications (such as strong photosensitizing preparations) without specialist supervision.".into(),
        },
        _ => return None,
    };
    Some(concept)
}

#[derive(Debug, Deserialize)]
struct RawSpeciesRow {
    plant_id: Option<String>,
    class_label: Option<String>,
    common_name: Option<String>,
    scientific_name: Option<String>,
    botanical_family: Option<String>,
    genus: Option<String>,
    image_count: Option<String>,
    sources: Option<String>,
    health_conditions: Option<String>,
    leaf_shape: Option<String>,
    leaf_margin: Option<String>,
    leaf_texture: Option<String>,
    medicinal_uses: Option<String>,
}

fn load_species_csv(path: &Path) -> Vec<SpeciesRecord> {
    let Ok(mut rdr) = csv::Reader::from_path(path) else {
        return Vec::new();
    };
    rdr.deserialize::<RawSpeciesRow>()
        .flatten()
        .map(|r| SpeciesRecord {
            plant_id: r.plant_id.unwrap_or_default(),
            class_label: r.class_label.unwrap_or_default(),
            common_name: r.common_name.unwrap_or_default(),
            scientific_name: r.scientific_name.unwrap_or_default(),
            botanical_family: r.botanical_family.unwrap_or_default(),
            genus: r.genus.unwrap_or_default(),
            image_count: r.image_count.and_then(|s| s.parse().ok()).unwrap_or(0),
            sources: r.sources.unwrap_or_default(),
            health_conditions: r.health_conditions.unwrap_or_default(),
            leaf_shape: r.leaf_shape.unwrap_or_default(),
            leaf_margin: r.leaf_margin.unwrap_or_default(),
            leaf_texture: r.leaf_texture.unwrap_or_default(),
            medicinal_uses: r.medicinal_uses.unwrap_or_default(),
        })
        .collect()
}

#[derive(Debug, Deserialize)]
struct RawLeafRow {
    image_id: Option<String>,
    common_name: Option<String>,
    scientific_name: Option<String>,
    plant_id: Option<String>,
    botanical_family: Option<String>,
    genus: Option<String>,
    leaf_shape: Option<String>,
    leaf_margin: Option<String>,
    leaf_color: Option<String>,
    leaf_texture: Option<String>,
    plant_part: Option<String>,
    health_condition: Option<String>,
    medicinal_uses: Option<String>,
    image_path: Option<String>,
    split: Option<String>,
    source: Option<String>,
    license: Option<String>,
    class_label: Option<String>,
}

fn load_leaf_metadata_csv(path: &Path) -> (HashMap<String, LeafImageRecord>, usize) {
    let mut index = HashMap::new();
    let mut count = 0usize;
    let Ok(mut rdr) = csv::Reader::from_path(path) else {
        return (index, 0);
    };
    for r in rdr.deserialize::<RawLeafRow>().flatten() {
        let entry = LeafImageRecord {
            image_id: r.image_id.unwrap_or_default(),
            common_name: r.common_name.unwrap_or_default(),
            scientific_name: r.scientific_name.unwrap_or_default(),
            plant_id: r.plant_id.unwrap_or_default(),
            botanical_family: r.botanical_family.unwrap_or_default(),
            genus: r.genus.unwrap_or_default(),
            leaf_shape: r.leaf_shape.unwrap_or_default(),
            leaf_margin: r.leaf_margin.unwrap_or_default(),
            leaf_color: r.leaf_color.unwrap_or_default(),
            leaf_texture: r.leaf_texture.unwrap_or_default(),
            plant_part: r.plant_part.unwrap_or_default(),
            health_condition: r.health_condition.unwrap_or_default(),
            medicinal_uses: r.medicinal_uses.unwrap_or_default(),
            image_path: r.image_path.unwrap_or_default(),
            split: r.split.unwrap_or_default(),
            source: r.source.unwrap_or_default(),
            license: r.license.unwrap_or_default(),
            class_label: r.class_label.unwrap_or_default(),
        };
        if !entry.image_id.is_empty() {
            count += 1;
            index.insert(entry.image_id.to_ascii_uppercase(), entry.clone());
        }
        if let Some(base) = Path::new(&entry.image_path)
            .file_name()
            .and_then(|n| n.to_str())
        {
            index.insert(base.to_ascii_lowercase(), entry);
        }
    }
    (index, count)
}

#[derive(Debug, Deserialize)]
struct RawSymptomRow {
    record_id: Option<String>,
    normalized_text: Option<String>,
    symptom_names: Option<String>,
    body_location: Option<String>,
    duration: Option<String>,
    severity: Option<String>,
    condition_label: Option<String>,
    condition_category: Option<String>,
    possible_conditions: Option<String>,
    urgency_level: Option<String>,
    red_flags: Option<String>,
    data_source: Option<String>,
    verification_status: Option<String>,
}

fn load_symptom_csv(path: &Path) -> Vec<SymptomRecord> {
    let Ok(mut rdr) = csv::Reader::from_path(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for r in rdr.deserialize::<RawSymptomRow>().flatten() {
        let raw_syms = r.symptom_names.unwrap_or_default();
        let symptom_names: Vec<String> = raw_syms
            .split(';')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let possible: Vec<String> = r
            .possible_conditions
            .unwrap_or_default()
            .split(';')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let red_flags: Vec<String> = r
            .red_flags
            .unwrap_or_default()
            .split(';')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let cond_label = r.condition_label.unwrap_or_default();
        let cond_cat = r.condition_category.unwrap_or_default();
        let body_loc = r.body_location.unwrap_or_default();
        let norm_text = r.normalized_text.unwrap_or_default();
        let blob = format!("{norm_text} {raw_syms} {cond_label} {cond_cat} {body_loc}");
        let tokens: HashSet<String> = tokenize_text(&blob).into_iter().collect();
        let symptom_tokens: HashSet<String> = tokenize_text(&raw_syms).into_iter().collect();
        out.push(SymptomRecord {
            record_id: r.record_id.unwrap_or_default(),
            symptom_names,
            body_location: body_loc,
            duration: r.duration.unwrap_or_default(),
            severity: r.severity.unwrap_or_default(),
            condition_label: cond_label,
            condition_category: cond_cat,
            possible_conditions: possible,
            urgency_level: r.urgency_level.unwrap_or_default(),
            red_flags,
            data_source: r.data_source.unwrap_or_default(),
            verification_status: r.verification_status.unwrap_or_default(),
            tokens,
            symptom_tokens,
        });
    }
    out
}

#[derive(Debug, Deserialize)]
struct RawSkinCatalogRow {
    condition_id: Option<String>,
    condition_name: Option<String>,
}

fn load_skin_catalog_names(path: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Ok(mut rdr) = csv::Reader::from_path(path) {
        for r in rdr.deserialize::<RawSkinCatalogRow>().flatten() {
            if let (Some(cid), Some(cname)) = (r.condition_id, r.condition_name) {
                map.insert(cid, cname);
            }
        }
    }
    map
}

fn load_plants_kb_json(path: &Path) -> HashMap<String, PlantMonographRecord> {
    let mut map = HashMap::new();
    let Ok(raw) = fs::read_to_string(path) else {
        return map;
    };
    if let Ok(items) = serde_json::from_str::<Vec<PlantMonographRecord>>(&raw) {
        for item in items {
            let key = item.scientific_name.trim().to_ascii_lowercase();
            if !key.is_empty() {
                map.insert(key, item);
            }
        }
    }
    map
}

fn load_formulations_kb_json(path: &Path) -> Vec<FormulationRecord> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<FormulationRecord>>(&raw).unwrap_or_default()
}

#[derive(Debug, Deserialize)]
struct AurPlantMasterRow {
    plant_id: Option<String>,
    scientific_name: Option<String>,
    sanskrit_name: Option<String>,
    telugu_name: Option<String>,
    common_name: Option<String>,
    botanical_family: Option<String>,
    source_datasets: Option<String>,
    verification_status: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AurPropsRow {
    plant_id: Option<String>,
    entity_title: Option<String>,
    plant_part_context: Option<String>,
    rasa: Option<String>,
    guna: Option<String>,
    virya: Option<String>,
    vipaka: Option<String>,
    prabhava: Option<String>,
    dosha_summary: Option<String>,
    karma: Option<String>,
    conflict_details: Option<String>,
    source_dataset: Option<String>,
    source_reference: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AurPartsRow {
    plant_id: Option<String>,
    plant_part_standardized: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AurUsesRow {
    plant_id: Option<String>,
    plant_part_used: Option<String>,
    condition_or_use_standardized: Option<String>,
    dosage_or_usage_context: Option<String>,
    source_reference: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AurVernacularRow {
    plant_id: Option<String>,
    scientific_name_normalized: Option<String>,
    english: Option<String>,
    sanskrit: Option<String>,
    hindi: Option<String>,
    bengali: Option<String>,
    malayalam: Option<String>,
    tamil: Option<String>,
    kannada: Option<String>,
    telugu: Option<String>,
    gujarati: Option<String>,
    assamese: Option<String>,
    punjabi: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AurSafetyRow {
    safety_id: Option<String>,
    plant_id: Option<String>,
    entity_name: Option<String>,
    botanical_raw: Option<String>,
    severity: Option<String>,
    safety_category: Option<String>,
    improper_usage_and_risks: Option<String>,
    contraindications: Option<String>,
    drug_interactions: Option<String>,
    evidence_note: Option<String>,
    source_dataset: Option<String>,
    source_page: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AurMarkerRow {
    plant_id: Option<String>,
    entity_name: Option<String>,
    marker_or_drug: Option<String>,
    qa_flag: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AurConservationRow {
    plant_id: Option<String>,
    botanical_raw: Option<String>,
    status_category: Option<String>,
    status_detail: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AurBibRow {
    plant_id: Option<String>,
    matched_scientific_name: Option<String>,
    citation_text: Option<String>,
}

#[derive(Default)]
struct AurEnrichedExtras {
    safety_interactions: Vec<HerbSafetyInteraction>,
    vernacular_names: HashMap<String, VernacularNamesEntry>,
    chemical_markers: HashMap<String, Vec<String>>,
    conservation_statuses: HashMap<String, String>,
    literature_refs: HashMap<String, Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct AurFormulationRow {
    formulation_id: Option<String>,
    formulation_name: Option<String>,
    formulation_slug: Option<String>,
    formulation_type: Option<String>,
    classical_source_reference: Option<String>,
    preparation_method: Option<String>,
    dosage_and_anupana: Option<String>,
    traditional_indications: Option<String>,
    verification_status: Option<String>,
    source_reference: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AurFormIngRow {
    formulation_id: Option<String>,
    ingredient_name_original: Option<String>,
    botanical_name_resolved: Option<String>,
    plant_part_used: Option<String>,
    quantity_original: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AurTreatmentRow {
    treatment_id: Option<String>,
    treatment_name: Option<String>,
    sanskrit_iast: Option<String>,
    category: Option<String>,
    disease_condition: Option<String>,
    description_or_protocol: Option<String>,
    duration_or_schedule: Option<String>,
    associated_formulations: Option<String>,
    safety_or_qualification_note: Option<String>,
    evidence_note: Option<String>,
    verification_status: Option<String>,
    source_reference: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AurRefRow {
    plant_id: Option<String>,
    source_dataset: Option<String>,
    reference_type: Option<String>,
    url_or_doi: Option<String>,
}

fn push_unique_capped(vec: &mut Vec<String>, val: &str, cap: usize) {
    let t = val.trim();
    if !t.is_empty() && vec.len() < cap && !vec.iter().any(|x| x.eq_ignore_ascii_case(t)) {
        vec.push(t.to_string());
    }
}

fn load_aurvedha_datasets(
    dir: &Path,
    monographs: &mut HashMap<String, PlantMonographRecord>,
    supplemental: &mut HashMap<String, PlantMonographRecord>,
    existing_formulations: &[FormulationRecord],
) -> (
    HashMap<String, PlantMonographRecord>,
    Vec<FormulationRecord>,
    Vec<TreatmentMethodRecord>,
    usize,
    AurEnrichedExtras,
) {
    if !dir.is_dir() {
        return (
            HashMap::new(),
            Vec::new(),
            Vec::new(),
            0,
            AurEnrichedExtras::default(),
        );
    }

    let mut props_by_pid: HashMap<String, AyurvedicProperties> = HashMap::new();
    let mut karma_by_pid: HashMap<String, String> = HashMap::new();
    let mut prop_notes_by_pid: HashMap<String, Vec<String>> = HashMap::new();
    if let Ok(mut rdr) = csv::Reader::from_path(dir.join("ayurvedic_properties.csv")) {
        for r in rdr.deserialize::<AurPropsRow>().flatten() {
            let pid = r.plant_id.unwrap_or_default().trim().to_string();
            if pid.is_empty() {
                continue;
            }
            let part_ctx = r.plant_part_context.unwrap_or_default().trim().to_string();
            let title = r.entity_title.unwrap_or_default().trim().to_string();
            let rasa = r.rasa.unwrap_or_default().trim().to_string();
            let guna = r.guna.unwrap_or_default().trim().to_string();
            let virya = r.virya.unwrap_or_default().trim().to_string();
            let vipaka = r.vipaka.unwrap_or_default().trim().to_string();
            let prabhava = r.prabhava.unwrap_or_default().trim().to_string();
            let dosha_sum = r.dosha_summary.unwrap_or_default().trim().to_string();
            let k = r.karma.unwrap_or_default().trim().to_string();
            let conflict = r.conflict_details.unwrap_or_default().trim().to_string();
            let src_ds = r.source_dataset.unwrap_or_default().trim().to_string();
            let props = AyurvedicProperties {
                rasa: rasa.clone(),
                guna: guna.clone(),
                virya: virya.clone(),
                vipaka: vipaka.clone(),
                dosha_karma: dosha_sum.clone(),
            };
            if part_ctx.is_empty() {
                if let Some(existing) = props_by_pid.get_mut(&pid) {
                    if !guna.is_empty() && !existing.guna.to_ascii_lowercase().contains(&guna.to_ascii_lowercase()) {
                        if existing.guna.is_empty() {
                            existing.guna = guna.clone();
                        } else if src_ds.contains("kumar") {
                            existing.guna = format!("{guna} [Kumar 2017 / API] | also cited: {}", existing.guna);
                        } else {
                            existing.guna = format!("{} | {guna}", existing.guna);
                        }
                    }
                    if existing.rasa.is_empty() && !rasa.is_empty() {
                        existing.rasa = rasa.clone();
                    }
                    if existing.virya.is_empty() && !virya.is_empty() {
                        existing.virya = virya.clone();
                    }
                    if existing.vipaka.is_empty() && !vipaka.is_empty() {
                        existing.vipaka = vipaka.clone();
                    }
                    if existing.dosha_karma.is_empty() && !dosha_sum.is_empty() {
                        existing.dosha_karma = dosha_sum.clone();
                    }
                } else {
                    props_by_pid.insert(pid.clone(), props);
                }
            } else {
                let note = format!(
                    "Part '{part_ctx}' ({title}): Rasa={rasa}, Guna={guna}, Virya={virya}, Vipaka={vipaka}, Dosha={dosha_sum}"
                );
                push_unique_capped(prop_notes_by_pid.entry(pid.clone()).or_default(), &note, 8);
            }
            if !conflict.is_empty() {
                let c_note = format!("Part-specific conflict note: {conflict}");
                push_unique_capped(prop_notes_by_pid.entry(pid.clone()).or_default(), &c_note, 8);
            }
            if !prabhava.is_empty() {
                let p_note = format!("Verified Prabhava: {prabhava}");
                push_unique_capped(prop_notes_by_pid.entry(pid.clone()).or_default(), &p_note, 8);
            } else if src_ds.contains("amidha") {
                push_unique_capped(
                    prop_notes_by_pid.entry(pid.clone()).or_default(),
                    "Distinct verified Prabhava: Missing / Unverified in database (prabhava field blank)",
                    8,
                );
            }
            if !k.is_empty() {
                karma_by_pid.entry(pid).or_insert(k);
            }
            let _ = r.source_reference;
        }
    }

    let mut parts_by_pid: HashMap<String, Vec<String>> = HashMap::new();
    if let Ok(mut rdr) = csv::Reader::from_path(dir.join("plant_parts.csv")) {
        for r in rdr.deserialize::<AurPartsRow>().flatten() {
            let pid = r.plant_id.unwrap_or_default().trim().to_string();
            let part = r.plant_part_standardized.unwrap_or_default();
            if !pid.is_empty() {
                push_unique_capped(parts_by_pid.entry(pid).or_default(), &part, 8);
            }
        }
    }

    let mut uses_by_pid: HashMap<String, Vec<String>> = HashMap::new();
    let mut doses_by_pid: HashMap<String, String> = HashMap::new();
    if let Ok(mut rdr) = csv::Reader::from_path(dir.join("traditional_uses.csv")) {
        for r in rdr.deserialize::<AurUsesRow>().flatten() {
            let pid = r.plant_id.unwrap_or_default().trim().to_string();
            if pid.is_empty() {
                continue;
            }
            let cond = r.condition_or_use_standardized.unwrap_or_default();
            push_unique_capped(uses_by_pid.entry(pid.clone()).or_default(), &cond, 12);
            let part = r.plant_part_used.unwrap_or_default();
            if !part.is_empty() {
                push_unique_capped(parts_by_pid.entry(pid.clone()).or_default(), &part, 8);
            }
            let dose = r.dosage_or_usage_context.unwrap_or_default().trim().to_string();
            if !dose.is_empty() {
                doses_by_pid.entry(pid).or_insert(dose);
            }
            let _ = r.source_reference;
        }
    }

    let mut ref_count = 0usize;
    let mut refs_by_pid: HashMap<String, Vec<String>> = HashMap::new();
    if let Ok(mut rdr) = csv::Reader::from_path(dir.join("plant_source_references.csv")) {
        for r in rdr.deserialize::<AurRefRow>().flatten() {
            ref_count += 1;
            let pid = r.plant_id.unwrap_or_default().trim().to_string();
            if pid.is_empty() {
                continue;
            }
            let url = r.url_or_doi.unwrap_or_default().trim().to_string();
            let ds = r.source_dataset.unwrap_or_default().trim().to_string();
            let label = if !url.is_empty() {
                url
            } else if !ds.is_empty() {
                ds
            } else {
                r.reference_type.unwrap_or_default()
            };
            push_unique_capped(refs_by_pid.entry(pid).or_default(), &label, 4);
        }
    }

    let mut pid_to_key: HashMap<String, String> = HashMap::new();
    let mut aur_plants = HashMap::new();
    if let Ok(mut rdr) = csv::Reader::from_path(dir.join("medicinal_plant_master.csv")) {
        for r in rdr.deserialize::<AurPlantMasterRow>().flatten() {
            let pid = r.plant_id.unwrap_or_default().trim().to_string();
            let sci = r.scientific_name.unwrap_or_default().trim().to_string();
            if sci.is_empty() || pid.is_empty() {
                continue;
            }
            let key = sci.to_ascii_lowercase();
            pid_to_key.insert(pid.clone(), key.clone());
            let parts = parts_by_pid.get(&pid).cloned().unwrap_or_default();
            let uses_list = uses_by_pid.get(&pid).cloned().unwrap_or_default();
            let karma = karma_by_pid.get(&pid).cloned().unwrap_or_default();
            let mut trad_uses = if uses_list.is_empty() {
                karma.clone()
            } else {
                uses_list.join("; ")
            };
            if trad_uses.is_empty() {
                trad_uses = format!(
                    "Listed in AURVEDHA medicinal plant database (sources: {}).",
                    r.source_datasets.as_deref().unwrap_or("IMPPAT/AYUSH")
                );
            }
            let props = props_by_pid.get(&pid).cloned().unwrap_or_default();
            let sanskrit = r.sanskrit_name.unwrap_or_default().trim().to_string();
            let telugu = r.telugu_name.unwrap_or_default().trim().to_string();
            let common = r.common_name.unwrap_or_default().trim().to_string();
            let ref_list = refs_by_pid.get(&pid).cloned().unwrap_or_default();
            let mut src_details = if ref_list.is_empty() {
                format!(
                    "AURVEDHA Database ({}; {})",
                    pid,
                    r.source_datasets.unwrap_or_default()
                )
            } else {
                format!("AURVEDHA Database ({pid}): {}", ref_list.join("; "))
            };
            if let Some(pnotes) = prop_notes_by_pid.get(&pid) {
                src_details.push_str(&format!(" | {}", pnotes.join(" | ")));
            }
            let dosage_info = doses_by_pid.get(&pid).cloned().unwrap_or_default();

            // Enrich missing fields in curated monographs without altering verification_status or existing curated entries.
            for target_map in [&mut *monographs, &mut *supplemental] {
                if let Some(cur) = target_map.get_mut(&key) {
                    if cur.plant_parts_used.is_empty() && !parts.is_empty() {
                        cur.plant_parts_used = parts.clone();
                    }
                    if cur.ayurvedic_properties.rasa.is_empty() && !props.rasa.is_empty() {
                        cur.ayurvedic_properties = props.clone();
                    }
                    if cur.telugu_name.is_empty() && !telugu.is_empty() {
                        cur.telugu_name = telugu.clone();
                    }
                    if cur.sanskrit_name.is_empty() && !sanskrit.is_empty() {
                        cur.sanskrit_name = sanskrit.clone();
                    }
                    if cur.dosage_information.is_empty() && !dosage_info.is_empty() {
                        cur.dosage_information = dosage_info.clone();
                    }
                }
            }

            aur_plants.insert(
                key,
                PlantMonographRecord {
                    plant_id: pid,
                    common_name: if common.is_empty() { sci.clone() } else { common },
                    scientific_name: sci,
                    ayurvedic_name: sanskrit.clone(),
                    telugu_name: telugu,
                    sanskrit_name: sanskrit,
                    botanical_family: r.botanical_family.unwrap_or_default().trim().to_string(),
                    plant_parts_used: parts,
                    associated_symptoms: uses_list,
                    traditional_uses: trad_uses,
                    skin_applications: String::new(),
                    preparation_methods: String::new(),
                    administration_route: String::new(),
                    contraindications: "Traditional database entry; confirm safety, pregnancy/lactation risk, and medication interactions with a qualified clinician.".into(),
                    side_effects: String::new(),
                    drug_interactions: String::new(),
                    safety_warnings: "Historical/pharmacopoeial dataset reference only; not a proven medical cure.".into(),
                    dosage_information: dosage_info,
                    source_details: src_details,
                    verification_status: r.verification_status.unwrap_or_else(|| "aurvedha_verified".into()),
                    leaf_morphology: LeafMorphologyRecord::default(),
                    ayurvedic_properties: props,
                },
            );
        }
    }

    let mut ing_names_by_fid: HashMap<String, Vec<String>> = HashMap::new();
    let mut ing_sci_by_fid: HashMap<String, Vec<String>> = HashMap::new();
    let mut ing_parts_by_fid: HashMap<String, Vec<String>> = HashMap::new();
    if let Ok(mut rdr) = csv::Reader::from_path(dir.join("formulation_ingredients.csv")) {
        for r in rdr.deserialize::<AurFormIngRow>().flatten() {
            let fid = r.formulation_id.unwrap_or_default().trim().to_string();
            if fid.is_empty() {
                continue;
            }
            let ing = r.ingredient_name_original.unwrap_or_default();
            let qty = r.quantity_original.unwrap_or_default().trim().to_string();
            let ing_disp = if qty.is_empty() || ing.contains(&qty) {
                ing
            } else {
                format!("{ing} ({qty})")
            };
            push_unique_capped(ing_names_by_fid.entry(fid.clone()).or_default(), &ing_disp, 16);
            let sci = r.botanical_name_resolved.unwrap_or_default();
            push_unique_capped(ing_sci_by_fid.entry(fid.clone()).or_default(), &sci, 16);
            let part = r.plant_part_used.unwrap_or_default();
            push_unique_capped(ing_parts_by_fid.entry(fid).or_default(), &part, 8);
        }
    }

    let existing_names: HashSet<String> = existing_formulations
        .iter()
        .map(|f| f.formulation_name.trim().to_ascii_lowercase())
        .collect();
    let mut aur_formulations = Vec::new();
    if let Ok(mut rdr) = csv::Reader::from_path(dir.join("classical_formulations.csv")) {
        for r in rdr.deserialize::<AurFormulationRow>().flatten() {
            let fid = r.formulation_id.unwrap_or_default().trim().to_string();
            let fname = r.formulation_name.unwrap_or_default().trim().to_string();
            if fid.is_empty() || fname.is_empty() || existing_names.contains(&fname.to_ascii_lowercase()) {
                continue;
            }
            let dosage = r.dosage_and_anupana.unwrap_or_default().trim().to_string();
            let src_ref = r.source_reference.unwrap_or_default().trim().to_string();
            let class_ref = r.classical_source_reference.unwrap_or_default().trim().to_string();
            let mut refs = Vec::new();
            if !class_ref.is_empty() {
                refs.push(class_ref);
            }
            if !src_ref.is_empty() {
                refs.push(src_ref);
            }
            if refs.is_empty() {
                refs.push("AURVEDHA Classical Formulations Database".into());
            }
            let verif = r.verification_status.unwrap_or_default();
            let established = !dosage.is_empty() && verif.contains("VERIFIED");
            let cat_str = r.formulation_type.unwrap_or_else(|| "Classical".into()).trim().to_string();
            let ing_names = ing_names_by_fid.remove(&fid).unwrap_or_default();
            let ing_sci = ing_sci_by_fid.remove(&fid).unwrap_or_default();
            let ing_parts = ing_parts_by_fid.remove(&fid).unwrap_or_default();
            let ing_blob = format!("{} {} {}", fname, cat_str, ing_names.join(" ")).to_ascii_lowercase();
            let is_mineral_or_toxic = [
                "bhasma", "pishti", "parpati", "lauha", "sindoora", "kupipakwa",
                "rasa", "calotropis", "arka", "orpiment", "realgar", "parada", "gandhaka",
            ]
            .iter()
            .any(|k| ing_blob.contains(k));
            let cat_low = cat_str.to_ascii_lowercase();
            let precaution_note = if is_mineral_or_toxic {
                "Mineral / herbo-mineral classical preparation: verify purified ingredients and heavy-metal safety testing; consult a qualified Ayurvedic physician before use.".into()
            } else if cat_low.contains("arishta") || cat_low.contains("asava") {
                "Fermented herbal preparation (contains self-generated alcohol); avoid unmonitored use in pregnancy, children, or alcohol-sensitive conditions, and consult a physician if taking regular medicines.".into()
            } else {
                "Classical herbal formulation reference; consult a qualified practitioner before use if pregnant, breastfeeding, or taking regular medications.".into()
            };
            aur_formulations.push(FormulationRecord {
                formulation_id: fid.clone(),
                formulation_name: fname,
                category: cat_str,
                classification: "classical_ayurvedic_reference".into(),
                ingredients: ing_names,
                ingredient_scientific_names: ing_sci,
                plant_parts_used: ing_parts,
                traditional_preparation_method: r.preparation_method.unwrap_or_default().trim().to_string(),
                traditional_indication: r.traditional_indications.unwrap_or_default().trim().to_string(),
                administration_route: "Traditional Ayurvedic clinical reference — consult practitioner".into(),
                relevant_skin_conditions: Vec::new(),
                contraindications_and_precautions: precaution_note,
                reference_dosage: dosage,
                intended_population: "General classical formulary reference only".into(),
                dosage_established: established,
                source_references: refs,
                search_aliases: {
                    let raw_slug = r
                        .formulation_slug
                        .unwrap_or_default()
                        .trim()
                        .to_ascii_lowercase();
                    let mut aliases = Vec::new();
                    if !raw_slug.is_empty() {
                        aliases.push(raw_slug.clone());
                        for part in raw_slug.split(['-', '_', ' ']) {
                            if part.len() >= 7
                                && (part.ends_with("arishta")
                                    || part.ends_with("arista")
                                    || part.ends_with("asava")
                                    || part.ends_with("churna")
                                    || part.ends_with("curna")
                                    || part.ends_with("kwatha")
                                    || part.ends_with("kvatha")
                                    || part.ends_with("ghrita")
                                    || part.ends_with("ghrta")
                                    || part.ends_with("taila")
                                    || part.ends_with("guggulu")
                                    || part.ends_with("avaleha")
                                    || part.ends_with("bhasma")
                                    || part.ends_with("rasayana"))
                            {
                                aliases.push(part.to_string());
                            }
                        }
                    }
                    aliases
                },
            });
        }
    }

    let mut treatment_methods = Vec::new();
    if let Ok(mut rdr) = csv::Reader::from_path(dir.join("treatment_methods.csv")) {
        for r in rdr.deserialize::<AurTreatmentRow>().flatten() {
            let tid = r.treatment_id.unwrap_or_default().trim().to_string();
            let tname = r.treatment_name.unwrap_or_default().trim().to_string();
            if tid.is_empty() || tname.is_empty() {
                continue;
            }
            treatment_methods.push(TreatmentMethodRecord {
                treatment_id: tid,
                treatment_name: tname,
                sanskrit_iast: r.sanskrit_iast.unwrap_or_default().trim().to_string(),
                category: r.category.unwrap_or_default().trim().to_string(),
                disease_condition: r.disease_condition.unwrap_or_default().trim().to_string(),
                description_or_protocol: r.description_or_protocol.unwrap_or_default().trim().to_string(),
                duration_or_schedule: r.duration_or_schedule.unwrap_or_default().trim().to_string(),
                associated_formulations: r.associated_formulations.unwrap_or_default().trim().to_string(),
                safety_or_qualification_note: r.safety_or_qualification_note.unwrap_or_default().trim().to_string(),
                evidence_note: r.evidence_note.unwrap_or_default().trim().to_string(),
                verification_status: r.verification_status.unwrap_or_default().trim().to_string(),
                source_reference: r.source_reference.unwrap_or_default().trim().to_string(),
            });
        }
    }

    let mut enriched = AurEnrichedExtras::default();

    // Enrich Telugu/Sanskrit/Common + multi-script Indian names from vernacular_names_multilingual.csv (394 rows)
    if let Ok(mut rdr) = csv::Reader::from_path(dir.join("vernacular_names_multilingual.csv")) {
        for r in rdr.deserialize::<AurVernacularRow>().flatten() {
            let pid = r.plant_id.unwrap_or_default().trim().to_string();
            let sci_norm = r.scientific_name_normalized.unwrap_or_default().trim().to_string();
            let key = pid_to_key
                .get(&pid)
                .cloned()
                .unwrap_or_else(|| sci_norm.to_ascii_lowercase());
            if key.is_empty() {
                continue;
            }
            let tel = r.telugu.unwrap_or_default().trim().to_string();
            let san = r.sanskrit.unwrap_or_default().trim().to_string();
            let eng = r.english.unwrap_or_default().trim().to_string();
            enriched.vernacular_names.insert(
                key.clone(),
                VernacularNamesEntry {
                    plant_id: pid.clone(),
                    scientific_name: if sci_norm.is_empty() { key.clone() } else { sci_norm },
                    english: eng.clone(),
                    sanskrit: san.clone(),
                    hindi: r.hindi.unwrap_or_default().trim().to_string(),
                    bengali: r.bengali.unwrap_or_default().trim().to_string(),
                    malayalam: r.malayalam.unwrap_or_default().trim().to_string(),
                    tamil: r.tamil.unwrap_or_default().trim().to_string(),
                    kannada: r.kannada.unwrap_or_default().trim().to_string(),
                    telugu: tel.clone(),
                    gujarati: r.gujarati.unwrap_or_default().trim().to_string(),
                    assamese: r.assamese.unwrap_or_default().trim().to_string(),
                    punjabi: r.punjabi.unwrap_or_default().trim().to_string(),
                },
            );
            for map in [&mut *monographs, &mut *supplemental, &mut aur_plants] {
                if let Some(rec) = map.get_mut(&key) {
                    if rec.telugu_name.is_empty() && !tel.is_empty() {
                        rec.telugu_name = tel.clone();
                    }
                    if rec.sanskrit_name.is_empty() && !san.is_empty() {
                        rec.sanskrit_name = san.clone();
                    }
                    if rec.ayurvedic_name.is_empty() && !san.is_empty() {
                        rec.ayurvedic_name = san.clone();
                    }
                    if (rec.common_name.is_empty() || rec.common_name.eq_ignore_ascii_case(&rec.scientific_name))
                        && !eng.is_empty()
                    {
                        rec.common_name = eng.clone();
                    }
                }
            }
        }
    }

    // Enrich phytochemical standardization markers from chemical_standardization_markers.csv
    let mut markers_by_key: HashMap<String, Vec<String>> = HashMap::new();
    if let Ok(mut rdr) = csv::Reader::from_path(dir.join("chemical_standardization_markers.csv")) {
        for r in rdr.deserialize::<AurMarkerRow>().flatten() {
            let pid = r.plant_id.unwrap_or_default().trim().to_string();
            let ent = r.entity_name.unwrap_or_default().trim().to_string();
            let mk = r.marker_or_drug.unwrap_or_default().trim().to_string();
            let qa = r.qa_flag.unwrap_or_default().trim().to_string();
            if mk.is_empty() {
                continue;
            }
            let entry_txt = if qa.is_empty() {
                mk
            } else {
                format!("{mk} [QA_FLAG: {qa}]")
            };
            if let Some(key) = pid_to_key.get(&pid) {
                push_unique_capped(markers_by_key.entry(key.clone()).or_default(), &entry_txt, 8);
            }
            if !ent.is_empty() {
                let mut ent_low = ent.to_ascii_lowercase();
                if ent_low == "bacopa monniera" {
                    ent_low = "bacopa monnieri".to_string();
                }
                push_unique_capped(markers_by_key.entry(ent_low).or_default(), &entry_txt, 8);
            }
        }
    }
    for (key, mks) in markers_by_key {
        enriched.chemical_markers.insert(key.clone(), mks.clone());
        if let Some(rec) = aur_plants.get_mut(&key) {
            rec.source_details
                .push_str(&format!(" | Chemical markers: {}", mks.join(", ")));
        }
    }

    // Conservation & trade status from conservation_and_trade_status.csv
    if let Ok(mut rdr) = csv::Reader::from_path(dir.join("conservation_and_trade_status.csv")) {
        for r in rdr.deserialize::<AurConservationRow>().flatten() {
            let pid = r.plant_id.unwrap_or_default().trim().to_string();
            let raw_bot = r.botanical_raw.unwrap_or_default().trim().to_ascii_lowercase();
            let cat = r.status_category.unwrap_or_default().trim().to_string();
            let det = r.status_detail.unwrap_or_default().trim().to_string();
            let label = if !cat.is_empty() && !det.is_empty() {
                format!("{cat}: {det}")
            } else if !det.is_empty() {
                det
            } else {
                cat
            };
            if label.is_empty() {
                continue;
            }
            if !raw_bot.is_empty() {
                enriched.conservation_statuses.entry(raw_bot).or_insert_with(|| label.clone());
            }
            if let Some(pid_key) = pid_to_key.get(&pid) {
                enriched.conservation_statuses.entry(pid_key.clone()).or_insert(label);
            }
        }
    }

    // Cited literature bibliography from literature_bibliography.csv
    if let Ok(mut rdr) = csv::Reader::from_path(dir.join("literature_bibliography.csv")) {
        for r in rdr.deserialize::<AurBibRow>().flatten() {
            let pid = r.plant_id.unwrap_or_default().trim().to_string();
            let key = pid_to_key.get(&pid).cloned().unwrap_or_else(|| {
                r.matched_scientific_name
                    .unwrap_or_default()
                    .trim()
                    .to_ascii_lowercase()
            });
            let cit = r.citation_text.unwrap_or_default();
            if !key.is_empty() && !cit.trim().is_empty() {
                push_unique_capped(
                    enriched.literature_refs.entry(key).or_default(),
                    &cit,
                    8,
                );
            }
        }
    }

    // Enrich peer-reviewed contraindications, drug interactions & safety overrides from herb_safety_interactions.csv
    if let Ok(mut rdr) = csv::Reader::from_path(dir.join("herb_safety_interactions.csv")) {
        for r in rdr.deserialize::<AurSafetyRow>().flatten() {
            let sid = r.safety_id.unwrap_or_default().trim().to_string();
            let pid = r.plant_id.unwrap_or_default().trim().to_string();
            let ent = r.entity_name.unwrap_or_default().trim().to_string();
            let raw_b = r.botanical_raw.unwrap_or_default().trim().to_string();
            let sev = r.severity.unwrap_or_default().trim().to_string();
            let scat = r.safety_category.unwrap_or_default().trim().to_string();
            let risks = r.improper_usage_and_risks.unwrap_or_default().trim().to_string();
            let contra = r.contraindications.unwrap_or_default().trim().to_string();
            let inter = r.drug_interactions.unwrap_or_default().trim().to_string();
            let ev_note = r.evidence_note.unwrap_or_default().trim().to_string();
            let src = r.source_dataset.unwrap_or_default().trim().to_string();
            let pg = r.source_page.unwrap_or_default().trim().to_string();

            enriched.safety_interactions.push(HerbSafetyInteraction {
                safety_id: sid,
                plant_id: pid.clone(),
                entity_name: ent,
                botanical_raw: raw_b,
                severity: sev.clone(),
                safety_category: scat,
                improper_usage_and_risks: risks.clone(),
                contraindications: contra.clone(),
                drug_interactions: inter.clone(),
                evidence_note: ev_note,
                source_dataset: src.clone(),
                source_page: pg.clone(),
            });

            let Some(key) = pid_to_key.get(&pid) else {
                continue;
            };
            let cite = if !src.is_empty() {
                format!("{src} ({pg})")
            } else {
                String::new()
            };
            for map in [&mut *monographs, &mut *supplemental, &mut aur_plants] {
                if let Some(rec) = map.get_mut(key) {
                    if !contra.is_empty() && !rec.contraindications.contains(&contra) {
                        if rec.contraindications.starts_with("Traditional database entry")
                            || rec.contraindications.is_empty()
                        {
                            rec.contraindications = contra.clone();
                        } else {
                            rec.contraindications = format!("{} | {contra}", rec.contraindications);
                        }
                    }
                    if !inter.is_empty() && !rec.drug_interactions.contains(&inter) {
                        if rec.drug_interactions.is_empty() {
                            rec.drug_interactions = inter.clone();
                        } else {
                            rec.drug_interactions = format!("{} | {inter}", rec.drug_interactions);
                        }
                    }
                    if !risks.is_empty() && !rec.safety_warnings.contains(&risks) {
                        rec.safety_warnings = format!(
                            "[{sev}] {risks}{}{}",
                            if cite.is_empty() { "" } else { " — " },
                            cite
                        );
                    }
                }
            }
        }
    }

    (aur_plants, aur_formulations, treatment_methods, ref_count, enriched)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn workspace_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf()
    }

    #[test]
    fn test_drug_rash_ayurvedic_concept_and_plant_suppression() {
        let concept = lookup_ayurvedic_skin_concept("COND_DRUG_RASH").expect("drug rash concept");
        assert!(!concept.self_treatment_appropriate);
        assert!(concept.ayurvedic_concept.contains("Rakta"));
        assert!(concept
            .botanical_guidance_note
            .to_ascii_lowercase()
            .contains("paste"));

        let cfg = AppConfig::from_root(&workspace_root());
        let kb = KnowledgeBase::load(&cfg);
        let res = kb.map_plants_and_symptoms(&[], &[], &["COND_DRUG_RASH".into()], &[], &[], 5);
        assert!(
            res.matched_species.is_empty(),
            "Drug Rash must NOT auto-recommend unrelated catalog/wild-flora plants: {:?}",
            res.matched_species
                .iter()
                .map(|s| &s.scientific_name)
                .collect::<Vec<_>>()
        );
        assert!(res
            .safety_notices
            .iter()
            .any(|n| n.contains("Drug-induced eruptions can progress rapidly")));
    }

    #[test]
    fn test_acne_curated_monograph_mapping() {
        let concept = lookup_ayurvedic_skin_concept("COND_ACNE").expect("acne concept");
        assert!(concept.self_treatment_appropriate);
        assert!(concept.ayurvedic_concept.contains("Mukhadushika"));

        let cfg = AppConfig::from_root(&workspace_root());
        let kb = KnowledgeBase::load(&cfg);
        let res = kb.map_plants_and_symptoms(&[], &[], &["COND_ACNE".into()], &[], &[], 5);
        assert!(!res.matched_species.is_empty());
        for sp in &res.matched_species {
            assert!(
                !sp.medicinal_uses
                    .to_ascii_lowercase()
                    .contains("wild flora"),
                "Skin recommendations must not pull uncurated wild flora: {} -> {}",
                sp.scientific_name,
                sp.medicinal_uses
            );
            assert!(
                kb.lookup_monograph(&sp.scientific_name).is_some(),
                "Curated Acne mapping should come from plants_kb.json: {}",
                sp.scientific_name
            );
        }
    }

    #[test]
    fn test_skin_condition_specificity_and_missing_kb_honesty() {
        let cfg = AppConfig::from_root(&workspace_root());
        let kb = KnowledgeBase::load(&cfg);

        // 1. Fungal Tinea -> must NOT recommend Aloe vera (soothing/eczema) or generic plants
        let fungal =
            kb.map_plants_and_symptoms(&[], &[], &["COND_FUNGAL_TINEA".into()], &[], &[], 5);
        let fungal_names: Vec<&str> = fungal
            .matched_species
            .iter()
            .map(|s| s.scientific_name.as_str())
            .collect();
        assert!(
            fungal_names.contains(&"Azadirachta indica"),
            "Tinea should include Azadirachta indica: {fungal_names:?}"
        );
        assert!(
            !fungal_names.contains(&"Aloe vera"),
            "Tinea must not automatically suggest Aloe vera: {fungal_names:?}"
        );

        // 2. Eczema / Atopic Dermatitis -> Aloe vera & Centella asiatica, not Cinnamomum camphora
        let eczema = kb.map_plants_and_symptoms(
            &[],
            &[],
            &["COND_ECZEMA_ATOPIC_DERMATITIS".into()],
            &[],
            &[],
            5,
        );
        let eczema_names: Vec<&str> = eczema
            .matched_species
            .iter()
            .map(|s| s.scientific_name.as_str())
            .collect();
        assert!(
            eczema_names.contains(&"Aloe vera"),
            "Eczema should include Aloe vera: {eczema_names:?}"
        );
        assert!(
            !eczema_names.contains(&"Cinnamomum camphora"),
            "Eczema must not suggest camphor insect-bite balm: {eczema_names:?}"
        );

        // 3. Vitiligo -> no local verified plants match -> returns empty without forcing random herbs
        let vit = kb.map_plants_and_symptoms(&[], &[], &["COND_VITILIGO".into()], &[], &[], 5);
        assert!(
            vit.matched_species.is_empty(),
            "Vitiligo should not force unrelated catalog plants: {:?}",
            vit.matched_species
                .iter()
                .map(|s| &s.scientific_name)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn test_aurvedha_real_ayurvedic_datasets_integrated() {
        let cfg = AppConfig::from_root(&workspace_root());
        let kb = KnowledgeBase::load(&cfg);

        assert!(
            kb.aurvedha_plants.len() > 4000,
            "Expected >4000 AURVEDHA plants, got {}",
            kb.aurvedha_plants.len()
        );
        assert!(
            kb.formulations.len() > 700,
            "Expected >700 merged classical formulations, got {}",
            kb.formulations.len()
        );
        assert!(
            kb.treatment_methods.len() >= 90,
            "Expected >=90 treatment methods, got {}",
            kb.treatment_methods.len()
        );
        assert!(
            kb.aurvedha_reference_count > 10_000,
            "Expected >10000 source references, got {}",
            kb.aurvedha_reference_count
        );

        // Telugu name resolution from AURVEDHA master CSV
        let pen = kb
            .lookup_monograph("Pennerugadda")
            .expect("Expected Telugu name Pennerugadda to resolve");
        assert_eq!(pen.scientific_name, "Withania somnifera");

        // Classical formulation search across merged 721 formulations + ingredients
        let abh = kb.search_knowledge("Abhayarishta", 5);
        assert!(
            abh.matched_formulations
                .iter()
                .any(|f| f.formulation_name.eq_ignore_ascii_case("ABHAYARISTA")
                    && f.ingredient_scientific_names
                        .iter()
                        .any(|s| s == "Terminalia chebula")),
            "Expected Abhayarista with Terminalia chebula ingredient"
        );

        // Treatment methods search
        let kwa = kb.search_knowledge("Kwatha", 5);
        assert!(
            !kwa.matched_treatment_methods.is_empty(),
            "Expected CCRAS treatment methods matching Kwatha"
        );

        // 6-PDF enrichment checks: vernacular Telugu enrichment + herb safety interactions
        let abel = kb
            .aurvedha_plants
            .get("abelmoschus moschatus")
            .expect("Expected Abelmoschus moschatus in AURVEDHA");
        assert!(
            abel.telugu_name.to_ascii_lowercase().contains("kasturi"),
            "Expected vernacular_names_multilingual Telugu enrichment, got '{}'",
            abel.telugu_name
        );
        let stry = kb
            .aurvedha_plants
            .get("strychnos nux-vomica")
            .expect("Expected Strychnos nux-vomica in AURVEDHA");
        assert!(
            stry.safety_warnings.to_ascii_lowercase().contains("strychnine"),
            "Expected herb_safety_interactions safety alert, got '{}'",
            stry.safety_warnings
        );
    }
}
