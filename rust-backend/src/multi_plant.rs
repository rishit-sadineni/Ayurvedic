//! Multi-plant region segmentation and per-region BioCLIP 2.5 ONNX identification.
//!
//! Combines local connected-component botanical segmentation with bounded spatial
//! quadrant/strip proposals so multi-plant photos (collages, bouquets, or arranged
//! leaves) identify each distinct plant separately, label image regions, avoid
//! duplicate identifications of the same species, and mark uncertain regions honestly.

use std::collections::{HashMap, VecDeque};

use image::{DynamicImage, GenericImageView};
use serde::{Deserialize, Serialize};

use crate::models::bioclip::{BioClipEngine, BioClipError, PlantPrediction};
use crate::ood_local::{evaluate_plant_ood, ImageDomain};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedPlantRegion {
    pub plant_index: usize,
    pub region_label: String,
    pub bbox_normalized: [f32; 4], // [x, y, w, h] in 0.0..=1.0
    pub predicted_botanical_name: Option<String>,
    pub predicted_common_name: Option<String>,
    pub confidence_score: Option<f32>,
    pub botanical_domain_score: Option<f32>,
    pub is_uncertain: bool,
    pub dataset_status: String,
    pub taxonomic_group: Option<String>,
    pub uncertainty_note: String,
    pub botanical_family: Option<String>,
    pub medicinal_uses: Option<String>,
    pub candidate_plants: Vec<PlantPrediction>,
}

#[derive(Debug, Clone)]
pub struct RegionProposal {
    pub label: String,
    pub bbox: [f32; 4], // [x, y, w, h] normalized
    pub from_ccl: bool,
}

fn describe_bbox(b: [f32; 4]) -> String {
    let cx = b[0] + b[2] * 0.5;
    let cy = b[1] + b[3] * 0.5;
    let horiz = if cx < 0.36 {
        "Left"
    } else if cx > 0.64 {
        "Right"
    } else {
        "Center"
    };
    let vert = if cy < 0.36 {
        "Upper"
    } else if cy > 0.64 {
        "Lower"
    } else {
        "Middle"
    };
    if vert == "Middle" && horiz == "Center" {
        "Center region".into()
    } else if vert == "Middle" {
        format!("{horiz} region")
    } else if horiz == "Center" {
        format!("{vert} region")
    } else {
        format!("{vert}-{} region", horiz.to_ascii_lowercase())
    }
}

fn bbox_iou(a: [f32; 4], b: [f32; 4]) -> f32 {
    let ax2 = a[0] + a[2];
    let ay2 = a[1] + a[3];
    let bx2 = b[0] + b[2];
    let by2 = b[1] + b[3];
    let ix1 = a[0].max(b[0]);
    let iy1 = a[1].max(b[1]);
    let ix2 = ax2.min(bx2);
    let iy2 = ay2.min(by2);
    let iw = (ix2 - ix1).max(0.0);
    let ih = (iy2 - iy1).max(0.0);
    let inter = iw * ih;
    if inter <= 0.0 {
        return 0.0;
    }
    let union = (a[2] * a[3]) + (b[2] * b[3]) - inter;
    if union <= 0.0 {
        0.0
    } else {
        inter / union
    }
}

fn round4(v: f32) -> f32 {
    (v * 10000.0).round() / 10000.0
}

