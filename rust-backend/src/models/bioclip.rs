//! BioCLIP 2.5 Huge + 391-species adapter ONNX inference + OpenCLIP BPE tokenizer in Rust.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};
use ndarray::{Array2, Array4};
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::TensorRef;
use regex::Regex;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{get_or_init_ort_env, round4, softmax};

pub const BIOCLIP_IMAGE_SIZE: u32 = 224;
pub const CLIP_MEAN: [f32; 3] = [0.48145466, 0.4578275, 0.40821073];
pub const CLIP_STD: [f32; 3] = [0.26862954, 0.26130258, 0.27577711];
const START_OF_TEXT: i64 = 49406;
const END_OF_TEXT: i64 = 49407;
pub const CONTEXT_LENGTH: usize = 77;

#[derive(Debug, Error)]
pub enum BioClipError {
    #[error("BioCLIP ONNX files missing: {0}")]
    MissingConfig(String),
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
pub struct BioClipMetadata {
    pub base_model: String,
    pub dataset_repo: String,
    pub num_classes: usize,
    pub base_logit_scale: f32,
    pub catalog: Vec<SpeciesCatalogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlantPrediction {
    pub class_id: usize,
    pub class_label: String,
    pub botanical_name: String,
    pub common_name: String,
    pub botanical_family: String,
    pub leaf_shape: String,
    pub leaf_margin: String,
    pub leaf_texture: String,
    pub medicinal_uses: String,
    pub confidence: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BioClipClassificationResult {
    pub model: String,
    pub num_species: usize,
    pub inference_ms: f64,
    pub botanical_domain_score: f32,
    pub predictions: Vec<PlantPrediction>,
}

fn bytes_to_unicode() -> HashMap<u8, char> {
    let mut bs: Vec<u8> = (b'!'..=b'~')
        .chain(0xA1u8..=0xACu8)
        .chain(0xAEu8..=0xFFu8)
        .collect();
    let mut cs: Vec<u32> = bs.iter().map(|&b| b as u32).collect();
    let mut n: u32 = 0;
    for b in 0u8..=255u8 {
        if !bs.contains(&b) {
            bs.push(b);
            cs.push(256 + n);
            n += 1;
        }
    }
    bs.into_iter()
        .zip(cs.into_iter().filter_map(char::from_u32))
        .collect()
}

fn get_pairs(word: &[String]) -> HashSet<(String, String)> {
    let mut pairs = HashSet::new();
    for win in word.windows(2) {
        pairs.insert((win[0].clone(), win[1].clone()));
    }
    pairs
}

pub struct ClipTokenizer {
    byte_encoder: HashMap<u8, char>,
    encoder: HashMap<String, i64>,
    bpe_ranks: HashMap<(String, String), usize>,
    pattern: Regex,
}

impl ClipTokenizer {
    pub fn from_files(vocab_path: &Path, merges_path: &Path) -> Result<Self, BioClipError> {
        let vocab_str = fs::read_to_string(vocab_path)?;
        let encoder: HashMap<String, i64> = serde_json::from_str(&vocab_str)?;
        let merges_str = fs::read_to_string(merges_path)?;
        let mut bpe_ranks = HashMap::new();
        for (rank, line) in merges_str.lines().skip(1).enumerate() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() == 2 {
                bpe_ranks.insert((parts[0].to_string(), parts[1].to_string()), rank);
            }
        }
        let pattern = Regex::new(
            r"(?i)<\|startoftext\|>|<\|endoftext\|>|'s|'t|'re|'ve|'m|'ll|'d|\p{L}+|\p{N}|[^\s\p{L}\p{N}]+",
        )
        .map_err(|e| BioClipError::Tokenizer(e.to_string()))?;

        Ok(Self {
            byte_encoder: bytes_to_unicode(),
            encoder,
            bpe_ranks,
            pattern,
        })
    }

    fn bpe(&self, token: &str) -> Vec<String> {
        let chars: Vec<char> = token.chars().collect();
        if chars.is_empty() {
            return Vec::new();
        }
        let mut word: Vec<String> = chars[..chars.len() - 1]
            .iter()
            .map(|c| c.to_string())
            .collect();
        word.push(format!("{}</w>", chars[chars.len() - 1]));
        let mut pairs = get_pairs(&word);
        if pairs.is_empty() {
            return word;
        }
        loop {
            let best = pairs
                .iter()
                .filter_map(|p| self.bpe_ranks.get(p).map(|&r| (r, p.clone())))
                .min_by_key(|(r, _)| *r);
            let Some((_, (first, second))) = best else {
                break;
            };
            let mut new_word = Vec::with_capacity(word.len());
            let mut i = 0;
            while i < word.len() {
                if let Some(j) = word[i..].iter().position(|w| w == &first) {
                    let abs_j = i + j;
                    new_word.extend_from_slice(&word[i..abs_j]);
                    if abs_j + 1 < word.len() && word[abs_j + 1] == second {
                        new_word.push(format!("{first}{second}"));
                        i = abs_j + 2;
                    } else {
                        new_word.push(word[abs_j].clone());
                        i = abs_j + 1;
                    }
                } else {
                    new_word.extend_from_slice(&word[i..]);
                    break;
                }
            }
            word = new_word;
            if word.len() == 1 {
                break;
            }
            pairs = get_pairs(&word);
        }
        word
    }

    pub fn encode(&self, text: &str) -> [i64; CONTEXT_LENGTH] {
        let cleaned = text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let mut tokens = Vec::with_capacity(CONTEXT_LENGTH);
        tokens.push(START_OF_TEXT);
        for mat in self.pattern.find_iter(&cleaned) {
            let mapped: String = mat
                .as_str()
                .as_bytes()
                .iter()
                .filter_map(|b| self.byte_encoder.get(b).copied())
                .collect();
            for bpe_tok in self.bpe(&mapped) {
                if let Some(&id) = self.encoder.get(&bpe_tok) {
                    tokens.push(id);
                }
            }
        }
        if tokens.len() >= CONTEXT_LENGTH {
            tokens.truncate(CONTEXT_LENGTH);
            tokens[CONTEXT_LENGTH - 1] = END_OF_TEXT;
        } else {
            tokens.push(END_OF_TEXT);
            tokens.resize(CONTEXT_LENGTH, 0);
        }
        let mut out = [0i64; CONTEXT_LENGTH];
        out.copy_from_slice(&tokens[..CONTEXT_LENGTH]);
        out
    }
}

pub fn preprocess_bioclip_dynamic(img: &DynamicImage) -> Result<Array4<f32>, BioClipError> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Err(BioClipError::Image("image has zero dimensions".into()));
    }
    let (new_w, new_h) = if w <= h {
        let nh = ((h as f64) * (BIOCLIP_IMAGE_SIZE as f64) / (w as f64)).round() as u32;
        (BIOCLIP_IMAGE_SIZE, nh.max(BIOCLIP_IMAGE_SIZE))
    } else {
        let nw = ((w as f64) * (BIOCLIP_IMAGE_SIZE as f64) / (h as f64)).round() as u32;
        (nw.max(BIOCLIP_IMAGE_SIZE), BIOCLIP_IMAGE_SIZE)
    };
    let resized = img.resize_exact(new_w, new_h, FilterType::CatmullRom);
    let crop_x = (new_w.saturating_sub(BIOCLIP_IMAGE_SIZE)) / 2;
    let crop_y = (new_h.saturating_sub(BIOCLIP_IMAGE_SIZE)) / 2;
    let cropped = resized
        .crop_imm(crop_x, crop_y, BIOCLIP_IMAGE_SIZE, BIOCLIP_IMAGE_SIZE)
        .to_rgb8();

