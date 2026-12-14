//! Native Rust ONNX Runtime inference engine for BioCLIP 2.5 Huge + Ayurvedic 391-species model.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use ndarray::Array2;
use ort::environment::Environment;
use ort::ep;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::TensorRef;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::preprocess::preprocess_image_file;
use crate::tokenizer::{ClipTokenizer, CONTEXT_LENGTH};

pub type Result<T> = std::result::Result<T, BioClipError>;

#[derive(Debug, Error)]
pub enum BioClipError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("ONNX Runtime error: {0}")]
    Ort(String),
    #[error("Image error: {0}")]
    Image(String),
    #[error("Tokenizer error: {0}")]
    Tokenizer(String),
    #[error("Invalid input: {0}")]
    InvalidInput(String),
}

impl<T> From<ort::Error<T>> for BioClipError {
    fn from(e: ort::Error<T>) -> Self {
        BioClipError::Ort(e.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeciesCatalogEntry {
    pub class_id: usize,
    pub class_label: String,
    pub scientific_name: String,
    pub common_name: String,
    pub botanical_family: String,
    pub leaf_shape: String,
    pub leaf_margin: String,
    pub leaf_texture: String,
    pub medicinal_uses: String,
    pub image_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModelMetadata {
    pub base_model: String,
    pub dataset_repo: String,
    pub num_classes: usize,
    pub base_logit_scale: f32,
    pub catalog: Vec<SpeciesCatalogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AyurvedicPrediction {
    pub class_id: usize,
    pub class_label: String,
    pub scientific_name: String,
    pub common_name: String,
    pub botanical_family: String,
    pub leaf_shape: String,
    pub leaf_margin: String,
    pub leaf_texture: String,
    pub medicinal_uses: String,
    pub probability: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AyurvedicClassificationResult {
    pub model: String,
    pub num_species: usize,
    pub inference_ms: f64,
    pub predictions: Vec<AyurvedicPrediction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZeroShotPrediction {
    pub label: String,
    pub prompt: String,
    pub probability: f32,
    pub cosine_similarity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZeroShotClassificationResult {
    pub model: String,
    pub logit_scale: f32,
    pub inference_ms: f64,
    pub predictions: Vec<ZeroShotPrediction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageComparisonResult {
    pub cosine_similarity: f32,
    pub similarity_percent: f32,
    pub inference_ms: f64,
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
        ort::init_from(&candidate_dll).map_err(|e| BioClipError::Ort(e.to_string()))?
    } else if let Ok(env_path) = std::env::var("ORT_DYLIB_PATH") {
        ort::init_from(env_path).map_err(|e| BioClipError::Ort(e.to_string()))?
    } else {
        ort::init()
    };

    let use_dml = std::env::var("BIOCLIP_USE_DIRECTML")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    let env = if use_dml {
        builder
            .with_name("bioclip25-dsh")
            .with_execution_providers([
                ep::DirectML::default().build(),
                ep::CPU::default().build(),
            ])
            .build()?
    } else {
        builder
            .with_name("bioclip25-dsh")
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

pub struct BioClipEngine {
    model_dir: PathBuf,
    visual_session: Mutex<Session>,
    text_session: Mutex<Session>,
    tokenizer: ClipTokenizer,
    metadata: ModelMetadata,
}

impl BioClipEngine {
    /// Load ONNX models, tokenizer, and 391-species botanical metadata from `model_dir`.
    pub fn load(model_dir: impl AsRef<Path>) -> Result<Self> {
        let model_dir = model_dir.as_ref().to_path_buf();
        let meta_str = fs::read_to_string(model_dir.join("ayurvedic_metadata.json"))?;
        let metadata: ModelMetadata = serde_json::from_str(&meta_str)?;
        let tokenizer = ClipTokenizer::from_files(
            &model_dir.join("vocab.json"),
            &model_dir.join("merges.txt"),
        )?;

        let env = get_or_init_ort_env(&model_dir)?;
        let visual_session = Session::builder(&env)?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .commit_from_file(model_dir.join("bioclip25_visual.onnx"))?;

        let text_session = Session::builder(&env)?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .commit_from_file(model_dir.join("bioclip25_text.onnx"))?;

        Ok(Self {
            model_dir,
            visual_session: Mutex::new(visual_session),
            text_session: Mutex::new(text_session),
            tokenizer,
            metadata,
        })
    }

    pub fn model_dir(&self) -> &Path {
        &self.model_dir
    }

    pub fn num_species(&self) -> usize {
        self.metadata.num_classes
    }

    fn run_visual(&self, image_path: &Path) -> Result<(Vec<f32>, Vec<f32>, Vec<f32>)> {
        let pixel_values = preprocess_image_file(image_path)?;
        let mut sess = self
            .visual_session
            .lock()
            .map_err(|_| BioClipError::Ort("visual session mutex poisoned".into()))?;
        let outputs = sess.run(ort::inputs![TensorRef::from_array_view(&pixel_values)?])?;

        let base_emb = outputs[0]
            .try_extract_array::<f32>()?
            .iter()
            .copied()
            .collect();
        let ayur_emb = outputs[1]
            .try_extract_array::<f32>()?
            .iter()
            .copied()
            .collect();
        let ayur_logits = outputs[2]
            .try_extract_array::<f32>()?
            .iter()
            .copied()
            .collect();
        Ok((base_emb, ayur_emb, ayur_logits))
    }

    fn encode_texts(&self, prompts: &[String]) -> Result<Vec<Vec<f32>>> {
        if prompts.is_empty() {
            return Ok(Vec::new());
        }
        let n = prompts.len();
        let mut arr = Array2::<i64>::zeros((n, CONTEXT_LENGTH));
        for (row_idx, prompt) in prompts.iter().enumerate() {
            let ids = self.tokenizer.encode(prompt);
            for (col_idx, &id) in ids.iter().enumerate() {
                arr[[row_idx, col_idx]] = id;
            }
        }

        let mut sess = self
            .text_session
            .lock()
            .map_err(|_| BioClipError::Ort("text session mutex poisoned".into()))?;
        let outputs = sess.run(ort::inputs![TensorRef::from_array_view(&arr)?])?;
        let flat = outputs[0].try_extract_array::<f32>()?;
        let dim = flat.shape()[1];
        let data: Vec<f32> = flat.iter().copied().collect();
        Ok(data.chunks_exact(dim).map(|c| c.to_vec()).collect())
    }

    /// Classify a leaf/plant image across the 391 fine-tuned Ayurvedic & botanical species.
    pub fn classify_ayurvedic(
        &self,
        image_path: impl AsRef<Path>,
        top_k: usize,
    ) -> Result<AyurvedicClassificationResult> {
        let t0 = Instant::now();
        let (_base_emb, _ayur_emb, logits) = self.run_visual(image_path.as_ref())?;
        let probs = softmax(&logits);

        let mut indexed: Vec<(usize, f32)> = probs.into_iter().enumerate().collect();
        indexed.sort_by(|a, b| b.1.total_cmp(&a.1));

        let k = top_k.max(1).min(indexed.len());
        let predictions = indexed[..k]
            .iter()
            .map(|&(idx, prob)| {
                let entry = &self.metadata.catalog[idx];
                AyurvedicPrediction {
                    class_id: entry.class_id,
                    class_label: entry.class_label.clone(),
                    scientific_name: entry.scientific_name.clone(),
                    common_name: entry.common_name.clone(),
                    botanical_family: entry.botanical_family.clone(),
                    leaf_shape: entry.leaf_shape.clone(),
                    leaf_margin: entry.leaf_margin.clone(),
                    leaf_texture: entry.leaf_texture.clone(),
                    medicinal_uses: entry.medicinal_uses.clone(),
                    probability: prob,
                }
            })
            .collect();

        Ok(AyurvedicClassificationResult {
            model: format!("{} (Ayurvedic 391-species fine-tuned)", self.metadata.base_model),
            num_species: self.metadata.num_classes,
            inference_ms: (t0.elapsed().as_secs_f64() * 10000.0).round() / 10.0,
            predictions,
        })
    }

    /// Zero-shot classification against arbitrary candidate species/labels using BioCLIP 2.5 Huge.
    pub fn classify_zero_shot(
        &self,
        image_path: impl AsRef<Path>,
        labels: &[String],
        template: &str,
        top_k: usize,
    ) -> Result<ZeroShotClassificationResult> {
        let cleaned: Vec<String> = labels
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if cleaned.is_empty() {
            return Err(BioClipError::InvalidInput(
                "at least one candidate label is required".into(),
            ));
        }

        let t0 = Instant::now();
        let prompts: Vec<String> = cleaned
            .iter()
            .map(|lbl| {
                if template.contains("{label}") {
                    template.replace("{label}", lbl)
                } else if template.trim().is_empty() {
                    lbl.clone()
                } else {
                    format!("{} {lbl}", template.trim())
                }
            })
            .collect();

        let (img_emb, _, _) = self.run_visual(image_path.as_ref())?;
        let text_embs = self.encode_texts(&prompts)?;
        let scale = self.metadata.base_logit_scale;

        let sims: Vec<f32> = text_embs
            .iter()
            .map(|t| img_emb.iter().zip(t.iter()).map(|(a, b)| a * b).sum())
            .collect();
        let scaled: Vec<f32> = sims.iter().map(|&s| s * scale).collect();
        let probs = softmax(&scaled);

        let mut rows: Vec<ZeroShotPrediction> = cleaned
            .into_iter()
            .enumerate()
            .map(|(i, label)| ZeroShotPrediction {
                label,
                prompt: prompts[i].clone(),
                probability: probs[i],
                cosine_similarity: sims[i],
            })
            .collect();
        rows.sort_by(|a, b| b.probability.total_cmp(&a.probability));
        rows.truncate(top_k.max(1));

        Ok(ZeroShotClassificationResult {
            model: self.metadata.base_model.clone(),
            logit_scale: scale,
            inference_ms: (t0.elapsed().as_secs_f64() * 10000.0).round() / 10.0,
            predictions: rows,
        })
    }

    /// Compute BioCLIP 2.5 Huge visual cosine similarity between two specimen images.
    pub fn compare_images(
        &self,
        image_a: impl AsRef<Path>,
        image_b: impl AsRef<Path>,
    ) -> Result<ImageComparisonResult> {
        let t0 = Instant::now();
        let (emb_a, _, _) = self.run_visual(image_a.as_ref())?;
        let (emb_b, _, _) = self.run_visual(image_b.as_ref())?;
        let sim: f32 = emb_a
            .iter()
            .zip(emb_b.iter())
            .map(|(a, b)| a * b)
            .sum::<f32>()
            .clamp(-1.0, 1.0);

        Ok(ImageComparisonResult {
            cosine_similarity: (sim * 1_000_000.0).round() / 1_000_000.0,
            similarity_percent: ((sim.max(0.0) * 100.0) * 100.0).round() / 100.0,
            inference_ms: (t0.elapsed().as_secs_f64() * 10000.0).round() / 10.0,
        })
    }
}