/// Segment separated botanical foreground regions using color/vegetation saliency +
/// border background estimation + 8-connected components on a 120x120 working grid.
pub fn segment_botanical_regions(img: &DynamicImage) -> Vec<RegionProposal> {
    const GW: u32 = 120;
    const GH: u32 = 120;
    let rgb = img
        .resize_exact(GW, GH, image::imageops::FilterType::Triangle)
        .to_rgb8();

    // Estimate dominant border background color from the 2px perimeter
    let mut border_rs = Vec::new();
    let mut border_gs = Vec::new();
    let mut border_bs = Vec::new();
    for y in 0..GH {
        for x in 0..GW {
            if x < 2 || x >= GW - 2 || y < 2 || y >= GH - 2 {
                let p = rgb.get_pixel(x, y);
                border_rs.push(p[0]);
                border_gs.push(p[1]);
                border_bs.push(p[2]);
            }
        }
    }
    border_rs.sort_unstable();
    border_gs.sort_unstable();
    border_bs.sort_unstable();
    let mid = border_rs.len() / 2;
    let bg_r = border_rs[mid] as i32;
    let bg_g = border_gs[mid] as i32;
    let bg_b = border_bs[mid] as i32;

    let n = (GW * GH) as usize;
    let mut raw_mask = vec![false; n];
    for y in 0..GH {
        for x in 0..GW {
            let p = rgb.get_pixel(x, y);
            let r = p[0] as i32;
            let g = p[1] as i32;
            let b = p[2] as i32;
            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            let sat = max_c - min_c;
            let is_green_foliage = g >= 35 && g > r - 8 && g > b + 6;
            let is_vivid_petal = sat >= 38 && max_c >= 60;
            let dist_bg = (r - bg_r).abs() + (g - bg_g).abs() + (b - bg_b).abs();
            // Chromatic plant/petal foreground check so adjacent photo backgrounds (white/gray) do not merge separate plants
            if (is_green_foliage || is_vivid_petal) && (dist_bg > 22 || sat >= 20) {
                raw_mask[(y * GW + x) as usize] = true;
            }
        }
    }

    // Light 3x3 closing bridges fine leaf veins without merging separated plant tiles
    let mut closed = raw_mask.clone();
    for y in 1..(GH - 1) {
        for x in 1..(GW - 1) {
            let idx = (y * GW + x) as usize;
            if raw_mask[idx] {
                continue;
            }
            let mut n_fg = 0u8;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let ny = (y as i32 + dy) as usize;
                    let nx = (x as i32 + dx) as usize;
                    if raw_mask[ny * GW as usize + nx] {
                        n_fg += 1;
                    }
                }
            }
            if n_fg >= 5 {
                closed[idx] = true;
            }
        }
    }

    // 8-connected component labeling
    let mut visited = vec![false; n];
    let mut boxes: Vec<(usize, [f32; 4])> = Vec::new();
    let mut q = VecDeque::new();
    let min_pixels = ((n as f32) * 0.035) as usize; // >= 3.5% foreground area

    for sy in 0..GH {
        for sx in 0..GW {
            let sidx = (sy * GW + sx) as usize;
            if !closed[sidx] || visited[sidx] {
                continue;
            }
            visited[sidx] = true;
            q.push_back((sx, sy));
            let mut count = 0usize;
            let (mut min_x, mut min_y, mut max_x, mut max_y) = (sx, sy, sx, sy);

            while let Some((cx, cy)) = q.pop_front() {
                count += 1;
                min_x = min_x.min(cx);
                min_y = min_y.min(cy);
                max_x = max_x.max(cx);
                max_y = max_y.max(cy);

                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = cx as i32 + dx;
                        let ny = cy as i32 + dy;
                        if nx >= 0 && ny >= 0 && nx < GW as i32 && ny < GH as i32 {
                            let nidx = (ny as u32 * GW + nx as u32) as usize;
                            if closed[nidx] && !visited[nidx] {
                                visited[nidx] = true;
                                q.push_back((nx as u32, ny as u32));
                            }
                        }
                    }
                }
            }

            if count >= min_pixels {
                let pad = 4u32;
                let px1 = min_x.saturating_sub(pad) as f32 / GW as f32;
                let py1 = min_y.saturating_sub(pad) as f32 / GH as f32;
                let px2 = ((max_x + 1 + pad).min(GW)) as f32 / GW as f32;
                let py2 = ((max_y + 1 + pad).min(GH)) as f32 / GH as f32;
                let bw = (px2 - px1).max(0.05);
                let bh = (py2 - py1).max(0.05);
                if bw >= 0.14 && bh >= 0.14 {
                    boxes.push((count, [round4(px1), round4(py1), round4(bw), round4(bh)]));
                }
            }
        }
    }

    // Sort largest first, suppress strongly nested duplicate boxes, then order top-to-bottom / left-to-right
    boxes.sort_by(|a, b| b.0.cmp(&a.0));
    let mut kept: Vec<[f32; 4]> = Vec::new();
    for (_cnt, b) in boxes {
        if kept.iter().any(|k| bbox_iou(*k, b) > 0.55) {
            continue;
        }
        kept.push(b);
        if kept.len() >= 6 {
            break;
        }
    }
    kept.sort_by(|a, b| {
        let cy_a = ((a[1] + a[3] * 0.5) * 2.2).floor() as i32;
        let cy_b = ((b[1] + b[3] * 0.5) * 2.2).floor() as i32;
        cy_a.cmp(&cy_b).then_with(|| a[0].total_cmp(&b[0]))
    });

    kept.into_iter()
        .map(|b| RegionProposal {
            label: describe_bbox(b),
            bbox: b,
            from_ccl: true,
        })
        .collect()
}

