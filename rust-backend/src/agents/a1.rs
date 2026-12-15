//! A1 - Input Processing Agent: image validation, quality diagnostics, and intent routing.

use image::imageops::FilterType;
use image::{GenericImageView, ImageFormat};
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::knowledge::tokenize_text;
use crate::logging::ExecutionTracker;

pub const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
pub const MIN_IMAGE_DIM: u32 = 16;
pub const LOW_RES_WARN_DIM: u32 = 128;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImagePayloadMeta {
    pub filename: String,
    pub content_type: Option<String>,
    pub size_bytes: usize,
    pub width: u32,
    pub height: u32,
    pub image_format: String,
    pub color_mode: String,
    pub mean_brightness: f64,
    pub mean_contrast_std: f64,
    pub quality_warnings: Vec<String>,
    pub sha256_prefix: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A1Output {
    pub agent: String,
    pub execution_mode: String,
    pub is_placeholder: bool,
    pub valid: bool,
    pub routing_mode: String,
    pub needs_web_search: bool,
    pub plant_image: Option<ImagePayloadMeta>,
    pub skin_image: Option<ImagePayloadMeta>,
    pub symptoms_text: Option<String>,
    pub extracted_symptom_tokens: Vec<String>,
    pub detected_urls: Vec<String>,
    pub validation_errors: Vec<String>,
    pub warnings: Vec<String>,
}

fn format_name(fmt: ImageFormat) -> Option<&'static str> {
    match fmt {
        ImageFormat::Png => Some("PNG"),
        ImageFormat::Jpeg => Some("JPEG"),
        ImageFormat::WebP => Some("WEBP"),
        ImageFormat::Bmp => Some("BMP"),
        _ => None,
    }
}

fn validate_image(
    data: &[u8],
    filename: &str,
    content_type: Option<&str>,
    label: &str,
) -> Result<ImagePayloadMeta, String> {
    if data.is_empty() {
        return Err(format!("{label} file '{filename}' is empty."));
    }
    if data.len() > MAX_IMAGE_BYTES {
        return Err(format!("{label} file '{filename}' exceeds {MAX_IMAGE_BYTES} byte limit."));
    }

    let fmt = image::guess_format(data)
        .map_err(|e| format!("{label} '{filename}' is not a valid image: {e}"))?;
    let fmt_str = format_name(fmt).ok_or_else(|| {
        format!("{label} format '{fmt:?}' is unsupported; allowed: [BMP, JPEG, PNG, WEBP].")
    })?;

    let img = image::load_from_memory(data)
        .map_err(|e| format!("{label} '{filename}' could not be decoded: {e}"))?;
    let (width, height) = img.dimensions();
    if width < MIN_IMAGE_DIM || height < MIN_IMAGE_DIM {
        return Err(format!(
            "{label} '{filename}' resolution ({width}x{height}) is too small (minimum {MIN_IMAGE_DIM}x{MIN_IMAGE_DIM})."
        ));
    }

    // Compute quick brightness and contrast stats on a bounded thumbnail so large images stay fast.
    let thumb = if width > 256 || height > 256 {
        img.resize(256, 256, FilterType::Nearest).to_rgb8()
    } else {
        img.to_rgb8()
    };
    let n = (thumb.width() * thumb.height()).max(1) as f64;
    let mut sum = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for px in thumb.pixels() {
        let lum = (px[0] as f64 + px[1] as f64 + px[2] as f64) / 3.0;
        sum += lum;
        sum_sq += lum * lum;
    }
    let mean_b = sum / n;
    let var = (sum_sq / n - mean_b * mean_b).max(0.0);
    let std_c = var.sqrt();

    let mut quality_warnings = Vec::new();
    if width < LOW_RES_WARN_DIM || height < LOW_RES_WARN_DIM {
        quality_warnings.push(format!(
            "Low resolution ({width}x{height}); higher-resolution photos improve accuracy."
        ));
    }
    if std_c < 4.0 {
        quality_warnings.push("Image has very low contrast/detail and may be blank or uniform.".into());
    }
    if mean_b < 18.0 {
        quality_warnings.push("Image appears very dark; lighting may affect visual accuracy.".into());
    } else if mean_b > 245.0 {
        quality_warnings.push("Image appears overexposed; bright glare may reduce detail.".into());
    }

    let mut hasher = Sha256::new();
    hasher.update(data);
    let digest = format!("{:x}", hasher.finalize());

    Ok(ImagePayloadMeta {
        filename: filename.to_string(),
        content_type: content_type.map(|s| s.to_string()),
        size_bytes: data.len(),
        width,
        height,
        image_format: fmt_str.to_string(),
        color_mode: format!("{:?}", img.color()),
        mean_brightness: (mean_b * 100.0).round() / 100.0,
        mean_contrast_std: (std_c * 100.0).round() / 100.0,
        quality_warnings,
        sha256_prefix: digest.chars().take(16).collect(),
    })
}

