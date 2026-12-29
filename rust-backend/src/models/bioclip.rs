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

use super::{decode_image_with_exif, get_or_init_ort_env, round4, softmax};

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

#[derive(Debug, Clone, Deserialize)]
pub struct ZeroShotSpeciesMeta {
    pub index: usize,
    #[serde(default)]
    pub plant_id: Option<String>,
    pub scientific_name: String,
    #[serde(default)]
    pub common_name: Option<String>,
    #[serde(default)]
    pub sanskrit_name: Option<String>,
    #[serde(default)]
    pub telugu_name: Option<String>,
    #[serde(default)]
    pub botanical_family: Option<String>,
    #[serde(default)]
    pub in_391_finetuned: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ZeroShot1357Metadata {
    pub num_species: usize,
    pub embed_dim: usize,
    pub base_logit_scale: f32,
    #[serde(default)]
    pub note: Option<String>,
    pub species: Vec<ZeroShotSpeciesMeta>,
}

pub struct ZeroShot1357Index {
    pub species: Vec<ZeroShotSpeciesMeta>,
    pub embed_dim: usize,
    pub base_logit_scale: f32,
    /// Row-major L2-normalized text embeddings [num_species * embed_dim].
    pub embeddings: Vec<f32>,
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
pub struct ZeroShotScore {
    pub label: String,
    pub group: String,
    pub score: f32,
    pub urgent_hint: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageDomainObservation {
    pub plant_score: f32,
    pub skin_score: f32,
    pub other_score: f32,
    pub unclear_score: f32,
    pub mean_brightness: f32,
    pub contrast_std: f32,
    pub sharpness_score: f32,
    pub broad_plant_taxa: Vec<ZeroShotScore>,
    pub skin_visual_features: Vec<ZeroShotScore>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BioClipClassificationResult {
    pub model: String,
    pub num_species: usize,
    pub inference_ms: f64,
    pub botanical_domain_score: f32,
    pub predictions: Vec<PlantPrediction>,
    pub domain_observation: ImageDomainObservation,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zero_shot_1357_candidates: Vec<PlantPrediction>,
}

pub struct BioClipSinglePassInspection {
    pub decoded_image: DynamicImage,
    pub classification: BioClipClassificationResult,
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
        let cleaned = text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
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

    let mut tensor = Array4::<f32>::zeros((
        1,
        3,
        BIOCLIP_IMAGE_SIZE as usize,
        BIOCLIP_IMAGE_SIZE as usize,
    ));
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

struct LabeledPromptEmb {
    label: String,
    group: String,
    urgent_hint: bool,
    embedding: Vec<f32>,
}

pub struct BioClipEngine {
    pub model_dir: PathBuf,
    visual_session: Mutex<Session>,
    domain_text_embeddings: Vec<Vec<f32>>,
    four_domain_embeddings: Vec<Vec<f32>>,
    broad_taxon_embeddings: Vec<LabeledPromptEmb>,
    skin_feature_embeddings: Vec<LabeledPromptEmb>,
    pub zero_shot_1357: Option<ZeroShot1357Index>,
    pub metadata: BioClipMetadata,
}

fn load_npy_f32_matrix(path: &Path) -> Result<(usize, usize, Vec<f32>), BioClipError> {
    let raw = fs::read(path)?;
    if raw.len() < 12 || &raw[..6] != b"\x93NUMPY" {
        return Err(BioClipError::Image(format!(
            "Invalid NPY magic header in {}",
            path.display()
        )));
    }
    let major = raw[6];
    let (hdr_len, data_offset) = match major {
        1 => {
            let hl = u16::from_le_bytes([raw[8], raw[9]]) as usize;
            (hl, 10usize + hl)
        }
        2 | 3 => {
            if raw.len() < 14 {
                return Err(BioClipError::Image("Truncated NPY v2/v3 header".into()));
            }
            let hl = u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]) as usize;
            (hl, 12usize + hl)
        }
        v => {
            return Err(BioClipError::Image(format!("Unsupported NPY version {v}")));
        }
    };
    if raw.len() < data_offset {
        return Err(BioClipError::Image("Truncated NPY header".into()));
    }
    let hdr_str = std::str::from_utf8(&raw[(data_offset - hdr_len)..data_offset])
        .map_err(|_| BioClipError::Image("Non-UTF8 NPY header".into()))?;
    if !hdr_str.contains("'<f4'") && !hdr_str.contains("\"<f4\"") {
        return Err(BioClipError::Image(format!(
            "Expected float32 (<f4) NPY dtype, got {hdr_str}"
        )));
    }
    let body = &raw[data_offset..];
    if body.len() % 4 != 0 {
        return Err(BioClipError::Image("NPY float32 body not 4-byte aligned".into()));
    }
    let mut vals = Vec::with_capacity(body.len() / 4);
    for chunk in body.chunks_exact(4) {
        vals.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Ok((0, 0, vals))
}

fn load_zero_shot_1357_index(zs_dir: &Path) -> Option<ZeroShot1357Index> {
    let meta_path = zs_dir.join("ayurveda_1357_index_metadata.json");
    let emb_path = zs_dir.join("ayurveda_1357_text_embeddings.npy");
    if !meta_path.is_file() || !emb_path.is_file() {
        return None;
    }
    let meta_str = fs::read_to_string(&meta_path).ok()?;
    let meta: ZeroShot1357Metadata = match serde_json::from_str(&meta_str) {
        Ok(m) => m,
        Err(e) => {
            tracing::warn!("Failed to parse {}: {e}", meta_path.display());
            return None;
        }
    };
    let (_, _, embeddings) = match load_npy_f32_matrix(&emb_path) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("Failed to read {}: {e}", emb_path.display());
            return None;
        }
    };
    let expected = meta.species.len().saturating_mul(meta.embed_dim);
    if expected == 0 || embeddings.len() != expected {
        tracing::warn!(
            "Zero-shot 1357 embedding dimension mismatch: expected {}, got {}",
            expected,
            embeddings.len()
        );
        return None;
    }
    Some(ZeroShot1357Index {
        species: meta.species,
        embed_dim: meta.embed_dim,
        base_logit_scale: meta.base_logit_scale,
        embeddings,
    })
}

fn encode_prompts_batch(
    text_session: &mut Session,
    tokenizer: &ClipTokenizer,
    prompts: &[&str],
) -> Result<Vec<Vec<f32>>, BioClipError> {
    let mut arr = Array2::<i64>::zeros((prompts.len(), CONTEXT_LENGTH));
    for (row_idx, p) in prompts.iter().enumerate() {
        let ids = tokenizer.encode(p);
        for (col_idx, &id) in ids.iter().enumerate() {
            arr[[row_idx, col_idx]] = id;
        }
    }
    let outputs = text_session.run(ort::inputs![TensorRef::from_array_view(&arr)?])?;
    let flat = outputs[0].try_extract_array::<f32>()?;
    let dim = flat.shape()[1];
    let data: Vec<f32> = flat.iter().copied().collect();
    Ok(data.chunks_exact(dim).map(|c| c.to_vec()).collect())
}

pub fn compute_visual_quality_metrics(img: &DynamicImage) -> (f32, f32, f32) {
    let thumb = img.resize_exact(128, 128, FilterType::Triangle).to_rgb8();
    let w = thumb.width() as usize;
    let h = thumb.height() as usize;
    let n = (w * h).max(1) as f64;
    let mut lums = vec![0.0_f64; w * h];
    let mut sum = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for (idx, px) in thumb.pixels().enumerate() {
        let lum = 0.299 * (px[0] as f64) + 0.587 * (px[1] as f64) + 0.114 * (px[2] as f64);
        lums[idx] = lum;
        sum += lum;
        sum_sq += lum * lum;
    }
    let mean_b = sum / n;
    let contrast_std = (sum_sq / n - mean_b * mean_b).max(0.0).sqrt();

    let mut grad_sum = 0.0_f64;
    let mut grad_cnt = 0usize;
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let gx = (lums[y * w + (x + 1)] - lums[y * w + (x - 1)]).abs();
            let gy = (lums[(y + 1) * w + x] - lums[(y - 1) * w + x]).abs();
            grad_sum += gx + gy;
            grad_cnt += 1;
        }
    }
    let sharpness = (grad_sum / (grad_cnt.max(1) as f64)) as f32;
    ((mean_b / 255.0) as f32, contrast_std as f32, sharpness)
}