fn spatial_fallback_proposals(w: u32, h: u32) -> Vec<RegionProposal> {
    if w as f32 >= (h as f32) * 1.15 {
        // Horizontal landscape layout: 3 overlapping horizontal strips cover 2 or 3 side-by-side plants cleanly.
        let boxes = [
            ("Left region", [0.0, 0.0, 0.42, 1.0]),
            ("Center region", [0.29, 0.0, 0.42, 1.0]),
            ("Right region", [0.58, 0.0, 0.42, 1.0]),
        ];
        boxes
            .into_iter()
            .map(|(lbl, bbox)| RegionProposal {
                label: lbl.into(),
                bbox,
                from_ccl: false,
            })
            .collect()
    } else if h as f32 >= (w as f32) * 1.25 {
        // Tall vertical layout: 3 vertical bands
        let boxes = [
            ("Upper region", [0.0, 0.0, 1.0, 0.42]),
            ("Middle region", [0.0, 0.29, 1.0, 0.42]),
            ("Lower region", [0.0, 0.58, 1.0, 0.42]),
        ];
        boxes
            .into_iter()
            .map(|(lbl, bbox)| RegionProposal {
                label: lbl.into(),
                bbox,
                from_ccl: false,
            })
            .collect()
    } else {
        // Near-square: 2x2 quadrants
        let boxes = [
            ("Upper-left region", [0.0, 0.0, 0.54, 0.54]),
            ("Upper-right region", [0.46, 0.0, 0.54, 0.54]),
            ("Lower-left region", [0.0, 0.46, 0.54, 0.54]),
            ("Lower-right region", [0.46, 0.46, 0.54, 0.54]),
        ];
        boxes
            .into_iter()
            .map(|(lbl, bbox)| RegionProposal {
                label: lbl.into(),
                bbox,
                from_ccl: false,
            })
            .collect()
    }
}

fn crop_normalized(img: &DynamicImage, bbox: [f32; 4]) -> Option<DynamicImage> {
    let (w, h) = img.dimensions();
    if w < 32 || h < 32 {
        return None;
    }
    let x = ((bbox[0] * w as f32).floor() as u32).min(w.saturating_sub(24));
    let y = ((bbox[1] * h as f32).floor() as u32).min(h.saturating_sub(24));
    let cw = ((bbox[2] * w as f32).round() as u32).max(24).min(w - x);
    let ch = ((bbox[3] * h as f32).round() as u32).max(24).min(h - y);
    if cw < 24 || ch < 24 {
        return None;
    }
    Some(img.crop_imm(x, y, cw, ch))
}

