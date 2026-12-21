//! A6 - Symptom-Plant Mapping Agent querying real botanical & clinical catalogs with safety checks.

use serde::{Deserialize, Serialize};

use crate::agents::a4::A4Result;
use crate::agents::a5::A5Result;
use crate::knowledge::{
    lookup_ayurvedic_skin_concept, skin_condition_keywords, AyurvedicSkinConcept, KnowledgeBase,
    MappedSpeciesEntry,
};
use crate::logging::ExecutionTracker;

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
        .map(|m| {
            let skin_syms: Vec<String> = m
                .associated_symptoms
                .iter()
                .filter(|s| {
                    let low = s.to_ascii_lowercase();
                    [
                        "skin",
                        "rash",
                        "itch",
                        "acne",
                        "fungal",
                        "eczema",
                        "psoriasis",
                        "scal",
                        "redness",
                        "boil",
                        "wound",
                        "burn",
                        "irritat",
                        "bite",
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
        .filter(|s| !s.is_empty())
        .or_else(|| {
            rec_opt
                .as_ref()
                .map(|r| r.health_conditions.clone())
                .filter(|s| !s.is_empty())
        });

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

    let mut cond_terms: Vec<String> = Vec::new();
    for cid in skin_ids {
        for &kw in skin_condition_keywords(cid) {
            if kw != "skin" && !cond_terms.iter().any(|t| t == kw) {
                cond_terms.push(kw.to_string());
            }
        }
    }
    for sym in symptoms {
        let low = sym.trim().to_ascii_lowercase();
        if low.len() >= 3
            && !matches!(
                low.as_str(),
                "skin" | "plant" | "plants" | "help" | "other" | "better"
            )
            && !cond_terms.iter().any(|t| t == &low)
        {
            cond_terms.push(low);
        }
    }
    let condition_relevance = if cond_terms.is_empty() {
        None
    } else {
        let corpus = format!(
            "{} {} {}",
            mono.map(|m| m.associated_symptoms.join(" "))
                .unwrap_or_default(),
            trad_uses,
            rec_opt
                .as_ref()
                .map(|r| r.health_conditions.as_str())
                .unwrap_or("")
        )
        .to_ascii_lowercase();
        let matched_kws: Vec<String> = cond_terms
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
        } else if !matched_kws.is_empty() {
            Some(format!(
                "Documented traditional/catalog match for condition keywords: {}",
                matched_kws.join(", ")
            ))
        } else {
            Some("No direct match for this skin condition in local monograph/catalog (general medicinal plant only — verify external research before suggesting use).".into())
        }
    };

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

    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A6",
            "COMPLETED",
            "REAL_AGENT",
            &format!(
                "Retrieved {} botanical catalog record(s) across {} per-plant mapping(s)",
                matched_records.len(),
                per_plant_mappings.len()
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
        safety_notices,
        source_references,
    }
}
