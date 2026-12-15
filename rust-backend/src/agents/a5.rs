//! A5 - Plant Identification Agent (BioCLIP 2.5 Huge ONNX + 391-species adapter + domain uncertainty checks).

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::agents::a2::A5PayloadMeta;
use crate::knowledge::KnowledgeBase;
use crate::logging::ExecutionTracker;
use crate::models::bioclip::{BioClipEngine, PlantPrediction};
use crate::vision_fallback::{
    match_gemini_to_catalog, GeminiFallbackMetadata, GeminiVisionAnalysis, VisionFallbackError,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A5Result {
    pub agent: String,
    pub execution_mode: String,
    pub is_mock: bool,
    pub real_model_available: bool,
    pub adapter_source: String,
    pub predicted_botanical_name: Option<String>,
    pub predicted_common_name: Option<String>,
    pub confidence_score: Option<f32>,
    pub botanical_domain_score: Option<f32>,
    pub is_uncertain: bool,
    pub is_unsupported_image: bool,
    pub uncertainty_note: String,
    pub inference_ms: Option<f64>,
    pub candidate_plants: Vec<PlantPrediction>,
    pub leaf_details: Option<Value>,
    #[serde(default)]
    pub gemini_vision_fallback: Option<GeminiFallbackMetadata>,
    pub notes: String,
}

pub fn run_a5(
    payload: &A5PayloadMeta,
    plant_bytes: Option<&[u8]>,
    bioclip_engine: Option<&BioClipEngine>,
    kb: &KnowledgeBase,
    tracker: Option<&mut ExecutionTracker>,
) -> Result<A5Result, String> {
    let mut tracker_opt = tracker;
    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A5",
            "STARTED",
            "REAL_MODEL",
            "Starting BioCLIP 2.5 ONNX 391-species identification",
            None,
        );
    }

    let engine = bioclip_engine.ok_or_else(|| {
        let err = "BioCLIP 2.5 ONNX engine is not loaded (ensure bioclip_2_5_ayurvedic/models/onnx files exist).".to_string();
        if let Some(t) = tracker_opt.as_deref_mut() {
            t.record_agent_stage("A5", "FAILED", "REAL_MODEL", &err, Some(&err));
        }
        err
    })?;

    let cls_res = if let Some(bytes) = plant_bytes {
        engine.predict_bytes(bytes, 5)
    } else if let Some(path_str) = &payload.plant_image_path {
        engine.predict_file(Path::new(path_str), 5)
    } else {
        let err = "No plant image bytes or valid path provided to A5.".to_string();
        if let Some(t) = tracker_opt.as_deref_mut() {
            t.record_agent_stage("A5", "FAILED", "REAL_MODEL", &err, Some(&err));
        }
        return Err(err);
    };

    let cls = match cls_res {
        Ok(c) => c,
        Err(e) => {
            let err = format!("BioCLIP 2.5 inference error: {e}");
            if let Some(t) = tracker_opt.as_deref_mut() {
                t.record_agent_stage("A5", "FAILED", "REAL_MODEL", &err, Some(&err));
            }
            return Err(err);
        }
    };

    let top = cls.predictions.first();
    let second = cls.predictions.get(1);
    let top_prob = top.map(|p| p.confidence).unwrap_or(0.0);
    let second_prob = second.map(|p| p.confidence).unwrap_or(0.0);
    let margin = top_prob - second_prob;
    let domain_score = cls.botanical_domain_score;

    let is_non_plant = domain_score < 0.40;
    let is_uncertain = is_non_plant || top_prob < 0.35 || (top_prob < 0.60 && margin < 0.12);

    let uncertainty_note = if is_non_plant {
        format!(
            "Out-of-domain / unsupported image warning: BioCLIP domain check scored botanical likelihood at {:.1}%. The uploaded image may not depict a plant or leaf.",
            domain_score * 100.0
        )
    } else if top_prob < 0.35 {
        format!(
            "Low species confidence ({:.1}%) across 391 classes; consider uploading a clearer close-up of a single leaf on a plain background.",
            top_prob * 100.0
        )
    } else if is_uncertain {
        format!(
            "Moderate uncertainty ({:.1}%, margin {:.1}% over second candidate); review top differential species below.",
            top_prob * 100.0,
            margin * 100.0
        )
    } else {
        format!(
            "High-confidence BioCLIP 2.5 match ({:.1}%) within the 391-species Ayurvedic classifier.",
            top_prob * 100.0
        )
    };

    let sci_name = top.map(|p| p.botanical_name.clone()).unwrap_or_default();
    let common_name = top.map(|p| p.common_name.clone()).unwrap_or_default();
    let sp_hits = if !sci_name.is_empty() {
        kb.lookup_species(&sci_name)
    } else {
        Vec::new()
    };
    let sp = sp_hits.first();
    let leaf_row = if !sci_name.is_empty() {
        kb.lookup_leaf_by_species(&sci_name)
    } else {
        None
    };

    let leaf_details = if is_non_plant || top.is_none() {
        None
    } else {
        let t = top.unwrap();
        Some(json!({
            "matched_from": "bioclip_2_5_ayurvedic + medicinal_plant_dataset/species_catalog.csv",
            "scientific_name": sci_name,
            "common_name": if !common_name.is_empty() { common_name.clone() } else { sp.map(|s| s.common_name.clone()).unwrap_or_default() },
            "botanical_family": if !t.botanical_family.is_empty() { t.botanical_family.clone() } else { sp.map(|s| s.botanical_family.clone()).unwrap_or_default() },
            "genus": sp.map(|s| s.genus.clone()).unwrap_or_default(),
            "leaf_shape": if !t.leaf_shape.is_empty() { t.leaf_shape.clone() } else { sp.map(|s| s.leaf_shape.clone()).unwrap_or_default() },
            "leaf_margin": if !t.leaf_margin.is_empty() { t.leaf_margin.clone() } else { sp.map(|s| s.leaf_margin.clone()).unwrap_or_default() },
            "leaf_texture": if !t.leaf_texture.is_empty() { t.leaf_texture.clone() } else { sp.map(|s| s.leaf_texture.clone()).unwrap_or_default() },
            "leaf_color": leaf_row.map(|r| r.leaf_color.clone()).unwrap_or_default(),
            "plant_part": leaf_row.map(|r| r.plant_part.clone()).unwrap_or_default(),
            "health_conditions": sp.map(|s| s.health_conditions.clone()).unwrap_or_default(),
            "medicinal_uses": if !t.medicinal_uses.is_empty() { t.medicinal_uses.clone() } else { sp.map(|s| s.medicinal_uses.clone()).unwrap_or_default() },
            "species_image_count": sp.map(|s| s.image_count),
            "dataset_sources": sp.map(|s| s.sources.clone()).unwrap_or_default(),
        }))
    };

    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A5",
            "COMPLETED",
            "REAL_MODEL",
            &format!(
                "BioCLIP predicted {} ({:.4})",
                if is_non_plant { "uncertain/non-plant" } else { &sci_name },
                top_prob
            ),
            None,
        );
    }

    Ok(A5Result {
        agent: "A5_PlantIdentification".into(),
        execution_mode: "REAL_MODEL".into(),
        is_mock: false,
        real_model_available: true,
        adapter_source: "rust_ort_bioclip25_onnx".into(),
        predicted_botanical_name: if is_non_plant { None } else { Some(sci_name) },
        predicted_common_name: if is_non_plant { None } else { Some(common_name) },
        confidence_score: Some(top_prob),
        botanical_domain_score: Some(domain_score),
        is_uncertain,
        is_unsupported_image: is_non_plant,
        uncertainty_note: uncertainty_note.clone(),
        inference_ms: Some(cls.inference_ms),
        candidate_plants: cls.predictions,
        leaf_details,
        gemini_vision_fallback: None,
        notes: uncertainty_note,
    })
}

