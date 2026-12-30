//! A5 - Plant Identification Agent (BioCLIP 2.5 Huge ONNX + 391-species adapter + domain uncertainty checks).

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::agents::a2::A5PayloadMeta;
use crate::knowledge::KnowledgeBase;
use crate::logging::ExecutionTracker;
use crate::models::bioclip::{BioClipEngine, PlantPrediction};
use crate::models::decode_image_with_exif;
use crate::models::plant_domain::{PlantDomainEngine, PlantDomainPrediction};
use crate::multi_plant::{detect_multi_plant_regions, DetectedPlantRegion};
use crate::ood_local::{evaluate_plant_ood_with_detector, ImageDomain, UnifiedOodAssessment};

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
    #[serde(default)]
    pub detected_plants: Vec<DetectedPlantRegion>,
    pub leaf_details: Option<Value>,
    #[serde(default)]
    pub domain_prediction: Option<PlantDomainPrediction>,
    #[serde(default)]
    pub ood_assessment: Option<UnifiedOodAssessment>,
    pub notes: String,
}

pub fn run_a5(
    payload: &A5PayloadMeta,
    plant_bytes: Option<&[u8]>,
    bioclip_engine: Option<&BioClipEngine>,
    kb: &KnowledgeBase,
    tracker: Option<&mut ExecutionTracker>,
) -> Result<A5Result, String> {
    run_a5_with_domain(payload, plant_bytes, bioclip_engine, None, kb, tracker)
}

pub fn run_a5_with_domain(
    payload: &A5PayloadMeta,
    plant_bytes: Option<&[u8]>,
    bioclip_engine: Option<&BioClipEngine>,
    domain_engine: Option<&PlantDomainEngine>,
    kb: &KnowledgeBase,
    tracker: Option<&mut ExecutionTracker>,
) -> Result<A5Result, String> {
    let mut tracker_opt = tracker;
    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A5",
            "STARTED",
            "REAL_MODEL",
            "Starting PlantDomainNet + BioCLIP 2.5 ONNX 391-species identification",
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

    let decoded_img = if let Some(bytes) = plant_bytes {
        match decode_image_with_exif(bytes) {
            Ok(img) => img,
            Err(e) => {
                let err = format!("Failed to decode plant image bytes: {e}");
                if let Some(t) = tracker_opt.as_deref_mut() {
                    t.record_agent_stage("A5", "FAILED", "REAL_MODEL", &err, Some(&err));
                }
                return Err(err);
            }
        }
    } else if let Some(path_str) = &payload.plant_image_path {
        match std::fs::read(Path::new(path_str))
            .map_err(|e| e.to_string())
            .and_then(|b| decode_image_with_exif(&b))
        {
            Ok(img) => img,
            Err(e) => {
                let err = format!("Failed to open {}: {e}", path_str);
                if let Some(t) = tracker_opt.as_deref_mut() {
                    t.record_agent_stage("A5", "FAILED", "REAL_MODEL", &err, Some(&err));
                }
                return Err(err);
            }
        }
    } else {
        let err = "No plant image bytes or valid path provided to A5.".to_string();
        if let Some(t) = tracker_opt.as_deref_mut() {
            t.record_agent_stage("A5", "FAILED", "REAL_MODEL", &err, Some(&err));
        }
        return Err(err);
    };

    let domain_pred = domain_engine.and_then(|de| de.predict_image(&decoded_img).ok());

    let cls = match engine.predict_image(&decoded_img, 5) {
        Ok(c) => c,
        Err(e) => {
            let err = format!("BioCLIP 2.5 inference error: {e}");
            if let Some(t) = tracker_opt.as_deref_mut() {
                t.record_agent_stage("A5", "FAILED", "REAL_MODEL", &err, Some(&err));
            }
            return Err(err);
        }
    };

    finalize_a5_result(
        payload,
        &decoded_img,
        cls,
        domain_pred,
        engine,
        kb,
        tracker_opt,
    )
}

/// Complete A5 using an already-executed single-pass BioCLIP classification + decoded image,
/// eliminating duplicate ViT-H visual encoder forward passes.
pub fn run_a5_with_precomputed(
    payload: &A5PayloadMeta,
    decoded_img: &image::DynamicImage,
    cls: crate::models::bioclip::BioClipClassificationResult,
    bioclip_engine: &BioClipEngine,
    kb: &KnowledgeBase,
    tracker: Option<&mut ExecutionTracker>,
) -> Result<A5Result, String> {
    run_a5_with_precomputed_and_domain(payload, decoded_img, cls, None, bioclip_engine, kb, tracker)
}