pub fn classify_text_intent(
    text: &str,
    has_plant_image: bool,
    has_skin_image: bool,
) -> (String, bool, Vec<String>) {
    let url_re = Regex::new(r"(?i)https?://\S+").expect("valid");
    let urls: Vec<String> = url_re.find_iter(text).map(|m| m.as_str().to_string()).collect();

    let sym_re = Regex::new(
        r"(?i)\b(?:symptom|symptoms|rash|itch|itching|itchy|redness|swelling|swollen|pain|ache|fever|cough|acne|eczema|psoriasis|vitiligo|tinea|fungal|urticaria|hives|herpes|impetigo|folliculitis|dermatitis|blister|lesion|bump|bite|nausea|dizzy|headache|chest|throat|stomach|skin|wound|burn|allergy|infection|diagnosis|triage|bleeding|crust)\b",
    ).expect("valid");
    let plant_re = Regex::new(
        r"(?i)\b(?:ayurved|ayurvedic|plant|leaf|leaves|herb|herbal|botanical|species|neem|azadirachta|turmeric|curcuma|tulsi|ocimum|aloe|ashwagandha|withania|brahmi|centella|triphala|haritaki|amla|giloy|moringa|medicinal|flora|foliage|genus)\b",
    ).expect("valid");
    let code_math_re = Regex::new(
        r"(?i)(?:\b(?:java|python|rust|javascript|typescript|c\+\+|sql|html|css|constructor|class|function|loop|array|algorithm|code|program|script|compile|syntax|equation|integral|derivative|matrix|algebra|calculus)\b|\d+(?:\.\d+)?\s*[+\-*/^]\s*\d+)",
    ).expect("valid");
    let web_re = Regex::new(
        r"(?i)\b(?:search\s+the\s+web|web\s+search|look\s+up\s+online|latest|recent|current|news|today|2025|2026|website|webpage|pubmed|nccih|wikipedia|source\s+link)\b",
    ).expect("valid");

    if has_plant_image && (has_skin_image || !text.is_empty()) {
        if has_skin_image || sym_re.is_match(text) {
            return ("combined".into(), false, urls);
        }
        return ("plant_only".into(), false, urls);
    }
    if has_plant_image {
        return ("plant_only".into(), false, urls);
    }
    if has_skin_image {
        return ("symptoms_only".into(), false, urls);
    }

    let wants_web = !urls.is_empty() || web_re.is_match(text);
    if !urls.is_empty() && !sym_re.is_match(text) {
        return ("external_research".into(), true, urls);
    }

    let has_sym = sym_re.is_match(text);
    let has_plant = plant_re.is_match(text);
    let has_code_math = code_math_re.is_match(text);

    if has_code_math && !has_sym && !has_plant {
        return ("general_chat".into(), wants_web, urls);
    }
    if has_sym {
        return ("symptoms_only".into(), wants_web, urls);
    }
    if has_plant && !has_code_math {
        return ("botanical_query".into(), wants_web, urls);
    }

    ("general_chat".into(), wants_web, urls)
}

pub fn run_a1(
    plant_bytes: Option<&[u8]>,
    plant_filename: Option<&str>,
    plant_content_type: Option<&str>,
    skin_bytes: Option<&[u8]>,
    skin_filename: Option<&str>,
    skin_content_type: Option<&str>,
    text: Option<&str>,
    tracker: Option<&mut ExecutionTracker>,
) -> A1Output {
    let mut tracker_opt = tracker;
    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage("A1", "STARTED", "REAL_AGENT", "Starting input validation and quality checks", None);
    }

    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let clean_text = text.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

    let plant_meta = if let Some(bytes) = plant_bytes {
        match validate_image(bytes, plant_filename.unwrap_or("plant.png"), plant_content_type, "Plant image") {
            Ok(m) => {
                for w in &m.quality_warnings {
                    warnings.push(format!("Plant image: {w}"));
                }
                Some(m)
            }
            Err(e) => {
                errors.push(e);
                None
            }
        }
    } else {
        None
    };

    let skin_meta = if let Some(bytes) = skin_bytes {
        match validate_image(bytes, skin_filename.unwrap_or("skin.png"), skin_content_type, "Skin image") {
            Ok(m) => {
                for w in &m.quality_warnings {
                    warnings.push(format!("Skin image: {w}"));
                }
                Some(m)
            }
            Err(e) => {
                errors.push(e);
                None
            }
        }
    } else {
        None
    };

    if let Some(ref txt) = clean_text {
        if txt.chars().count() > 4000 {
            errors.push("Input text exceeds 4000 character limit.".into());
        }
    }

    let has_plant = plant_meta.is_some();
    let has_skin = skin_meta.is_some();
    if !has_plant && !has_skin && clean_text.is_none() && errors.is_empty() {
        errors.push("At least one input is required: message text, plant image, or skin image.".into());
    }

    let (routing_mode, needs_web_search, detected_urls) = if !errors.is_empty() {
        ("invalid".into(), false, Vec::new())
    } else {
        classify_text_intent(clean_text.as_deref().unwrap_or(""), has_plant, has_skin)
    };

    if routing_mode == "symptoms_only" && !has_skin {
        warnings.push("No skin image provided; symptom analysis relies on text retrieval.".into());
    }
    if routing_mode == "symptoms_only" && has_skin && clean_text.is_none() {
        warnings.push("No symptom text provided; analysis relies on the skin photograph only.".into());
    }

    let tokens = clean_text.as_deref().map(tokenize_text).unwrap_or_default();
    let valid = errors.is_empty();

    if let Some(t) = tracker_opt.as_deref_mut() {
        if valid {
            t.set_workflow(&routing_mode);
            t.record_agent_stage("A1", "COMPLETED", "REAL_AGENT", &format!("Validated routing_mode={routing_mode}"), None);
        } else {
            let err_msg = errors.join("; ");
            t.record_agent_stage("A1", "FAILED", "REAL_AGENT", &err_msg, Some(&err_msg));
        }
    }

    A1Output {
        agent: "A1_InputProcessing".into(),
        execution_mode: "REAL_AGENT".into(),
        is_placeholder: false,
        valid,
        routing_mode,
        needs_web_search,
        plant_image: plant_meta,
        skin_image: skin_meta,
        symptoms_text: clean_text,
        extracted_symptom_tokens: tokens,
        detected_urls,
        validation_errors: errors,
        warnings,
    }
}
