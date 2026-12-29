//! A6 - Symptom-Plant Mapping Agent querying real botanical & clinical catalogs with safety checks.

use serde::{Deserialize, Serialize};

use crate::agents::a1::is_first_aid_burn_or_injury;
use crate::agents::a4::A4Result;
use crate::agents::a5::A5Result;
use crate::knowledge::{
    lookup_ayurvedic_skin_concept, skin_condition_keywords, AyurvedicProperties,
    AyurvedicSkinConcept, DosageReferenceEntry, FormulationRecord, KnowledgeBase,
    MappedSpeciesEntry,
};
use crate::logging::ExecutionTracker;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SafetyValidationReport {
    #[serde(default)]
    pub age_restrictions: Vec<String>,
    #[serde(default)]
    pub pregnancy_and_lactation: Vec<String>,
    #[serde(default)]
    pub known_allergies: Vec<String>,
    #[serde(default)]
    pub medication_interactions: Vec<String>,
    #[serde(default)]
    pub contraindications: Vec<String>,
    #[serde(default)]
    pub plant_toxicity_alerts: Vec<String>,
    #[serde(default)]
    pub administration_route_guidance: Vec<String>,
    #[serde(default)]
    pub skin_irritation_risk: Vec<String>,
    #[serde(default)]
    pub condition_specific_risks: Vec<String>,
    #[serde(default)]
    pub patient_context_flags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DiseaseMappingChain {
    pub condition_id: String,
    pub condition_name: String,
    pub ayurvedic_concept: String,
    #[serde(default)]
    pub symptoms: Vec<String>,
    #[serde(default)]
    pub relevant_plants: Vec<String>,
    #[serde(default)]
    pub relevant_formulations: Vec<String>,
    pub traditional_uses_summary: String,
    pub research_evidence_note: String,
    pub safety_checks_passed: bool,
    pub suitability_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AlternativePlantComparison {
    pub scientific_name: String,
    #[serde(default)]
    pub common_name: Option<String>,
    #[serde(default)]
    pub ayurvedic_name: Option<String>,
    pub why_relevant: String,
    #[serde(default)]
    pub traditional_preparation: Option<String>,
    pub safety_comparison: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlantEvaluationVerdict {
    pub primary_plant: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_condition: Option<String>,
    pub suitability_status: String,
    pub rationale: String,
    #[serde(default)]
    pub alternative_candidates: Vec<AlternativePlantComparison>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerPlantMappingEntry {
    pub plant_index: usize,
    pub region_label: Option<String>,
    pub scientific_name: Option<String>,
    pub common_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub botanical_family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ayurvedic_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub telugu_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sanskrit_name: Option<String>,
    #[serde(default)]
    pub is_primary_plant: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plant_parts_used: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub associated_symptoms: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf_morphology: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition_relevance: Option<String>,
    pub confidence_score: Option<f32>,
    pub is_uncertain: bool,
    pub traditional_uses: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin_applications: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preparation_methods: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub administration_route: Option<String>,
    pub evidence_status: String,
    pub source_details: String,
    pub contraindications: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_effects: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drug_interactions: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dosage_information: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consistency_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ayurvedic_properties: Option<AyurvedicProperties>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suitability_status: Option<String>,
    pub precautions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A6Output {
    pub agent: String,
    pub execution_mode: String,
    pub is_placeholder: bool,
    pub queried_plants: Vec<String>,
    pub queried_symptoms: Vec<String>,
    pub queried_skin_conditions: Vec<String>,
    #[serde(default)]
    pub ayurvedic_concepts: Vec<AyurvedicSkinConcept>,
    pub matched_records: Vec<MappedSpeciesEntry>,
    #[serde(default)]
    pub per_plant_mappings: Vec<PerPlantMappingEntry>,
    #[serde(default)]
    pub matched_formulations: Vec<FormulationRecord>,
    #[serde(default)]
    pub dosage_references: Vec<DosageReferenceEntry>,
    #[serde(default)]
    pub disease_condition_chains: Vec<DiseaseMappingChain>,
    #[serde(default)]
    pub safety_validation: SafetyValidationReport,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plant_evaluation_verdict: Option<PlantEvaluationVerdict>,
    pub safety_notices: Vec<String>,
    pub source_references: Vec<String>,
}

fn map_individual_species(
    plant_index: usize,
    region_label: Option<String>,
    sci: &str,
    common_fallback: Option<&str>,
    confidence_score: Option<f32>,
    is_primary_plant: bool,
    symptoms: &[String],
    skin_ids: &[String],
    urgencies: &[String],
    red_flags: &[String],
    kb: &KnowledgeBase,
) -> (
    PerPlantMappingEntry,
    Option<MappedSpeciesEntry>,
    Vec<String>,
    Vec<String>,
) {
    let single = kb.map_plants_and_symptoms(
        &[sci.to_string()],
        symptoms,
        skin_ids,
        urgencies,
        red_flags,
        1,
    );
    let rec_opt = single.matched_species.into_iter().next();
    let mono = kb.lookup_monograph(sci);

    let common_out = mono
        .map(|m| m.common_name.clone())
        .filter(|s| !s.is_empty())
        .or_else(|| rec_opt.as_ref().map(|r| r.common_name.clone()))
        .or_else(|| common_fallback.map(|s| s.to_string()));

    let trad_uses = mono
        .map(|m| m.traditional_uses.clone())
        .filter(|s| !s.is_empty())
        .or_else(|| rec_opt.as_ref().map(|r| r.medicinal_uses.clone()))
        .unwrap_or_else(|| "Traditional use not documented in catalog.".into());

    let evidence_status = mono
        .map(|m| m.verification_status.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "botanical_catalog_only_unverified_monograph".into());

    let source_details = mono
        .map(|m| m.source_details.clone())
        .filter(|s| !s.is_empty())
        .or_else(|| rec_opt.as_ref().map(|r| r.sources.clone()))
        .unwrap_or_else(|| "medicinal_plant_dataset/species_catalog.csv".into());

    let contraindications = mono
        .map(|m| m.contraindications.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            "Not verified in local monograph; consult a clinician before topical or internal use."
                .into()
        });

    let mut precautions = Vec::new();
    if let Some(m) = mono {
        if !m.safety_warnings.trim().is_empty() {
            precautions.push(m.safety_warnings.clone());
        }
        if !m.side_effects.trim().is_empty() && !m.side_effects.contains("Unknown") {
            precautions.push(format!("Side effects: {}", m.side_effects));
        }
        if !m.drug_interactions.trim().is_empty() && !m.drug_interactions.contains("Unknown") {
            precautions.push(format!("Drug interactions: {}", m.drug_interactions));
        }
    }
    for n in &single.safety_notices {
        if !precautions.contains(n) {
            precautions.push(n.clone());
        }
    }

    let ayurvedic_name = mono
        .map(|m| m.ayurvedic_name.clone())
        .filter(|s| !s.is_empty());
    let telugu_name = mono
        .map(|m| m.telugu_name.clone())
        .filter(|s| !s.is_empty());
    let sanskrit_name = mono
        .map(|m| m.sanskrit_name.clone())
        .filter(|s| !s.is_empty());
    let plant_id = mono.map(|m| m.plant_id.clone()).filter(|s| !s.is_empty());
    let botanical_family = mono
        .map(|m| m.botanical_family.clone())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            rec_opt
                .as_ref()
                .map(|r| r.botanical_family.clone())
                .filter(|s| !s.is_empty())
        });
    let associated_symptoms: Vec<String> = mono
        .map(|m| m.associated_symptoms.clone())
        .unwrap_or_default();
    let leaf_morphology = rec_opt
        .as_ref()
        .map(|r| {
            format!(
                "Shape: {}; Margin: {}; Texture: {}",
                r.leaf_shape, r.leaf_margin, r.leaf_texture
            )
        })
        .or_else(|| {
            mono.filter(|m| !m.leaf_morphology.leaf_shape.is_empty())
                .map(|m| {
                    format!(
                        "Shape: {}; Margin: {}; Texture: {}",
                        m.leaf_morphology.leaf_shape,
                        m.leaf_morphology.leaf_margin,
                        m.leaf_morphology.leaf_texture
                    )
                })
        });
    let side_effects = mono
        .map(|m| m.side_effects.clone())
        .filter(|s| !s.is_empty());
    let drug_interactions = mono
        .map(|m| m.drug_interactions.clone())
        .filter(|s| !s.is_empty());
    let dosage_information = mono
        .map(|m| m.dosage_information.clone())
        .filter(|s| !s.is_empty());

    let consistency_status = match (mono, rec_opt.as_ref()) {
        (Some(m), Some(r)) => {
            let mut issues = Vec::new();
            if !m.scientific_name.eq_ignore_ascii_case(&r.scientific_name) {
                issues.push(format!(
                    "scientific_name mismatch (KB='{}' vs Catalog='{}')",
                    m.scientific_name, r.scientific_name
                ));
            }
            if !m.botanical_family.is_empty()
                && !r.botanical_family.is_empty()
                && !m.botanical_family.eq_ignore_ascii_case(&r.botanical_family)
            {
                issues.push(format!(
                    "botanical_family mismatch (KB='{}' vs Catalog='{}')",
                    m.botanical_family, r.botanical_family
                ));
            }
            if issues.is_empty() {
                Some(format!(
                    "Verified consistent across plants_kb.json and species_catalog.csv (Plant_ID: {}, verification_status: {})",
                    m.plant_id, m.verification_status
                ))
            } else {
                Some(format!("CONFLICT DETECTED: {}", issues.join("; ")))
            }
        }
        (Some(m), None) => Some(format!(
            "Present in plants_kb.json only (Plant_ID: {}, verification_status: {})",
            m.plant_id, m.verification_status
        )),
        (None, Some(_)) => {
            Some("Present in species_catalog.csv only (no plants_kb.json monograph)".into())
        }
        (None, None) => Some("No matching record in plants_kb.json or species_catalog.csv".into()),
    };

    let skin_applications = mono
        .map(|m| m.skin_applications.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            mono.map(|m| {
                let skin_syms: Vec<String> = m
                    .associated_symptoms
                    .iter()
                    .filter(|s| {
                        let low = s.to_ascii_lowercase();
                        [
                            "skin", "rash", "itch", "acne", "fungal", "eczema", "psoriasis",
                            "scal", "redness", "boil", "wound", "burn", "irritat", "bite",
                        ]
                        .iter()
                        .any(|kw| low.contains(kw))
                    })
                    .cloned()
                    .collect();
                if !skin_syms.is_empty() {
                    skin_syms.join(", ")
                } else {
                    rec_opt
                        .as_ref()
                        .map(|r| r.health_conditions.clone())
                        .unwrap_or_default()
                }
            })
        })
        .filter(|s| !s.is_empty())
        .or_else(|| {
            rec_opt
                .as_ref()
                .map(|r| r.health_conditions.clone())
                .filter(|s| !s.is_empty())
        });

    let ayurvedic_properties = mono
        .filter(|m| {
            !m.ayurvedic_properties.rasa.is_empty()
                || !m.ayurvedic_properties.virya.is_empty()
                || !m.ayurvedic_properties.dosha_karma.is_empty()
        })
        .map(|m| m.ayurvedic_properties.clone());

    let preparation_methods = mono
        .map(|m| m.preparation_methods.clone())
        .filter(|s| !s.is_empty());
    let administration_route = mono
        .map(|m| m.administration_route.clone())
        .filter(|s| !s.is_empty());
    let plant_parts_used: Vec<String> = mono
        .map(|m| {
            m.plant_parts_used
                .iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let mut skin_only_terms: Vec<String> = Vec::new();
    for cid in skin_ids {
        for &kw in skin_condition_keywords(cid) {
            if kw != "skin" && !skin_only_terms.iter().any(|t| t == kw) {
                skin_only_terms.push(kw.to_string());
            }
        }
    }
    let mut sym_only_terms: Vec<String> = Vec::new();
    for sym in symptoms {
        let low = sym.trim().to_ascii_lowercase();
        if low.len() >= 3
            && !matches!(
                low.as_str(),
                "skin" | "plant" | "plants" | "help" | "other" | "better"
            )
            && !sym_only_terms.iter().any(|t| t == &low)
        {
            sym_only_terms.push(low);
        }
    }
    let condition_relevance = if skin_only_terms.is_empty() && sym_only_terms.is_empty() {
        None
    } else {
        let corpus = format!(
            "{} {} {} {}",
            mono.map(|m| m.associated_symptoms.join(" "))
                .unwrap_or_default(),
            skin_applications.as_deref().unwrap_or(""),
            trad_uses,
            rec_opt
                .as_ref()
                .map(|r| r.health_conditions.as_str())
                .unwrap_or("")
        )
        .to_ascii_lowercase();
        let matched_skin: Vec<String> = skin_only_terms
            .iter()
            .filter(|kw| corpus.contains(kw.as_str()))
            .cloned()
            .collect();
        let matched_sym: Vec<String> = sym_only_terms
            .iter()
            .filter(|kw| corpus.contains(kw.as_str()))
            .cloned()
            .collect();
        if skin_ids.iter().any(|c| {
            matches!(
                c.as_str(),
                "COND_DRUG_RASH" | "COND_HERPES" | "COND_IMPETIGO_BACTERIAL"
            )
        }) {
            Some("Unsuitable for self-treatment — acute condition requires medical evaluation; do not apply topical herbal preparations.".into())
        } else if !skin_only_terms.is_empty() {
            if !matched_skin.is_empty() {
                Some(format!(
                    "Documented traditional/catalog match for condition keywords: {}",
                    matched_skin.join(", ")
                ))
            } else {
                Some("No direct match for this skin condition in local monograph/catalog (general medicinal plant only — verify external research before suggesting use).".into())
            }
        } else if !matched_sym.is_empty() {
            Some(format!(
                "Documented traditional/catalog match for condition keywords: {}",
                matched_sym.join(", ")
            ))
        } else {
            Some("No direct match for this skin condition in local monograph/catalog (general medicinal plant only — verify external research before suggesting use).".into())
        }
    };

    let suitability_status = condition_relevance.as_ref().map(|cr| {
        if cr.starts_with("Unsuitable") || contraindications.contains("TOXIC") || evidence_status == "botanical_catalog_only_unverified_monograph" && cr.starts_with("No direct match") {
            if cr.starts_with("Unsuitable") {
                "Unsuitable / Unsafe for Condition".to_string()
            } else {
                "Unsupported for This Condition".to_string()
            }
        } else if cr.starts_with("Documented traditional/catalog match") {
            "Potentially Relevant (Traditional Reference)".to_string()
        } else {
            "Unsupported for This Condition".to_string()
        }
    });

    let entry = PerPlantMappingEntry {
        plant_index,
        region_label,
        scientific_name: Some(sci.to_string()),
        common_name: common_out,
        plant_id,
        botanical_family,
        ayurvedic_name,
        telugu_name,
        sanskrit_name,
        is_primary_plant,
        plant_parts_used,
        associated_symptoms,
        leaf_morphology,
        condition_relevance,
        confidence_score,
        is_uncertain: false,
        traditional_uses: trad_uses,
        skin_applications,
        preparation_methods,
        administration_route,
        evidence_status,
        source_details,
        contraindications,
        side_effects,
        drug_interactions,
        dosage_information,
        consistency_status,
        ayurvedic_properties,
        suitability_status,
        precautions,
    };

    (
        entry,
        rec_opt,
        single.safety_notices,
        single.source_references,
    )
}

pub fn run_a6(
    a4: Option<&A4Result>,
    a5: Option<&A5Result>,
    extra_plant_names: &[String],
    kb: &KnowledgeBase,
    tracker: Option<&mut ExecutionTracker>,
) -> A6Output {
    run_a6_with_query(a4, a5, extra_plant_names, None, kb, tracker)
}

pub fn run_a6_with_query(
    a4: Option<&A4Result>,
    a5: Option<&A5Result>,
    extra_plant_names: &[String],
    user_query: Option<&str>,
    kb: &KnowledgeBase,
    tracker: Option<&mut ExecutionTracker>,
) -> A6Output {
    let mut tracker_opt = tracker;
    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A6",
            "STARTED",
            "REAL_AGENT",
            "Querying botanical catalog and safety checks",
            None,
        );
    }

    let symptoms = a4
        .map(|r| r.identified_symptoms.clone())
        .unwrap_or_default();
    let mut skin_ids = a4.map(|r| r.skin_condition_ids.clone()).unwrap_or_default();
    let urgencies = a4.map(|r| r.urgency_levels.clone()).unwrap_or_default();
    let red_flags = a4.map(|r| r.red_flags.clone()).unwrap_or_default();

    // When DenseNet201 was below threshold (`outside_or_ambiguous_12_classes`) but preserved
    // plausible visual differential possibilities (`differential_predictions`), map Ayurvedic
    // concepts & curated plant context for top differential candidates so Gemini can give an
    // evidence-based skin assessment instead of an empty warning.
    let mut is_uncertain_skin_diff = false;
    if skin_ids.is_empty() {
        if let Some(sa) = a4.and_then(|r| r.skin_analysis.as_ref()) {
            if !sa.differential_predictions.is_empty() {
                is_uncertain_skin_diff = true;
                for pred in sa.differential_predictions.iter().take(2) {
                    if pred.confidence >= 0.14 || skin_ids.is_empty() {
                        if !skin_ids.contains(&pred.condition_id) {
                            skin_ids.push(pred.condition_id.clone());
                        }
                    }
                }
            }
        }
    }

    let mut plants = Vec::new();
    for p in extra_plant_names {
        if !p.trim().is_empty() && !plants.contains(p) {
            plants.push(p.clone());
        }
    }

    let is_first_aid_q = user_query.map(is_first_aid_burn_or_injury).unwrap_or(false) && a5.is_none();
    if is_first_aid_q {
        if let Some(t) = tracker_opt.as_deref_mut() {
            t.record_agent_stage(
                "A6",
                "COMPLETED",
                "REAL_AGENT",
                "Suppressed herbal/formulation suggestions for acute first-aid/burn safety",
                None,
            );
        }
        return A6Output {
            agent: "A6_SymptomPlantMapping".into(),
            execution_mode: "REAL_AGENT".into(),
            is_placeholder: false,
            queried_plants: Vec::new(),
            queried_symptoms: symptoms,
            queried_skin_conditions: Vec::new(),
            ayurvedic_concepts: Vec::new(),
            matched_records: Vec::new(),
            per_plant_mappings: Vec::new(),
            matched_formulations: Vec::new(),
            dosage_references: Vec::new(),
            disease_condition_chains: Vec::new(),
            safety_validation: SafetyValidationReport {
                condition_specific_risks: vec![
                    "Acute burn/injury requires immediate cool running water (20 minutes) and medical evaluation; do NOT apply ghee, herbal pastes, oils, or aloe vera on fresh burns.".into(),
                ],
                ..Default::default()
            },
            plant_evaluation_verdict: None,
            safety_notices: vec![
                "First-aid priority: cool a fresh burn under cool running water for 20 minutes, cover loosely with a clean dressing, and seek medical care. Do not apply ghee, oils, or herbal pastes.".into(),
            ],
            source_references: Vec::new(),
        };
    }

    let explicit_formulation_only = a5.is_none()
        && user_query
            .map(|q| !kb.find_named_formulations(q).is_empty())
            .unwrap_or(false);
    if explicit_formulation_only {
        // Focus cleanly on the named formulations rather than mixing standalone individual-herb alerts across formulas.
        plants.clear();
    }

    let mut per_plant_mappings = Vec::new();
    let mut multi_records = Vec::new();
    let mut multi_notices = Vec::new();
    let mut multi_sources = Vec::new();

    if let Some(a5_res) = a5 {
        if a5_res.detected_plants.len() >= 2 {
            // Multi-plant image: map each identified plant independently through A6
            for dp in &a5_res.detected_plants {
                if let Some(ref sci) = dp.predicted_botanical_name {
                    if !plants.contains(sci) {
                        plants.push(sci.clone());
                    }
                    let (entry, rec_opt, notes, srcs) = map_individual_species(
                        dp.plant_index,
                        Some(dp.region_label.clone()),
                        sci,
                        dp.predicted_common_name.as_deref(),
                        dp.confidence_score,
                        true,
                        &symptoms,
                        &skin_ids,
                        &urgencies,
                        &red_flags,
                        kb,
                    );
                    per_plant_mappings.push(entry);
                    if let Some(r) = rec_opt {
                        if !multi_records
                            .iter()
                            .any(|x: &MappedSpeciesEntry| x.scientific_name == r.scientific_name)
                        {
                            multi_records.push(r);
                        }
                    }
                    for n in notes {
                        if !multi_notices.contains(&n) {
                            multi_notices.push(n);
                        }
                    }
                    for s in srcs {
                        if !multi_sources.contains(&s) {
                            multi_sources.push(s);
                        }
                    }
                } else {
                    // Uncertain/unidentified region: never fabricate medicinal uses
                    per_plant_mappings.push(PerPlantMappingEntry {
                        plant_index: dp.plant_index,
                        region_label: Some(dp.region_label.clone()),
                        scientific_name: None,
                        common_name: dp.taxonomic_group.clone(),
                        plant_id: None,
                        botanical_family: None,
                        ayurvedic_name: None,
                        telugu_name: None,
                        sanskrit_name: None,
                        is_primary_plant: true,
                        plant_parts_used: Vec::new(),
                        associated_symptoms: Vec::new(),
                        leaf_morphology: None,
                        condition_relevance: None,
                        confidence_score: dp.confidence_score,
                        is_uncertain: true,
                        traditional_uses: "Withheld — plant identification in this image region is uncertain.".into(),
                        skin_applications: None,
                        preparation_methods: None,
                        administration_route: None,
                        evidence_status: "unidentified_region".into(),
                        source_details: "BioCLIP 2.5 open-set region check (not matched in 391-species catalog)".into(),
                        contraindications: "Do not ingest or apply an unidentified specimen.".into(),
                        side_effects: None,
                        drug_interactions: None,
                        dosage_information: None,
                        consistency_status: None,
                        ayurvedic_properties: None,
                        suitability_status: Some("Uncertain / Unidentified Plant".into()),
                        precautions: vec!["Upload a clearer close-up of this plant alone before interpreting botanical uses.".into()],
                    });
                }
            }
        } else {
            let in_catalog = a5_res
                .ood_assessment
                .as_ref()
                .map(|o| o.dataset_status == "in_391_species_catalog")
                .unwrap_or(!a5_res.is_unsupported_image);
            if in_catalog {
                if let Some(ref b) = a5_res.predicted_botanical_name {
                    if !plants.contains(b) {
                        plants.push(b.clone());
                    }
                }
                if let Some(ref c) = a5_res.predicted_common_name {
                    if !c.is_empty() && !plants.contains(c) {
                        plants.push(c.clone());
                    }
                }
            }
        }
    }

    let mut ayurvedic_concepts = Vec::new();
    for cid in &skin_ids {
        if let Some(concept) = lookup_ayurvedic_skin_concept(cid) {
            if !ayurvedic_concepts
                .iter()
                .any(|c: &AyurvedicSkinConcept| c.condition_id == concept.condition_id)
            {
                ayurvedic_concepts.push(concept);
            }
        }
    }
    if ayurvedic_concepts.is_empty() {
        if let Some(top_name) = a4
            .and_then(|r| r.skin_analysis.as_ref())
            .and_then(|sa| sa.top_prediction.as_deref())
        {
            if let Some(concept) = lookup_ayurvedic_skin_concept(top_name) {
                ayurvedic_concepts.push(concept);
            }
        }
    }

    let (matched_records, mut safety_notices, source_references) = if !multi_records.is_empty()
        || !per_plant_mappings.is_empty()
    {
        if !skin_ids.is_empty() || !symptoms.is_empty() {
            let extra_alt =
                kb.map_plants_and_symptoms(&[], &symptoms, &skin_ids, &urgencies, &red_flags, 4);
            let mut alt_idx = per_plant_mappings.len();
            for rec in extra_alt.matched_species {
                if per_plant_mappings.iter().any(|e| {
                    e.scientific_name
                        .as_deref()
                        .map(|s| s.eq_ignore_ascii_case(&rec.scientific_name))
                        .unwrap_or(false)
                }) {
                    continue;
                }
                alt_idx += 1;
                let (entry, _, _, _) = map_individual_species(
                    alt_idx,
                    Some("Condition-matched local alternative".into()),
                    &rec.scientific_name,
                    Some(&rec.common_name),
                    None,
                    false,
                    &symptoms,
                    &skin_ids,
                    &urgencies,
                    &red_flags,
                    kb,
                );
                per_plant_mappings.push(entry);
                if alt_idx >= per_plant_mappings.len().saturating_add(1)
                    && per_plant_mappings
                        .iter()
                        .filter(|e| !e.is_primary_plant)
                        .count()
                        >= 2
                {
                    break;
                }
            }
        }
        (multi_records, multi_notices, multi_sources)
    } else {
        let mapped =
            kb.map_plants_and_symptoms(&plants, &symptoms, &skin_ids, &urgencies, &red_flags, 6);
        for (idx, rec) in mapped.matched_species.iter().take(6).enumerate() {
            let is_primary = rec
                .matched_by
                .iter()
                .any(|m| m.starts_with("identified_plant:"));
            let (entry, _, _, _) = map_individual_species(
                idx + 1,
                if !is_primary && (!skin_ids.is_empty() || !symptoms.is_empty()) {
                    Some("Condition-matched local alternative".into())
                } else {
                    None
                },
                &rec.scientific_name,
                Some(&rec.common_name),
                if is_primary {
                    a5.and_then(|r| r.confidence_score)
                } else {
                    None
                },
                is_primary,
                &symptoms,
                &skin_ids,
                &urgencies,
                &red_flags,
                kb,
            );
            per_plant_mappings.push(entry);
        }
        (
            mapped.matched_species,
            mapped.safety_notices,
            mapped.source_references,
        )
    };

    if is_uncertain_skin_diff {
        safety_notices.push(
            "Because automated skin visual confidence was low/ambiguous, any Ayurvedic perspectives and plant associations below correspond strictly to broad differential possibilities — never an established diagnosis or prescribed treatment."
                .into(),
        );
    }
    for concept in &ayurvedic_concepts {
        if !concept.self_treatment_appropriate
            && !safety_notices.contains(&concept.botanical_guidance_note)
        {
            safety_notices.push(concept.botanical_guidance_note.clone());
        }
    }

    // Task 2: Classical Ayurvedic Formulations (matched cleanly by condition, plants, and user query)
    let matched_formulations = kb.lookup_formulations(&plants, &skin_ids, user_query, 5);

    // Task 3: Structured Dosage References
    let dosage_references = kb.extract_dosage_references(&plants, &matched_formulations);

    // Task 3: Structured 9-Axis Safety Validation Layer
    let safety_validation = build_safety_validation_report(
        &per_plant_mappings,
        &matched_formulations,
        &ayurvedic_concepts,
        &urgencies,
        &red_flags,
        user_query,
    );
    for flag in &safety_validation.patient_context_flags {
        if !safety_notices.contains(flag) {
            safety_notices.push(flag.clone());
        }
    }
    for tox in &safety_validation.plant_toxicity_alerts {
        if !safety_notices.contains(tox) {
            safety_notices.push(tox.clone());
        }
    }

    // Task 4: Disease -> Symptom -> Plant -> Formulation -> Evidence -> Safety Chains
    let disease_condition_chains = build_disease_condition_chains(
        &skin_ids,
        &symptoms,
        &ayurvedic_concepts,
        &per_plant_mappings,
        &matched_formulations,
        &safety_validation,
        kb,
    );

    // Task 6: Primary Plant Suitability Verdict & Condition-Specific Alternative Comparisons
    let plant_evaluation_verdict = build_plant_evaluation_verdict(
        a5,
        &per_plant_mappings,
        &ayurvedic_concepts,
        &skin_ids,
        &matched_formulations,
        kb,
    );

    // Add formulation source references without duplicate entries
    let mut source_references = source_references;
    for form in &matched_formulations {
        for s in &form.source_references {
            let line = format!("ayurvedic_kb/formulations_kb.json ({}: {s})", form.formulation_name);
            if !source_references.contains(&line) {
                source_references.push(line);
            }
        }
    }

    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A6",
            "COMPLETED",
            "REAL_AGENT",
            &format!(
                "Retrieved {} catalog record(s), {} per-plant mapping(s), {} formulation(s), {} dosage ref(s)",
                matched_records.len(),
                per_plant_mappings.len(),
                matched_formulations.len(),
                dosage_references.len()
            ),
            None,
        );
    }

    A6Output {
        agent: "A6_SymptomPlantMapping".into(),
        execution_mode: "REAL_AGENT".into(),
        is_placeholder: false,
        queried_plants: plants,
        queried_symptoms: symptoms,
        queried_skin_conditions: skin_ids,
        ayurvedic_concepts,
        matched_records,
        per_plant_mappings,
        matched_formulations,
        dosage_references,
        disease_condition_chains,
        safety_validation,
        plant_evaluation_verdict,
        safety_notices,
        source_references,
    }
}