    let mut tensor = Array4::<f32>::zeros((1, 3, BIOCLIP_IMAGE_SIZE as usize, BIOCLIP_IMAGE_SIZE as usize));
    for (x, y, px) in cropped.enumerate_pixels() {
        let xi = x as usize;
        let yi = y as usize;
        for c in 0..3 {
            let val = (px[c] as f32) / 255.0;
            tensor[[0, c, yi, xi]] = (val - CLIP_MEAN[c]) / CLIP_STD[c];
        }
    }
    Ok(tensor)
}

pub struct BioClipEngine {
    pub model_dir: PathBuf,
    visual_session: Mutex<Session>,
    domain_text_embeddings: Vec<Vec<f32>>,
    pub metadata: BioClipMetadata,
}

impl BioClipEngine {
    pub fn load(model_dir: impl AsRef<Path>) -> Result<Self, BioClipError> {
        let model_dir = model_dir.as_ref().to_path_buf();
        let meta_path = model_dir.join("ayurvedic_metadata.json");
        let visual_path = model_dir.join("bioclip25_visual.onnx");
        let text_path = model_dir.join("bioclip25_text.onnx");
        let vocab_path = model_dir.join("vocab.json");
        let merges_path = model_dir.join("merges.txt");

        for req in [&meta_path, &visual_path, &text_path, &vocab_path, &merges_path] {
            if !req.is_file() {
                return Err(BioClipError::MissingConfig(format!(
                    "Missing BioCLIP ONNX artifact: {}",
                    req.display()
                )));
            }
        }

        let meta_str = fs::read_to_string(&meta_path)?;
        let metadata: BioClipMetadata = serde_json::from_str(&meta_str)?;
        let tokenizer = ClipTokenizer::from_files(&vocab_path, &merges_path)?;
        let env = get_or_init_ort_env(&model_dir).map_err(BioClipError::Ort)?;

        // Precompute the 2 domain-check text embeddings using bioclip25_text.onnx, then drop text_session to keep RAM lean.
        let domain_prompts = [
            "a botanical photograph of a plant, leaf, flower, herb, fruit, seed, bark, or tree",
            "a non-plant photograph of human skin, a person, face, animal, building, text, or manufactured object",
        ];
        let mut arr = Array2::<i64>::zeros((domain_prompts.len(), CONTEXT_LENGTH));
        for (row_idx, p) in domain_prompts.iter().enumerate() {
            let ids = tokenizer.encode(p);
            for (col_idx, &id) in ids.iter().enumerate() {
                arr[[row_idx, col_idx]] = id;
            }
        }
        let domain_text_embeddings = {
            let mut text_session = Session::builder(&env)?
                .with_optimization_level(GraphOptimizationLevel::Level3)?
                .commit_from_file(&text_path)?;
            let outputs = text_session.run(ort::inputs![TensorRef::from_array_view(&arr)?])?;
            let flat = outputs[0].try_extract_array::<f32>()?;
            let dim = flat.shape()[1];
            let data: Vec<f32> = flat.iter().copied().collect();
            data.chunks_exact(dim).map(|c| c.to_vec()).collect()
        };

        let visual_session = Session::builder(&env)?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .commit_from_file(&visual_path)?;

        Ok(Self {
            model_dir,
            visual_session: Mutex::new(visual_session),
            domain_text_embeddings,
            metadata,
        })
    }