pub fn run_a5_with_precomputed_and_domain(
    payload: &A5PayloadMeta,
    decoded_img: &image::DynamicImage,
    cls: crate::models::bioclip::BioClipClassificationResult,
    domain_pred: Option<PlantDomainPrediction>,
    bioclip_engine: &BioClipEngine,
    kb: &KnowledgeBase,
    tracker: Option<&mut ExecutionTracker>,
) -> Result<A5Result, String> {
    let mut tracker_opt = tracker;
    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A5",
            "STARTED",
            "REAL_MODEL",
            "Finalizing A5 from single-pass PlantDomainNet + BioCLIP 2.5 ONNX result",
            None,
        );
    }
    finalize_a5_result(
        payload,
        decoded_img,
        cls,
        domain_pred,
        bioclip_engine,
        kb,
        tracker_opt,
    )
}

fn finalize_a5_result(
    _payload: &A5PayloadMeta,
    decoded_img: &image::DynamicImage,
    cls: crate::models::bioclip::BioClipClassificationResult,
    domain_pred: Option<PlantDomainPrediction>,
    engine: &BioClipEngine,
    kb: &KnowledgeBase,
    mut tracker_opt: Option<&mut ExecutionTracker>,
) -> Result<A5Result, String> {
    let top = cls.predictions.first();
    let second_prob = cls.predictions.get(1).map(|p| p.confidence).unwrap_or(0.0);
    let top_prob = top.map(|p| p.confidence).unwrap_or(0.0);
    let domain_score = cls.botanical_domain_score;
    let sci_name = top.map(|p| p.botanical_name.clone()).unwrap_or_default();
    let common_name = top.map(|p| p.common_name.clone()).unwrap_or_default();

    let mut decision = evaluate_plant_ood_with_detector(
        top.map(|p| p.botanical_name.as_str()),
        top.map(|p| p.common_name.as_str()),
        top_prob,
        domain_score,
        &cls.domain_observation,
        domain_pred.as_ref(),
    );

    let detected_plants =
        detect_multi_plant_regions(&decoded_img, engine, top_prob, second_prob, decision.domain)
            .unwrap_or_default();

    let (adapter_source, pred_botanical, pred_common, leaf_details, final_conf, is_uncertain_final) =
        if detected_plants.len() >= 2 {
            let primary = detected_plants
                .iter()
                .filter(|p| p.predicted_botanical_name.is_some())
                .max_by(|a, b| {
                    a.confidence_score
                        .unwrap_or(0.0)
                        .total_cmp(&b.confidence_score.unwrap_or(0.0))
                })
                .or_else(|| detected_plants.first())
                .unwrap();

            let confirmed_labels: Vec<String> = detected_plants
                .iter()
                .map(
                    |p| match (&p.predicted_botanical_name, &p.predicted_common_name) {
                        (Some(s), Some(c)) if !c.is_empty() => format!(
                            "Plant {}: {} ({}) at {:.1}% [{}]",
                            p.plant_index,
                            c,
                            s,
                            p.confidence_score.unwrap_or(0.0) * 100.0,
                            p.region_label
                        ),
                        (Some(s), _) => format!(
                            "Plant {}: {} at {:.1}% [{}]",
                            p.plant_index,
                            s,
                            p.confidence_score.unwrap_or(0.0) * 100.0,
                            p.region_label
                        ),
                        _ => format!(
                            "Plant {}: Uncertain / Unidentified [{}]",
                            p.plant_index, p.region_label
                        ),
                    },
                )
                .collect();

            decision.is_unsupported_image = false;
            decision.assessment.dataset_status = "multi_plant_regions".into();
            decision.assessment.identification_method =
                "Region segmentation + BioCLIP 2.5 multi-crop ONNX (local)".into();
            decision.assessment.identification_result = format!(
                "{} distinct plant regions evaluated: {}",
                detected_plants.len(),
                confirmed_labels.join("; ")
            );
            decision.note = format!(
                "Detected {} distinguishable plant regions in this image: {}. Each identified species is mapped separately.",
                detected_plants.len(),
                confirmed_labels.join("; ")
            );
            let p_sci = primary.predicted_botanical_name.clone();
            let p_comm = primary.predicted_common_name.clone();
            let p_conf = primary.confidence_score.unwrap_or(top_prob);
            let sp = p_sci
                .as_deref()
                .and_then(|s| kb.lookup_species(s).into_iter().next());
            let details = Some(json!({
                "matched_from": "multi_plant_region_segmentation + bioclip_2_5_ayurvedic",
                "dataset_status": "multi_plant_regions",
                "multi_plant_count": detected_plants.len(),
                "botanical_family": primary.botanical_family.clone().or_else(|| sp.as_ref().map(|s| s.botanical_family.clone())).unwrap_or_default(),
                "medicinal_uses": primary.medicinal_uses.clone().or_else(|| sp.as_ref().map(|s| s.medicinal_uses.clone())).unwrap_or_default(),
                "visible_characteristics": decision.assessment.visible_characteristics,
                "limitations": decision.assessment.limitations,
            }));
            (
                "rust_ort_bioclip25_multi_plant_onnx".to_string(),
                p_sci,
                p_comm,
                details,
                p_conf,
                detected_plants.iter().any(|p| p.is_uncertain),
            )
        } else if decision.allow_catalog_match {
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
            let details = top.map(|t| {
                json!({
                    "matched_from": "bioclip_2_5_ayurvedic + medicinal_plant_dataset/species_catalog.csv",
                    "dataset_status": decision.assessment.dataset_status,
                    "image_domain": decision.assessment.image_domain,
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
                    "visible_characteristics": decision.assessment.visible_characteristics,
                    "zero_shot_1357_candidates": cls.zero_shot_1357_candidates,
                    "limitations": decision.assessment.limitations,
                })
            });
            (
                "rust_ort_bioclip25_onnx".to_string(),
                Some(sci_name.clone()),
                Some(common_name.clone()),
                details,
                top_prob,
                decision.is_uncertain,
            )
        } else if decision.domain == ImageDomain::Plant {
            let group_label = decision
                .broad_taxon_label
                .clone()
                .unwrap_or_else(|| "Unlisted plant specimen".to_string());
            let zs_top = cls.zero_shot_1357_candidates.first();
            if let Some(cand) = zs_top {
                if cand.confidence >= 0.15 {
                    decision.assessment.additional_information = format!(
                        "Zero-shot 1,357 Ayurveda index fallback top candidate: {} ({}) — {:.1}% (lower accuracy than fine-tuned 391-species head).",
                        cand.botanical_name,
                        cand.common_name,
                        cand.confidence * 100.0
                    );
                }
            }
            let details = Some(json!({
                "matched_from": if cls.zero_shot_1357_candidates.is_empty() {
                    "bioclip25_open_set_broad_taxonomy"
                } else {
                    "bioclip25_open_set_broad_taxonomy + zero_shot_1357_fallback"
                },
                "dataset_status": decision.assessment.dataset_status,
                "image_domain": decision.assessment.image_domain,
                "taxonomic_group": group_label,
                "visible_characteristics": decision.assessment.visible_characteristics,
                "additional_information": decision.assessment.additional_information,
                "zero_shot_1357_candidates": cls.zero_shot_1357_candidates,
                "limitations": decision.assessment.limitations,
            }));
            (
                "rust_ort_bioclip25_ood_open_set".to_string(),
                None,
                Some(format!("Plant outside 391-species catalog ({group_label})")),
                details,
                top_prob,
                decision.is_uncertain,
            )
        } else {
            (
                "rust_ort_bioclip25_ood_domain_guard".to_string(),
                None,
                None,
                None,
                top_prob,
                decision.is_uncertain,
            )
        };

    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A5",
            "COMPLETED",
            "REAL_MODEL",
            &format!(
                "BioCLIP domain={} multi_plants={} allow_catalog={} ({:.4})",
                decision.domain.as_str(),
                detected_plants.len(),
                decision.allow_catalog_match,
                final_conf
            ),
            None,
        );
    }

    Ok(A5Result {
        agent: "A5_PlantIdentification".into(),
        execution_mode: "REAL_MODEL".into(),
        is_mock: false,
        real_model_available: true,
        adapter_source,
        predicted_botanical_name: pred_botanical,
        predicted_common_name: pred_common,
        confidence_score: Some(final_conf),
        botanical_domain_score: Some(domain_score),
        is_uncertain: is_uncertain_final,
        is_unsupported_image: decision.is_unsupported_image,
        uncertainty_note: decision.note.clone(),
        inference_ms: Some(cls.inference_ms),
        candidate_plants: if decision.is_unsupported_image {
            Vec::new()
        } else {
            cls.predictions
        },
        detected_plants,
        leaf_details,
        domain_prediction: domain_pred,
        ood_assessment: Some(decision.assessment),
        notes: decision.note,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;

    #[test]
    fn test_a5_unavailable_engine_records_failure_in_tracker() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = AppConfig::from_root(tmp.path());
        let kb = KnowledgeBase::load(&cfg);
        let mut tracker = ExecutionTracker::new("plant_only", tmp.path());
        let payload = A5PayloadMeta {
            plant_image_meta: None,
            plant_image_path: None,
            has_plant_bytes: true,
            preprocessing: json!({}),
        };

        let err = run_a5(&payload, Some(b"bytes"), None, &kb, Some(&mut tracker)).unwrap_err();
        assert!(err.contains("BioCLIP 2.5 ONNX engine is not loaded"));

        let trace = tracker.to_value();
        assert_eq!(trace["agents"]["A5"]["status"], "Failed");
        assert_eq!(trace["agents"]["A5"]["execution_mode"], "REAL_MODEL");
        assert!(trace["agents"]["A5"]["error_message"]
            .as_str()
            .unwrap()
            .contains("BioCLIP 2.5 ONNX engine is not loaded"));
    }
}