fn push_unique(target: &mut Vec<String>, item: String) {
    let trimmed = item.trim();
    if !trimmed.is_empty() && !target.iter().any(|x| x == trimmed) {
        target.push(trimmed.to_string());
    }
}

fn build_safety_validation_report(
    mappings: &[PerPlantMappingEntry],
    formulations: &[FormulationRecord],
    concepts: &[AyurvedicSkinConcept],
    urgencies: &[String],
    red_flags: &[String],
    user_query: Option<&str>,
) -> SafetyValidationReport {
    let mut rep = SafetyValidationReport::default();
    let q_low = user_query.unwrap_or("").to_ascii_lowercase();

    for m in mappings {
        let name = m
            .scientific_name
            .as_deref()
            .or(m.common_name.as_deref())
            .unwrap_or("Identified plant");
        let contra_low = m.contraindications.to_ascii_lowercase();
        let side_low = m.side_effects.as_deref().unwrap_or("").to_ascii_lowercase();
        let route_low = m
            .administration_route
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase();
        let warn_all = m.precautions.join(" ").to_ascii_lowercase();

        if contra_low.contains("pregnan") || contra_low.contains("lactat") || contra_low.contains("breastfeed") {
            push_unique(
                &mut rep.pregnancy_and_lactation,
                format!("{name}: {}", m.contraindications),
            );
        }
        if contra_low.contains("child") || contra_low.contains("infant") || contra_low.contains("neonate") {
            push_unique(
                &mut rep.age_restrictions,
                format!("{name}: Avoid/restrict in infants or young children ({}).", m.contraindications),
            );
        }
        if contra_low.contains("allerg") || side_low.contains("contact dermatitis") || warn_all.contains("allerg") {
            push_unique(
                &mut rep.known_allergies,
                format!("{name}: Allergy / contact-sensitivity risk noted ({}).", m.contraindications),
            );
        }
        if let Some(ref di) = m.drug_interactions {
            if !di.trim().is_empty() && !di.contains("Unknown") && !di.starts_with("None significant") {
                push_unique(
                    &mut rep.medication_interactions,
                    format!("{name}: {di}"),
                );
            }
        }
        if !m.contraindications.trim().is_empty() && !m.contraindications.contains("Unknown") {
            push_unique(
                &mut rep.contraindications,
                format!("{name}: {}", m.contraindications),
            );
        }
        if warn_all.contains("toxic")
            || warn_all.contains("poison")
            || warn_all.contains("schedule e-1")
            || warn_all.contains("ricin")
            || warn_all.contains("vinca")
            || warn_all.contains("solanine")
            || warn_all.contains("phototox")
        {
            push_unique(
                &mut rep.plant_toxicity_alerts,
                format!("TOXICITY ALERT ({name}): {}", m.precautions.first().cloned().unwrap_or_else(|| m.contraindications.clone())),
            );
        }
        if let Some(ref r) = m.administration_route {
            if !r.trim().is_empty() && !r.contains("Unknown") {
                push_unique(
                    &mut rep.administration_route_guidance,
                    format!("{name}: {r}"),
                );
            }
        }
        if route_low.contains("external") || route_low.contains("topical") || warn_all.contains("patch test") || side_low.contains("dermatitis") {
            push_unique(
                &mut rep.skin_irritation_risk,
                format!("{name}: Perform a small intact-skin patch test 24h before broader topical use; avoid broken, oozing, or blistering skin."),
            );
        }
    }

    for f in formulations {
        let fc_low = f.contraindications_and_precautions.to_ascii_lowercase();
        if !f.contraindications_and_precautions.trim().is_empty() {
            push_unique(
                &mut rep.contraindications,
                format!("{}: {}", f.formulation_name, f.contraindications_and_precautions),
            );
        }
        if fc_low.contains("pregnan") || fc_low.contains("lactat") {
            push_unique(
                &mut rep.pregnancy_and_lactation,
                format!("{}: Avoid during pregnancy/breastfeeding without physician approval.", f.formulation_name),
            );
        }
        if fc_low.contains("children") || fc_low.contains("infant") {
            push_unique(
                &mut rep.age_restrictions,
                format!("{}: Restricted in infants/children ({})", f.formulation_name, f.intended_population),
            );
        }
        if fc_low.contains("safety critical")
            || fc_low.contains("calotropis")
            || fc_low.contains("orpiment")
            || fc_low.contains("realgar")
            || fc_low.contains("heavy-metal toxicity")
            || (fc_low.contains("heavy-metal safety testing") && (f.category.eq_ignore_ascii_case("Bhasma") || f.category.eq_ignore_ascii_case("Rasa")))
        {
            push_unique(
                &mut rep.plant_toxicity_alerts,
                format!("FORMULATION SAFETY CHECK ({}): {}", f.formulation_name, f.contraindications_and_precautions),
            );
        }
        push_unique(
            &mut rep.administration_route_guidance,
            format!("{} ({}): {}", f.formulation_name, f.category, f.administration_route),
        );
    }

    for c in concepts {
        if !c.self_treatment_appropriate {
            push_unique(
                &mut rep.condition_specific_risks,
                format!("{}: {}", c.clinical_name, c.botanical_guidance_note),
            );
        }
    }
    if urgencies.iter().any(|u| u.eq_ignore_ascii_case("EMERGENCY") || u.eq_ignore_ascii_case("URGENT")) || !red_flags.is_empty() {
        push_unique(
            &mut rep.condition_specific_risks,
            format!(
                "Urgent triage / red-flag signs present (urgency: {:?}; red flags: {:?}). Prioritize timely in-person physician evaluation over herbal experimentation.",
                urgencies, red_flags
            ),
        );
    }

    // Check explicit patient risk modifiers mentioned in the user's question
    if q_low.contains("pregnan") || q_low.contains("breastfeed") || q_low.contains("nursing") {
        push_unique(
            &mut rep.patient_context_flags,
            "PATIENT CONTEXT FLAG (Pregnancy/Breastfeeding): Many traditional skin & detoxifying herbs (Neem, Manjistha, Khadira, Ashwagandha, Ashoka, Ruta, Berberine/Daruharidra, oral Aloe latex) are contraindicated during pregnancy or lactation. Do not self-use without obstetrician/physician approval.".into(),
        );
    }
    if q_low.contains("child") || q_low.contains("baby") || q_low.contains("infant") || q_low.contains("toddler") || q_low.contains("kid") {
        push_unique(
            &mut rep.patient_context_flags,
            "PATIENT CONTEXT FLAG (Pediatric/Infant): Infants and young children have higher systemic toxicity sensitivity (e.g., Neem seed oil encephalopathy, Camphor seizures, Lawsone/G6PD hemolysis, Berberine bilirubin displacement). Pediatrician review is mandatory.".into(),
        );
    }
    if q_low.contains("warfarin")
        || q_low.contains("blood thinner")
        || q_low.contains("aspirin")
        || q_low.contains("diabetes")
        || q_low.contains("metformin")
        || q_low.contains("insulin")
        || q_low.contains("thyroid")
        || q_low.contains("immunosuppress")
        || q_low.contains("medication")
        || q_low.contains("tablet")
    {
        push_unique(
            &mut rep.patient_context_flags,
            "PATIENT CONTEXT FLAG (Medication Interactions): User referenced current medicines/conditions — check herb-drug interactions carefully (Curcuma/Piper/Zingiber with anticoagulants; Azadirachta/Tinospora with antidiabetics/immunosuppressants; Withania with thyroid/sedatives; Hypericum with CYP3A4 drugs).".into(),
        );
    }
    if q_low.contains("allerg") {
        push_unique(
            &mut rep.patient_context_flags,
            "PATIENT CONTEXT FLAG (Known Allergy): Discontinue suspect triggers immediately; seek emergency care if lip/tongue swelling, wheezing, or dizziness appears.".into(),
        );
    }
    if rep.skin_irritation_risk.is_empty() && !concepts.is_empty() {
        rep.skin_irritation_risk.push(
            "Topical botanicals can trigger contact sensitization on inflamed skin; never apply herbal pastes over broken blisters or weeping wounds without clinician guidance.".into(),
        );
    }

    rep
}

