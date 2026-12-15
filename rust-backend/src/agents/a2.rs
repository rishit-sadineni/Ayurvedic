//! A2 - Detail Analysis Agent: model-exact preprocessing and real image byte/temp-path handoff.

use std::fs;
use std::io::Cursor;
use std::path::PathBuf;

use image::imageops::FilterType;
use image::{GenericImageView, ImageFormat};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tempfile::TempDir;

use crate::agents::a1::{A1Output, ImagePayloadMeta};
use crate::logging::ExecutionTracker;
use crate::models::bioclip::{BIOCLIP_IMAGE_SIZE, CLIP_MEAN, CLIP_STD};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A4PayloadMeta {
    pub symptoms_text: Option<String>,
    pub symptom_tokens: Vec<String>,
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
    pub agent: String,
    pub execution_mode: String,
    pub is_placeholder: bool,
    pub routing_mode: String,
    pub original_input_preserved: A1Output,
    pub preprocessing_metadata: Value,
    pub a4_payload: Option<A4PayloadMeta>,
    pub a5_payload: Option<A5PayloadMeta>,
}

pub struct A2RuntimeBundle {
    pub output: A2Output,
    pub skin_image_bytes: Option<Vec<u8>>,
    pub plant_image_bytes: Option<Vec<u8>>,
    pub _temp_dir: Option<TempDir>,
}

fn prepare_cropped_png(raw_bytes: &[u8], img_size: u32, short_edge: u32) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory(raw_bytes).map_err(|e| format!("Decode image failed: {e}"))?;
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

pub fn run_a2(
    a1: &A1Output,
    plant_bytes: Option<&[u8]>,
    skin_bytes: Option<&[u8]>,
    persist_temp_files: bool,
    tracker: Option<&mut ExecutionTracker>,
) -> Result<A2RuntimeBundle, String> {
    let mut tracker_opt = tracker;
    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage("A2", "STARTED", "REAL_AGENT", "Starting model-exact image preprocessing", None);
    }

    if !a1.valid {
        return Err(format!("Cannot run A2 on invalid A1 output: {:?}", a1.validation_errors));
    }

    let run_a4 = a1.routing_mode == "symptoms_only" || a1.routing_mode == "combined";
    let run_a5 = a1.routing_mode == "plant_only" || a1.routing_mode == "combined";

    let temp_dir = if persist_temp_files && (plant_bytes.is_some() || skin_bytes.is_some()) {
        Some(tempfile::Builder::new().prefix("ayur_rust_a2_").tempdir().map_err(|e| e.to_string())?)
    } else {
        None
    };

    let mut plant_temp_path: Option<String> = None;
    if run_a5 {
        if let Some(pb) = plant_bytes {
            let pre_png = prepare_cropped_png(pb, BIOCLIP_IMAGE_SIZE, BIOCLIP_IMAGE_SIZE)?;
            if let Some(td) = &temp_dir {
                let p: PathBuf = td.path().join("plant_224.png");
                fs::write(&p, &pre_png).map_err(|e| e.to_string())?;
                plant_temp_path = Some(p.to_string_lossy().to_string());
            }
        }
    }

    let mut skin_temp_path: Option<String> = None;
    if run_a4 {
        if let Some(sb) = skin_bytes {
            let pre_png = prepare_cropped_png(sb, 288, 322)?;
            if let Some(td) = &temp_dir {
                let p: PathBuf = td.path().join("skin_288.png");
                fs::write(&p, &pre_png).map_err(|e| e.to_string())?;
                skin_temp_path = Some(p.to_string_lossy().to_string());
            }
        }
    }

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
            "temp_path": skin_temp_path,
        })
    });

    let preprocessing_meta = json!({
        "mode": "MODEL_EXACT_PREPROCESSING",
        "plant_image_pipeline": plant_pipe,
        "skin_image_pipeline": skin_pipe,
        "text_normalization": if a1.symptoms_text.is_some() { Value::String("lowercase_alphanumeric_stopword_filtered".into()) } else { Value::Null },
    });

    let a4_payload = if run_a4 {
        Some(A4PayloadMeta {
            symptoms_text: a1.symptoms_text.clone(),
            symptom_tokens: a1.extracted_symptom_tokens.clone(),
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
            agent: "A2_DetailAnalysis".into(),
            execution_mode: "REAL_AGENT".into(),
            is_placeholder: false,
            routing_mode: a1.routing_mode.clone(),
            original_input_preserved: a1.clone(),
            preprocessing_metadata: preprocessing_meta,
            a4_payload,
            a5_payload,
        },
        skin_image_bytes: if run_a4 { skin_bytes.map(|b| b.to_vec()) } else { None },
        plant_image_bytes: if run_a5 { plant_bytes.map(|b| b.to_vec()) } else { None },
        _temp_dir: temp_dir,
    })
}
