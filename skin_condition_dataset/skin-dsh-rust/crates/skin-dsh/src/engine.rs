//! Native Rust ONNX Runtime inference engine for the DenseNet201 Skin Condition Classifier.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use ort::environment::Environment;
use ort::ep;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::TensorRef;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::preprocess::preprocess_image_file;

pub type Result<T> = std::result::Result<T, SkinError>;

#[derive(Debug, Error)]
pub enum SkinError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("ONNX Runtime error: {0}")]
    Ort(String),
    #[error("Image error: {0}")]
    Image(String),
    #[error("Invalid input: {0}")]
    InvalidInput(String),
}

impl<T> From<ort::Error<T>> for SkinError {
    fn from(e: ort::Error<T>) -> Self {
        SkinError::Ort(e.to_string())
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
pub struct BenchmarkMetrics {
    pub held_out_test_top1: Option<f64>,
    pub held_out_test_top3: Option<f64>,
    pub held_out_test_macro_f1: Option<f64>,
    pub unclean_external_top1: Option<f64>,
    pub unclean_external_top3: Option<f64>,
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
    pub benchmarks: Option<BenchmarkMetrics>,
    pub classes: Vec<SkinClassEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinPrediction {
    pub condition_id: String,
    pub condition_name: String,
    pub confidence: f32,
    pub clinical_group: String,
    pub typical_visible_features: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinAnalysisResult {
    pub model: String,
    pub image_size: String,
    pub top_prediction: Option<String>,
    pub clinical_group: Option<String>,
    pub top_confidence: f32,
    pub uncertainty_note: String,
    pub clarifying_symptom_questions: Vec<String>,
    pub differential_predictions: Vec<SkinPrediction>,
    pub inference_ms: f64,
    pub medical_disclaimer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupportedConditionsResult {
    pub model: String,
    pub num_classes: usize,
    pub benchmarks: Option<BenchmarkMetrics>,
    pub conditions: Vec<SkinClassEntry>,
}

static ORT_ENV: OnceLock<Environment> = OnceLock::new();

fn get_or_init_ort_env(model_dir: &Path) -> Result<Environment> {
    if let Some(env) = ORT_ENV.get() {
        return Ok(env.clone());
    }

    let dll_name = if cfg!(target_os = "windows") {
        "onnxruntime.dll"
    } else if cfg!(target_os = "macos") {
        "libonnxruntime.dylib"
    } else {
        "libonnxruntime.so"
    };

    let candidate_dll = model_dir.join(dll_name);
    let builder = if candidate_dll.exists() {
        ort::init_from(&candidate_dll).map_err(|e| SkinError::Ort(e.to_string()))?
    } else if let Ok(env_path) = std::env::var("ORT_DYLIB_PATH") {
        ort::init_from(env_path).map_err(|e| SkinError::Ort(e.to_string()))?
    } else {
        ort::init()
    };

    let use_dml = std::env::var("SKIN_USE_DIRECTML")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    let env = if use_dml {
        builder
            .with_name("skin-dsh")
            .with_execution_providers([
                ep::DirectML::default().build(),
                ep::CPU::default().build(),
            ])
            .build()?
    } else {
        builder
            .with_name("skin-dsh")
            .with_execution_providers([ep::CPU::default().build()])
            .build()?
    };

    let _ = ORT_ENV.set(env.clone());
    Ok(ORT_ENV.get().cloned().unwrap_or(env))
}

fn softmax(logits: &[f32]) -> Vec<f32> {
    if logits.is_empty() {
        return Vec::new();
    }
    let max_v = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exps: Vec<f32> = logits.iter().map(|&v| (v - max_v).exp()).collect();
    let sum: f32 = exps.iter().sum();
    if sum <= 0.0 {
        return vec![0.0; logits.len()];
    }
    exps.into_iter().map(|e| e / sum).collect()
}

fn round4(val: f32) -> f32 {
    (val * 10000.0).round() / 10000.0
}

pub struct SkinEngine {
    model_dir: PathBuf,
    session: Mutex<Session>,
    metadata: SkinModelMetadata,
}

impl SkinEngine {
    /// Load ONNX model and condition metadata from `model_dir`.
    pub fn load(model_dir: impl AsRef<Path>) -> Result<Self> {
        let model_dir = model_dir.as_ref().to_path_buf();
        let meta_str = fs::read_to_string(model_dir.join("skin_metadata.json"))?;
        let metadata: SkinModelMetadata = serde_json::from_str(&meta_str)?;

        let env = get_or_init_ort_env(&model_dir)?;
        let session = Session::builder(&env)?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .commit_from_file(model_dir.join("skin_densenet201.onnx"))?;

        Ok(Self {
            model_dir,
            session: Mutex::new(session),
            metadata,
        })
    }

    pub fn model_dir(&self) -> &Path {
        &self.model_dir
    }

    pub fn metadata(&self) -> &SkinModelMetadata {
        &self.metadata
    }

    pub fn list_supported_conditions(&self) -> SupportedConditionsResult {
        SupportedConditionsResult {
            model: self.metadata.model_name.clone(),
            num_classes: self.metadata.num_classes,
            benchmarks: self.metadata.benchmarks.clone(),
            conditions: self.metadata.classes.clone(),
        }
    }

    pub fn analyze_skin_condition(
        &self,
        image_path: impl AsRef<Path>,
        top_k: usize,
    ) -> Result<SkinAnalysisResult> {
        let path = image_path.as_ref();
        if !path.exists() {
            return Err(SkinError::InvalidInput(format!(
                "Image file not found: {}",
                path.display()
            )));
        }

        let t0 = Instant::now();
        let (tensor, orig_w, orig_h) = preprocess_image_file(
            path,
            self.metadata.img_size,
            self.metadata.resize_short_edge,
            self.metadata.mean,
            self.metadata.std,
            self.metadata.tta,
        )?;

        let batch = tensor.shape()[0] as f32;
        let num_classes = self.metadata.num_classes;
        let mut mean_logits = vec![0.0_f32; num_classes];

        {
            let mut sess = self
                .session
                .lock()
                .map_err(|_| SkinError::Ort("session mutex poisoned".into()))?;
            let outputs = sess.run(ort::inputs![TensorRef::from_array_view(&tensor)?])?;
            let view = outputs[0].try_extract_array::<f32>()?;
            let flat: Vec<f32> = view.iter().copied().collect();
            let b_cnt = tensor.shape()[0];
            if flat.len() != b_cnt * num_classes {
                return Err(SkinError::Ort(format!(
                    "unexpected output size {} for {}x{}",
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
            });
            if !entry.clarifying_symptom_question.is_empty() {
                clarifying_questions.push(entry.clarifying_symptom_question.clone());
            }
        }

        let top_conf = predictions.first().map(|p| p.confidence).unwrap_or(0.0);
        let threshold = self.metadata.confidence_threshold;
        let low_conf = top_conf < threshold;
        if !low_conf {
            clarifying_questions.clear();
        }

        let uncertainty_note = if low_conf {
            "Low visual confidence — multiple skin conditions share overlapping appearance; ask the follow-up symptom questions below and combine with symptom text before guidance.".to_string()
        } else {
            "Moderate-to-high visual match; combine with patient symptom history before guidance.".to_string()
        };

        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        Ok(SkinAnalysisResult {
            model: self.metadata.model_name.clone(),
            image_size: format!("{orig_w}x{orig_h}"),
            top_prediction: predictions.first().map(|p| p.condition_name.clone()),
            clinical_group: predictions.first().map(|p| p.clinical_group.clone()),
            top_confidence: top_conf,
            uncertainty_note,
            clarifying_symptom_questions: clarifying_questions,
            differential_predictions: predictions,
            inference_ms: (elapsed_ms * 100.0).round() / 100.0,
            medical_disclaimer: "AI image predictions are for decision-support and educational research only and are NOT confirmed medical diagnoses. Please consult a qualified dermatologist or healthcare professional.".to_string(),
        })
    }
}
