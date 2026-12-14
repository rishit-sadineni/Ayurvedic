//! Image preprocessing matching PyTorch `Resize(short_edge, BICUBIC) + CenterCrop + ImageNet Normalize`.

use std::path::Path;

use image::imageops::FilterType;
use image::GenericImageView;
use ndarray::Array4;

use crate::engine::{Result, SkinError};

/// Load an image and preprocess it into a `[1 or 2, 3, H, W]` NCHW float32 tensor.
/// Returns `(tensor, orig_width, orig_height)`. When `use_tta` is true, batch index 1 holds the horizontally flipped view.
pub fn preprocess_image_file(
    path: &Path,
    img_size: u32,
    resize_short_edge: u32,
    mean: [f32; 3],
    std: [f32; 3],
    use_tta: bool,
) -> Result<(Array4<f32>, u32, u32)> {
    let img = image::open(path)
        .map_err(|e| SkinError::Image(format!("failed to open {}: {e}", path.display())))?;
    let (orig_w, orig_h) = img.dimensions();
    if orig_w == 0 || orig_h == 0 {
        return Err(SkinError::Image("image has zero dimensions".into()));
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
    let cropped = resized.crop_imm(crop_x, crop_y, img_size, img_size).to_rgb8();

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