/// Detect and classify multiple distinguishable plant regions when appropriate, avoiding
/// splitting a clear single-specimen photo and deduplicating repeated predictions.
pub fn detect_multi_plant_regions(
    img: &DynamicImage,
    engine: &BioClipEngine,
    whole_top_conf: f32,
    whole_second_conf: f32,
    whole_domain: ImageDomain,
) -> Result<Vec<DetectedPlantRegion>, BioClipError> {
    if whole_domain != ImageDomain::Plant {
        return Ok(Vec::new());
    }

    let (w, h) = img.dimensions();
    let mut ccl = segment_botanical_regions(img);

    // Avoid unnecessary multi-crop work when whole image is a confident single specimen and CCL found <= 1 blob.
    let single_leaf_certain =
        ccl.len() <= 1 && whole_top_conf >= 0.72 && (whole_top_conf - whole_second_conf) >= 0.45;
    if single_leaf_certain {
        return Ok(Vec::new());
    }

    let proposals = if ccl.len() >= 2 {
        ccl.truncate(6);
        ccl
    } else {
        spatial_fallback_proposals(w, h)
    };

    let mut raw_detections: Vec<(bool, f32, DetectedPlantRegion)> = Vec::new();
    for prop in &proposals {
        let Some(crop) = crop_normalized(img, prop.bbox) else {
            continue;
        };
        let cls = engine.predict_image(&crop, 3)?;
        let top = cls.predictions.first();
        let top_prob = top.map(|p| p.confidence).unwrap_or(0.0);
        let dec = evaluate_plant_ood(
            top.map(|p| p.botanical_name.as_str()),
            top.map(|p| p.common_name.as_str()),
            top_prob,
            cls.botanical_domain_score,
            &cls.domain_observation,
        );

        // Skip non-plant / empty / severely blurry regions
        if dec.domain != ImageDomain::Plant || dec.is_unsupported_image {
            continue;
        }

        let (bot_name, comm_name, fam, uses) = if dec.allow_catalog_match {
            let t = top.unwrap();
            (
                Some(t.botanical_name.clone()),
                Some(t.common_name.clone()),
                Some(t.botanical_family.clone()),
                Some(t.medicinal_uses.clone()),
            )
        } else {
            (None, None, None, None)
        };

        raw_detections.push((
            prop.from_ccl,
            cls.domain_observation.plant_score,
            DetectedPlantRegion {
                plant_index: 0,
                region_label: prop.label.clone(),
                bbox_normalized: prop.bbox,
                predicted_botanical_name: bot_name,
                predicted_common_name: comm_name,
                confidence_score: Some(top_prob),
                botanical_domain_score: Some(cls.botanical_domain_score),
                is_uncertain: dec.is_uncertain,
                dataset_status: dec.assessment.dataset_status,
                taxonomic_group: dec.broad_taxon_label,
                uncertainty_note: dec.note,
                botanical_family: fam,
                medicinal_uses: uses,
                candidate_plants: cls.predictions,
            },
        ));
    }

    // Deduplicate confirmed species (keep highest confidence per unique scientific_name)
    let mut best_by_species: HashMap<String, (bool, f32, DetectedPlantRegion)> = HashMap::new();
    let mut uncertain_regions: Vec<(bool, f32, DetectedPlantRegion)> = Vec::new();
    for (from_ccl, pscore, det) in raw_detections {
        if let Some(ref sci) = det.predicted_botanical_name {
            let key = sci.to_ascii_lowercase();
            let replace = best_by_species
                .get(&key)
                .map(|(_, _, prev)| {
                    det.confidence_score.unwrap_or(0.0) > prev.confidence_score.unwrap_or(0.0)
                })
                .unwrap_or(true);
            if replace {
                best_by_species.insert(key, (from_ccl, pscore, det));
            }
        } else {
            uncertain_regions.push((from_ccl, pscore, det));
        }
    }

    let mut confirmed: Vec<DetectedPlantRegion> =
        best_by_species.into_values().map(|(_, _, d)| d).collect();
    confirmed.sort_by(|a, b| {
        let row_a = (a.bbox_normalized[1] * 3.0).round() as i32;
        let row_b = (b.bbox_normalized[1] * 3.0).round() as i32;
        row_a
            .cmp(&row_b)
            .then_with(|| a.bbox_normalized[0].total_cmp(&b.bbox_normalized[0]))
    });

    // Only keep uncertain regions when they represent a genuinely distinct separated specimen
    // (multiple confirmed species present, OR an isolated CCL component with strong plant signal >= 0.75)
    let mut final_list = confirmed.clone();
    for (from_ccl, pscore, u) in uncertain_regions {
        let overlaps_confirmed = final_list
            .iter()
            .any(|c| bbox_iou(c.bbox_normalized, u.bbox_normalized) > 0.15);
        if !overlaps_confirmed
            && (confirmed.len() >= 2 || (from_ccl && pscore >= 0.85 && whole_top_conf < 0.72))
        {
            final_list.push(u);
        }
    }

    // Only treat as multi-plant when we genuinely found >= 2 distinct plant entries!
    if final_list.len() < 2 {
        return Ok(Vec::new());
    }

    // Re-index cleanly 1..=N in visual order
    final_list.sort_by(|a, b| {
        let cy_a = ((a.bbox_normalized[1] + a.bbox_normalized[3] * 0.5) * 2.2).floor() as i32;
        let cy_b = ((b.bbox_normalized[1] + b.bbox_normalized[3] * 0.5) * 2.2).floor() as i32;
        cy_a.cmp(&cy_b)
            .then_with(|| a.bbox_normalized[0].total_cmp(&b.bbox_normalized[0]))
    });
    for (idx, item) in final_list.iter_mut().enumerate() {
        item.plant_index = idx + 1;
    }

    Ok(final_list)
}
