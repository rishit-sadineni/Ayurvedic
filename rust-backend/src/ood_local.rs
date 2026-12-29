//! Shared local Out-of-Domain (OOD) image intelligence layer.
//!
//! Uses only existing local ONNX models (`BioCLIP 2.5` visual/text encoders and
//! `DenseNet201`) plus deterministic visual-quality metrics to:
//! 1. Classify image domain (`Plant`, `Human skin`, `Other object`, `Unclear image`).
//! 2. Handle plants outside the 391-species catalog cleanly without rejecting them
//!    or inventing medicinal uses.
//! 3. Prevent forcing non-skin objects, normal skin, unclear photos, or unknown skin
//!    conditions into DenseNet201's 12 disease classes, while surfacing observable
//!    visual descriptors and clear medical safety limitations.

use crate::models::bioclip::{ImageDomainObservation, ZeroShotScore};
use crate::models::plant_domain::PlantDomainPrediction;
use serde::{Deserialize, Serialize};

/// Supported top-level image domains routed by the shared OOD layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImageDomain {
    Plant,
    HumanSkin,
    OtherObject,
    UnclearImage,
}

impl ImageDomain {
    pub fn as_str(&self) -> &'static str {
        match self {
            ImageDomain::Plant => "Plant",
            ImageDomain::HumanSkin => "Human skin",
            ImageDomain::OtherObject => "Other object",
            ImageDomain::UnclearImage => "Unclear image",
        }
    }
}

/// Unified structured OOD assessment returned by both Plant (A5) and Skin (A4) agents.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnifiedOodAssessment {
    pub image_domain: String,
    pub identification_result: String,
    pub scientific_name: Option<String>,
    pub taxonomic_or_clinical_group: Option<String>,
    pub identification_method: String,
    pub dataset_status: String,
    pub confidence_or_uncertainty: String,
    pub visible_characteristics: Vec<String>,
    pub additional_information: String,
    pub limitations: String,
    pub urgent_medical_warning: bool,
}

/// Decision returned after evaluating a BioCLIP 2.5 prediction with local OOD cues.
#[derive(Debug, Clone)]
pub struct PlantOodDecision {
    pub domain: ImageDomain,
    pub allow_catalog_match: bool,
    pub is_uncertain: bool,
    pub is_unsupported_image: bool,
    pub broad_taxon_label: Option<String>,
    pub broad_taxon_score: Option<f32>,
    pub note: String,
    pub assessment: UnifiedOodAssessment,
}

/// Decision returned after evaluating a DenseNet201 prediction with local OOD cues.
#[derive(Debug, Clone)]
pub struct SkinOodDecision {
    pub domain: ImageDomain,
    pub suppress_class_diagnosis: bool,
    pub urgent_warning: bool,
    pub visible_features: Vec<String>,
    pub note: String,
    pub assessment: UnifiedOodAssessment,
}

const PLANT_ACCEPT_CONF: f32 = 0.55;
const PLANT_DOMAIN_FLOOR: f32 = 0.40;
const SKIN_ACCEPT_CONF: f32 = 0.55;

/// Determine image domain (`Plant`, `Human skin`, `Other object`, `Unclear image`)
/// from BioCLIP domain probabilities + image sharpness/contrast telemetry.
pub fn classify_image_domain(obs: &ImageDomainObservation) -> ImageDomain {
    classify_image_domain_with_detector(None, Some(obs)).0
}