impl BioClipEngine {
    pub fn load(model_dir: impl AsRef<Path>) -> Result<Self, BioClipError> {
        Self::load_with_zero_shot(model_dir, None)
    }

    pub fn load_with_zero_shot(
        model_dir: impl AsRef<Path>,
        zero_shot_dir: Option<&Path>,
    ) -> Result<Self, BioClipError> {
        let model_dir = model_dir.as_ref().to_path_buf();
        let meta_path = model_dir.join("ayurvedic_metadata.json");
        let visual_path = model_dir.join("bioclip25_visual.onnx");
        let text_path = model_dir.join("bioclip25_text.onnx");
        let vocab_path = model_dir.join("vocab.json");
        let merges_path = model_dir.join("merges.txt");

        for req in [
            &meta_path,
            &visual_path,
            &text_path,
            &vocab_path,
            &merges_path,
        ] {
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

        // Precompute domain-check, 4-class OOD domain, open-set taxon, and descriptive skin-feature text embeddings,
        // then drop text_session to keep RAM lean.
        let domain_prompts = [
            "a botanical photograph of a plant, colorful flower petals, green leaf, medicinal herb, cactus, fruit, bark, or tree",
            "a non-plant photograph of human arm skin, a person, vehicle, coffee mug, building, text screenshot, or manufactured object",
        ];
        // Note: deliberately avoid color words like "redness" in skin prompt so crimson/pink flowers
        // (Hibiscus, Rose, Lotus) are never misrouted into the skin domain by single-word prompt overlap.
        let four_domain_prompts = [
            "a botanical photograph of a living plant, vibrant flower petals with stamens, green leaf, herb, cactus, succulent, tree, or garden foliage",
            "a clinical photograph of human dermatology skin lesion on arm, face, torso, palm, or body epidermis",
            "a photograph of a car, vehicle, coffee mug, furniture, laptop, brick building, text UI screenshot, or manufactured object",
            "an unreadable severely blurry, solid blank, pitch black, or overexposed photograph",
        ];
        let taxon_specs: &[(&str, &str, &str)] = &[
            (
                "Cactus / Succulent",
                "Family: Cactaceae / Succulent (outside 391-species catalog)",
                "a photograph of a cactus or desert succulent with thick fleshy stems or spines",
            ),
            (
                "Succulent Rosette",
                "Family: Crassulaceae / Asphodelaceae",
                "a succulent plant with thick fleshy rosette leaves",
            ),
            (
                "Fern",
                "Class: Polypodiopsida (outside 391-species catalog)",
                "a fern plant with divided feathery green fronds",
            ),
            (
                "Conifer / Pine",
                "Division: Pinophyta (outside 391-species catalog)",
                "a conifer pine or fir branch with needle-like leaves",
            ),
            (
                "Palm / Cycad",
                "Family: Arecaceae (outside 391-species catalog)",
                "a palm plant with large fan-shaped or feather fronds",
            ),
            (
                "Grass / Bamboo",
                "Family: Poaceae (outside 391-species catalog)",
                "a grass, bamboo, or narrow blade-leaved monocot plant",
            ),
            (
                "Orchid / Bulbous Blossom",
                "Family: Orchidaceae / Liliaceae",
                "a flowering orchid, lily, or bulbous ornamental bloom",
            ),
            (
                "Flowering Plant",
                "Clade: Angiospermae (flowering plant)",
                "a close-up of colorful garden flowers and petals",
            ),
            (
                "Shrub / Woody Tree",
                "Clade: Woody Angiosperm / Tree or Shrub",
                "a photograph of a woody tree branch, shrub, or garden bush with leaves",
            ),
            (
                "Vine / Climber",
                "Habit: Climbing Vine / Creeper",
                "a climbing botanical vine or trailing creeper plant with stems and leaves",
            ),
            (
                "Aquatic Plant / Moss",
                "Habit: Aquatic Flora / Bryophyte Moss",
                "a photograph of moss, lichen, or a floating water plant like lotus or water lily",
            ),
            (
                "Broadleaf Herb / Foliage",
                "Clade: Eudicots / Medicinal Broadleaf Flora",
                "a green broadleaf herb, shrub leaf, or tree foliage specimen",
            ),
        ];
        let skin_specs: &[(&str, bool, &str)] = &[
            (
                "visible redness / erythema",
                false,
                "close-up human skin showing visible redness, pink flushing, or erythema",
            ),
            (
                "raised bumps / papules or pustules",
                false,
                "close-up human skin with small raised bumps, papules, pimples, or pustules",
            ),
            (
                "dryness / scaling or flaking",
                false,
                "close-up human skin with dry, rough, cracked, scaly, or flaky patches",
            ),
            (
                "discoloration / pigment variation",
                false,
                "close-up human skin showing dark spots, pale patches, or uneven pigmentation",
            ),
            (
                "blisters / vesicles or crusting",
                true,
                "close-up human skin showing fluid-filled blisters, vesicles, sores, or crusting",
            ),
            (
                "localized swelling / edema",
                true,
                "close-up human skin showing swollen, puffy, or raised inflamed tissue",
            ),
            (
                "normal / largely unblemished skin",
                false,
                "close-up photograph of healthy smooth normal human skin without rash or lesion",
            ),
        ];

        let (
            domain_text_embeddings,
            four_domain_embeddings,
            broad_taxon_embeddings,
            skin_feature_embeddings,
        ) = {
            let mut text_session = Session::builder(&env)?
                .with_optimization_level(GraphOptimizationLevel::Level3)?
                .commit_from_file(&text_path)?;
            let bin_embs = encode_prompts_batch(&mut text_session, &tokenizer, &domain_prompts)?;
            let four_embs =
                encode_prompts_batch(&mut text_session, &tokenizer, &four_domain_prompts)?;

            let t_prompts: Vec<&str> = taxon_specs.iter().map(|s| s.2).collect();
            let t_embs = encode_prompts_batch(&mut text_session, &tokenizer, &t_prompts)?;
            let taxa = taxon_specs
                .iter()
                .zip(t_embs.into_iter())
                .map(|((lbl, grp, _), emb)| LabeledPromptEmb {
                    label: (*lbl).to_string(),
                    group: (*grp).to_string(),
                    urgent_hint: false,
                    embedding: emb,
                })
                .collect();

            let s_prompts: Vec<&str> = skin_specs.iter().map(|s| s.2).collect();
            let s_embs = encode_prompts_batch(&mut text_session, &tokenizer, &s_prompts)?;
            let skins = skin_specs
                .iter()
                .zip(s_embs.into_iter())
                .map(|((lbl, urg, _), emb)| LabeledPromptEmb {
                    label: (*lbl).to_string(),
                    group: if lbl.contains("normal") {
                        "normal_skin".to_string()
                    } else {
                        "Observable Skin Visual Feature".to_string()
                    },
                    urgent_hint: *urg,
                    embedding: emb,
                })
                .collect();

            (bin_embs, four_embs, taxa, skins)
        };

        let visual_session = Session::builder(&env)?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .commit_from_file(&visual_path)?;

        let zero_shot_1357 = zero_shot_dir.and_then(load_zero_shot_1357_index);

        Ok(Self {
            model_dir,
            visual_session: Mutex::new(visual_session),
            domain_text_embeddings,
            four_domain_embeddings,
            broad_taxon_embeddings,
            skin_feature_embeddings,
            zero_shot_1357,
            metadata,
        })
    }

    pub fn has_zero_shot_1357(&self) -> bool {
        self.zero_shot_1357.is_some()
    }

    pub fn zero_shot_1357_count(&self) -> usize {
        self.zero_shot_1357
            .as_ref()
            .map(|z| z.species.len())
            .unwrap_or(0)
    }

    pub fn score_zero_shot_1357(&self, base_emb: &[f32], top_k: usize) -> Vec<PlantPrediction> {
        let Some(ref zs) = self.zero_shot_1357 else {
            return Vec::new();
        };
        if base_emb.len() != zs.embed_dim || zs.species.is_empty() {
            return Vec::new();
        }
        let scale = zs.base_logit_scale.clamp(1.0, 45.0);
        let logits: Vec<f32> = zs
            .embeddings
            .chunks_exact(zs.embed_dim)
            .map(|row| {
                let sim: f32 = base_emb.iter().zip(row.iter()).map(|(a, b)| a * b).sum();
                sim * scale
            })
            .collect();
        let probs = softmax(&logits);
        let mut indexed: Vec<(usize, f32)> = probs.into_iter().enumerate().collect();
        indexed.sort_by(|a, b| b.1.total_cmp(&a.1));
        indexed
            .into_iter()
            .take(top_k.max(1))
            .filter_map(|(idx, prob)| {
                let sp = zs.species.get(idx)?;
                Some(PlantPrediction {
                    class_id: sp.index,
                    class_label: sp
                        .plant_id
                        .clone()
                        .unwrap_or_else(|| sp.scientific_name.replace(' ', "_")),
                    botanical_name: sp.scientific_name.clone(),
                    common_name: sp
                        .common_name
                        .clone()
                        .unwrap_or_else(|| sp.scientific_name.clone()),
                    botanical_family: sp.botanical_family.clone().unwrap_or_default(),
                    leaf_shape: String::new(),
                    leaf_margin: String::new(),
                    leaf_texture: String::new(),
                    medicinal_uses: String::new(),
                    confidence: round4(prob),
                })
            })
            .collect()
    }

    pub fn predict_bytes(
        &self,
        image_bytes: &[u8],
        top_k: usize,
    ) -> Result<BioClipClassificationResult, BioClipError> {
        let img = decode_image_with_exif(image_bytes)
            .map_err(|e| BioClipError::Image(format!("Failed to decode plant image bytes: {e}")))?;
        self.predict_image(&img, top_k)
    }

    pub fn predict_file(
        &self,
        path: &Path,
        top_k: usize,
    ) -> Result<BioClipClassificationResult, BioClipError> {
        let bytes = fs::read(path)?;
        self.predict_bytes(&bytes, top_k)
    }

    /// Decode once and execute a single BioCLIP 2.5 ViT-H visual pass yielding BOTH
    /// zero-shot domain/OOD observations and the 391-species classification logits.
    pub fn inspect_bytes_single_pass(
        &self,
        image_bytes: &[u8],
        top_k: usize,
    ) -> Result<BioClipSinglePassInspection, BioClipError> {
        let decoded_image = decode_image_with_exif(image_bytes)
            .map_err(|e| BioClipError::Image(format!("Failed to decode image bytes: {e}")))?;
        let classification = self.predict_image(&decoded_image, top_k)?;
        Ok(BioClipSinglePassInspection {
            decoded_image,
            classification,
        })
    }

    /// Shared zero-shot domain + botanical group + observable skin-feature assessment using BioCLIP 2.5 base encoder.
    pub fn observe_domain_bytes(
        &self,
        image_bytes: &[u8],
    ) -> Result<ImageDomainObservation, BioClipError> {
        let img = decode_image_with_exif(image_bytes)
            .map_err(|e| BioClipError::Image(format!("Failed to decode image bytes: {e}")))?;
        let pixel_values = preprocess_bioclip_dynamic(&img)?;
        let base_emb = {
            let mut sess = self
                .visual_session
                .lock()
                .map_err(|_| BioClipError::Ort("visual session mutex poisoned".into()))?;
            let outputs = sess.run(ort::inputs![TensorRef::from_array_view(&pixel_values)?])?;
            let base: Vec<f32> = outputs[0]
                .try_extract_array::<f32>()?
                .iter()
                .copied()
                .collect();
            base
        };
        Ok(self.score_base_embedding(&img, &base_emb))
    }

    fn score_base_embedding(&self, img: &DynamicImage, base_emb: &[f32]) -> ImageDomainObservation {
        // Clamp zero-shot domain temperature scale so single-prompt dot-product margins
        // cannot collapse into extreme 99%/1% spikes (domain calibration best practice).
        let scale = self.metadata.base_logit_scale.min(30.0);
        let four_scaled: Vec<f32> = self
            .four_domain_embeddings
            .iter()
            .map(|t| {
                let sim: f32 = base_emb.iter().zip(t.iter()).map(|(a, b)| a * b).sum();
                sim * scale
            })
            .collect();
        let four_probs = softmax(&four_scaled);

        let taxon_scaled: Vec<f32> = self
            .broad_taxon_embeddings
            .iter()
            .map(|item| {
                let sim: f32 = base_emb
                    .iter()
                    .zip(item.embedding.iter())
                    .map(|(a, b)| a * b)
                    .sum();
                sim * scale
            })
            .collect();
        let taxon_probs = softmax(&taxon_scaled);
        let mut broad_plant_taxa: Vec<ZeroShotScore> = self
            .broad_taxon_embeddings
            .iter()
            .zip(taxon_probs.into_iter())
            .map(|(item, p)| ZeroShotScore {
                label: item.label.clone(),
                group: item.group.clone(),
                score: round4(p),
                urgent_hint: item.urgent_hint,
            })
            .collect();
        broad_plant_taxa.sort_by(|a, b| b.score.total_cmp(&a.score));

        let skin_scaled: Vec<f32> = self
            .skin_feature_embeddings
            .iter()
            .map(|item| {
                let sim: f32 = base_emb
                    .iter()
                    .zip(item.embedding.iter())
                    .map(|(a, b)| a * b)
                    .sum();
                sim * scale
            })
            .collect();
        let skin_probs = softmax(&skin_scaled);
        let mut skin_visual_features: Vec<ZeroShotScore> = self
            .skin_feature_embeddings
            .iter()
            .zip(skin_probs.into_iter())
            .map(|(item, p)| ZeroShotScore {
                label: item.label.clone(),
                group: item.group.clone(),
                score: round4(p),
                urgent_hint: item.urgent_hint,
            })
            .collect();
        skin_visual_features.sort_by(|a, b| b.score.total_cmp(&a.score));

        let (mean_brightness, contrast_std, sharpness_score) = compute_visual_quality_metrics(img);

        ImageDomainObservation {
            plant_score: round4(four_probs.first().copied().unwrap_or(0.0)),
            skin_score: round4(four_probs.get(1).copied().unwrap_or(0.0)),
            other_score: round4(four_probs.get(2).copied().unwrap_or(0.0)),
            unclear_score: round4(four_probs.get(3).copied().unwrap_or(0.0)),
            mean_brightness,
            contrast_std,
            sharpness_score,
            broad_plant_taxa,
            skin_visual_features,
        }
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
            let base: Vec<f32> = outputs[0]
                .try_extract_array::<f32>()?
                .iter()
                .copied()
                .collect();
            let logits: Vec<f32> = outputs[2]
                .try_extract_array::<f32>()?
                .iter()
                .copied()
                .collect();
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
        let domain_observation = self.score_base_embedding(img, &base_emb);

        let probs = softmax(&ayur_logits);
        let mut indexed: Vec<(usize, f32)> = probs.into_iter().enumerate().collect();
        indexed.sort_by(|a, b| b.1.total_cmp(&a.1));
        let k = top_k.max(1).min(indexed.len());

        let predictions: Vec<PlantPrediction> = indexed[..k]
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

        let top_prob = predictions.first().map(|p| p.confidence).unwrap_or(0.0);
        let zero_shot_1357_candidates = if top_prob < 0.65 || botanical_domain_score < 0.55 {
            self.score_zero_shot_1357(&base_emb, 5)
        } else {
            Vec::new()
        };

        Ok(BioClipClassificationResult {
            model: format!("{} (Ayurvedic 391-species ONNX)", self.metadata.base_model),
            num_species: self.metadata.num_classes,
            inference_ms: (t0.elapsed().as_secs_f64() * 100.0).round() / 100.0,
            botanical_domain_score,
            predictions,
            domain_observation,
            zero_shot_1357_candidates,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zero_shot_metadata_accepts_null_fields() {
        let raw = r#"{
            "num_species": 1,
            "embed_dim": 1024,
            "base_logit_scale": 98.86,
            "note": null,
            "species": [{
                "index": 0,
                "plant_id": null,
                "scientific_name": "Abelmoschus moschatus",
                "common_name": null,
                "sanskrit_name": null,
                "telugu_name": null,
                "botanical_family": null,
                "in_391_finetuned": false
            }]
        }"#;
        let parsed: ZeroShot1357Metadata = serde_json::from_str(raw).expect("nulls must parse");
        assert_eq!(parsed.species.len(), 1);
        assert!(parsed.species[0].telugu_name.is_none());
        assert!(parsed.species[0].common_name.is_none());
    }
}