fn build_disease_condition_chains(
    skin_ids: &[String],
    symptoms: &[String],
    concepts: &[AyurvedicSkinConcept],
    mappings: &[PerPlantMappingEntry],
    formulations: &[FormulationRecord],
    safety: &SafetyValidationReport,
    kb: &KnowledgeBase,
) -> Vec<DiseaseMappingChain> {
    let mut chains = Vec::new();
    for cid in skin_ids {
        let concept_opt = concepts.iter().find(|c| &c.condition_id == cid);
        let cname = concept_opt
            .map(|c| c.clinical_name.clone())
            .or_else(|| kb.skin_condition_names.get(cid).cloned())
            .unwrap_or_else(|| cid.clone());
        let ayur_concept = concept_opt
            .map(|c| c.ayurvedic_concept.clone())
            .unwrap_or_else(|| "No direct classical Ayurvedic mapping verified".into());
        let self_ok = concept_opt
            .map(|c| c.self_treatment_appropriate)
            .unwrap_or(false);

        let relevant_plants: Vec<String> = mappings
            .iter()
            .filter(|m| {
                m.suitability_status
                    .as_deref()
                    .map(|s| s.starts_with("Potentially Relevant"))
                    .unwrap_or(false)
            })
            .filter_map(|m| {
                m.scientific_name.as_ref().map(|sci| {
                    if let Some(ref comm) = m.common_name {
                        format!("{sci} ({comm})")
                    } else {
                        sci.clone()
                    }
                })
            })
            .collect();

        let relevant_formulations: Vec<String> = formulations
            .iter()
            .filter(|f| f.relevant_skin_conditions.iter().any(|c| c == cid))
            .map(|f| format!("{} [{}]", f.formulation_name, f.category))
            .collect();

        let uses_summary = if !self_ok {
            format!(
                "Herbal self-treatment is withheld/inappropriate for suspected {cname} — requires medical diagnosis and prescription care."
            )
        } else if relevant_plants.is_empty() && relevant_formulations.is_empty() {
            format!(
                "No locally verified botanicals or formulations establish disease-specific efficacy for {cname}."
            )
        } else {
            format!(
                "Educational traditional references connect {cname} with {} plant candidate(s) and {} classical formulation(s) strictly as supportive adjuncts.",
                relevant_plants.len(),
                relevant_formulations.len()
            )
        };

        chains.push(DiseaseMappingChain {
            condition_id: cid.clone(),
            condition_name: cname.clone(),
            ayurvedic_concept: ayur_concept,
            symptoms: symptoms.to_vec(),
            relevant_plants,
            relevant_formulations,
            traditional_uses_summary: uses_summary,
            research_evidence_note: "Visual model screening + traditional literature references only; verify human clinical evidence per retrieved PubMed/EuropePMC citations and consult a dermatologist.".into(),
            safety_checks_passed: self_ok && safety.plant_toxicity_alerts.is_empty(),
            suitability_summary: if self_ok {
                "Supportive educational botanical & classical formulation discussion permitted with patch-testing and medical precautions.".into()
            } else {
                "Unsuitable for self-care herbal remedies — prompt medical evaluation required.".into()
            },
        });
    }
    chains
}