/// Consensus domain routing combining dedicated calibrated `PlantDomainNet` (primary) with
/// BioCLIP zero-shot broad-taxon & visual clarity verification (secondary/fallback).
pub fn classify_image_domain_with_detector(
    detector_opt: Option<&PlantDomainPrediction>,
    obs_opt: Option<&ImageDomainObservation>,
) -> (ImageDomain, bool) {
    if let Some(det) = detector_opt {
        if det.domain == "Unclear image" {
            return (ImageDomain::UnclearImage, true);
        }
        if det.domain == "Plant" {
            return (ImageDomain::Plant, det.is_uncertain);
        }
        if det.is_uncertain || det.needs_verification {
            if det.spatial_plant_coverage >= 0.22 && det.human_skin_prob < 0.72 {
                return (ImageDomain::Plant, true);
            }
            if let Some(obs) = obs_opt {
                let top_taxon_score = obs.broad_plant_taxa.first().map(|t| t.score).unwrap_or(0.0);
                if (obs.plant_score >= 0.35 || top_taxon_score >= 0.42)
                    && det.human_skin_prob < 0.72
                {
                    return (ImageDomain::Plant, true);
                }
            }
        }
        if det.domain == "Human skin" {
            return (ImageDomain::HumanSkin, det.is_uncertain);
        }
        return (ImageDomain::OtherObject, det.is_uncertain);
    }

    let Some(obs) = obs_opt else {
        return (ImageDomain::UnclearImage, true);
    };

    // Severe technical blur/exposure loss when CLIP also flags unclear or lacks domain strength.
    let extreme_exposure = obs.mean_brightness < 0.04 || obs.mean_brightness > 0.97;
    let flat_uniform = obs.contrast_std < 3.0;
    let very_blurry = obs.sharpness_score < 2.2;
    let top_semantic = obs.plant_score.max(obs.skin_score).max(obs.other_score);

    if flat_uniform
        || extreme_exposure
        || (very_blurry && obs.unclear_score >= 0.25)
        || (obs.unclear_score >= 0.48 && top_semantic < 0.45)
        || (very_blurry && top_semantic < 0.52)
    {
        return (ImageDomain::UnclearImage, true);
    }

    if obs.plant_score >= obs.skin_score
        && obs.plant_score >= obs.other_score
        && obs.plant_score >= 0.30
    {
        (ImageDomain::Plant, false)
    } else if obs.skin_score > obs.plant_score
        && obs.skin_score >= obs.other_score
        && obs.skin_score >= 0.30
    {
        // Guard against single-prompt CLIP false positives when broad floral/botanical prompt is strong
        if let Some(t) = obs.broad_plant_taxa.first() {
            if (t.label.contains("Flowering Plant") || t.label.contains("Broadleaf"))
                && t.score >= 0.55
                && obs.skin_score < 0.75
                && obs.plant_score >= 0.22
            {
                return (ImageDomain::Plant, true);
            }
        }
        (ImageDomain::HumanSkin, false)
    } else if obs.other_score > obs.plant_score && obs.other_score > obs.skin_score {
        (ImageDomain::OtherObject, false)
    } else if obs.plant_score >= obs.skin_score && obs.plant_score >= 0.22 {
        (ImageDomain::Plant, true)
    } else if obs.skin_score > obs.plant_score && obs.skin_score >= 0.22 {
        (ImageDomain::HumanSkin, true)
    } else {
        (ImageDomain::UnclearImage, true)
    }
}

fn quality_observations(obs: &ImageDomainObservation) -> Vec<String> {
    let mut notes = Vec::new();
    notes.push(format!(
        "Domain likelihoods (BioCLIP zero-shot): Plant {:.1}%, Human skin {:.1}%, Other object {:.1}%, Unclear {:.1}%",
        obs.plant_score * 100.0,
        obs.skin_score * 100.0,
        obs.other_score * 100.0,
        obs.unclear_score * 100.0
    ));
    notes.push(format!(
        "Image quality metrics: mean brightness {:.2}, contrast std {:.1}, edge sharpness {:.1}",
        obs.mean_brightness, obs.contrast_std, obs.sharpness_score
    ));
    notes
}

fn top_broad_taxon(obs: &ImageDomainObservation) -> Option<&ZeroShotScore> {
    obs.broad_plant_taxa.first()
}

/// Evaluate BioCLIP 2.5 plant classification alongside open-set domain & broad-taxon scores.
pub fn evaluate_plant_ood(
    top_botanical: Option<&str>,
    top_common: Option<&str>,
    top_conf: f32,
    botanical_domain_score: f32,
    obs: &ImageDomainObservation,
) -> PlantOodDecision {
    evaluate_plant_ood_with_detector(
        top_botanical,
        top_common,
        top_conf,
        botanical_domain_score,
        obs,
        None,
    )
}

