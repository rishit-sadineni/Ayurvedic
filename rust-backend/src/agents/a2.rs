//! A2 - Context and Preprocessing Agent:
//! 1. Prepares separate preprocessed image copies (224x224 BioCLIP, 288x288 DenseNet201)
//!    and normalized text without mutating original user inputs.
//! 2. Extracts non-inventive contextual cues strictly from user text and optional context_json.
//! 3. Enforces strict separation between Raw Evidence, Derived Information, and Inferred Information.

use std::fs;
use std::io::Cursor;
use std::path::PathBuf;

use image::imageops::FilterType;
use image::{GenericImageView, ImageFormat};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tempfile::TempDir;

use crate::agents::a1::{A1Output, AvailableModalities, ImagePayloadMeta};
use crate::logging::ExecutionTracker;
use crate::models::bioclip::{BIOCLIP_IMAGE_SIZE, CLIP_MEAN, CLIP_STD};

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ExtractedContext {
    pub body_locations: Vec<String>,
    pub reported_duration: Option<String>,
    pub reported_severity: Option<String>,
    pub associated_cues: Vec<String>,
    pub user_supplied_context_json: Option<Value>,
    pub context_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawImageRef {
    pub filename: String,
    pub content_type: Option<String>,
    pub size_bytes: usize,
    pub width: u32,
    pub height: u32,
    pub image_format: String,
    pub sha256_prefix: String,
}

impl From<&ImagePayloadMeta> for RawImageRef {
    fn from(m: &ImagePayloadMeta) -> Self {
        Self {
            filename: m.filename.clone(),
            content_type: m.content_type.clone(),
            size_bytes: m.size_bytes,
            width: m.width,
            height: m.height,
            image_format: m.image_format.clone(),
            sha256_prefix: m.sha256_prefix.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawEvidenceLayer {
    pub request_id: String,
    pub original_text: Option<String>,
    pub plant_image_provided: bool,
    pub plant_image_raw: Option<RawImageRef>,
    pub skin_image_provided: bool,
    pub skin_image_raw: Option<RawImageRef>,
    pub user_context_json: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DerivedInformationLayer {
    pub routing_mode: String,
    pub available_modalities: AvailableModalities,
    pub normalized_text: Option<String>,
    pub prepared_model_text: Option<String>,
    #[serde(default)]
    pub detected_language: Option<String>,
    pub symptom_tokens: Vec<String>,
    pub extracted_context: ExtractedContext,
    pub image_quality_flags: Value,
    pub preprocessing_pipelines: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferredInformationLayer {
    pub status: String,
    pub note: String,
    pub model_predictions: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceLayers {
    pub raw_evidence: RawEvidenceLayer,
    pub derived_information: DerivedInformationLayer,
    pub inferred_information: InferredInformationLayer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A4PayloadMeta {
    pub symptoms_text: Option<String>,
    pub symptom_tokens: Vec<String>,
    #[serde(default)]
    pub detected_language: Option<String>,
    #[serde(default)]
    pub extracted_context: ExtractedContext,
    pub skin_image_meta: Option<ImagePayloadMeta>,
    pub skin_image_path: Option<String>,
    pub has_skin_bytes: bool,
    pub preprocessing: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A5PayloadMeta {
    pub plant_image_meta: Option<ImagePayloadMeta>,
    pub plant_image_path: Option<String>,
    pub has_plant_bytes: bool,
    pub preprocessing: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A2Output {
    pub request_id: String,
    pub agent: String,
    pub execution_mode: String,
    pub is_placeholder: bool,
    pub routing_mode: String,
    pub evidence_layers: EvidenceLayers,
    pub original_input_preserved: A1Output,
    pub preprocessing_metadata: Value,
    pub a4_payload: Option<A4PayloadMeta>,
    pub a5_payload: Option<A5PayloadMeta>,
}

pub struct A2RuntimeBundle {
    pub output: A2Output,
    pub skin_image_bytes: Option<Vec<u8>>,
    pub plant_image_bytes: Option<Vec<u8>>,
    pub preprocessed_skin_png: Option<Vec<u8>>,
    pub preprocessed_plant_png: Option<Vec<u8>>,
    pub _temp_dir: Option<TempDir>,
}

fn prepare_cropped_png(
    raw_bytes: &[u8],
    img_size: u32,
    short_edge: u32,
) -> Result<Vec<u8>, String> {
    let img =
        image::load_from_memory(raw_bytes).map_err(|e| format!("Decode image failed: {e}"))?;
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Err("Image has zero dimensions".into());
    }
    let (new_w, new_h) = if w <= h {
        let nh = ((h as f64) * (short_edge as f64) / (w as f64)).round() as u32;
        (short_edge, nh.max(img_size))
    } else {
        let nw = ((w as f64) * (short_edge as f64) / (h as f64)).round() as u32;
        (nw.max(img_size), short_edge)
    };
    let resized = img.resize_exact(new_w, new_h, FilterType::CatmullRom);
    let cx = (new_w.saturating_sub(img_size)) / 2;
    let cy = (new_h.saturating_sub(img_size)) / 2;
    let cropped = resized.crop_imm(cx, cy, img_size, img_size).to_rgb8();
    let dyn_img = image::DynamicImage::ImageRgb8(cropped);
    let mut out = Cursor::new(Vec::new());
    dyn_img
        .write_to(&mut out, ImageFormat::Png)
        .map_err(|e| format!("Encode PNG failed: {e}"))?;
    Ok(out.into_inner())
}

/// Prepare text for downstream keyword/model processing without altering or inventing symptoms.
/// Preserves Unicode Telugu and Devanagari scripts alongside lowercase ASCII tokens.
pub fn prepare_model_text(normalized_text: &str) -> String {
    normalized_text
        .chars()
        .flat_map(|c| {
            let is_indic =
                ('\u{0C00}'..='\u{0C7F}').contains(&c) || ('\u{0900}'..='\u{097F}').contains(&c);
            if is_indic || c.is_ascii_alphanumeric() || c.is_ascii_whitespace() || c == '-' {
                c.to_lowercase().collect::<Vec<_>>()
            } else {
                vec![' ']
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Extract factual contextual attributes strictly from what the user actually wrote
/// and optional `context_json`. Never fabricates unmentioned attributes.
pub fn extract_non_inventive_context(
    text: Option<&str>,
    user_context_json: Option<&Value>,
) -> ExtractedContext {
    let mut body_locations = Vec::new();
    let mut reported_duration = None;
    let mut reported_severity = None;
    let mut associated_cues = Vec::new();

    if let Some(raw) = text {
        let low = raw.to_ascii_lowercase();

        const LOCATIONS: &[&str] = &[
            "scalp",
            "face",
            "facial",
            "forehead",
            "cheek",
            "cheeks",
            "chin",
            "nose",
            "ear",
            "ears",
            "eye",
            "eyes",
            "lip",
            "lips",
            "mouth",
            "neck",
            "throat",
            "chest",
            "back",
            "shoulder",
            "shoulders",
            "arm",
            "arms",
            "forearm",
            "elbow",
            "elbows",
            "wrist",
            "hand",
            "hands",
            "finger",
            "fingers",
            "palm",
            "abdomen",
            "stomach",
            "waist",
            "hip",
            "leg",
            "legs",
            "thigh",
            "knee",
            "knees",
            "shin",
            "ankle",
            "foot",
            "feet",
            "toe",
            "toes",
            "nail",
            "nails",
            "skin",
        ];
        let loc_re = Regex::new(&format!(r"(?i)\b({})\b", LOCATIONS.join("|"))).expect("valid");
        for m in loc_re.find_iter(&low) {
            let loc = m.as_str().to_string();
            if !body_locations.contains(&loc) {
                body_locations.push(loc);
            }
        }

        let dur_re = Regex::new(
            r"(?i)\b(?:for\s+(?:the\s+past\s+|about\s+)?(?:\d+|one|two|three|four|five|six|seven|ten|several|a\s+few)\s+(?:hour|hours|day|days|week|weeks|month|months|year|years)|since\s+(?:yesterday|last\s+night|last\s+week|last\s+month|\d+\s+(?:days?|weeks?|months?)\s+ago))\b",
        )
        .expect("valid");
        if let Some(m) = dur_re.find(&low) {
            reported_duration = Some(m.as_str().to_string());
        }

        let sev_re =
            Regex::new(r"(?i)\b(mild|moderate|severe|intense|extreme|slight|painful|unbearable)\b")
                .expect("valid");
        if let Some(m) = sev_re.find(&low) {
            reported_severity = Some(m.as_str().to_string());
        }

        const CUES: &[&str] = &[
            "spreading",
            "worsening",
            "persistent",
            "recurrent",
            "fever",
            "bleeding",
            "blister",
            "blisters",
            "blistering",
            "crust",
            "crusting",
            "scaly",
            "scales",
            "itch",
            "itching",
            "itchy",
            "burning",
            "swelling",
            "swollen",
            "oozing",
            "pus",
            "redness",
            "dry",
            "dryness",
            "peeling",
            "warm",
            "tender",
        ];
        let cue_re = Regex::new(&format!(r"(?i)\b({})\b", CUES.join("|"))).expect("valid");
        for m in cue_re.find_iter(&low) {
            let cue = m.as_str().to_string();
            if !associated_cues.contains(&cue) {
                associated_cues.push(cue);
            }
        }
    }

    ExtractedContext {
        body_locations,
        reported_duration,
        reported_severity,
        associated_cues,
        user_supplied_context_json: user_context_json.cloned(),
        context_note: "Extracted strictly from user-supplied text and context_json; unmentioned fields remain omitted.".into(),
    }
}

pub fn run_a2(
    a1: &A1Output,
    plant_bytes: Option<&[u8]>,
    skin_bytes: Option<&[u8]>,
    persist_temp_files: bool,
    tracker: Option<&mut ExecutionTracker>,
) -> Result<A2RuntimeBundle, String> {
    run_a2_with_context(
        a1,
        plant_bytes,
        skin_bytes,
        None,
        persist_temp_files,
        tracker,
    )
}

pub fn run_a2_with_context(
    a1: &A1Output,
    plant_bytes: Option<&[u8]>,
    skin_bytes: Option<&[u8]>,
    user_context_json: Option<&Value>,
    persist_temp_files: bool,
    tracker: Option<&mut ExecutionTracker>,
) -> Result<A2RuntimeBundle, String> {
    let mut tracker_opt = tracker;
    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A2",
            "STARTED",
            "REAL_AGENT",
            "Starting context extraction and model-exact image preprocessing",
            None,
        );
    }

    if !a1.valid {
        return Err(format!(
            "Cannot run A2 on invalid A1 output: {:?}",
            a1.validation_errors
        ));
    }

    let run_a4 = a1.routing_mode == "symptoms_only" || a1.routing_mode == "combined";
    let run_a5 = a1.routing_mode == "plant_only" || a1.routing_mode == "combined";

    let temp_dir = if persist_temp_files && (plant_bytes.is_some() || skin_bytes.is_some()) {
        Some(
            tempfile::Builder::new()
                .prefix("ayur_rust_a2_")
                .tempdir()
                .map_err(|e| e.to_string())?,
        )
    } else {
        None
    };

    let mut plant_temp_path: Option<String> = None;
    let mut preprocessed_plant_png: Option<Vec<u8>> = None;
    if let Some(pb) = plant_bytes {
        let pre_png = prepare_cropped_png(pb, BIOCLIP_IMAGE_SIZE, BIOCLIP_IMAGE_SIZE)?;
        if run_a5 {
            if let Some(td) = &temp_dir {
                let p: PathBuf = td.path().join("plant_224.png");
                fs::write(&p, &pre_png).map_err(|e| e.to_string())?;
                plant_temp_path = Some(p.to_string_lossy().to_string());
            }
        }
        preprocessed_plant_png = Some(pre_png);
    }

    let mut skin_temp_path: Option<String> = None;
    let mut preprocessed_skin_png: Option<Vec<u8>> = None;
    if let Some(sb) = skin_bytes {
        let pre_png = prepare_cropped_png(sb, 288, 322)?;
        if run_a4 {
            if let Some(td) = &temp_dir {
                let p: PathBuf = td.path().join("skin_288.png");
                fs::write(&p, &pre_png).map_err(|e| e.to_string())?;
                skin_temp_path = Some(p.to_string_lossy().to_string());
            }
        }
        preprocessed_skin_png = Some(pre_png);
    }

    let extracted_context = extract_non_inventive_context(
        a1.normalized_text
            .as_deref()
            .or(a1.symptoms_text.as_deref()),
        user_context_json,
    );
    let prepared_model_text = a1
        .normalized_text
        .as_deref()
        .or(a1.symptoms_text.as_deref())
        .map(prepare_model_text)
        .filter(|s| !s.is_empty());

    let plant_pipe = a1.plant_image.as_ref().map(|pm| {
        json!({
            "target_model": "BioCLIP 2.5 Huge (ViT-H/14 ONNX)",
            "resize_short_edge": 224,
            "target_resolution": "224x224",
            "interpolation": "BICUBIC",
            "color_space": "RGB",
            "mean": CLIP_MEAN,
            "std": CLIP_STD,
            "source_dimensions": format!("{}x{}", pm.width, pm.height),
            "bytes_attached": plant_bytes.is_some(),
            "preprocessed_png_bytes": preprocessed_plant_png.as_ref().map(|b| b.len()),
            "exif_stripped_in_preprocessed_copy": preprocessed_plant_png.is_some(),
            "temp_path": plant_temp_path,
        })
    });

    let skin_pipe = a1.skin_image.as_ref().map(|sm| {
        json!({
            "target_model": "DenseNet201 ONNX (288x288, 2-view TTA)",
            "resize_short_edge": 322,
            "target_resolution": "288x288",
            "interpolation": "BICUBIC",
            "color_space": "RGB",
            "mean": [0.485, 0.456, 0.406],
            "std": [0.229, 0.224, 0.225],
            "source_dimensions": format!("{}x{}", sm.width, sm.height),
            "bytes_attached": skin_bytes.is_some(),
            "preprocessed_png_bytes": preprocessed_skin_png.as_ref().map(|b| b.len()),
            "exif_stripped_in_preprocessed_copy": preprocessed_skin_png.is_some(),
            "temp_path": skin_temp_path,
        })
    });

    let preprocessing_meta = json!({
        "mode": "MODEL_EXACT_PREPROCESSING",
        "plant_image_pipeline": plant_pipe,
        "skin_image_pipeline": skin_pipe,
        "text_normalization": if prepared_model_text.is_some() {
            Value::String("whitespace_collapsed_lowercase_alphanumeric_stopword_filtered".into())
        } else {
            Value::Null
        },
        "original_inputs_mutated": false,
    });

    let evidence_layers = EvidenceLayers {
        raw_evidence: RawEvidenceLayer {
            request_id: a1.request_id.clone(),
            original_text: a1.original_text.clone(),
            plant_image_provided: a1.plant_image.is_some(),
            plant_image_raw: a1.plant_image.as_ref().map(RawImageRef::from),
            skin_image_provided: a1.skin_image.is_some(),
            skin_image_raw: a1.skin_image.as_ref().map(RawImageRef::from),
            user_context_json: user_context_json.cloned(),
        },
        derived_information: DerivedInformationLayer {
            routing_mode: a1.routing_mode.clone(),
            available_modalities: a1.available_modalities.clone(),
            normalized_text: a1.normalized_text.clone(),
            prepared_model_text,
            detected_language: a1.detected_language.clone(),
            symptom_tokens: a1.extracted_symptom_tokens.clone(),
            extracted_context: extracted_context.clone(),
            image_quality_flags: json!({
                "plant_image": a1.plant_image.as_ref().map(|p| &p.quality_flags),
                "skin_image": a1.skin_image.as_ref().map(|s| &s.quality_flags),
            }),
            preprocessing_pipelines: preprocessing_meta.clone(),
        },
        inferred_information: InferredInformationLayer {
            status: "NOT_YET_RUN".into(),
            note: "Reserved strictly for downstream ML model and reasoning outputs (M1/M2/M3/A4/A5/A6/A3).".into(),
            model_predictions: None,
        },
    };

    let a4_payload = if run_a4 {
        Some(A4PayloadMeta {
            symptoms_text: a1.symptoms_text.clone(),
            symptom_tokens: a1.extracted_symptom_tokens.clone(),
            detected_language: a1.detected_language.clone(),
            extracted_context,
            skin_image_meta: a1.skin_image.clone(),
            skin_image_path: skin_temp_path,
            has_skin_bytes: skin_bytes.is_some(),
            preprocessing: preprocessing_meta["skin_image_pipeline"].clone(),
        })
    } else {
        None
    };

    let a5_payload = if run_a5 {
        Some(A5PayloadMeta {
            plant_image_meta: a1.plant_image.clone(),
            plant_image_path: plant_temp_path,
            has_plant_bytes: plant_bytes.is_some(),
            preprocessing: preprocessing_meta["plant_image_pipeline"].clone(),
        })
    } else {
        None
    };

    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A2",
            "COMPLETED",
            "REAL_AGENT",
            &format!(
                "Prepared a4_payload={}, a5_payload={}",
                a4_payload.is_some(),
                a5_payload.is_some()
            ),
            None,
        );
    }

    Ok(A2RuntimeBundle {
        output: A2Output {
            request_id: a1.request_id.clone(),
            agent: "A2_DetailAnalysis".into(),
            execution_mode: "REAL_AGENT".into(),
            is_placeholder: false,
            routing_mode: a1.routing_mode.clone(),
            evidence_layers,
            original_input_preserved: a1.clone(),
            preprocessing_metadata: preprocessing_meta,
            a4_payload,
            a5_payload,
        },
        skin_image_bytes: if run_a4 {
            skin_bytes.map(|b| b.to_vec())
        } else {
            None
        },
        plant_image_bytes: if run_a5 {
            plant_bytes.map(|b| b.to_vec())
        } else {
            None
        },
        preprocessed_skin_png: if run_a4 { preprocessed_skin_png } else { None },
        preprocessed_plant_png: if run_a5 { preprocessed_plant_png } else { None },
        _temp_dir: temp_dir,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::a1::run_a1;
    use image::{DynamicImage, RgbImage};

    fn make_png(w: u32, h: u32) -> Vec<u8> {
        let mut img = RgbImage::new(w, h);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = image::Rgb([((x + y) % 200) as u8, 120, 60]);
        }
        let mut buf = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(img)
            .write_to(&mut buf, ImageFormat::Png)
            .unwrap();
        buf.into_inner()
    }

    #[test]
    fn test_a2_image_preprocessing_dimensions_and_original_preservation() {
        let plant = make_png(600, 400);
        let skin = make_png(500, 350);
        let a1 = run_a1(
            Some(&plant),
            Some("leaf.png"),
            Some("image/png"),
            Some(&skin),
            Some("rash.png"),
            Some("image/png"),
            Some("itchy rash"),
            None,
        );
        let bundle = run_a2(&a1, Some(&plant), Some(&skin), false, None).unwrap();

        let pre_plant = bundle.preprocessed_plant_png.as_ref().unwrap();
        let pre_skin = bundle.preprocessed_skin_png.as_ref().unwrap();
        let plant_img = image::load_from_memory(pre_plant).unwrap();
        let skin_img = image::load_from_memory(pre_skin).unwrap();
        assert_eq!(plant_img.dimensions(), (224, 224));
        assert_eq!(skin_img.dimensions(), (288, 288));

        // Original raw bytes remain untouched in bundle and original dimensions preserved in raw layer
        assert_eq!(bundle.plant_image_bytes.as_deref(), Some(plant.as_slice()));
        assert_eq!(bundle.skin_image_bytes.as_deref(), Some(skin.as_slice()));
        assert_eq!(
            bundle
                .output
                .evidence_layers
                .raw_evidence
                .plant_image_raw
                .as_ref()
                .unwrap()
                .width,
            600
        );
    }

    #[test]
    fn test_a2_text_preprocessing_and_context_extraction_non_inventive() {
        let raw_text = "  Severe   itchy, scaly rash on my forearm for 5 days!!  ";
        let a1 = run_a1(None, None, None, None, None, None, Some(raw_text), None);
        let ctx_in = json!({"age_group": "adult"});
        let bundle = run_a2_with_context(&a1, None, None, Some(&ctx_in), false, None).unwrap();

        let derived = &bundle.output.evidence_layers.derived_information;
        assert_eq!(
            derived.prepared_model_text.as_deref(),
            Some("severe itchy scaly rash on my forearm for 5 days")
        );
        assert_eq!(
            derived.extracted_context.body_locations,
            vec!["forearm".to_string()]
        );
        assert_eq!(
            derived.extracted_context.reported_duration.as_deref(),
            Some("for 5 days")
        );
        assert_eq!(
            derived.extracted_context.reported_severity.as_deref(),
            Some("severe")
        );
        assert!(derived
            .extracted_context
            .associated_cues
            .contains(&"itchy".to_string()));
        assert!(derived
            .extracted_context
            .associated_cues
            .contains(&"scaly".to_string()));
        assert_eq!(
            derived.extracted_context.user_supplied_context_json,
            Some(ctx_in)
        );

        // Unmentioned fields must remain empty/None
        let a1_min = run_a1(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("mild headache"),
            None,
        );
        let bundle_min = run_a2(&a1_min, None, None, false, None).unwrap();
        let min_ctx = &bundle_min
            .output
            .evidence_layers
            .derived_information
            .extracted_context;
        assert!(min_ctx.body_locations.is_empty());
        assert!(min_ctx.reported_duration.is_none());
        assert_eq!(min_ctx.reported_severity.as_deref(), Some("mild"));
    }

    #[test]
    fn test_a2_raw_derived_inferred_evidence_separation() {
        let raw_text = "  Itching   on elbow  ";
        let a1 = run_a1(None, None, None, None, None, None, Some(raw_text), None);
        let bundle = run_a2(&a1, None, None, false, None).unwrap();

        let layers = &bundle.output.evidence_layers;
        assert_eq!(layers.raw_evidence.original_text.as_deref(), Some(raw_text));
        assert_eq!(
            layers.derived_information.normalized_text.as_deref(),
            Some("Itching on elbow")
        );
        assert_eq!(layers.inferred_information.status, "NOT_YET_RUN");
        assert!(layers.inferred_information.model_predictions.is_none());
    }

    #[test]
    fn test_a2_single_and_multi_modality_inputs() {
        // Plant-only
        let leaf = make_png(300, 300);
        let a1_p = run_a1(
            Some(&leaf),
            Some("leaf.png"),
            None,
            None,
            None,
            None,
            None,
            None,
        );
        let b_p = run_a2(&a1_p, Some(&leaf), None, false, None).unwrap();
        assert!(b_p.output.a5_payload.is_some());
        assert!(b_p.output.a4_payload.is_none());

        // Skin-only
        let skin = make_png(300, 300);
        let a1_s = run_a1(
            None,
            None,
            None,
            Some(&skin),
            Some("skin.png"),
            None,
            None,
            None,
        );
        let b_s = run_a2(&a1_s, None, Some(&skin), false, None).unwrap();
        assert!(b_s.output.a4_payload.is_some());
        assert!(b_s.output.a5_payload.is_none());

        // Text-only
        let a1_t = run_a1(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("itching and redness"),
            None,
        );
        let b_t = run_a2(&a1_t, None, None, false, None).unwrap();
        assert!(b_t.output.a4_payload.is_some());
        assert!(!b_t.output.a4_payload.as_ref().unwrap().has_skin_bytes);
        assert!(b_t.output.a5_payload.is_none());

        // Combined
        let a1_c = run_a1(
            Some(&leaf),
            Some("leaf.png"),
            None,
            Some(&skin),
            Some("skin.png"),
            None,
            Some("itching"),
            None,
        );
        let b_c = run_a2(&a1_c, Some(&leaf), Some(&skin), false, None).unwrap();
        assert!(b_c.output.a4_payload.is_some());
        assert!(b_c.output.a5_payload.is_some());
    }
}