fn build_plant_evaluation_verdict(
    a5: Option<&A5Result>,
    mappings: &[PerPlantMappingEntry],
    concepts: &[AyurvedicSkinConcept],
    skin_ids: &[String],
    formulations: &[FormulationRecord],
    kb: &KnowledgeBase,
) -> Option<PlantEvaluationVerdict> {
    let primary = mappings
        .iter()
        .find(|m| m.is_primary_plant)
        .or_else(|| {
            if a5.is_some() {
                mappings.first()
            } else {
                None
            }
        })?;
    let p_name = primary
        .scientific_name
        .clone()
        .or_else(|| primary.common_name.clone())
        .unwrap_or_else(|| "Unidentified Specimen".into());
    let target_cond = concepts
        .first()
        .map(|c| c.clinical_name.clone())
        .or_else(|| {
            skin_ids
                .first()
                .and_then(|cid| kb.skin_condition_names.get(cid).cloned())
        });

    let suitability_status = if concepts.iter().any(|c| !c.self_treatment_appropriate) {
        "Unsuitable / Unsafe for Self-Use".to_string()
    } else if primary
        .precautions
        .iter()
        .any(|p| p.contains("HIGH TOXICITY") || p.contains("Schedule E-1") || p.contains("CYTOTOXIC") || p.contains("PHOTOTOXIC"))
    {
        "Unsuitable / Unsafe for Self-Use".to_string()
    } else if let Some(ref st) = primary.suitability_status {
        st.clone()
    } else if target_cond.is_none() {
        "General Botanical Profile Only (No Target Condition)".to_string()
    } else {
        "Unsupported for This Condition".to_string()
    };

    let mut alt_candidates = Vec::new();
    for m in mappings.iter().filter(|m| !m.is_primary_plant) {
        let Some(ref sci) = m.scientific_name else {
            continue;
        };
        let matching_form = formulations
            .iter()
            .find(|f| f.ingredient_scientific_names.iter().any(|s| s.eq_ignore_ascii_case(sci)))
            .map(|f| format!("{} ({})", f.formulation_name, f.traditional_preparation_method));
        alt_candidates.push(AlternativePlantComparison {
            scientific_name: sci.clone(),
            common_name: m.common_name.clone(),
            ayurvedic_name: m.ayurvedic_name.clone(),
            why_relevant: m
                .condition_relevance
                .clone()
                .unwrap_or_else(|| m.traditional_uses.clone()),
            traditional_preparation: matching_form.or_else(|| m.preparation_methods.clone()),
            safety_comparison: format!(
                "Evidence: {} | Contraindications: {}",
                m.evidence_status, m.contraindications
            ),
        });
    }

    let rationale = match target_cond {
        Some(ref cname) => format!(
            "Evaluated {} against {cname}: {} (Alternative condition-relevant options compared: {}).",
            p_name,
            primary
                .condition_relevance
                .as_deref()
                .unwrap_or("See traditional monograph."),
            alt_candidates.len()
        ),
        None => format!(
            "Retrieved verified monograph/catalog profile for {}; no skin disease selected for cross-suitability comparison.",
            p_name
        ),
    };

    Some(PlantEvaluationVerdict {
        primary_plant: p_name,
        target_condition: target_cond,
        suitability_status,
        rationale,
        alternative_candidates: alt_candidates,
    })
}