/// Evaluate plant identification using calibrated `PlantDomainNet` (primary) plus
/// BioCLIP zero-shot broad-taxon verification (secondary fallback).
pub fn evaluate_plant_ood_with_detector(
    top_botanical: Option<&str>,
    top_common: Option<&str>,
    top_conf: f32,
    botanical_domain_score: f32,
    obs: &ImageDomainObservation,
    detector_opt: Option<&PlantDomainPrediction>,
) -> PlantOodDecision {
    let (domain, domain_uncertain) = classify_image_domain_with_detector(detector_opt, Some(obs));
    let mut characteristics = quality_observations(obs);
    if let Some(det) = detector_opt {
        characteristics.insert(
            0,
            format!(
                "Dedicated domain detector ({}): Plant {:.1}%, Human skin {:.1}%, Non-plant {:.1}% | spatial plant coverage {:.0}%",
                det.model_name,
                det.plant_prob * 100.0,
                det.human_skin_prob * 100.0,
                det.non_plant_prob * 100.0,
                det.spatial_plant_coverage * 100.0
            ),
        );
        if det.flower_score >= 0.40 || det.leaf_score >= 0.40 {
            characteristics.push(format!(
                "Botanical morphology cues: flower {:.1}%, leaf {:.1}%",
                det.flower_score * 100.0,
                det.leaf_score * 100.0
            ));
        }
        if det.multi_plant_detected {
            characteristics.push(format!(
                "Multiple distinct plant regions localized ({} regions)",
                det.plant_regions.len()
            ));
        }
    }
    let top_taxon = top_broad_taxon(obs);
    if let Some(t) = top_taxon {
        characteristics.push(format!(
            "Top broad botanical group (BioCLIP zero-shot): {} ({:.1}%)",
            t.label,
            t.score * 100.0
        ));
    }

    let limitation_msg = "Zero-API local mode uses dedicated calibrated PlantDomainNet ONNX (domain + spatial region detection) followed by BioCLIP 2.5 (391 trained Ayurvedic species + zero-shot broad botanical prompts). Specimens outside the 391 species are identified at broad morphological/taxonomic level rather than exact species, and no medicinal uses are inferred beyond the verified catalog.";
    let eff_plant_p = detector_opt
        .map(|d| d.plant_prob)
        .unwrap_or(obs.plant_score);
    let eff_skin_p = detector_opt
        .map(|d| d.human_skin_prob)
        .unwrap_or(obs.skin_score);
    let eff_other_p = detector_opt
        .map(|d| d.non_plant_prob)
        .unwrap_or(obs.other_score);

    // 1. Unclear / severely blurry or flat images
    if domain == ImageDomain::UnclearImage {
        return PlantOodDecision {
            domain,
            allow_catalog_match: false,
            is_uncertain: true,
            is_unsupported_image: true,
            broad_taxon_label: None,
            broad_taxon_score: None,
            note: "Image quality appears too blurry, dark, overexposed, or low-detail for reliable botanical identification. Please upload a clearer, well-lit, focused photo of the plant.".into(),
            assessment: UnifiedOodAssessment {
                image_domain: domain.as_str().into(),
                identification_result: "Unclear image — cannot confirm plant specimen".into(),
                scientific_name: None,
                taxonomic_or_clinical_group: None,
                identification_method: "BioCLIP 2.5 domain & quality check (local, no API key)".into(),
                dataset_status: "unclear_image".into(),
                confidence_or_uncertainty: format!(
                    "Uncertain / low visual clarity (sharpness {:.1}, unclear score {:.1}%)",
                    obs.sharpness_score,
                    obs.unclear_score * 100.0
                ),
                visible_characteristics: characteristics,
                additional_information: "Capture a sharp, evenly lit close-up against a plain background before interpreting botanical traits.".into(),
                limitations: limitation_msg.into(),
                urgent_medical_warning: false,
            },
        };
    }

    // 2. Clearly non-plant object or human skin uploaded in plant slot
    if domain == ImageDomain::OtherObject || domain == ImageDomain::HumanSkin {
        let label = if domain == ImageDomain::HumanSkin {
            "Human skin (not a medicinal plant specimen)"
        } else {
            "Non-plant object (outside botanical domain)"
        };
        return PlantOodDecision {
            domain,
            allow_catalog_match: false,
            is_uncertain: domain_uncertain,
            is_unsupported_image: true,
            broad_taxon_label: None,
            broad_taxon_score: None,
            note: format!(
                "Image domain checks indicate '{}' rather than a plant specimen (Plant {:.1}%, Other {:.1}%, Skin {:.1}%). Refusing to force a 391-species plant label.",
                domain.as_str(),
                eff_plant_p * 100.0,
                eff_other_p * 100.0,
                eff_skin_p * 100.0
            ),
            assessment: UnifiedOodAssessment {
                image_domain: domain.as_str().into(),
                identification_result: label.into(),
                scientific_name: None,
                taxonomic_or_clinical_group: None,
                identification_method: if detector_opt.is_some() {
                    "PlantDomainNet ONNX + BioCLIP fallback verification (local, no API key)".into()
                } else {
                    "BioCLIP 2.5 shared domain check (local, no API key)".into()
                },
                dataset_status: "non_plant_domain".into(),
                confidence_or_uncertainty: format!(
                    "Non-plant domain detected ({:.1}% plant vs {:.1}% other / {:.1}% skin)",
                    eff_plant_p * 100.0,
                    eff_other_p * 100.0,
                    eff_skin_p * 100.0
                ),
                visible_characteristics: characteristics,
                additional_information: if domain == ImageDomain::HumanSkin {
                    "If this image shows a skin concern, please submit it under Skin Analysis.".into()
                } else {
                    "Upload a clear photograph of plant leaves, stems, flowers, or whole botanical specimens.".into()
                },
                limitations: limitation_msg.into(),
                urgent_medical_warning: false,
            },
        };
    }

    // 3. Domain is Plant — allow catalog match when dedicated PlantDomainNet OR BioCLIP domain supports plant + top species score is confident.
    let detector_confirms_plant = detector_opt
        .map(|d| d.domain == "Plant" && d.plant_prob >= 0.45)
        .unwrap_or(false);
    let domain_ok = botanical_domain_score >= PLANT_DOMAIN_FLOOR
        || obs.plant_score >= 0.60
        || detector_confirms_plant;
    let in_catalog_confident = top_conf >= PLANT_ACCEPT_CONF && domain_ok;

    // Also inspect whether top broad taxon strongly points to non-leaf-catalog morphology (e.g. Cactus, Fern, Conifer, Palm, Grass)
    let taxon_label = top_taxon.map(|t| t.label.clone());
    let taxon_score = top_taxon.map(|t| t.score);
    let morph_outside_catalog = top_conf < 0.62
        && top_taxon
            .map(|t| {
                t.score >= 0.55
                    && (t.label.contains("Cactus")
                        || t.label.contains("Succulent")
                        || t.label.contains("Conifer")
                        || t.label.contains("Palm")
                        || t.label.contains("Fern")
                        || t.label.contains("Grass")
                        || t.label.contains("Orchid")
                        || t.label.contains("Aquatic"))
            })
            .unwrap_or(false);

    if in_catalog_confident && !morph_outside_catalog {
        let sci = top_botanical.unwrap_or("Unknown").to_string();
        let display = match top_common {
            Some(c) if !c.is_empty() => format!("{} ({})", sci, c),
            _ => sci.clone(),
        };
        return PlantOodDecision {
            domain: ImageDomain::Plant,
            allow_catalog_match: true,
            is_uncertain: false,
            is_unsupported_image: false,
            broad_taxon_label: taxon_label,
            broad_taxon_score: taxon_score,
            note: format!(
                "High-confidence BioCLIP 2.5 match ({:.1}%) within the 391-species Ayurvedic classifier.",
                top_conf * 100.0
            ),
            assessment: UnifiedOodAssessment {
                image_domain: ImageDomain::Plant.as_str().into(),
                identification_result: display,
                scientific_name: Some(sci),
                taxonomic_or_clinical_group: top_taxon.map(|t| t.label.clone()),
                identification_method: "BioCLIP 2.5 391-species Ayurvedic classifier (local ONNX)".into(),
                dataset_status: "in_391_species_catalog".into(),
                confidence_or_uncertainty: format!("{:.1}% species confidence", top_conf * 100.0),
                visible_characteristics: characteristics,
                additional_information: "Matched against the verified 391-species botanical catalog.".into(),
                limitations: "Automated visual classification cannot confirm safety for ingestion or replace botanical/clinical verification.".into(),
                urgent_medical_warning: false,
            },
        };
    }

    // Plant detected, but absent from or uncertain within the 391-species dataset (e.g., Cactus or unfamiliar plant)
    let broad_desc = top_taxon
        .map(|t| format!("{} ({:.1}%)", t.label, t.score * 100.0))
        .unwrap_or_else(|| "Unclassified plant specimen".into());
    let ref_candidate = top_botanical
        .map(|b| {
            format!(
                "Nearest 391-species reference (low certainty / not confirmed): {} ({:.1}%)",
                b,
                top_conf * 100.0
            )
        })
        .unwrap_or_default();
    if !ref_candidate.is_empty() {
        characteristics.push(ref_candidate);
    }

    PlantOodDecision {
        domain: ImageDomain::Plant,
        allow_catalog_match: false,
        is_uncertain: true,
        is_unsupported_image: false,
        broad_taxon_label: taxon_label,
        broad_taxon_score: taxon_score,
        note: format!(
            "Plant specimen recognized locally ({:.1}% plant likelihood), but it is outside or ambiguous within the 391-species Ayurvedic catalog (best 391-species score {:.1}%, domain margin {:.1}%). Broad group: {}. No unverified species or medicinal claims fabricated.",
            eff_plant_p * 100.0,
            top_conf * 100.0,
            botanical_domain_score * 100.0,
            broad_desc
        ),
        assessment: UnifiedOodAssessment {
            image_domain: ImageDomain::Plant.as_str().into(),
            identification_result: format!("Recognized plant outside 391-species catalog — {}", broad_desc),
            scientific_name: None,
            taxonomic_or_clinical_group: top_taxon.map(|t| t.label.clone()),
            identification_method: if detector_opt.is_some() {
                "PlantDomainNet ONNX + BioCLIP 2.5 open-set broad taxonomic scoring (local)".into()
            } else {
                "BioCLIP 2.5 open-set domain + broad taxonomic scoring (local ONNX, no API key)".into()
            },
            dataset_status: "outside_or_uncertain_391_species_catalog".into(),
            confidence_or_uncertainty: format!(
                "Plant domain confirmed ({:.1}%), exact 391-species match uncertain ({:.1}%)",
                eff_plant_p * 100.0,
                top_conf * 100.0
            ),
            visible_characteristics: characteristics,
            additional_information: "This specimen appears to be a genuine plant that is not represented cleanly in the 391-species Ayurvedic leaf dataset, so exact species and medicinal catalog entries are intentionally withheld.".into(),
            limitations: limitation_msg.into(),
            urgent_medical_warning: false,
        },
    }
}