    pub fn predict_bytes(
        &self,
        image_bytes: &[u8],
        top_k: usize,
    ) -> Result<BioClipClassificationResult, BioClipError> {
        let img = image::load_from_memory(image_bytes)
            .map_err(|e| BioClipError::Image(format!("Failed to decode plant image bytes: {e}")))?;
        self.predict_image(&img, top_k)
    }

    pub fn predict_file(
        &self,
        path: &Path,
        top_k: usize,
    ) -> Result<BioClipClassificationResult, BioClipError> {
        let img = image::open(path)
            .map_err(|e| BioClipError::Image(format!("Failed to open {}: {e}", path.display())))?;
        self.predict_image(&img, top_k)
    }

    pub fn predict_image(
        &self,
        img: &DynamicImage,
        top_k: usize,
    ) -> Result<BioClipClassificationResult, BioClipError> {
        let t0 = Instant::now();
        let pixel_values = preprocess_bioclip_dynamic(img)?;

        let (base_emb, ayur_logits) = {
            let mut sess = self
                .visual_session
                .lock()
                .map_err(|_| BioClipError::Ort("visual session mutex poisoned".into()))?;
            let outputs = sess.run(ort::inputs![TensorRef::from_array_view(&pixel_values)?])?;
            let base: Vec<f32> = outputs[0].try_extract_array::<f32>()?.iter().copied().collect();
            let logits: Vec<f32> = outputs[2].try_extract_array::<f32>()?.iter().copied().collect();
            (base, logits)
        };

        // Zero-shot botanical domain score from base_embedding vs precomputed text embeddings.
        let scale = self.metadata.base_logit_scale;
        let domain_scaled: Vec<f32> = self
            .domain_text_embeddings
            .iter()
            .map(|t| {
                let sim: f32 = base_emb.iter().zip(t.iter()).map(|(a, b)| a * b).sum();
                sim * scale
            })
            .collect();
        let domain_probs = softmax(&domain_scaled);
        let botanical_domain_score = round4(domain_probs.first().copied().unwrap_or(1.0));

        let probs = softmax(&ayur_logits);
        let mut indexed: Vec<(usize, f32)> = probs.into_iter().enumerate().collect();
        indexed.sort_by(|a, b| b.1.total_cmp(&a.1));
        let k = top_k.max(1).min(indexed.len());

        let predictions = indexed[..k]
            .iter()
            .map(|&(idx, prob)| {
                let entry = &self.metadata.catalog[idx];
                PlantPrediction {
                    class_id: entry.class_id,
                    class_label: entry.class_label.clone(),
                    botanical_name: entry.scientific_name.clone(),
                    common_name: entry.common_name.clone(),
                    botanical_family: entry.botanical_family.clone(),
                    leaf_shape: entry.leaf_shape.clone(),
                    leaf_margin: entry.leaf_margin.clone(),
                    leaf_texture: entry.leaf_texture.clone(),
                    medicinal_uses: entry.medicinal_uses.clone(),
                    confidence: round4(prob),
                }
            })
            .collect();

        Ok(BioClipClassificationResult {
            model: format!("{} (Ayurvedic 391-species ONNX)", self.metadata.base_model),
            num_species: self.metadata.num_classes,
            inference_ms: (t0.elapsed().as_secs_f64() * 100.0).round() / 100.0,
            botanical_domain_score,
            predictions,
        })
    }
}
