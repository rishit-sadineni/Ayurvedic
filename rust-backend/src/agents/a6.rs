//! A6 - Symptom-Plant Mapping Agent querying real botanical & clinical catalogs with safety checks.

use serde::{Deserialize, Serialize};

use crate::agents::a4::A4Result;
use crate::agents::a5::A5Result;
use crate::knowledge::{KnowledgeBase, MappedSpeciesEntry};
use crate::logging::ExecutionTracker;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A6Output {
    pub agent: String,
    pub execution_mode: String,
    pub is_placeholder: bool,
    pub queried_plants: Vec<String>,
    pub queried_symptoms: Vec<String>,
    pub queried_skin_conditions: Vec<String>,
    pub matched_records: Vec<MappedSpeciesEntry>,
    pub safety_notices: Vec<String>,
    pub source_references: Vec<String>,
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

    let mut plants = Vec::new();
    for p in extra_plant_names {
        if !p.trim().is_empty() && !plants.contains(p) {
            plants.push(p.clone());
        }
    }
    if let Some(a5_res) = a5 {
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

    let symptoms = a4.map(|r| r.identified_symptoms.clone()).unwrap_or_default();
    let skin_ids = a4.map(|r| r.skin_condition_ids.clone()).unwrap_or_default();
    let urgencies = a4.map(|r| r.urgency_levels.clone()).unwrap_or_default();
    let red_flags = a4.map(|r| r.red_flags.clone()).unwrap_or_default();

    let mapped = kb.map_plants_and_symptoms(&plants, &symptoms, &skin_ids, &urgencies, &red_flags, 6);

    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A6",
            "COMPLETED",
            "REAL_AGENT",
            &format!("Retrieved {} botanical catalog record(s)", mapped.matched_species.len()),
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
        matched_records: mapped.matched_species,
        safety_notices: mapped.safety_notices,
        source_references: mapped.source_references,
    }
}
