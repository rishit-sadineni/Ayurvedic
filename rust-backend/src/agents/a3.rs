//! A3 - Explainable AI Agent: deterministic explanation assembly & source attribution.
//! Transparently formats real A4/A5/A6 model outputs without pretending to be generative AI.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::agents::a1::A1Output;
use crate::agents::a4::A4Result;
use crate::agents::a5::A5Result;
use crate::agents::a6::A6Output;
use crate::logging::ExecutionTracker;
use crate::tools::{PageExtractionOutput, SearchResultItem};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalSourceSummary {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A3Output {
    pub agent: String,
    pub execution_mode: String,
    pub is_placeholder: bool,
    pub explanation_type: String,
    pub routing_mode: String,
    pub explanation_summary: String,
    pub available_confidence_scores: Value,
    pub missing_information: Vec<String>,
    pub safety_notices: Vec<String>,
    pub source_references: Vec<String>,
    pub external_sources: Vec<ExternalSourceSummary>,
}

pub fn run_a3(
    a1: &A1Output,
    a4: Option<&A4Result>,
    a5: Option<&A5Result>,
    a6: &A6Output,
    search_items: &[SearchResultItem],
    fetched_pages: &[PageExtractionOutput],
    tracker: Option<&mut ExecutionTracker>,
) -> A3Output {
    let mut tracker_opt = tracker;
    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A3",
            "STARTED",
            "REAL_AGENT",
            "Assembling deterministic grounded explanation",
            None,
        );
    }

    let mut lines = Vec::new();
    let mut missing = Vec::new();

    if a1.plant_image.is_none() && a5.is_none() {
        missing.push("No plant image provided.".to_string());
    }
    if a1.skin_image.is_none() && a4.and_then(|r| r.skin_analysis.as_ref()).is_none() {
        missing.push("No skin photograph provided.".to_string());
    }
    if a1.symptoms_text.is_none() {
        missing.push("No written symptom description provided.".to_string());
    }

    if let Some(a5_res) = a5 {
        if a5_res.detected_plants.len() >= 2 {
            let mut plant_blocks = Vec::new();
            plant_blocks.push(format!(
                "Detected **{}** plant regions in the uploaded image:",
                a5_res.detected_plants.len()
            ));
            for dp in &a5_res.detected_plants {
                let mapping = a6
                    .per_plant_mappings
                    .iter()
                    .find(|m| m.plant_index == dp.plant_index);
                if let Some(ref sci) = dp.predicted_botanical_name {
                    let common = mapping
                        .and_then(|m| m.common_name.clone())
                        .or_else(|| dp.predicted_common_name.clone())
                        .unwrap_or_else(|| sci.clone());
                    let conf_str = format!("{:.1}%", dp.confidence_score.unwrap_or(0.0) * 100.0);
                    let mut entry_lines = vec![format!(
                        "**Plant {}: {}** (`{}`) — **{}** [{}]",
                        dp.plant_index, common, sci, conf_str, dp.region_label
                    )];
                    if let Some(m) = mapping {
                        entry_lines.push(format!("- Traditional uses: {}", m.traditional_uses));
                        entry_lines.push(format!(
                            "- Evidence status: {} ({})",
                            m.evidence_status, m.source_details
                        ));
                        entry_lines.push(format!("- Contraindications: {}", m.contraindications));
                        if let Some(prec) = m.precautions.first() {
                            entry_lines.push(format!("- Precautions: {}", prec));
                        }
                    } else if let Some(ref u) = dp.medicinal_uses {
                        entry_lines.push(format!("- Traditional uses: {u}"));
                    }
                    plant_blocks.push(entry_lines.join("\n"));
                } else {
                    let group_note = dp
                        .taxonomic_group
                        .as_deref()
                        .map(|g| format!(" ({g})"))
                        .unwrap_or_default();
                    plant_blocks.push(format!(
                        "**Plant {}: Uncertain / Unidentified Plant{}** — [{}]\n- Confidence was too low ({:.1}%) or outside the verified 391-species catalog; no species guessed.",
                        dp.plant_index,
                        group_note,
                        dp.region_label,
                        dp.confidence_score.unwrap_or(0.0) * 100.0
                    ));
                    missing.push(format!(
                        "Plant {} ({}): uncertain identification.",
                        dp.plant_index, dp.region_label
                    ));
                }
            }
            lines.push(plant_blocks.join("\n\n"));
        } else if a5_res.is_unsupported_image {
            lines.push(format!("Plant image check: {}", a5_res.uncertainty_note));
        } else if let Some(ref ood) = a5_res.ood_assessment {
            if ood.dataset_status == "in_391_species_catalog" {
                let uses_brief = a6
                    .matched_records
                    .first()
                    .map(|r| r.medicinal_uses.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|u| format!(" Traditional uses: {u}."))
                    .unwrap_or_default();
                lines.push(format!(
                    "Identified (BioCLIP 2.5): {} ({}) at {:.1}% confidence.{uses_brief}",
                    a5_res
                        .predicted_botanical_name
                        .as_deref()
                        .unwrap_or("Unknown"),
                    a5_res.predicted_common_name.as_deref().unwrap_or("N/A"),
                    a5_res.confidence_score.unwrap_or(0.0) * 100.0,
                ));
            } else {
                lines.push(format!(
                    "{}\nObservable traits: {}\nNote: {}",
                    ood.identification_result,
                    ood.visible_characteristics.join("; "),
                    ood.additional_information
                ));
            }
        } else {
            let uses_brief = a6
                .matched_records
                .first()
                .map(|r| r.medicinal_uses.as_str())
                .filter(|s| !s.is_empty())
                .map(|u| format!(" Traditional uses: {u}."))
                .unwrap_or_default();
            lines.push(format!(
                "Identified (BioCLIP 2.5): {} ({}) at {:.1}% confidence.{uses_brief}",
                a5_res
                    .predicted_botanical_name
                    .as_deref()
                    .unwrap_or("Unknown"),
                a5_res.predicted_common_name.as_deref().unwrap_or("N/A"),
                a5_res.confidence_score.unwrap_or(0.0) * 100.0,
            ));
        }
        if a5_res.is_uncertain && a5_res.detected_plants.len() < 2 {
            missing.push(a5_res.uncertainty_note.clone());
        }
    }

    if let Some(a4_res) = a4 {
        if let Some(ref sa) = a4_res.skin_analysis {
            if let Some(ref ood) = a4_res.ood_assessment {
                if sa.top_prediction.is_none() {
                    let features = if ood.visible_characteristics.is_empty() {
                        String::new()
                    } else {
                        format!(
                            "\nVisible characteristics: {}",
                            ood.visible_characteristics.join("; ")
                        )
                    };
                    lines.push(format!(
                        "Skin assessment [{}]: {}.{}\n{}",
                        ood.image_domain,
                        ood.identification_result,
                        features,
                        ood.additional_information
                    ));
                    missing.push(ood.limitations.clone());
                } else {
                    lines.push(format!(
                        "Skin visual match: {} ({:.1}% confidence; {}). {}\nDecision-support only — not a medical diagnosis; consult a clinician.",
                        sa.top_prediction.as_deref().unwrap_or("Unknown"),
                        sa.top_confidence * 100.0,
                        sa.clinical_group.as_deref().unwrap_or("Other"),
                        ood.additional_information,
                    ));
                }
            } else {
                lines.push(format!(
                    "Skin visual match: {} ({:.1}% confidence; {}). Decision-support only — consult a clinician for diagnosis.",
                    sa.top_prediction.as_deref().unwrap_or("Unknown"),
                    sa.top_confidence * 100.0,
                    sa.clinical_group.as_deref().unwrap_or("Other"),
                ));
            }
            if !sa.clarifying_symptom_questions.is_empty() && sa.top_prediction.is_some() {
                lines.push(format!(
                    "Check next:\n- {}",
                    sa.clarifying_symptom_questions
                        .iter()
                        .take(2)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n- ")
                ));
                for q in sa.clarifying_symptom_questions.iter().take(2) {
                    missing.push(q.clone());
                }
            }
        }
        if let Some(ref tr) = a4_res.symptom_text_analysis {
            let syms = if tr.extracted_symptoms.is_empty() {
                "none matched".to_string()
            } else {
                tr.extracted_symptoms.join(", ")
            };
            let cats = if tr.candidate_categories.is_empty() {
                "general symptom".to_string()
            } else {
                tr.candidate_categories.join(", ")
            };
            let user_low = a1.symptoms_text.as_deref().unwrap_or("").to_ascii_lowercase();
            let has_user_red_flag = [
                "fever", "breath", "chest pain", "swell", "blister", "oozing", "severe",
                "rapid", "spreading", "new medicine",
            ]
            .iter()
            .any(|k| user_low.contains(k));
            let urg_note = if has_user_red_flag {
                "Urgent signs noted — seek prompt in-person medical care."
            } else {
                "Share where it is, how long it has lasted, and whether you have itching, pain, or fever. Seek prompt medical care if it spreads quickly, blisters, or comes with fever."
            };
            lines.push(format!(
                "Symptom triage: {syms} ({cats}). {urg_note}"
            ));
        }
    }

    if !a6.ayurvedic_concepts.is_empty() {
        for c in &a6.ayurvedic_concepts {
            lines.push(format!(
                "Ayurvedic perspective ({}): {} Traditional Dosha lens (conceptual only, never diagnosed from image): {}. {}",
                c.clinical_name,
                c.ayurvedic_concept,
                c.traditional_dosha_lens,
                c.botanical_guidance_note
            ));
        }
    }

    if !a6.matched_records.is_empty() && a5.is_none() {
        let mut refs = Vec::new();
        for rec in a6.matched_records.iter().take(2) {
            refs.push(format!(
                "{} ({}): {}",
                rec.scientific_name, rec.common_name, rec.medicinal_uses
            ));
        }
        lines.push(format!(
            "Related botanical entries:\n- {}",
            refs.join("\n- ")
        ));
    } else if a6.matched_records.is_empty()
        && a6.ayurvedic_concepts.is_empty()
        && a6.matched_formulations.is_empty()
        && (a4.is_some() || a5.is_some() || a1.routing_mode == "botanical_query")
    {
        lines.push("No direct entry found in the local 391-species catalog or Dataset 4 for this query; provide established general knowledge clearly distinguished from local datasets, or state what is insufficiently supported.".into());
    }

    if let Some(ref verdict) = a6.plant_evaluation_verdict {
        lines.push(format!(
            "Plant suitability evaluation ({}): {} — {}",
            verdict.primary_plant, verdict.suitability_status, verdict.rationale
        ));
    }

    if !a6.matched_formulations.is_empty() {
        let f_lines: Vec<String> = a6
            .matched_formulations
            .iter()
            .take(3)
            .map(|f| {
                format!(
                    "- {} ({}, {}): {} Route: {}. Reference dosage: {}. Caution: {}",
                    f.formulation_name,
                    f.category,
                    f.classification,
                    f.traditional_indication,
                    f.administration_route,
                    f.reference_dosage,
                    f.contraindications_and_precautions
                )
            })
            .collect();
        lines.push(format!(
            "Documented classical Ayurvedic formulations:\n{}",
            f_lines.join("\n")
        ));
    }

    if !a6.dosage_references.is_empty() {
        let d_lines: Vec<String> = a6
            .dosage_references
            .iter()
            .take(4)
            .map(|d| {
                format!(
                    "- {} [{}]: {} (Route: {}; Population: {}; Source: {})",
                    d.entity_name,
                    if d.is_established { "Reference range" } else { "Not established" },
                    d.dosage_value_and_unit,
                    d.administration_route,
                    d.intended_population,
                    d.source
                )
            })
            .collect();
        lines.push(format!(
            "Traceable dosage references (non-prescriptive):\n{}",
            d_lines.join("\n")
        ));
    }

    let mut ext_sources = Vec::new();
    for item in search_items {
        ext_sources.push(ExternalSourceSummary {
            title: item.title.clone(),
            url: item.url.clone(),
            snippet: item.snippet.clone(),
        });
    }
    for page in fetched_pages {
        ext_sources.push(ExternalSourceSummary {
            title: page.title.clone(),
            url: page.final_url.clone(),
            snippet: page.extracted_text.chars().take(280).collect(),
        });
    }

    let mut conf_map = serde_json::Map::new();
    if let Some(a5_res) = a5 {
        conf_map.insert(
            "a5_plant_confidence".into(),
            json!({
                "botanical_name": a5_res.predicted_botanical_name,
                "common_name": a5_res.predicted_common_name,
                "score": a5_res.confidence_score,
                "botanical_domain_score": a5_res.botanical_domain_score,
                "is_uncertain": a5_res.is_uncertain,
                "is_unsupported_image": a5_res.is_unsupported_image,
            }),
        );
    }
    if let Some(a4_res) = a4 {
        if !a4_res.confidence_scores.is_empty() {
            conf_map.insert(
                "a4_symptom_confidences".into(),
                json!({
                    "scores": a4_res.confidence_scores,
                    "top_prediction": a4_res.skin_analysis.as_ref().and_then(|s| s.top_prediction.clone()),
                    "top_confidence": a4_res.skin_analysis.as_ref().map(|s| s.top_confidence),
                }),
            );
        }
    }

    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A3",
            "COMPLETED",
            "REAL_AGENT",
            "Assembled deterministic grounded explanation",
            None,
        );
    }

    A3Output {
        agent: "A3_ExplainableAI".into(),
        execution_mode: "REAL_AGENT".into(),
        is_placeholder: false,
        explanation_type: "deterministic_grounded_assembly".into(),
        routing_mode: a1.routing_mode.clone(),
        explanation_summary: lines.join("\n\n"),
        available_confidence_scores: Value::Object(conf_map),
        missing_information: missing,
        safety_notices: a6.safety_notices.clone(),
        source_references: a6.source_references.clone(),
        external_sources: ext_sources,
    }
}