/// Evaluate DenseNet201 skin classification alongside BioCLIP zero-shot domain and skin-feature scores.
pub fn evaluate_skin_ood(
    top_label: Option<&str>,
    top_conf: f32,
    obs_opt: Option<&ImageDomainObservation>,
) -> SkinOodDecision {
    evaluate_skin_ood_with_detector(top_label, top_conf, obs_opt, None)
}

/// Evaluate skin screening using `PlantDomainNet` (when available) + BioCLIP OOD observer.
pub fn evaluate_skin_ood_with_detector(
    top_label: Option<&str>,
    top_conf: f32,
    obs_opt: Option<&ImageDomainObservation>,
    detector_opt: Option<&PlantDomainPrediction>,
) -> SkinOodDecision {
    let limitation_msg = "Skin analysis is strictly educational/screening support, not a medical diagnosis. In zero-API local mode, visual skin descriptors come from BioCLIP zero-shot visual prompts alongside the 12-class DenseNet201 model; an image alone cannot diagnose dermatological disease.";

    if obs_opt.is_none() && detector_opt.is_none() {
        // Fallback when BioCLIP encoder is unavailable — rely conservatively on DenseNet201 threshold.
        let suppress = top_conf < SKIN_ACCEPT_CONF || top_label.is_none();
        let ident = if suppress {
            "Uncertain skin appearance (within 12 trained classes threshold not met)".to_string()
        } else {
            top_label.unwrap_or("Unknown").to_string()
        };
        return SkinOodDecision {
            domain: ImageDomain::HumanSkin,
            suppress_class_diagnosis: suppress,
            urgent_warning: false,
            visible_features: Vec::new(),
            note: if suppress {
                "DenseNet201 confidence was below threshold; refusing to force a 12-class skin diagnosis.".into()
            } else {
                format!(
                    "DenseNet201 prediction ({:.1}% confidence); BioCLIP OOD observer unavailable.",
                    top_conf * 100.0
                )
            },
            assessment: UnifiedOodAssessment {
                image_domain: ImageDomain::HumanSkin.as_str().into(),
                identification_result: ident,
                scientific_name: None,
                taxonomic_or_clinical_group: top_label.filter(|_| !suppress).map(|s| s.to_string()),
                identification_method: "DenseNet201 12-class ONNX classifier".into(),
                dataset_status: if suppress {
                    "outside_or_ambiguous_12_classes"
                } else {
                    "in_12_skin_classes"
                }
                .into(),
                confidence_or_uncertainty: format!(
                    "{:.1}% DenseNet201 top score",
                    top_conf * 100.0
                ),
                visible_characteristics: Vec::new(),
                additional_information:
                    "Consult a licensed dermatologist or physician for evaluation.".into(),
                limitations: limitation_msg.into(),
                urgent_medical_warning: false,
            },
        };
    };

    let (domain, _) = classify_image_domain_with_detector(detector_opt, obs_opt);
    let mut visible_features: Vec<String> = Vec::new();
    let mut urgent_warning = false;
    let mut top_normal_score = 0.0_f32;
    let mut top_lesion_score = 0.0_f32;
    let eff_plant_p = detector_opt
        .map(|d| d.plant_prob)
        .or_else(|| obs_opt.map(|o| o.plant_score))
        .unwrap_or(0.0);
    let eff_skin_p = detector_opt
        .map(|d| d.human_skin_prob)
        .or_else(|| obs_opt.map(|o| o.skin_score))
        .unwrap_or(0.0);
    let eff_other_p = detector_opt
        .map(|d| d.non_plant_prob)
        .or_else(|| obs_opt.map(|o| o.other_score))
        .unwrap_or(0.0);
    let eff_brightness = detector_opt
        .map(|d| d.mean_brightness)
        .or_else(|| obs_opt.map(|o| o.mean_brightness))
        .unwrap_or(0.5);
    let eff_contrast = detector_opt
        .map(|d| d.contrast_std)
        .or_else(|| obs_opt.map(|o| o.contrast_std))
        .unwrap_or(32.0);
    let eff_sharpness = detector_opt
        .map(|d| d.sharpness_score)
        .or_else(|| obs_opt.map(|o| o.sharpness_score))
        .unwrap_or(12.0);
    let eff_unclear = obs_opt.map(|o| o.unclear_score).unwrap_or(0.0);

    if let Some(obs) = obs_opt {
        for feat in &obs.skin_visual_features {
            if feat.group == "normal_skin" {
                top_normal_score = top_normal_score.max(feat.score);
            } else {
                top_lesion_score = top_lesion_score.max(feat.score);
            }
            if feat.score >= 0.14 {
                visible_features.push(format!("{} ({:.1}%)", feat.label, feat.score * 100.0));
                if feat.urgent_hint && feat.score >= 0.25 {
                    urgent_warning = true;
                }
            }
        }
    }
    if let Some(det) = detector_opt {
        visible_features.insert(
            0,
            format!(
                "Dedicated domain detector ({}): Human skin {:.1}%, Plant {:.1}%, Non-plant {:.1}%",
                det.model_name,
                det.human_skin_prob * 100.0,
                det.plant_prob * 100.0,
                det.non_plant_prob * 100.0
            ),
        );
    }
    if visible_features.is_empty() {
        if let Some(obs) = obs_opt {
            visible_features = quality_observations(obs);
        }
    } else {
        visible_features.push(format!(
            "Image clarity: brightness {:.2}, sharpness {:.1}",
            eff_brightness, eff_sharpness
        ));
    }

    // 1. Blurry / dark / flat image -> Unclear image
    if domain == ImageDomain::UnclearImage {
        return SkinOodDecision {
            domain,
            suppress_class_diagnosis: true,
            urgent_warning: false,
            visible_features,
            note: "Uploaded skin image is too blurry, dark, overexposed, or lacking focus for reliable visual assessment. Please provide a well-lit, focused photo.".into(),
            assessment: UnifiedOodAssessment {
                image_domain: domain.as_str().into(),
                identification_result: "Unclear image — unable to assess skin features reliably".into(),
                scientific_name: None,
                taxonomic_or_clinical_group: None,
                identification_method: "Shared domain & clarity check (local, no API key)".into(),
                dataset_status: "unclear_image".into(),
                confidence_or_uncertainty: format!(
                    "Low clarity (sharpness {:.1}, unclear score {:.1}%)",
                    eff_sharpness,
                    eff_unclear * 100.0
                ),
                visible_characteristics: vec![format!(
                    "Brightness {:.2}, contrast std {:.1}, sharpness {:.1}",
                    eff_brightness, eff_contrast, eff_sharpness
                )],
                additional_information: "If you are experiencing acute pain, fever, rapid spreading redness, bleeding, or swelling, seek in-person medical care promptly.".into(),
                limitations: limitation_msg.into(),
                urgent_medical_warning: false,
            },
        };
    }

    // 2. Non-skin object (e.g., car, plant, furniture) uploaded into skin module
    if domain == ImageDomain::OtherObject || domain == ImageDomain::Plant {
        return SkinOodDecision {
            domain,
            suppress_class_diagnosis: true,
            urgent_warning: false,
            visible_features: visible_features.clone(),
            note: format!(
                "Image domain check indicates '{}' rather than visible human skin (Skin {:.1}%, Plant {:.1}%, Other {:.1}%). Suppressing DenseNet201 disease classes so an unrelated object is never mislabeled as a skin condition.",
                domain.as_str(),
                eff_skin_p * 100.0,
                eff_plant_p * 100.0,
                eff_other_p * 100.0
            ),
            assessment: UnifiedOodAssessment {
                image_domain: domain.as_str().into(),
                identification_result: format!("Not recognized as human skin ({})", domain.as_str()),
                scientific_name: None,
                taxonomic_or_clinical_group: None,
                identification_method: "Shared domain check (local, no API key)".into(),
                dataset_status: "non_skin_domain".into(),
                confidence_or_uncertainty: format!(
                    "Human skin likelihood low ({:.1}%)",
                    eff_skin_p * 100.0
                ),
                visible_characteristics: visible_features,
                additional_information: if domain == ImageDomain::Plant {
                    "This image looks like plant material; use Plant Identification if inspecting a botanical specimen.".into()
                } else {
                    "Please upload a focused photograph of the affected skin area.".into()
                },
                limitations: limitation_msg.into(),
                urgent_medical_warning: false,
            },
        };
    }

    // 3. Domain is Human Skin: check normal-looking skin vs ambiguous/outside-12-class condition vs in-dataset class
    let normal_skin_leads = top_normal_score > 0.28 && top_normal_score >= top_lesion_score * 1.15;

    if normal_skin_leads && top_conf < 0.85 {
        return SkinOodDecision {
            domain: ImageDomain::HumanSkin,
            suppress_class_diagnosis: true,
            urgent_warning: false,
            visible_features: visible_features.clone(),
            note: format!(
                "Visible skin appears largely normal / unremarkable in local visual feature scoring ({:.1}% normal-skin cue vs {:.1}% lesion cues). DenseNet201 12-disease label is withheld so healthy skin is not forced into a disease class.",
                top_normal_score * 100.0,
                top_lesion_score * 100.0
            ),
            assessment: UnifiedOodAssessment {
                image_domain: ImageDomain::HumanSkin.as_str().into(),
                identification_result: "Visible human skin — no strong lesion signature detected".into(),
                scientific_name: None,
                taxonomic_or_clinical_group: Some("Normal-appearing skin / non-diagnostic".into()),
                identification_method: "DenseNet201 + BioCLIP OOD skin-feature observer (local ONNX)".into(),
                dataset_status: "normal_appearing_or_minimal_lesion".into(),
                confidence_or_uncertainty: format!(
                    "Human skin confirmed ({:.1}%), no confident 12-class disease pattern",
                    eff_skin_p * 100.0
                ),
                visible_characteristics: visible_features,
                additional_information: "If you have localized itching, pain, or subtle changes not captured clearly in this photo, consult a clinician.".into(),
                limitations: limitation_msg.into(),
                urgent_medical_warning: false,
            },
        };
    }

    if top_conf < SKIN_ACCEPT_CONF || top_label.is_none() {
        return SkinOodDecision {
            domain: ImageDomain::HumanSkin,
            suppress_class_diagnosis: true,
            urgent_warning,
            visible_features: visible_features.clone(),
            note: format!(
                "Human skin is visible ({:.1}% skin likelihood), but DenseNet201 top score ({:.1}%) is below the {:.0}% confidence threshold. This appearance may belong to a skin condition outside the 12 trained classes. Observable features are reported without forcing an unverified diagnosis.",
                eff_skin_p * 100.0,
                top_conf * 100.0,
                SKIN_ACCEPT_CONF * 100.0
            ),
            assessment: UnifiedOodAssessment {
                image_domain: ImageDomain::HumanSkin.as_str().into(),
                identification_result: "Visible skin pattern outside / uncertain within the 12 trained classes".into(),
                scientific_name: None,
                taxonomic_or_clinical_group: Some("Outside or uncertain within DenseNet201 12 classes".into()),
                identification_method: "DenseNet201 12-class ONNX + BioCLIP visual feature descriptors".into(),
                dataset_status: "outside_or_ambiguous_12_classes".into(),
                confidence_or_uncertainty: format!(
                    "Uncertain 12-class match ({:.1}% top score; condition may be outside training set)",
                    top_conf * 100.0
                ),
                visible_characteristics: visible_features,
                additional_information: if urgent_warning {
                    "Observable blistering, crusting, or swelling was flagged visually. Seek prompt evaluation from a dermatologist or healthcare clinician, especially if painful, warm, spreading, or accompanied by fever.".into()
                } else {
                    "Please consult a qualified dermatologist or primary clinician for an accurate examination.".into()
                },
                limitations: limitation_msg.into(),
                urgent_medical_warning: urgent_warning,
            },
        };
    }

    // 4. Confident DenseNet201 prediction on confirmed Human skin
    let label = top_label.unwrap_or("Unknown").to_string();
    SkinOodDecision {
        domain: ImageDomain::HumanSkin,
        suppress_class_diagnosis: false,
        urgent_warning,
        visible_features: visible_features.clone(),
        note: format!(
            "DenseNet201 12-class screening signal: {} ({:.1}% confidence) on verified human skin ({:.1}%). Educational visual pattern match only — not a medical diagnosis.",
            label,
            top_conf * 100.0,
            eff_skin_p * 100.0
        ),
        assessment: UnifiedOodAssessment {
            image_domain: ImageDomain::HumanSkin.as_str().into(),
            identification_result: format!("Possible {} pattern (12-class classifier signal)", label),
            scientific_name: None,
            taxonomic_or_clinical_group: Some(label),
            identification_method: "DenseNet201 12-class ONNX + BioCLIP OOD domain/feature verification".into(),
            dataset_status: "in_12_skin_classes".into(),
            confidence_or_uncertainty: format!("{:.1}% 12-class screening score", top_conf * 100.0),
            visible_characteristics: visible_features,
            additional_information: if urgent_warning {
                "Observable blistering, crusting, or swelling was also noted; seek timely medical assessment if symptoms are severe or worsening.".into()
            } else {
                "Discuss these visual findings with a dermatologist or healthcare provider before starting any treatment.".into()
            },
            limitations: limitation_msg.into(),
            urgent_medical_warning: urgent_warning,
        },
    }
}

