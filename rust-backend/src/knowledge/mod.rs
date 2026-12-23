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
    pub traditional_uses: String,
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

pub struct KnowledgeBase {
    pub species: Vec<SpeciesRecord>,
    pub monographs: HashMap<String, PlantMonographRecord>,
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
        let monographs =
            load_plants_kb_json(&cfg.project_root.join("ayurvedic_kb").join("plants_kb.json"));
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
            leaf_index,
            unique_leaf_count,
            symptoms,
            symptom_catalog,
            skin_condition_names,
            sample_test_dir: cfg.plant_dataset_dir.join("images").join("test"),
        }
    }

    pub fn lookup_monograph(&self, scientific_name: &str) -> Option<&PlantMonographRecord> {
        let key = scientific_name.trim().to_ascii_lowercase();
        if key.is_empty() {
            return None;
        }
        self.monographs.get(&key)
    }

    pub fn lookup_species(&self, query: &str) -> Vec<SpeciesRecord> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        self.species
            .iter()
            .filter(|sp| {
                let hay = format!(
                    "{} {} {} {} {} {}",
                    sp.scientific_name,
                    sp.common_name,
                    sp.class_label,
                    sp.botanical_family,
                    sp.leaf_shape,
                    sp.medicinal_uses
                )
                .to_ascii_lowercase();
                hay.contains(&q)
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

        for pname in plant_names {
            if pname.trim().is_empty() {
                continue;
            }
            for sp in self.lookup_species(pname) {
                if !seen_sci.insert(sp.scientific_name.clone()) {
                    continue;
                }
                matched_species.push(to_mapped_entry(
                    &sp,
                    vec![format!("identified_plant:{pname}")],
                ));
            }
        }

        if !search_terms.is_empty() && !self.species.is_empty() {
            let mut scored: Vec<(usize, &SpeciesRecord, Vec<String>)> = Vec::new();
            for sp in &self.species {
                if seen_sci.contains(&sp.scientific_name) {
                    continue;
                }
                let uses_low =
                    format!("{} {}", sp.medicinal_uses, sp.health_conditions).to_ascii_lowercase();
                let hits: Vec<String> = search_terms
                    .iter()
                    .filter(|term| uses_low.contains(term.as_str()))
                    .cloned()
                    .collect();
                if !hits.is_empty() {
                    let bonus = if uses_low.contains("wild flora") {
                        0
                    } else {
                        1
                    };
                    scored.push((hits.len() * 2 + bonus, sp, hits));
                }
            }
            scored.sort_by(|a, b| b.0.cmp(&a.0));
            let remaining = limit.saturating_sub(matched_species.len()).max(1);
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
        "itching" | "itch" | "pruritus" | "rash" | "redness" | "erythema" | "hives" => {
            &["skin", "soothing", "anti-inflammatory", "dermatitis"]
        }
        "swelling" | "inflammation" | "pain" | "ache" => &["anti-inflammatory", "analgesic"],
        "dry" | "dryness" | "scaling" | "flaking" | "peeling" => &["skin", "soothing"],
        "blister" | "blisters" | "wound" | "cut" | "burn" => {
            &["wound", "antimicrobial", "soothing"]
        }
        "cough" | "cold" | "wheezing" | "breathlessness" | "phlegm" => {
            &["respiratory", "cough", "expectorant"]
        }
        "fever" | "chills" => &["fever", "antipyretic"],
        "nausea" | "bloating" | "indigestion" | "stomach" | "diarrhea" => &["digestive", "stomach"],
        "fungal" | "ringworm" => &["antifungal", "skin"],
        _ => &[],
    }
}

fn skin_condition_keywords(cid: &str) -> &'static [&'static str] {
    match cid {
        "COND_ACNE" => &["acne", "antibacterial", "antimicrobial", "skin"],
        "COND_CONTACT_DERMATITIS" => &[
            "dermatitis",
            "rash",
            "soothing",
            "anti-inflammatory",
            "skin",
        ],
        "COND_DRUG_RASH" => &["rash", "skin"],
        "COND_ECZEMA_ATOPIC_DERMATITIS" => {
            &["eczema", "skin", "soothing", "anti-inflammatory", "itch"]
        }
        "COND_FOLLICULITIS" => &["antibacterial", "antimicrobial", "skin"],
        "COND_FUNGAL_TINEA" => &["antifungal", "fungal", "ringworm", "skin"],
        "COND_HERPES" => &["antiviral", "herpes", "soothing"],
        "COND_IMPETIGO_BACTERIAL" => &["antibacterial", "antimicrobial", "wound"],
        "COND_INSECT_BITE" => &["bite", "soothing", "anti-inflammatory", "itching"],
        "COND_PSORIASIS" => &["psoriasis", "skin", "anti-inflammatory"],
        "COND_URTICARIA" => &["urticaria", "itching", "soothing", "anti-inflammatory"],
        "COND_VITILIGO" => &["vitiligo", "leucoderma", "skin"],
        _ => &["skin"],
    }
}

fn high_risk_skin_warning(cid: &str) -> Option<&'static str> {
    match cid {
        "COND_DRUG_RASH" => Some("Drug-induced eruptions can progress rapidly; review recent medications promptly with a physician."),
        "COND_HERPES" => Some("Suspected herpes simplex/zoster vesicles require timely medical evaluation; avoid unverified topical pastes on open blisters."),
        "COND_IMPETIGO_BACTERIAL" => Some("Suspected bacterial skin infection (impetigo) may require prescription antimicrobial therapy; avoid applying unsterile plant pastes to weeping lesions."),
        _ => None,
    }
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
