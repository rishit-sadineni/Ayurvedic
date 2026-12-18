//! DenseNet201 ONNX skin-condition inference matching skin_condition_dataset/skin_tool.py & skin_metadata.json.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};
use ndarray::Array4;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::TensorRef;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{get_or_init_ort_env, round4, softmax};

#[derive(Debug, Error)]
pub enum SkinModelError {
    #[error("Skin model configuration missing: {0}")]
    MissingConfig(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("ONNX Runtime error: {0}")]
    Ort(String),
    #[error("Image error: {0}")]
    Image(String),
}

impl<T> From<ort::Error<T>> for SkinModelError {
    fn from(e: ort::Error<T>) -> Self {
        SkinModelError::Ort(e.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinClassEntry {
    pub class_id: usize,
    pub condition_id: String,
    pub condition_name: String,
    pub typical_visible_features: String,
    pub clinical_group: String,
    pub clarifying_symptom_question: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinModelMetadata {
    pub model_name: String,
    pub img_size: u32,
    pub resize_short_edge: u32,
    pub tta: bool,
    pub mean: [f32; 3],
    pub std: [f32; 3],
    pub confidence_threshold: f32,
    pub num_classes: usize,
    pub classes: Vec<SkinClassEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinPrediction {
    pub condition_id: String,
    pub condition_name: String,
    pub confidence: f32,
    pub clinical_group: String,
    pub typical_visible_features: String,
    pub clarifying_symptom_question: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinAnalysisResult {
    pub model: String,
    pub runtime: String,
    pub image_size: String,
    pub preprocessed_size: String,
    pub top_condition_id: Option<String>,
    pub top_prediction: Option<String>,
    pub clinical_group: Option<String>,
    pub top_confidence: f32,
    pub uncertainty_note: String,
    pub clarifying_symptom_questions: Vec<String>,
    pub differential_predictions: Vec<SkinPrediction>,
    pub inference_ms: f64,
}

pub fn preprocess_skin_dynamic(
    img: &DynamicImage,
    img_size: u32,
    resize_short_edge: u32,
    mean: [f32; 3],
    std: [f32; 3],
    use_tta: bool,
) -> Result<(Array4<f32>, u32, u32), SkinModelError> {
    let (orig_w, orig_h) = img.dimensions();
    if orig_w == 0 || orig_h == 0 {
        return Err(SkinModelError::Image("image has zero dimensions".into()));
    }

    let (new_w, new_h) = if orig_w <= orig_h {
        let nh = ((orig_h as f64) * (resize_short_edge as f64) / (orig_w as f64)).round() as u32;
        (resize_short_edge, nh.max(img_size))
    } else {
        let nw = ((orig_w as f64) * (resize_short_edge as f64) / (orig_h as f64)).round() as u32;
        (nw.max(img_size), resize_short_edge)
    };

    let resized = img.resize_exact(new_w, new_h, FilterType::CatmullRom);
    let crop_x = (new_w.saturating_sub(img_size)) / 2;
    let crop_y = (new_h.saturating_sub(img_size)) / 2;
    let cropped = resized
        .crop_imm(crop_x, crop_y, img_size, img_size)
        .to_rgb8();

    let sz = img_size as usize;
    let batch = if use_tta { 2 } else { 1 };
    let mut tensor = Array4::<f32>::zeros((batch, 3, sz, sz));

    for (x, y, px) in cropped.enumerate_pixels() {
        let xi = x as usize;
        let yi = y as usize;
        let flip_x = sz - 1 - xi;
        for c in 0..3 {
            let norm = ((px[c] as f32) / 255.0 - mean[c]) / std[c];
            tensor[[0, c, yi, xi]] = norm;
            if use_tta {
                tensor[[1, c, yi, flip_x]] = norm;
            }
        }
    }

    Ok((tensor, orig_w, orig_h))
}

pub struct SkinEngine {
    pub model_dir: PathBuf,
    session: Mutex<Session>,
    pub metadata: SkinModelMetadata,
}

impl SkinEngine {
    pub fn load(model_dir: impl AsRef<Path>) -> Result<Self, SkinModelError> {
        let model_dir = model_dir.as_ref().to_path_buf();
        let meta_path = model_dir.join("skin_metadata.json");
        let onnx_path = model_dir.join("skin_densenet201.onnx");
        if !meta_path.is_file() || !onnx_path.is_file() {
            return Err(SkinModelError::MissingConfig(format!(
                "Expected skin_metadata.json and skin_densenet201.onnx in {}",
                model_dir.display()
            )));
        }
        let meta_str = fs::read_to_string(&meta_path)?;
        let metadata: SkinModelMetadata = serde_json::from_str(&meta_str)?;

        let env = get_or_init_ort_env(&model_dir).map_err(SkinModelError::Ort)?;
        let session = Session::builder(&env)?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .commit_from_file(&onnx_path)?;

        Ok(Self {
            model_dir,
            session: Mutex::new(session),
            metadata,
        })
    }

    pub fn predict_bytes(
        &self,
        image_bytes: &[u8],
        top_k: usize,
    ) -> Result<SkinAnalysisResult, SkinModelError> {
        let img = image::load_from_memory(image_bytes).map_err(|e| {
            SkinModelError::Image(format!("Failed to decode skin image bytes: {e}"))
        })?;
        self.predict_image(&img, top_k)
    }

    pub fn predict_file(
        &self,
        path: &Path,
        top_k: usize,
    ) -> Result<SkinAnalysisResult, SkinModelError> {
        let img = image::open(path).map_err(|e| {
            SkinModelError::Image(format!("Failed to open {}: {e}", path.display()))
        })?;
        self.predict_image(&img, top_k)
    }

    pub fn predict_image(
        &self,
        img: &DynamicImage,
        top_k: usize,
    ) -> Result<SkinAnalysisResult, SkinModelError> {
        let t0 = Instant::now();
        let (tensor, orig_w, orig_h) = preprocess_skin_dynamic(
            img,
            self.metadata.img_size,
            self.metadata.resize_short_edge,
            self.metadata.mean,
            self.metadata.std,
            self.metadata.tta,
        )?;

        let b_cnt = tensor.shape()[0];
        let batch = b_cnt as f32;
        let num_classes = self.metadata.num_classes;
        let mut mean_logits = vec![0.0_f32; num_classes];

        {
            let mut sess = self
                .session
                .lock()
                .map_err(|_| SkinModelError::Ort("skin session mutex poisoned".into()))?;
            let outputs = sess.run(ort::inputs![TensorRef::from_array_view(&tensor)?])?;
            let view = outputs[0].try_extract_array::<f32>()?;
            let flat: Vec<f32> = view.iter().copied().collect();
            if flat.len() != b_cnt * num_classes {
                return Err(SkinModelError::Ort(format!(
                    "Unexpected output size {} for {}x{}",
                    flat.len(),
                    b_cnt,
                    num_classes
                )));
            }
            for b in 0..b_cnt {
                for c in 0..num_classes {
                    mean_logits[c] += flat[b * num_classes + c] / batch;
                }
            }
        }

        let probs = softmax(&mean_logits);
        let mut order: Vec<usize> = (0..probs.len()).collect();
        order.sort_by(|&a, &b| probs[b].total_cmp(&probs[a]));
        order.truncate(top_k.clamp(1, num_classes));

        let mut predictions = Vec::with_capacity(order.len());
        let mut clarifying_questions = Vec::new();
        for &idx in &order {
            let entry = &self.metadata.classes[idx];
            predictions.push(SkinPrediction {
                condition_id: entry.condition_id.clone(),
                condition_name: entry.condition_name.clone(),
                confidence: round4(probs[idx]),
                clinical_group: entry.clinical_group.clone(),
                typical_visible_features: entry.typical_visible_features.clone(),
                clarifying_symptom_question: entry.clarifying_symptom_question.clone(),
            });
            if !entry.clarifying_symptom_question.is_empty() {
                clarifying_questions.push(entry.clarifying_symptom_question.clone());
            }
        }

        let top_pred = predictions.first().cloned();
        let top_conf = top_pred.as_ref().map(|p| p.confidence).unwrap_or(0.0);
        let threshold = self.metadata.confidence_threshold;
        if top_conf >= threshold {
            clarifying_questions.clear();
        }

        let uncertainty_note = if top_conf < 0.35 {
            "Low visual confidence — skin conditions often overlap visually; treat these as broad differential candidates and confirm with symptom history and a dermatologist.".into()
        } else if top_conf < threshold {
            "Moderate visual ambiguity — multiple conditions share overlapping features; review the clarifying questions below alongside symptom history.".into()
        } else {
            "Stronger visual match within the 12-class DenseNet201 model; still requires clinical correlation and professional evaluation for diagnosis.".into()
        };

        Ok(SkinAnalysisResult {
            model: self.metadata.model_name.clone(),
            runtime: if self.metadata.tta {
                "rust_ort_2view_tta".into()
            } else {
                "rust_ort".into()
            },
            image_size: format!("{orig_w}x{orig_h}"),
            preprocessed_size: format!("{}x{}", self.metadata.img_size, self.metadata.img_size),
            top_condition_id: top_pred.as_ref().map(|p| p.condition_id.clone()),
            top_prediction: top_pred.as_ref().map(|p| p.condition_name.clone()),
            clinical_group: top_pred.as_ref().map(|p| p.clinical_group.clone()),
            top_confidence: top_conf,
            uncertainty_note,
            clarifying_symptom_questions: clarifying_questions,
            differential_predictions: predictions,
            inference_ms: (t0.elapsed().as_secs_f64() * 100.0).round() / 100.0,
        })
    }
}