/// Target pipeline chosen automatically for an untyped uploaded image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutoImageTarget {
    Plant,
    HumanSkin,
    UnsupportedOther,
    UnclearOrAmbiguous,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoImageRoutingDecision {
    pub target: AutoImageTarget,
    pub domain_label: String,
    pub plant_domain_score: f32,
    pub skin_domain_score: f32,
    pub other_domain_score: f32,
    pub unclear_score: f32,
    pub user_message: String,
    pub visible_characteristics: Vec<String>,
}

const AUTO_DOMAIN_FLOOR: f32 = 0.38;
const AUTO_DOMAIN_MARGIN: f32 = 0.12;

/// Automatically route an untyped image using BioCLIP zero-shot domain scores and visual clarity metrics.
pub fn route_uploaded_image_domain(obs: &ImageDomainObservation) -> AutoImageRoutingDecision {
    route_uploaded_image_domain_with_detector(None, Some(obs))
}

/// Automatically route an untyped image using calibrated `PlantDomainNet` (primary) + BioCLIP
/// consensus & visual clarity checks (never misrouting red flowers into skin, never forcing non-plant/blurry photos).
pub fn route_uploaded_image_domain_with_detector(
    detector_opt: Option<&PlantDomainPrediction>,
    obs_opt: Option<&ImageDomainObservation>,
) -> AutoImageRoutingDecision {
    let (base_domain, is_uncertain) = classify_image_domain_with_detector(detector_opt, obs_opt);
    let mut chars = obs_opt.map(quality_observations).unwrap_or_default();
    if let Some(det) = detector_opt {
        chars.insert(
            0,
            format!(
                "Dedicated domain detector ({}): Plant {:.1}%, Human skin {:.1}%, Non-plant {:.1}% | spatial plant coverage {:.0}%",
                det.model_name,
                det.plant_prob * 100.0,
                det.human_skin_prob * 100.0,
                det.non_plant_prob * 100.0,
                det.spatial_plant_coverage * 100.0
            ),
        );
    }

    let eff_plant = detector_opt
        .map(|d| d.plant_prob)
        .or_else(|| obs_opt.map(|o| o.plant_score))
        .unwrap_or(0.0);
    let eff_skin = detector_opt
        .map(|d| d.human_skin_prob)
        .or_else(|| obs_opt.map(|o| o.skin_score))
        .unwrap_or(0.0);
    let eff_other = detector_opt
        .map(|d| d.non_plant_prob)
        .or_else(|| obs_opt.map(|o| o.other_score))
        .unwrap_or(0.0);
    let eff_unclear = obs_opt.map(|o| o.unclear_score).unwrap_or(0.0);

    if base_domain == ImageDomain::UnclearImage {
        return AutoImageRoutingDecision {
            target: AutoImageTarget::UnclearOrAmbiguous,
            domain_label: "Unclear image".into(),
            plant_domain_score: eff_plant,
            skin_domain_score: eff_skin,
            other_domain_score: eff_other,
            unclear_score: eff_unclear,
            user_message: "The uploaded image appears too blurry, dark, overexposed, or low-detail to identify reliably. Please upload a clearer, well-lit, focused photo of the plant or skin area instead of guessing.".into(),
            visible_characteristics: chars,
        };
    }

    if base_domain == ImageDomain::OtherObject {
        return AutoImageRoutingDecision {
            target: AutoImageTarget::UnsupportedOther,
            domain_label: "Unrelated / non-botanical & non-skin image".into(),
            plant_domain_score: eff_plant,
            skin_domain_score: eff_skin,
            other_domain_score: eff_other,
            unclear_score: eff_unclear,
            user_message: format!(
                "This image appears to show a non-botanical, non-skin object (Other object {:.1}%, Plant {:.1}%, Human skin {:.1}%). I cannot force a plant or dermatology classification on an unrelated photo — please upload a focused plant specimen or human skin photo.",
                eff_other * 100.0,
                eff_plant * 100.0,
                eff_skin * 100.0
            ),
            visible_characteristics: chars,
        };
    }

    if base_domain == ImageDomain::Plant {
        // Accept strong PlantDomainNet confidence directly, or require strict CLIP margin when detector is absent.
        let clip_plant_leads = obs_opt
            .map(|o| {
                o.plant_score >= AUTO_DOMAIN_FLOOR
                    && (o.plant_score - o.skin_score) >= AUTO_DOMAIN_MARGIN
                    && (o.plant_score - o.other_score) >= 0.08
            })
            .unwrap_or(false);
        let det_plant_ok = detector_opt
            .map(|d| {
                d.domain == "Plant"
                    && (!is_uncertain || d.plant_prob >= 0.45 || d.spatial_plant_coverage >= 0.22)
            })
            .unwrap_or(false);
        let consensus_plant = detector_opt.is_some() && !is_uncertain;
        if det_plant_ok || clip_plant_leads || consensus_plant {
            return AutoImageRoutingDecision {
                target: AutoImageTarget::Plant,
                domain_label: "Plant".into(),
                plant_domain_score: eff_plant,
                skin_domain_score: eff_skin,
                other_domain_score: eff_other,
                unclear_score: eff_unclear,
                user_message: format!(
                    "Detected Plant domain ({:.1}% plant vs {:.1}% skin, {:.1}% other); routing to BioCLIP 2.5 plant identification.",
                    eff_plant * 100.0,
                    eff_skin * 100.0,
                    eff_other * 100.0
                ),
                visible_characteristics: chars,
            };
        }
    }

    if base_domain == ImageDomain::HumanSkin {
        let clip_skin_leads = obs_opt
            .map(|o| {
                o.skin_score >= AUTO_DOMAIN_FLOOR
                    && (o.skin_score - o.plant_score) >= AUTO_DOMAIN_MARGIN
                    && (o.skin_score - o.other_score) >= 0.08
            })
            .unwrap_or(false);
        let det_skin_ok = detector_opt
            .map(|d| d.domain == "Human skin" && !is_uncertain && d.human_skin_prob >= 0.55)
            .unwrap_or(false);
        if det_skin_ok || clip_skin_leads {
            return AutoImageRoutingDecision {
                target: AutoImageTarget::HumanSkin,
                domain_label: "Human skin".into(),
                plant_domain_score: eff_plant,
                skin_domain_score: eff_skin,
                other_domain_score: eff_other,
                unclear_score: eff_unclear,
                user_message: format!(
                    "Detected Human skin domain ({:.1}% skin vs {:.1}% plant, {:.1}% other); routing to skin screening.",
                    eff_skin * 100.0,
                    eff_plant * 100.0,
                    eff_other * 100.0
                ),
                visible_characteristics: chars,
            };
        }
    }

    AutoImageRoutingDecision {
        target: AutoImageTarget::UnclearOrAmbiguous,
        domain_label: "Ambiguous image domain".into(),
        plant_domain_score: eff_plant,
        skin_domain_score: eff_skin,
        other_domain_score: eff_other,
        unclear_score: eff_unclear,
        user_message: format!(
            "Could not reliably separate whether this photo shows a plant ({:.1}%), human skin ({:.1}%), or another subject ({:.1}%). Please upload a clearer, closer photograph of the plant or skin region.",
            eff_plant * 100.0,
            eff_skin * 100.0,
            eff_other * 100.0
        ),
        visible_characteristics: chars,
    }
}
