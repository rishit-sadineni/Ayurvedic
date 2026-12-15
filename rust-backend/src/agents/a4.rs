//! A4 - Symptom Identification Agent (DenseNet201 ONNX skin classifier + 1,700-record symptom retrieval).

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::agents::a2::A4PayloadMeta;
use crate::knowledge::{KnowledgeBase, SymptomRetrievalResult};
use crate::logging::ExecutionTracker;
use crate::models::skin::{SkinAnalysisResult, SkinEngine};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A4Result {
    pub agent: String,
    pub execution_mode: String,
    pub is_mock: bool,
    pub real_model_available: bool,
    pub adapter_source: String,
    pub identified_symptoms: Vec<String>,
    pub confidence_scores: HashMap<String, f32>,
    pub skin_analysis: Option<SkinAnalysisResult>,
    pub symptom_text_analysis: Option<SymptomRetrievalResult>,
    pub skin_condition_ids: Vec<String>,
    pub urgency_levels: Vec<String>,
    pub red_flags: Vec<String>,
    pub candidate_categories: Vec<String>,
    pub notes: String,
}

pub fn run_a4(
    payload: &A4PayloadMeta,
    skin_bytes: Option<&[u8]>,
    skin_engine: Option<&SkinEngine>,
    kb: &KnowledgeBase,
    tracker: Option<&mut ExecutionTracker>,
) -> Result<A4Result, String> {
    let has_skin = skin_bytes.is_some() || payload.skin_image_path.is_some();
    let mode = if has_skin { "REAL_MODEL" } else { "REAL_AGENT" };

    let mut tracker_opt = tracker;
    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage("A4", "STARTED", mode, "Starting A4 Symptom Identification", None);
    }

    let skin_analysis = if has_skin {
        let engine = skin_engine.ok_or_else(|| {
            let err = "Skin DenseNet201 ONNX engine is not loaded or skin_densenet201.onnx is missing.".to_string();
            if let Some(t) = tracker_opt.as_deref_mut() {
                t.record_agent_stage("A4", "FAILED", mode, &err, Some(&err));
            }
            err
        })?;
        let res = if let Some(bytes) = skin_bytes {
            engine.predict_bytes(bytes, 3)
        } else if let Some(path_str) = &payload.skin_image_path {
            engine.predict_file(Path::new(path_str), 3)
        } else {
            unreachable!()
        };
        match res {
            Ok(sa) => Some(sa),
            Err(e) => {
                let err = format!("Skin DenseNet201 inference error: {e}");
                if let Some(t) = tracker_opt.as_deref_mut() {
                    t.record_agent_stage("A4", "FAILED", mode, &err, Some(&err));
                }
                return Err(err);
            }
        }
    } else {
        None
    };

    let symptom_text_analysis = payload
        .symptoms_text
        .as_deref()
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .map(|txt| kb.search_symptom_records(txt, 5));

    let mut identified_symptoms = Vec::new();
    let mut confidence_scores = HashMap::new();
    let mut skin_condition_ids = Vec::new();
    let mut urgency_levels = Vec::new();
    let mut red_flags = Vec::new();
    let mut candidate_categories = Vec::new();
    let mut notes_parts = Vec::new();

    if let Some(ref sa) = skin_analysis {
        for pred in &sa.differential_predictions {
            if !identified_symptoms.contains(&pred.condition_name) {
                identified_symptoms.push(pred.condition_name.clone());
            }
            confidence_scores.insert(pred.condition_name.clone(), pred.confidence);
            if !skin_condition_ids.contains(&pred.condition_id) && pred.confidence >= 0.15 {
                skin_condition_ids.push(pred.condition_id.clone());
            }
        }
        if skin_condition_ids.is_empty() {
            if let Some(ref top_cid) = sa.top_condition_id {
                skin_condition_ids.push(top_cid.clone());
            }
        }
        notes_parts.push(format!(
            "DenseNet201 ({}) top skin match: {} ({:.1}%).",
            sa.runtime,
            sa.top_prediction.as_deref().unwrap_or("Unknown"),
            sa.top_confidence * 100.0
        ));
    }

    if let Some(ref tr) = symptom_text_analysis {
        for sym in &tr.extracted_symptoms {
            if !identified_symptoms.contains(sym) {
                identified_symptoms.push(sym.clone());
            }
        }
        if identified_symptoms.is_empty() {
            for tok in tr.query_tokens.iter().take(6) {
                if !identified_symptoms.contains(tok) {
                    identified_symptoms.push(tok.clone());
                }
            }
        }
        urgency_levels = tr.urgency_levels.clone();
        red_flags = tr.red_flags.clone();
        candidate_categories = tr.candidate_categories.clone();
        if !tr.matched_records.is_empty() {
            notes_parts.push(format!(
                "Matched {} record(s) from symptom_text_dataset (top category: {}, urgency: {}).",
                tr.matched_records.len(),
                candidate_categories.first().map(|s| s.as_str()).unwrap_or("unspecified"),
                urgency_levels.first().map(|s| s.as_str()).unwrap_or("unspecified"),
            ));
        } else {
            notes_parts.push("No close match found in symptom_text_dataset; extracted query terms only.".into());
        }
    }

    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A4",
            "COMPLETED",
            mode,
            &format!("A4 identified {} finding(s)", identified_symptoms.len()),
            None,
        );
    }

    Ok(A4Result {
        agent: "A4_SymptomIdentification".into(),
        execution_mode: mode.into(),
        is_mock: false,
        real_model_available: true,
        adapter_source: "rust_ort_densenet201 + symptom_text_dataset".into(),
        identified_symptoms,
        confidence_scores,
        skin_analysis,
        symptom_text_analysis,
        skin_condition_ids,
        urgency_levels,
        red_flags,
        candidate_categories,
        notes: notes_parts.join(" "),
    })
}
