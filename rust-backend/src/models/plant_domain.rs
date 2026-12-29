//! Dedicated lightweight PlantDomainNet ONNX engine (`plant_domain_detector.onnx`).
//!
//! Decouples Plant vs Human Skin vs Non-Plant domain gating from uncalibrated BioCLIP zero-shot
//! softmax scores, provides calibrated probabilities, botanical organ cues (`flower`, `leaf`,
//! `succulent_cactus`, etc.), and 7x7 spatial plant localization boxes for mixed/multi-plant photos.

use std::collections::VecDeque;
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

use super::{decode_image_with_exif, get_or_init_ort_env, round4, softmax};

#[derive(Debug, Error)]
pub enum PlantDomainError {
    #[error("Plant domain ONNX config missing: {0}")]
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

impl<T> From<ort::Error<T>> for PlantDomainError {
    fn from(e: ort::Error<T>) -> Self {
        PlantDomainError::Ort(e.to_string())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlantDomainMetadata {
    pub model_name: String,
    pub backbone: String,
    pub img_size: u32,
    pub resize_short_edge: u32,
    pub mean: [f32; 3],
    pub std: [f32; 3],
    pub domain_classes: Vec<String>,
    pub organ_labels: Vec<String>,
    pub temperature: f32,
    pub confident_accept_threshold: f32,
    pub uncertain_floor_threshold: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlantRegionBox {
    pub region_id: usize,
    pub bbox_norm: [f32; 4], // [x0, y0, x1, y1]
    pub bbox_px: [u32; 4],
    pub plant_score: f32,
    pub area_fraction: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrganProbability {
    pub organ: String,
    pub score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlantDomainPrediction {
    pub model_name: String,
    pub domain: String,
    pub raw_domain_label: String,
    pub plant_prob: f32,
    pub human_skin_prob: f32,
    pub non_plant_prob: f32,
    pub confidence: f32,
    pub is_uncertain: bool,
    pub needs_verification: bool,
    pub organ_scores: Vec<OrganProbability>,
    pub flower_score: f32,
    pub leaf_score: f32,
    pub spatial_plant_coverage: f32,
    pub spatial_plant_max: f32,
    pub multi_plant_detected: bool,
    pub plant_regions: Vec<PlantRegionBox>,
    pub mean_brightness: f32,
    pub contrast_std: f32,
    pub sharpness_score: f32,
    pub laplacian_score: f32,
    pub flat_hv: f32,
    pub inference_ms: f64,
}

fn sigmoid(x: f32) -> f32 {
    let clamped = x.clamp(-40.0, 40.0);
    1.0 / (1.0 + (-clamped).exp())
}

pub fn preprocess_domain_image(
    img: &DynamicImage,
    img_size: u32,
    resize_short_edge: u32,
    mean: [f32; 3],
    std: [f32; 3],
) -> Result<Array4<f32>, PlantDomainError> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Err(PlantDomainError::Image("image has zero dimensions".into()));
    }
    let (new_w, new_h) = if w <= h {
        let nh = ((h as f64) * (resize_short_edge as f64) / (w as f64)).round() as u32;
        (resize_short_edge, nh.max(img_size))
    } else {
        let nw = ((w as f64) * (resize_short_edge as f64) / (h as f64)).round() as u32;
        (nw.max(img_size), resize_short_edge)
    };
    let resized = img.resize_exact(new_w, new_h, FilterType::CatmullRom);
    let crop_x = (new_w.saturating_sub(img_size)) / 2;
    let crop_y = (new_h.saturating_sub(img_size)) / 2;
    let cropped = resized
        .crop_imm(crop_x, crop_y, img_size, img_size)
        .to_rgb8();

    let sz = img_size as usize;
    let mut tensor = Array4::<f32>::zeros((1, 3, sz, sz));
    for (x, y, px) in cropped.enumerate_pixels() {
        let xi = x as usize;
        let yi = y as usize;
        for c in 0..3 {
            let val = (px[c] as f32) / 255.0;
            tensor[[0, c, yi, xi]] = (val - mean[c]) / std[c];
        }
    }
    Ok(tensor)
}

fn compute_clarity_metrics(img: &DynamicImage) -> (f32, f32, f32, f32, f32) {
    // 256x256 adjacent pixel flatness (detects uniform UI / chat / graphic screens)
    let flat_img = img.resize_exact(128, 128, FilterType::Triangle).to_rgb8();
    let fw = flat_img.width() as usize;
    let fh = flat_img.height() as usize;
    let mut flat_h_cnt = 0usize;
    let mut flat_h_tot = 0usize;
    let mut flat_v_cnt = 0usize;
    let mut flat_v_tot = 0usize;

    let mut lums = vec![0.0_f64; fw * fh];
    let mut sum = 0.0_f64;
    let mut sum_sq = 0.0_f64;

    for y in 0..fh {
        for x in 0..fw {
            let p = flat_img.get_pixel(x as u32, y as u32);
            let lum = 0.299 * (p[0] as f64) + 0.587 * (p[1] as f64) + 0.114 * (p[2] as f64);
            lums[y * fw + x] = lum;
            sum += lum;
            sum_sq += lum * lum;
            if x + 1 < fw {
                let px = flat_img.get_pixel((x + 1) as u32, y as u32);
                if p[0] == px[0] && p[1] == px[1] && p[2] == px[2] {
                    flat_h_cnt += 1;
                }
                flat_h_tot += 1;
            }
            if y + 1 < fh {
                let py = flat_img.get_pixel(x as u32, (y + 1) as u32);
                if p[0] == py[0] && p[1] == py[1] && p[2] == py[2] {
                    flat_v_cnt += 1;
                }
                flat_v_tot += 1;
            }
        }
    }

    let n = (fw * fh).max(1) as f64;
    let mean_b = sum / n;
    let contrast_std = (sum_sq / n - mean_b * mean_b).max(0.0).sqrt();

    let mut grad_sum = 0.0_f64;
    let mut lap_sum = 0.0_f64;
    let mut grad_cnt = 0usize;
    for y in 1..(fh - 1) {
        for x in 1..(fw - 1) {
            let c = lums[y * fw + x];
            let l = lums[y * fw + (x - 1)];
            let r = lums[y * fw + (x + 1)];
            let u = lums[(y - 1) * fw + x];
            let d = lums[(y + 1) * fw + x];
            grad_sum += (r - l).abs() + (d - u).abs();
            lap_sum += (4.0 * c - l - r - u - d).abs();
            grad_cnt += 1;
        }
    }
    let sharpness = (grad_sum / (grad_cnt.max(1) as f64)) as f32;
    let laplacian = (lap_sum / (grad_cnt.max(1) as f64)) as f32;
    let flat_h = (flat_h_cnt as f64) / (flat_h_tot.max(1) as f64);
    let flat_v = (flat_v_cnt as f64) / (flat_v_tot.max(1) as f64);
    let flat_hv = ((flat_h + flat_v) * 0.5) as f32;

    (
        (mean_b / 255.0) as f32,
        contrast_std as f32,
        sharpness,
        round4(flat_hv),
        laplacian,
    )
}

fn extract_spatial_regions(
    spatial_plant: &[[f32; 7]; 7],
    spatial_skin: &[[f32; 7]; 7],
    orig_w: u32,
    orig_h: u32,
) -> Vec<PlantRegionBox> {
    let mut visited = [[false; 7]; 7];
    let mut clusters: Vec<(f32, Vec<(usize, usize)>)> = Vec::new();

    for r in 0..7usize {
        for c in 0..7usize {
            let is_plant_cell =
                spatial_plant[r][c] >= 0.52 && spatial_plant[r][c] > spatial_skin[r][c] + 0.05;
            if !is_plant_cell || visited[r][c] {
                continue;
            }
            let mut q = VecDeque::new();
            q.push_back((r, c));
            visited[r][c] = true;
            let mut cells = Vec::new();

            while let Some((cr, cc)) = q.pop_front() {
                cells.push((cr, cc));
                for dr in -1isize..=1 {
                    for dc in -1isize..=1 {
                        if dr == 0 && dc == 0 {
                            continue;
                        }
                        let nr = cr as isize + dr;
                        let nc = cc as isize + dc;
                        if (0..7).contains(&nr) && (0..7).contains(&nc) {
                            let (ur, uc) = (nr as usize, nc as usize);
                            if !visited[ur][uc]
                                && spatial_plant[ur][uc] >= 0.52
                                && spatial_plant[ur][uc] > spatial_skin[ur][uc] + 0.05
                            {
                                visited[ur][uc] = true;
                                q.push_back((ur, uc));
                            }
                        }
                    }
                }
            }

            let max_p = cells
                .iter()
                .map(|&(cr, cc)| spatial_plant[cr][cc])
                .fold(0.0_f32, f32::max);
            let mean_p = cells
                .iter()
                .map(|&(cr, cc)| spatial_plant[cr][cc])
                .sum::<f32>()
                / (cells.len().max(1) as f32);
            if cells.len() >= 2 && max_p >= 0.62 {
                clusters.push((mean_p * (cells.len() as f32), cells));
            }
        }
    }

    clusters.sort_by(|a, b| b.0.total_cmp(&a.0));
    clusters
        .into_iter()
        .take(4)
        .enumerate()
        .map(|(i, (_score, cells))| {
            let min_r = cells.iter().map(|&(r, _)| r).min().unwrap_or(0);
            let max_r = cells.iter().map(|&(r, _)| r).max().unwrap_or(6);
            let min_c = cells.iter().map(|&(_, c)| c).min().unwrap_or(0);
            let max_c = cells.iter().map(|&(_, c)| c).max().unwrap_or(6);
            let pad = 0.08_f32;
            let x0 = ((min_c as f32) / 7.0 - pad).max(0.0);
            let y0 = ((min_r as f32) / 7.0 - pad).max(0.0);
            let x1 = (((max_c + 1) as f32) / 7.0 + pad).min(1.0);
            let y1 = (((max_r + 1) as f32) / 7.0 + pad).min(1.0);
            let area = ((x1 - x0) * (y1 - y0)).max(0.0);
            let mean_p = cells
                .iter()
                .map(|&(cr, cc)| spatial_plant[cr][cc])
                .sum::<f32>()
                / (cells.len().max(1) as f32);

            PlantRegionBox {
                region_id: i + 1,
                bbox_norm: [round4(x0), round4(y0), round4(x1), round4(y1)],
                bbox_px: [
                    (x0 * orig_w as f32).round() as u32,
                    (y0 * orig_h as f32).round() as u32,
                    (x1 * orig_w as f32).round() as u32,
                    (y1 * orig_h as f32).round() as u32,
                ],
                plant_score: round4(mean_p),
                area_fraction: round4(area),
            }
        })
        .collect()
}

pub struct PlantDomainEngine {
    pub model_dir: PathBuf,
    session: Mutex<Session>,
    pub metadata: PlantDomainMetadata,
}

impl PlantDomainEngine {
    pub fn load(model_dir: impl AsRef<Path>) -> Result<Self, PlantDomainError> {
        let model_dir = model_dir.as_ref().to_path_buf();
        let meta_path = model_dir.join("plant_domain_metadata.json");
        let onnx_path = model_dir.join("plant_domain_detector.onnx");
        if !meta_path.is_file() || !onnx_path.is_file() {
            return Err(PlantDomainError::MissingConfig(format!(
                "Expected plant_domain_metadata.json and plant_domain_detector.onnx in {}",
                model_dir.display()
            )));
        }
        let meta_str = fs::read_to_string(&meta_path)?;
        let metadata: PlantDomainMetadata = serde_json::from_str(&meta_str)?;

        let env = get_or_init_ort_env(&model_dir).map_err(PlantDomainError::Ort)?;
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
    ) -> Result<PlantDomainPrediction, PlantDomainError> {
        let img = decode_image_with_exif(image_bytes).map_err(PlantDomainError::Image)?;
        self.predict_image(&img)
    }

    pub fn predict_image(
        &self,
        img: &DynamicImage,
    ) -> Result<PlantDomainPrediction, PlantDomainError> {
        let t0 = Instant::now();
        let (mean_brightness, contrast_std, sharpness_score, flat_hv, laplacian_score) =
            compute_clarity_metrics(img);
        let tensor = preprocess_domain_image(
            img,
            self.metadata.img_size,
            self.metadata.resize_short_edge,
            self.metadata.mean,
            self.metadata.std,
        )?;

        let (dom_logits, org_logits, sp_logits): (Vec<f32>, Vec<f32>, Vec<f32>) = {
            let mut sess = self
                .session
                .lock()
                .map_err(|_| PlantDomainError::Ort("plant_domain session mutex poisoned".into()))?;
            let outputs = sess.run(ort::inputs![TensorRef::from_array_view(&tensor)?])?;
            (
                outputs[0]
                    .try_extract_array::<f32>()?
                    .iter()
                    .copied()
                    .collect(),
                outputs[1]
                    .try_extract_array::<f32>()?
                    .iter()
                    .copied()
                    .collect(),
                outputs[2]
                    .try_extract_array::<f32>()?
                    .iter()
                    .copied()
                    .collect(),
            )
        };

        let temp = self.metadata.temperature.max(0.25);
        let scaled_dom: Vec<f32> = dom_logits.iter().map(|&l| l / temp).collect();
        let cal_probs = softmax(&scaled_dom);
        let plant_p = cal_probs.first().copied().unwrap_or(0.0);
        let skin_p = cal_probs.get(1).copied().unwrap_or(0.0);
        let non_plant_p = cal_probs.get(2).copied().unwrap_or(0.0);

        let organ_scores: Vec<OrganProbability> = self
            .metadata
            .organ_labels
            .iter()
            .enumerate()
            .map(|(i, lbl)| OrganProbability {
                organ: lbl.clone(),
                score: round4(sigmoid(org_logits.get(i).copied().unwrap_or(-10.0))),
            })
            .collect();
        let flower_score = organ_scores
            .iter()
            .find(|o| o.organ == "flower")
            .map(|o| o.score)
            .unwrap_or(0.0);
        let leaf_score = organ_scores
            .iter()
            .find(|o| o.organ == "leaf")
            .map(|o| o.score)
            .unwrap_or(0.0);

        // Compute 7x7 spatial softmax across the 3 domain channels (shape [3, 7, 7])
        let mut spatial_plant = [[0.0_f32; 7]; 7];
        let mut spatial_skin = [[0.0_f32; 7]; 7];
        let mut plant_cell_cnt = 0usize;
        let mut spatial_plant_max = 0.0_f32;
        if sp_logits.len() >= 3 * 49 {
            for r in 0..7usize {
                for c in 0..7usize {
                    let idx = r * 7 + c;
                    let cell_probs = softmax(&[
                        sp_logits[idx] / temp,
                        sp_logits[49 + idx] / temp,
                        sp_logits[98 + idx] / temp,
                    ]);
                    spatial_plant[r][c] = cell_probs[0];
                    spatial_skin[r][c] = cell_probs[1];
                    if cell_probs[0] >= 0.50 {
                        plant_cell_cnt += 1;
                    }
                    spatial_plant_max = spatial_plant_max.max(cell_probs[0]);
                }
            }
        }
        let spatial_plant_coverage = round4(plant_cell_cnt as f32 / 49.0);
        let (orig_w, orig_h) = img.dimensions();
        let plant_regions = extract_spatial_regions(&spatial_plant, &spatial_skin, orig_w, orig_h);
        let multi_plant_detected = plant_regions.len() >= 2;

        let (raw_idx, max_p) = cal_probs
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, &p)| (i, p))
            .unwrap_or((2, 0.0));
        let raw_label = self
            .metadata
            .domain_classes
            .get(raw_idx)
            .cloned()
            .unwrap_or_else(|| "non_plant_other".into());

        let extreme_exposure = mean_brightness < 0.04 || mean_brightness > 0.97;
        let flat_blank = contrast_std < 3.0 || flat_hv >= 0.96;
        let very_blurry = sharpness_score < 1.8 || laplacian_score < 1.6;

        let (domain, is_uncertain, needs_verification) = if extreme_exposure
            || (flat_blank && contrast_std < 3.0)
            || laplacian_score < 1.6
            || (very_blurry && max_p < 0.80)
        {
            ("Unclear image".to_string(), true, true)
        } else if raw_label == "plant" {
            let unc = max_p < self.metadata.confident_accept_threshold;
            ("Plant".to_string(), unc, unc)
        } else if spatial_plant_coverage >= 0.28 && spatial_plant_max >= 0.72 && skin_p < 0.82 {
            // Local plant foreground inside a mixed room/desk scene
            ("Plant".to_string(), true, true)
        } else if raw_label == "human_skin" {
            let unc = max_p < self.metadata.confident_accept_threshold;
            ("Human skin".to_string(), unc, unc)
        } else {
            let unc = max_p < self.metadata.confident_accept_threshold;
            ("Other object".to_string(), unc, unc)
        };

        Ok(PlantDomainPrediction {
            model_name: self.metadata.model_name.clone(),
            domain,
            raw_domain_label: raw_label,
            plant_prob: round4(plant_p),
            human_skin_prob: round4(skin_p),
            non_plant_prob: round4(non_plant_p),
            confidence: round4(max_p),
            is_uncertain,
            needs_verification,
            organ_scores,
            flower_score,
            leaf_score,
            spatial_plant_coverage,
            spatial_plant_max: round4(spatial_plant_max),
            multi_plant_detected,
            plant_regions,
            mean_brightness,
            contrast_std,
            sharpness_score,
            laplacian_score,
            flat_hv,
            inference_ms: (t0.elapsed().as_secs_f64() * 100.0).round() / 100.0,
        })
    }
}
