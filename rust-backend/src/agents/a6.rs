//! A6 - Symptom-Plant Mapping Agent querying real botanical & clinical catalogs with safety checks.

use serde::{Deserialize, Serialize};

use crate::agents::a4::A4Result;
use crate::agents::a5::A5Result;
use crate::knowledge::{KnowledgeBase, MappedSpeciesEntry};
use crate::logging::ExecutionTracker;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerPlantMappingEntry {
    pub plant_index: usize,
    pub region_label: Option<String>,
    pub scientific_name: Option<String>,
    pub common_name: Option<String>,
    pub confidence_score: Option<f32>,
    pub is_uncertain: bool,
    pub traditional_uses: String,
    pub evidence_status: String,
    pub source_details: String,
    pub contraindications: String,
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

    let entry = PerPlantMappingEntry {
        plant_index,
        region_label,
        scientific_name: Some(sci.to_string()),
        common_name: common_out,
        confidence_score,
        is_uncertain: false,
        traditional_uses: trad_uses,
        evidence_status,
        source_details,
        contraindications,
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
    let skin_ids = a4.map(|r| r.skin_condition_ids.clone()).unwrap_or_default();
    let urgencies = a4.map(|r| r.urgency_levels.clone()).unwrap_or_default();
    let red_flags = a4.map(|r| r.red_flags.clone()).unwrap_or_default();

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
                        confidence_score: dp.confidence_score,
                        is_uncertain: true,
                        traditional_uses: "Withheld — plant identification in this image region is uncertain.".into(),
                        evidence_status: "unidentified_region".into(),
                        source_details: "BioCLIP 2.5 open-set region check (not matched in 391-species catalog)".into(),
                        contraindications: "Do not ingest or apply an unidentified specimen.".into(),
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

    let (matched_records, safety_notices, source_references) =
        if !multi_records.is_empty() || !per_plant_mappings.is_empty() {
            (multi_records, multi_notices, multi_sources)
        } else {
            let mapped = kb
                .map_plants_and_symptoms(&plants, &symptoms, &skin_ids, &urgencies, &red_flags, 6);
            for (idx, rec) in mapped.matched_species.iter().take(3).enumerate() {
                let (entry, _, _, _) = map_individual_species(
                    idx + 1,
                    None,
                    &rec.scientific_name,
                    Some(&rec.common_name),
                    a5.and_then(|r| r.confidence_score),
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
        matched_records,
        per_plant_mappings,
        safety_notices,
        source_references,
    }
}
