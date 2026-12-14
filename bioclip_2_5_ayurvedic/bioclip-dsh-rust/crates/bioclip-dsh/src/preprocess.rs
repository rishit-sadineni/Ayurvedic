//! Image preprocessing matching OpenCLIP `preprocess_cfg` (shortest resize 224 + center crop + normalize).

use std::path::Path;

use image::imageops::FilterType;
use image::GenericImageView;
use ndarray::Array4;

use crate::engine::{BioClipError, Result};

pub const IMAGE_SIZE: u32 = 224;
pub const CLIP_MEAN: [f32; 3] = [0.48145466, 0.4578275, 0.40821073];
pub const CLIP_STD: [f32; 3] = [0.26862954, 0.26130258, 0.27577711];

/// Load an image from disk and preprocess it into a `[1, 3, 224, 224]` NCHW f32 tensor.
pub fn preprocess_image_file(path: &Path) -> Result<Array4<f32>> {
    let img = image::open(path)
        .map_err(|e| BioClipError::Image(format!("failed to open {}: {e}", path.display())))?;
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Err(BioClipError::Image("image has zero dimensions".into()));
    }

    // Resize shortest edge to 224 using bicubic interpolation (CatmullRom).
    let (new_w, new_h) = if w <= h {
        let nh = ((h as f64) * (IMAGE_SIZE as f64) / (w as f64)).round() as u32;
        (IMAGE_SIZE, nh.max(IMAGE_SIZE))
    } else {
        let nw = ((w as f64) * (IMAGE_SIZE as f64) / (h as f64)).round() as u32;
        (nw.max(IMAGE_SIZE), IMAGE_SIZE)
    };

    let resized = img.resize_exact(new_w, new_h, FilterType::CatmullRom);
    let crop_x = (new_w.saturating_sub(IMAGE_SIZE)) / 2;
    let crop_y = (new_h.saturating_sub(IMAGE_SIZE)) / 2;
    let cropped = resized.crop_imm(crop_x, crop_y, IMAGE_SIZE, IMAGE_SIZE).to_rgb8();

    let mut tensor = Array4::<f32>::zeros((1, 3, IMAGE_SIZE as usize, IMAGE_SIZE as usize));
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