pub fn apply_gemini_vision_fallback(
    mut a5: A5Result,
    vis_res: Result<GeminiVisionAnalysis, VisionFallbackError>,
    model_name: &str,
    kb: &KnowledgeBase,
) -> A5Result {
    match vis_res {
        Err(err) => {
            let msg = format!("{err}");
            let safe_note = format!(
                "{} Secondary Gemini Vision fallback is unavailable ({msg}).",
                a5.uncertainty_note
            );
            a5.uncertainty_note = safe_note.clone();
            a5.notes = safe_note;
            a5.gemini_vision_fallback = Some(GeminiFallbackMetadata {
                triggered: true,
                available: false,
                status: "unavailable".into(),
                model: Some(model_name.to_string()),
                contains_plant_or_leaf: None,
                is_blurry_or_unclear: None,
                suggested_scientific_name: None,
                suggested_common_name: None,
                visual_characteristics: None,
                catalog_verified: false,
                note: msg,
            });
            a5
        }
        Ok(vis) => {
            if !vis.contains_plant_or_leaf {
                let reason = if vis.visual_characteristics.trim().is_empty() {
                    "Uploaded image does not appear to depict a plant or leaf specimen.".to_string()
                } else {
                    format!(
                        "The uploaded image does not appear to contain a supported plant or leaf specimen (visual observation: {}). Please upload a clear botanical/leaf photograph.",
                        vis.visual_characteristics.trim()
                    )
                };
                a5.predicted_botanical_name = None;
                a5.predicted_common_name = None;
                a5.is_unsupported_image = true;
                a5.is_uncertain = true;
                a5.leaf_details = None;
                a5.uncertainty_note = reason.clone();
                a5.notes = reason.clone();
                a5.gemini_vision_fallback = Some(GeminiFallbackMetadata {
                    triggered: true,
                    available: true,
                    status: "non_plant_confirmed".into(),
                    model: Some(model_name.to_string()),
                    contains_plant_or_leaf: Some(false),
                    is_blurry_or_unclear: Some(vis.is_blurry_or_unclear),
                    suggested_scientific_name: None,
                    suggested_common_name: None,
                    visual_characteristics: Some(vis.visual_characteristics),
                    catalog_verified: false,
                    note: reason,
                });
                return a5;
            }

            if vis.is_blurry_or_unclear
                || vis.confidence < 0.55
                || (vis.scientific_name.is_none() && vis.common_name.is_none())
            {
                let why = vis
                    .uncertainty_reason
                    .clone()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Image appears blurry, dark, or visually ambiguous".into());
                let msg = format!(
                    "Neither BioCLIP 2.5 nor Gemini Vision could reliably identify this plant ({why}; visual cues: {}). Please upload a clearer, well-lit close-up photo of a single leaf.",
                    vis.visual_characteristics.trim()
                );
                a5.predicted_botanical_name = None;
                a5.predicted_common_name = None;
                a5.is_unsupported_image = true;
                a5.is_uncertain = true;
                a5.leaf_details = None;
                a5.uncertainty_note = msg.clone();
                a5.notes = msg.clone();
                a5.gemini_vision_fallback = Some(GeminiFallbackMetadata {
                    triggered: true,
                    available: true,
                    status: "uncertain_clearer_image_needed".into(),
                    model: Some(model_name.to_string()),
                    contains_plant_or_leaf: Some(true),
                    is_blurry_or_unclear: Some(vis.is_blurry_or_unclear),
                    suggested_scientific_name: vis.scientific_name,
                    suggested_common_name: vis.common_name,
                    visual_characteristics: Some(vis.visual_characteristics),
                    catalog_verified: false,
                    note: msg,
                });
                return a5;
            }

            if let Some(sp) = match_gemini_to_catalog(&vis, kb) {
                let leaf_row = kb.lookup_leaf_by_species(&sp.scientific_name);
                let bio_dom = a5.botanical_domain_score.unwrap_or(0.0) * 100.0;
                let note = format!(
                    "BioCLIP 2.5 reported low botanical domain/confidence ({bio_dom:.1}% domain); secondary Gemini Vision analysis identified {} ({}) at {:.1}% confidence, verified against the 391-species catalog. Supporting visual characteristics: {}",
                    sp.scientific_name,
                    sp.common_name,
                    vis.confidence * 100.0,
                    vis.visual_characteristics.trim()
                );
                a5.adapter_source = "bioclip25_onnx_with_gemini_vision_fallback".into();
                a5.predicted_botanical_name = Some(sp.scientific_name.clone());
                a5.predicted_common_name = Some(sp.common_name.clone());
                a5.confidence_score = Some(vis.confidence);
                a5.is_unsupported_image = false;
                a5.is_uncertain = vis.confidence < 0.75;
                a5.leaf_details = Some(json!({
                    "matched_from": "gemini_vision_fallback + medicinal_plant_dataset/species_catalog.csv",
                    "scientific_name": sp.scientific_name,
                    "common_name": sp.common_name,
                    "botanical_family": sp.botanical_family,
                    "genus": sp.genus,
                    "leaf_shape": sp.leaf_shape,
                    "leaf_margin": sp.leaf_margin,
                    "leaf_texture": sp.leaf_texture,
                    "leaf_color": leaf_row.map(|r| r.leaf_color.clone()).unwrap_or_default(),
                    "plant_part": leaf_row.map(|r| r.plant_part.clone()).unwrap_or_default(),
                    "health_conditions": sp.health_conditions,
                    "medicinal_uses": sp.medicinal_uses,
                    "species_image_count": sp.image_count,
                    "dataset_sources": sp.sources,
                    "gemini_visual_characteristics": vis.visual_characteristics,
                }));
                a5.uncertainty_note = note.clone();
                a5.notes = note.clone();
                a5.gemini_vision_fallback = Some(GeminiFallbackMetadata {
                    triggered: true,
                    available: true,
                    status: "verified_in_catalog".into(),
                    model: Some(model_name.to_string()),
                    contains_plant_or_leaf: Some(true),
                    is_blurry_or_unclear: Some(false),
                    suggested_scientific_name: vis.scientific_name,
                    suggested_common_name: vis.common_name,
                    visual_characteristics: Some(vis.visual_characteristics),
                    catalog_verified: true,
                    note,
                });
                return a5;
            }

            // Plant recognized by Gemini Vision, but not present in the 391-species local catalog.
            let sci_out = vis
                .scientific_name
                .clone()
                .or_else(|| vis.common_name.clone())
                .unwrap_or_else(|| "Unlisted plant species".into());
            let common_out = vis.common_name.clone().unwrap_or_default();
            let note = format!(
                "Secondary Gemini Vision identified a botanical specimen ({sci_out}{}) at {:.1}% confidence, which is not in the 391-species Ayurvedic dataset catalog (no local medicinal catalog entries verified). Supporting visual characteristics: {}",
                if common_out.is_empty() { String::new() } else { format!(" / {common_out}") },
                vis.confidence * 100.0,
                vis.visual_characteristics.trim()
            );
            a5.adapter_source = "gemini_vision_outside_catalog".into();
            a5.predicted_botanical_name = Some(sci_out.clone());
            a5.predicted_common_name = if common_out.is_empty() { None } else { Some(common_out.clone()) };
            a5.confidence_score = Some(vis.confidence);
            a5.is_unsupported_image = false;
            a5.is_uncertain = true;
            a5.leaf_details = Some(json!({
                "matched_from": "gemini_vision_secondary_outside_391_catalog",
                "scientific_name": sci_out,
                "common_name": common_out,
                "gemini_visual_characteristics": vis.visual_characteristics,
            }));
            a5.uncertainty_note = note.clone();
            a5.notes = note.clone();
            a5.gemini_vision_fallback = Some(GeminiFallbackMetadata {
                triggered: true,
                available: true,
                status: "identified_outside_catalog".into(),
                model: Some(model_name.to_string()),
                contains_plant_or_leaf: Some(true),
                is_blurry_or_unclear: Some(false),
                suggested_scientific_name: vis.scientific_name,
                suggested_common_name: vis.common_name,
                visual_characteristics: Some(vis.visual_characteristics),
                catalog_verified: false,
                note,
            });
            a5
        }
    }
}
