//! A1 - Input Processing Agent: multimodal input validation, MIME/size checks,
//! basic image quality diagnostics, whitespace text normalization, modality routing,
//! and per-request ID generation.

use std::io::Cursor;

use chrono::Utc;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageFormat};
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::knowledge::{tokenize_text, KnowledgeBase};
use crate::logging::ExecutionTracker;
use crate::symptoms::{detect_language, is_multilingual_symptom_text, tokenize_multilingual};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AyurvedicDomainStatus {
    InDomainHealthcare,
    OutOfDomainDecline,
    MixedHealthcareAndOther,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AyurvedicDomainClassification {
    pub status: AyurvedicDomainStatus,
    pub healthcare_topics: Vec<String>,
    pub out_of_domain_topics: Vec<String>,
    pub filtered_healthcare_query: Option<String>,
    pub decline_message: Option<String>,
}

pub const OUT_OF_DOMAIN_DECLINE_MESSAGE: &str = "I'm specialized in Ayurvedic healthcare, medicinal plants and traditional medicine. I can help you with questions related to these areas.";

pub const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_TEXT_CHARS: usize = 4000;
pub const MIN_IMAGE_DIM: u32 = 16;
pub const LOW_RES_WARN_DIM: u32 = 128;

const ALLOWED_MIME_TYPES: &[&str] = &[
    "image/png",
    "image/jpeg",
    "image/jpg",
    "image/webp",
    "image/bmp",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImageQualityFlags {
    pub is_usable: bool,
    pub is_low_resolution: bool,
    pub is_low_contrast: bool,
    pub is_too_dark: bool,
    pub is_overexposed: bool,
    pub is_low_sharpness: bool,
    pub disclaimer: String,
}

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
    pub sharpness_score: f64,
    pub quality_flags: ImageQualityFlags,
    pub quality_warnings: Vec<String>,
    pub sha256_prefix: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QueryIntentCategory {
    FirstAidInjury,
    FormulationComparison,
    FormulationInfo,
    PlantIdentification,
    PlantInfo,
    SkinAssessment,
    SymptomAssessment,
    GeneralAyurveda,
    OutOfDomain,
}

pub fn is_first_aid_burn_or_injury(text: &str) -> bool {
    let low = text.trim().to_ascii_lowercase();
    if low.is_empty() {
        return false;
    }
    let burn_re = Regex::new(
        r"(?i)\b(?:burn|burned|burns|burning\s+injury|scald|scalded|scalds|charcoal|boiling\s+water|hot\s+oil|fire\s+burn|chemical\s+burn|electrical\s+burn|electric\s+shock|deep\s+cut|heavy\s+bleeding|severe\s+bleeding|fracture|broken\s+bone|choking|poisoning|swallowed\s+poison|snake\s+bite)\b",
    )
    .expect("valid");
    burn_re.is_match(&low)
}

pub fn classify_query_intent_category(
    text: &str,
    has_plant_image: bool,
    has_skin_image: bool,
    kb: Option<&KnowledgeBase>,
) -> QueryIntentCategory {
    if is_first_aid_burn_or_injury(text) && !has_plant_image && !has_skin_image {
        return QueryIntentCategory::FirstAidInjury;
    }
    if has_skin_image {
        return QueryIntentCategory::SkinAssessment;
    }
    if has_plant_image {
        return QueryIntentCategory::PlantIdentification;
    }
    if let Some(kbase) = kb {
        let named_forms = kbase.find_named_formulations(text);
        if named_forms.len() >= 2 {
            return QueryIntentCategory::FormulationComparison;
        }
        if named_forms.len() == 1 {
            return QueryIntentCategory::FormulationInfo;
        }
    }
    let low = text.trim().to_ascii_lowercase();
    let form_word_re = Regex::new(
        r"(?i)\b(?:\w*(?:arishta|asava|churna|kwatha|guggulu|ghrita|taila|avaleha|lepa|khanda|swarasa)|triphala|chyawanprash|cyavanaprasa|amrtaprasa|sitopaladi|avipattikar)\b",
    )
    .expect("valid");
    if form_word_re.is_match(&low) {
        let hits = form_word_re.find_iter(&low).count();
        if hits >= 2 {
            return QueryIntentCategory::FormulationComparison;
        }
        return QueryIntentCategory::FormulationInfo;
    }

    let ayur_concept_re = Regex::new(
        r"(?i)\b(?:jwara|amavata|prameha|pandu|kamala|kasa|shwasa|atisara|grahani|arsha|vibandha|tridosha|dosha|vata|pitta|kapha|prakriti|agni|ama|ojas|panchakarma|rasayana|dinacharya|ritucharya|ayurveda|ayurvedic\s+(?:perspective|concept|view|meaning|definition))\b",
    )
    .expect("valid");
    let sym_re = Regex::new(
        r"(?i)\b(?:i\s+have|experiencing|suffering\s+from|my\s+(?:skin|foot|feet|arm|leg|head|stomach|chest|throat)|fever|rash|itch|itching|pain|headache|cough|nausea|vomiting|dizziness|blister|bleeding|swelling|diarrhea|constipation|acidity|bloating|fatigue|insomnia)\b",
    )
    .expect("valid");
    let herb_re = Regex::new(
        r"(?i)\b(?:ashwagandha|withania|tulsi|ocimum|neem|azadirachta|turmeric|curcuma|haridra|aloe|kumari|brahmi|centella|bacopa|giloy|guduchi|tinospora|moringa|manjistha|khadira|karanja|daruharidra|sandalwood|raktachandana|pterocarpus|triphala|amalaki|amla|haritaki|bibhitaki|ginger|shunthi|garlic|cinnamon|pennerugadda|plant|herb|leaf|leaves)\b",
    )
    .expect("valid");

    if herb_re.is_match(&low) && !sym_re.is_match(&low) {
        return QueryIntentCategory::PlantInfo;
    }
    if ayur_concept_re.is_match(&low)
        && (low.starts_with("what is ")
            || low.starts_with("what are ")
            || low.starts_with("explain ")
            || low.starts_with("define "))
    {
        return QueryIntentCategory::GeneralAyurveda;
    }
    if sym_re.is_match(&low) {
        return QueryIntentCategory::SymptomAssessment;
    }
    if herb_re.is_match(&low) {
        return QueryIntentCategory::PlantInfo;
    }
    QueryIntentCategory::GeneralAyurveda
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AvailableModalities {
    pub plant_image: bool,
    pub skin_image: bool,
    pub symptom_text: bool,
    pub list: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A1Metadata {
    pub timestamp_utc: String,
    pub max_image_bytes: usize,
    pub max_text_chars: usize,
    pub text_was_empty: bool,
    pub privacy_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A1Output {
    pub request_id: String,
    pub agent: String,
    pub execution_mode: String,
    pub is_placeholder: bool,
    pub valid: bool,
    pub validation_status: String,
    pub has_oversized_input: bool,
    pub routing_mode: String,
    pub available_modalities: AvailableModalities,
    pub plant_image: Option<ImagePayloadMeta>,
    pub skin_image: Option<ImagePayloadMeta>,
    pub original_text: Option<String>,
    pub normalized_text: Option<String>,
    pub symptoms_text: Option<String>,
    #[serde(default)]
    pub detected_language: Option<String>,
    pub extracted_symptom_tokens: Vec<String>,
    pub detected_urls: Vec<String>,
    pub validation_errors: Vec<String>,
    pub warnings: Vec<String>,
    pub metadata: A1Metadata,
}

#[derive(Debug)]
struct ImageValidationError {
    message: String,
    is_oversized: bool,
}

/// Generate a unique request ID matching the repository's `req_<12-hex>` convention.
pub fn generate_request_id() -> String {
    format!("req_{}", &Uuid::new_v4().simple().to_string()[..12])
}

/// Normalize whitespace in incoming text without altering meaning or inventing symptoms.
pub fn normalize_user_text(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Re-encode a validated image as clean RGB PNG bytes to strip EXIF/ancillary metadata.
pub fn strip_image_metadata_to_png(data: &[u8]) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory(data).map_err(|e| format!("Failed to decode image: {e}"))?;
    let rgb = DynamicImage::ImageRgb8(img.to_rgb8());
    let mut out = Cursor::new(Vec::new());
    rgb.write_to(&mut out, ImageFormat::Png)
        .map_err(|e| format!("Failed to encode sanitized PNG: {e}"))?;
    Ok(out.into_inner())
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

fn normalize_mime(ct: &str) -> String {
    ct.split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
}

fn validate_mime_type(
    content_type: Option<&str>,
    detected_format: &str,
    label: &str,
    filename: &str,
) -> Result<Option<String>, ImageValidationError> {
    let Some(raw_ct) = content_type else {
        return Ok(None);
    };
    let mime = normalize_mime(raw_ct);
    if mime.is_empty() || mime == "application/octet-stream" {
        return Ok(None);
    }
    if !ALLOWED_MIME_TYPES.contains(&mime.as_str()) {
        return Err(ImageValidationError {
            message: format!(
                "{label} '{filename}' has unsupported MIME type '{mime}'; allowed: [image/png, image/jpeg, image/webp, image/bmp]."
            ),
            is_oversized: false,
        });
    }

    let expected_format = match mime.as_str() {
        "image/png" => "PNG",
        "image/jpeg" | "image/jpg" => "JPEG",
        "image/webp" => "WEBP",
        "image/bmp" => "BMP",
        _ => detected_format,
    };
    if expected_format != detected_format {
        return Ok(Some(format!(
            "{label} '{filename}' declared MIME '{mime}' but image bytes are {detected_format}."
        )));
    }
    Ok(None)
}

fn compute_sharpness_score(rgb: &image::RgbImage) -> f64 {
    let w = rgb.width() as usize;
    let h = rgb.height() as usize;
    if w < 2 || h < 2 {
        return 0.0;
    }
    let mut total_diff = 0.0_f64;
    let mut count = 0_usize;
    for y in 0..(h - 1) {
        for x in 0..(w - 1) {
            let p = rgb.get_pixel(x as u32, y as u32);
            let px = rgb.get_pixel((x + 1) as u32, y as u32);
            let py = rgb.get_pixel(x as u32, (y + 1) as u32);
            let lum = (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0;
            let lum_x = (px[0] as f64 + px[1] as f64 + px[2] as f64) / 3.0;
            let lum_y = (py[0] as f64 + py[1] as f64 + py[2] as f64) / 3.0;
            total_diff += (lum - lum_x).abs() + (lum - lum_y).abs();
            count += 1;
        }
    }
    if count == 0 {
        0.0
    } else {
        (total_diff / count as f64 * 100.0).round() / 100.0
    }
}

fn validate_image(
    data: &[u8],
    filename: &str,
    content_type: Option<&str>,
    label: &str,
) -> Result<(ImagePayloadMeta, Vec<String>), ImageValidationError> {
    if data.is_empty() {
        return Err(ImageValidationError {
            message: format!("{label} file '{filename}' is empty."),
            is_oversized: false,
        });
    }
    if data.len() > MAX_IMAGE_BYTES {
        return Err(ImageValidationError {
            message: format!("{label} file '{filename}' exceeds {MAX_IMAGE_BYTES} byte limit."),
            is_oversized: true,
        });
    }

    let fmt = image::guess_format(data).map_err(|e| ImageValidationError {
        message: format!("{label} '{filename}' is not a valid image: {e}"),
        is_oversized: false,
    })?;
    let fmt_str = format_name(fmt).ok_or_else(|| ImageValidationError {
        message: format!(
            "{label} format '{fmt:?}' is unsupported; allowed: [BMP, JPEG, PNG, WEBP]."
        ),
        is_oversized: false,
    })?;

    let mut extra_warnings = Vec::new();
    if let Some(mime_warn) = validate_mime_type(content_type, fmt_str, label, filename)? {
        extra_warnings.push(mime_warn);
    }

    let img = image::load_from_memory(data).map_err(|e| ImageValidationError {
        message: format!("{label} '{filename}' could not be decoded: {e}"),
        is_oversized: false,
    })?;
    let (width, height) = img.dimensions();
    if width < MIN_IMAGE_DIM || height < MIN_IMAGE_DIM {
        return Err(ImageValidationError {
            message: format!(
                "{label} '{filename}' resolution ({width}x{height}) is too small (minimum {MIN_IMAGE_DIM}x{MIN_IMAGE_DIM})."
            ),
            is_oversized: false,
        });
    }

    // Compute quick brightness, contrast, and gradient sharpness stats on a bounded thumbnail.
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
    let sharpness = compute_sharpness_score(&thumb);

    let is_low_res = width < LOW_RES_WARN_DIM || height < LOW_RES_WARN_DIM;
    let is_low_contrast = std_c < 4.0;
    let is_too_dark = mean_b < 18.0;
    let is_overexposed = mean_b > 245.0;
    let is_low_sharpness = sharpness < 2.2;

    let mut quality_warnings = Vec::new();
    if is_low_res {
        quality_warnings.push(format!(
            "Low resolution ({width}x{height}); higher-resolution photos improve accuracy."
        ));
    }
    if is_low_contrast {
        quality_warnings
            .push("Image has very low contrast/detail and may be blank or uniform.".into());
    }
    if is_too_dark {
        quality_warnings
            .push("Image appears very dark; lighting may affect visual accuracy.".into());
    } else if is_overexposed {
        quality_warnings.push("Image appears overexposed; bright glare may reduce detail.".into());
    }
    if is_low_sharpness && !is_low_contrast {
        quality_warnings
            .push("Image appears blurry or soft; a sharper photo is recommended.".into());
    }

    let is_usable = !(is_low_contrast && is_low_sharpness);
    let quality_flags = ImageQualityFlags {
        is_usable,
        is_low_resolution: is_low_res,
        is_low_contrast,
        is_too_dark,
        is_overexposed,
        is_low_sharpness,
        disclaimer:
            "Basic technical image-quality check only; not a clinical or botanical diagnosis."
                .into(),
    };

    let mut hasher = Sha256::new();
    hasher.update(data);
    let digest = format!("{:x}", hasher.finalize());

    Ok((
        ImagePayloadMeta {
            filename: filename.to_string(),
            content_type: content_type.map(|s| s.to_string()),
            size_bytes: data.len(),
            width,
            height,
            image_format: fmt_str.to_string(),
            color_mode: format!("{:?}", img.color()),
            mean_brightness: (mean_b * 100.0).round() / 100.0,
            mean_contrast_std: (std_c * 100.0).round() / 100.0,
            sharpness_score: sharpness,
            quality_flags,
            quality_warnings,
            sha256_prefix: digest.chars().take(16).collect(),
        },
        extra_warnings,
    ))
}

/// Public A1 pre-validation helper for universal `"image"` uploads prior to automatic domain detection.
pub fn precheck_uploaded_image(
    data: &[u8],
    filename: Option<&str>,
    content_type: Option<&str>,
) -> Result<(ImagePayloadMeta, Vec<String>), (String, bool)> {
    validate_image(
        data,
        filename.unwrap_or("upload.png"),
        content_type,
        "Uploaded image",
    )
    .map_err(|e| (e.message, e.is_oversized))
}

pub fn classify_text_intent(
    text: &str,
    has_plant_image: bool,
    has_skin_image: bool,
) -> (String, Vec<String>) {
    let url_re = Regex::new(r"(?i)https?://\S+").expect("valid");
    let urls: Vec<String> = url_re
        .find_iter(text)
        .map(|m| m.as_str().to_string())
        .collect();

    let sym_re = Regex::new(
        r"(?i)\b(?:symptom|symptoms|rash|itch|itching|itchy|redness|swelling|swollen|pain|ache|fever|cough|acne|eczema|psoriasis|vitiligo|tinea|fungal|urticaria|hives|herpes|impetigo|folliculitis|dermatitis|blister|lesion|bump|bite|nausea|dizzy|headache|headaches|indigestion|bloating|acidity|fatigue|sleep|insomnia|inflammation|irritation|digestive|discomfort|chest|throat|stomach|skin|wound|wounds|burn|burned|burns|scald|scalded|scalds|charcoal|first\s+aid|fracture|allergy|infection|diagnosis|triage|bleeding|bleed|crust|diabetes|diabetic|hypertension|cholesterol|thyroid|arthritis|asthma|migraine|anemia|pcod|pcos|jaundice|constipation|diarrhea|ulcer|gastritis|disease|diseases|illness|disorder)\b",
    ).expect("valid");
    let plant_re = Regex::new(
        r"(?i)\b(?:ayurved|ayurvedic|ayurveda|tridosha|dosha|doshas|vata|pitta|kapha|prakriti|agni|ama|ojas|jwara|amavata|prameha|pandu|kamala|kasa|shwasa|atisara|grahani|arsha|vibandha|kushtha|vicharchika|mukhadushika|dadru|visarpa|sheetapitta|shvitra|ekakushtha|rasayana|panchakarma|dravyaguna|virya|vipaka|prabhava|rasa|guna|shodhana|anupana|standardized|marker|markers|endangered|almost\s+extinct|greatly\s+threatened|conservation|telugu|sanskrit|\w*(?:churna|kwatha|kashaya|lepa|taila|ghrita|swarasa|avaleha|khanda|arishta|asava|guggulu|bhasma|vati)|form_\d+|plt_\d+|formulation|formulations|dosage|dosages|contraindication|contraindications|diet|nutrition|lifestyle|ahara|vihara|dinacharya|ritucharya|wellness|yoga|pranayama|plant|leaf|leaves|herb|herbal|botanical|species|genus|taxonomy|distribution|flower|flowers|tree|trees|shrub|shrubs|cactus|cacti|succulent|fern|ferns|palm|moss|vine|orchid|rose|lavender|chamomile|echinacea|ginkgo|ginseng|dandelion|valerian|elderberry|peppermint|rosemary|thyme|sage|oregano|basil|mint|jasmine|lotus|lily|tulip|sunflower|daisy|hibiscus|maple|oak|pine|eucalyptus|bamboo|marigold|garlic|ginger|cinnamon|neem|azadirachta|turmeric|curcuma|haridra|manjistha|khadira|karanja|raktachandana|daruharidra|madayantika|tulsi|ocimum|aloe|ashwagandha|withania|brahmi|centella|bacopa|triphala|haritaki|amla|giloy|moringa|pennerugadda|uttareni|jeddapala|boswellia|hordeum|justicia|andrographis|abutilon|aconitum|abrus|plumbago|achyranthes|wrightia|medicinal|flora|foliage|preparation|infusion|decoction|poultice|tincture)\b",
    ).expect("valid");
    let latin_binomial_re = Regex::new(
        r"\b(?:[A-Z][a-z]{2,}\s+(?:[a-z-]+(?:folia|flora|indica|sativa|sativum|officinalis|angustifolia|chamomilla|vulgaris|purpurea|biloba|deliciosa|sinensis|verum|globulus|canina|rubiginosa|alba|nigra|rubra|piperita|rosmarinus|nucifera|chinensis|asiatica|tenuiflorum|serrata|vulgare|adhatoda|paniculata|monnieri|monniera|indicum|aspera|tinctoria|ferox|precatorius|ovata|zeylanica|deinorrhizum|heterophyllum|somnifera|longa|oleifera|racemosus|chebula|bellirica|emblica|communis|virginianum|xanthocarpum|zedoaria|cordifolia|glabra|latifolia|spicata)|sp\.|spp\.)|(?:Boswellia|Hordeum|Justicia|Andrographis|Bacopa|Aconitum|Abrus|Plumbago|Abutilon|Wrightia|Achyranthes|Terminalia|Solanum|Ricinus|Phyllanthus|Zingiber|Curcuma|Moringa|Azadirachta|Ocimum|Withania|Centella|Pterocarpus|Rubia|Pongamia|Berberis|Lawsonia|Tinospora|Calendula|Cinnamomum|Calotropis|Mangifera|Bunium|Angelica|Rauwolfia|Picrorhiza|Swertia|Strychnos|Aristolochia)\s+[a-z-]{3,})\b",
    ).expect("valid");
    let code_math_re = Regex::new(
        r"(?i)(?:\b(?:java|python|rust|javascript|typescript|c\+\+|c|sql|html|css|constructor|inheritance|polymorphism|class|function|method|loop|array|algorithm|code|program|script|compile|syntax|equation|integral|derivative|matrix|algebra|calculus|prime|snippet)\b|line\s+by\s+line|\d+(?:\.\d+)?\s*[+\-*/^]\s*\d+)",
    ).expect("valid");

    if has_plant_image && (has_skin_image || !text.is_empty()) {
        if has_skin_image
            || ((sym_re.is_match(text) || is_multilingual_symptom_text(text))
                && !plant_re.is_match(text))
        {
            return ("combined".into(), urls);
        }
        return ("plant_only".into(), urls);
    }
    if has_plant_image {
        return ("plant_only".into(), urls);
    }
    if has_skin_image {
        return ("symptoms_only".into(), urls);
    }

    let has_sym = sym_re.is_match(text) || is_multilingual_symptom_text(text);
    let has_plant = plant_re.is_match(text)
        || (!code_math_re.is_match(text) && latin_binomial_re.is_match(text));
    let has_code_math = code_math_re.is_match(text);

    if is_first_aid_burn_or_injury(text) {
        return ("symptoms_only".into(), urls);
    }
    if has_code_math && !has_sym && !has_plant {
        return ("general_chat".into(), urls);
    }
    if has_plant && !has_code_math {
        return ("botanical_query".into(), urls);
    }
    if has_sym {
        return ("symptoms_only".into(), urls);
    }

    ("general_chat".into(), urls)
}

fn detect_clause_healthcare_topics(clause_low: &str, kb: Option<&KnowledgeBase>) -> Vec<String> {
    let mut topics = Vec::new();
    let ayur_re = Regex::new(
        r"(?i)\b(?:ayurved\w*|tridosha|dosha\w*|vata|pitta|kapha|prakriti|agni|ama|ojas|jwara|amavata|prameha|pandu|kamala|kasa|shwasa|atisara|grahani|arsha|vibandha|kushtha|vicharchika|mukhadushika|dadru|visarpa|sheetapitta|shvitra|ekakushtha|rasayana|panchakarma|dravyaguna|\w*(?:churna|kwatha|kashaya|lepa|taila|ghrita|swarasa|avaleha|khanda|vati|guggulu|arishta|asava)|form_\d+|plt_\d+|formulation\w*|preparation\w*|decoction|infusion|poultice|tincture|rasa|guna|virya|vipaka|prabhava|shodhana|anupana|siddha|unani|traditional\s+medicine|herbal\w*|medicinal)\b",
    )
    .expect("valid");
    if ayur_re.is_match(clause_low) {
        topics.push("ayurveda_and_formulations".into());
    }
    if is_multilingual_symptom_text(clause_low) {
        topics.push("multilingual_symptom_match".into());
    }

    let disease_sym_re = Regex::new(
        r"(?i)\b(?:disease\w*|illness\w*|ailment\w*|disorder\w*|syndrome\w*|condition\w*|symptom\w*|diagnosis|treatment\w*|remed\w*|therap\w*|clinical|medical|health\w*|medicine\w*|drug\w*|medication\w*|dosage\w*|dose\w*|contraindication\w*|side\s+effect\w*|interaction\w*|precaution\w*|red\s+flag\w*|warning\w*|diabetes|diabetic|blood\s+sugar|glycemic|hypertension|blood\s+pressure|cholesterol|thyroid|hypothyroid\w*|hyperthyroid\w*|arthritis|joint\s+pain|asthma|bronchitis|migraine|anemia|pcod|pcos|jaundice|liver|kidney|cardiac|heart|ulcer|gastritis|constipation|diarrhea|indigestion|bloating|acidity|reflux|nausea|vomiting|fever|cough|cold|flu|infection\w*|bacterial|fungal|viral|allerg\w*|rash|itch\w*|redness|swelling|pain|ache|headache\w*|fatigue|weakness|insomnia|sleep\w*|anxiety|stress|acne|eczema|psoriasis|vitiligo|tinea|ringworm|urticaria|hives|herpes|impetigo|folliculitis|dermatitis|blister|lesion|skin|scalp|hair|dandruff|wound\w*|burn\w*|scald\w*|first\s+aid|fracture\w*|choking|poisoning|bite|bleed\w*|inflammation|immunit\w*|immune|antioxidant|antimicrobial|antifungal|anti-inflammatory|pregnancy|pregnant|breastfeed\w*|lactation|pubmed|evidence)\b",
    )
    .expect("valid");
    if disease_sym_re.is_match(clause_low) {
        topics.push("healthcare_diseases_and_symptoms".into());
    }

    let diet_lifestyle_re = Regex::new(
        r"(?i)\b(?:diet\w*|nutrition\w*|nutrients|vitamin\w*|mineral\w*|food\w*|ahara|vihara|dinacharya|ritucharya|pathya|apathya|fasting|hydration|lifestyle|wellness|yoga|pranayama|meditation|digestion|digestive|metabolism|metabolic|obesity|weight\s+loss)\b",
    )
    .expect("valid");
    if diet_lifestyle_re.is_match(clause_low) {
        topics.push("nutrition_diet_and_lifestyle".into());
    }

    let specific_herb_re = Regex::new(
        r"(?i)\b(?:tulsi|ocimum|neem|azadirachta|turmeric|curcuma|haridra|aloe|kumari|ashwagandha|withania|brahmi|centella|bacopa|triphala|haritaki|amla|bibhitaki|giloy|guduchi|tinospora|moringa|manjistha|rubia|khadira|acacia|karanja|pongamia|daruharidra|berberis|raktachandana|pterocarpus|madayantika|lawsonia|henna|ginger|shunthi|zingiber|garlic|cinnamon|black\s+pepper|piper|hibiscus|calendula|camphor|karpura|castor|ricinus|calotropis|datura|curry\s+leaf|murraya|pomegranate|punica|ashoka|saraca|peepal|ficus|solanum|ruta|catharanthus|hypericum|ginseng|ginkgo|chamomile|lavender|peppermint|rosemary|boswellia|hordeum|justicia|andrographis|abutilon|aconitum|abrus|plumbago|achyranthes|wrightia|pennerugadda|uttareni|jeddapala)\b",
    )
    .expect("valid");
    if specific_herb_re.is_match(clause_low) {
        topics.push("medicinal_plants_and_herbs".into());
    } else if !clause_low.contains("photosynthesis")
        && !clause_low.contains("chlorophyll")
        && Regex::new(r"(?i)\b(?:botanical|leaf|leaves|herb|herbs)\b")
            .expect("valid")
            .is_match(clause_low)
    {
        topics.push("medicinal_plants_and_herbs".into());
    }

    if let Some(kbase) = kb {
        let is_explicit_ood = !detect_clause_out_of_domain_topics(clause_low).is_empty();
        if !is_explicit_ood {
            let sym_ret = kbase.search_symptom_records(clause_low, 1);
            if sym_ret
                .matched_records
                .first()
                .map(|r| r.similarity_score >= 0.45)
                .unwrap_or(false)
            {
                topics.push("symptom_dataset_match".into());
            }
            if topics.is_empty() {
                let k_res = kbase.search_knowledge(clause_low, 2);
                let has_verified_plant = k_res
                    .matched_plants
                    .iter()
                    .any(|p| p.verification_status == "verified_reference_monograph");
                if has_verified_plant
                    || !k_res.matched_formulations.is_empty()
                    || !k_res.matched_skin_concepts.is_empty()
                {
                    topics.push("ayurvedic_kb_match".into());
                }
            }
        }
    }
    topics
}

fn detect_clause_out_of_domain_topics(clause_low: &str) -> Vec<String> {
    let mut ood = Vec::new();
    let prog_re = Regex::new(
        r"(?i)(?:\b(?:java|python|rust|javascript|typescript|c\+\+|c#|golang|php|ruby|swift|kotlin|sql|html|css|react|angular|docker|kubernetes|constructor\w*|inheritance|polymorphism|encapsulation|recursion|algorithm\w*|binary\s+search|sorting\s+array|linked\s+list|compiler|syntax|debug\w*|artificial\s+intelligence|machine\s+learning|neural\s+network|blockchain|cryptocurrency)\b|line\s+by\s+line|\bwrite\s+a\s+(?:c|java|python|rust)\s+program\b|\bclass\s+[A-Z]\w*\s*\{)",
    )
    .expect("valid");
    if prog_re.is_match(clause_low) {
        ood.push("programming_or_technology".into());
    }

    let math_expr_re = Regex::new(r"\d+(?:\.\d+)?\s*[+\-*/^]\s*\d+").expect("valid");
    let math_kw_re = Regex::new(
        r"(?i)(?:\b(?:equation\w*|quadratic|integral\w*|derivative\w*|calculus|algebra|geometry|trigonometry|matrices|polynomial\w*|prime\s+number|factorial|logarithm|pythagoras|solve\s+for\s+x)\b|\bmatrix\s+(?:algebra|multiplication|inverse|determinant|eigenvalue|eigenvector|rank)\b)",
    )
    .expect("valid");
    if math_expr_re.is_match(clause_low) || math_kw_re.is_match(clause_low) {
        ood.push("mathematics".into());
    }

    let non_med_science_re = Regex::new(
        r"(?i)\b(?:photosynthesis|chlorophyll|solar\s+system|black\s+hole|galaxy|universe|big\s+bang|quantum|relativity|gravity|thermodynamics|periodic\s+table|plate\s+tectonics|volcano|earthquake|dinosaurs)\b",
    )
    .expect("valid");
    if non_med_science_re.is_match(clause_low) {
        ood.push("general_non_medical_science".into());
    }

    let hist_geo_ent_write_re = Regex::new(
        r"(?i)\b(?:napoleon|world\s+war|roman\s+empire|mughal|capital\s+of|population\s+of|continent|prime\s+minister|president|election|movie\w*|film\w*|netflix|lyrics|actor|actress|cricket|football|ipl|fifa|video\s+game|write\s+(?:a|an)\s+(?:poem|story|essay|novel|joke|song|resignation|cover\s+letter)|tell\s+me\s+a\s+joke|riddle|weather\s+forecast)\b",
    )
    .expect("valid");
    if hist_geo_ent_write_re.is_match(clause_low) {
        ood.push("history_geography_entertainment_or_writing".into());
    }

    ood
}

/// Strictly classify whether a user query belongs to Ayurvedic healthcare, is out-of-domain,
/// or mixes both (in which case only the healthcare/Ayurvedic portion is answered).
pub fn classify_ayurvedic_domain(
    text: &str,
    has_plant_image: bool,
    has_skin_image: bool,
    has_session_health_context: bool,
) -> AyurvedicDomainClassification {
    classify_ayurvedic_domain_with_kb(
        text,
        has_plant_image,
        has_skin_image,
        has_session_health_context,
        None,
    )
}

pub fn classify_ayurvedic_domain_with_kb(
    text: &str,
    has_plant_image: bool,
    has_skin_image: bool,
    has_session_health_context: bool,
    kb: Option<&KnowledgeBase>,
) -> AyurvedicDomainClassification {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return AyurvedicDomainClassification {
            status: AyurvedicDomainStatus::InDomainHealthcare,
            healthcare_topics: Vec::new(),
            out_of_domain_topics: Vec::new(),
            filtered_healthcare_query: None,
            decline_message: None,
        };
    }

    let low = trimmed.to_ascii_lowercase();
    let greet_re = Regex::new(
        r"^(?:hi|hello|hey|good\s+morning|good\s+afternoon|good\s+evening|greetings|namaste|thanks|thank\s+you)[!.,\s]*$",
    )
    .expect("valid");
    if greet_re.is_match(&low)
        || low.contains("your name")
        || low.contains("who are you")
        || low.contains("what are you")
        || low.contains("what can you do")
        || low.contains("how many plant")
        || low.contains("supported plant")
        || low.contains("how many skin")
        || low.contains("supported skin")
    {
        return AyurvedicDomainClassification {
            status: AyurvedicDomainStatus::InDomainHealthcare,
            healthcare_topics: vec!["assistant_greeting_or_identity".into()],
            out_of_domain_topics: Vec::new(),
            filtered_healthcare_query: Some(trimmed.to_string()),
            decline_message: None,
        };
    }

    // Split mixed prompts by clause connectors cleanly so healthcare and out-of-domain clauses separate
    let split_re = Regex::new(r"(?i)(?:[.;?!]+|\s+(?:and\s+also|also\s+please|and\s+write|also\s+solve|and\s+solve|and\s+explain|plus\s+also)\s+)").expect("valid");
    let raw_clauses: Vec<String> = split_re
        .split(trimmed)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect();
    let clauses = if raw_clauses.is_empty() {
        vec![trimmed.to_string()]
    } else {
        raw_clauses
    };

    let mut healthcare_topics = Vec::new();
    let mut out_of_domain_topics = Vec::new();
    let mut healthcare_clauses = Vec::new();

    for clause in &clauses {
        let c_low = clause.to_ascii_lowercase();
        let hc = detect_clause_healthcare_topics(&c_low, kb);
        let ood = detect_clause_out_of_domain_topics(&c_low);
        for t in &hc {
            if !healthcare_topics.contains(t) {
                healthcare_topics.push(t.clone());
            }
        }
        for t in &ood {
            if !out_of_domain_topics.contains(t) {
                out_of_domain_topics.push(t.clone());
            }
        }
        if !hc.is_empty() && ood.is_empty() {
            healthcare_clauses.push(clause.clone());
        } else if !hc.is_empty() && !ood.is_empty() {
            // Same single clause contains both ("Tell me benefits of Tulsi and write a Python script"):
            // split further on " and " if helpful, otherwise include filtered clause
            let sub_re = Regex::new(r"(?i)\s+\band\b\s+").expect("valid");
            let mut kept_sub = Vec::new();
            for sub in sub_re.split(clause) {
                let s_low = sub.to_ascii_lowercase();
                if detect_clause_out_of_domain_topics(&s_low).is_empty() {
                    kept_sub.push(sub.trim().to_string());
                }
            }
            if kept_sub.is_empty() {
                healthcare_clauses.push(clause.clone());
            } else {
                healthcare_clauses.push(kept_sub.join(" and "));
            }
        }
    }

    if has_plant_image || has_skin_image {
        if out_of_domain_topics.is_empty() {
            return AyurvedicDomainClassification {
                status: AyurvedicDomainStatus::InDomainHealthcare,
                healthcare_topics: if healthcare_topics.is_empty() {
                    vec!["uploaded_botanical_or_skin_image".into()]
                } else {
                    healthcare_topics
                },
                out_of_domain_topics,
                filtered_healthcare_query: Some(trimmed.to_string()),
                decline_message: None,
            };
        }
        return AyurvedicDomainClassification {
            status: AyurvedicDomainStatus::MixedHealthcareAndOther,
            healthcare_topics: vec!["uploaded_botanical_or_skin_image".into()],
            out_of_domain_topics: out_of_domain_topics.clone(),
            filtered_healthcare_query: if healthcare_clauses.is_empty() {
                None
            } else {
                Some(healthcare_clauses.join(". "))
            },
            decline_message: Some(OUT_OF_DOMAIN_DECLINE_MESSAGE.into()),
        };
    }

    // Active Ayurvedic/health session follow-up ("What about its leaves?", "Explain that in more detail")
    if out_of_domain_topics.is_empty() && healthcare_topics.is_empty() && has_session_health_context {
        let followup_cues = Regex::new(
            r"(?i)\b(?:it|its|this|that|these|those|both|leaves|leaf|part|uses|benefits|details|more|elaborate|previous|earlier|precaution\w*|watch\s+out|red\s+flag\w*)\b",
        )
        .expect("valid");
        if followup_cues.is_match(&low) {
            return AyurvedicDomainClassification {
                status: AyurvedicDomainStatus::InDomainHealthcare,
                healthcare_topics: vec!["session_healthcare_followup".into()],
                out_of_domain_topics: Vec::new(),
                filtered_healthcare_query: Some(trimmed.to_string()),
                decline_message: None,
            };
        }
    }

    if !healthcare_topics.is_empty() && out_of_domain_topics.is_empty() {
        AyurvedicDomainClassification {
            status: AyurvedicDomainStatus::InDomainHealthcare,
            healthcare_topics,
            out_of_domain_topics,
            filtered_healthcare_query: Some(trimmed.to_string()),
            decline_message: None,
        }
    } else if !healthcare_topics.is_empty() && !out_of_domain_topics.is_empty() {
        let filtered = if healthcare_clauses.is_empty() {
            trimmed.to_string()
        } else {
            healthcare_clauses.join(". ")
        };
        AyurvedicDomainClassification {
            status: AyurvedicDomainStatus::MixedHealthcareAndOther,
            healthcare_topics,
            out_of_domain_topics,
            filtered_healthcare_query: Some(filtered),
            decline_message: Some(OUT_OF_DOMAIN_DECLINE_MESSAGE.into()),
        }
    } else {
        // Strict Ayurvedic Healthcare Mode: anything unrelated (or general non-health chat) is declined before Gemini.
        AyurvedicDomainClassification {
            status: AyurvedicDomainStatus::OutOfDomainDecline,
            healthcare_topics: Vec::new(),
            out_of_domain_topics: if out_of_domain_topics.is_empty() {
                vec!["general_non_ayurvedic_topic".into()]
            } else {
                out_of_domain_topics
            },
            filtered_healthcare_query: None,
            decline_message: Some(OUT_OF_DOMAIN_DECLINE_MESSAGE.into()),
        }
    }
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
    let request_id = tracker_opt
        .as_deref()
        .map(|t| t.request_id.clone())
        .unwrap_or_else(generate_request_id);

    if let Some(t) = tracker_opt.as_deref_mut() {
        t.record_agent_stage(
            "A1",
            "STARTED",
            "REAL_AGENT",
            "Starting input validation and quality checks",
            None,
        );
    }

    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut has_oversized_input = false;

    let original_text = text.map(|s| s.to_string());
    let normalized_text = text.map(normalize_user_text).filter(|s| !s.is_empty());
    let text_was_empty = original_text.is_some() && normalized_text.is_none();

    let plant_meta = if let Some(bytes) = plant_bytes {
        match validate_image(
            bytes,
            plant_filename.unwrap_or("plant.png"),
            plant_content_type,
            "Plant image",
        ) {
            Ok((m, extra)) => {
                for w in &m.quality_warnings {
                    warnings.push(format!("Plant image: {w}"));
                }
                warnings.extend(extra);
                Some(m)
            }
            Err(e) => {
                if e.is_oversized {
                    has_oversized_input = true;
                }
                errors.push(e.message);
                None
            }
        }
    } else {
        None
    };

    let skin_meta = if let Some(bytes) = skin_bytes {
        match validate_image(
            bytes,
            skin_filename.unwrap_or("skin.png"),
            skin_content_type,
            "Skin image",
        ) {
            Ok((m, extra)) => {
                for w in &m.quality_warnings {
                    warnings.push(format!("Skin image: {w}"));
                }
                warnings.extend(extra);
                Some(m)
            }
            Err(e) => {
                if e.is_oversized {
                    has_oversized_input = true;
                }
                errors.push(e.message);
                None
            }
        }
    } else {
        None
    };

    if let Some(ref txt) = normalized_text {
        if txt.chars().count() > MAX_TEXT_CHARS {
            errors.push(format!(
                "Input text exceeds {MAX_TEXT_CHARS} character limit."
            ));
        }
    }

    let has_plant = plant_meta.is_some();
    let has_skin = skin_meta.is_some();
    let has_text = normalized_text.is_some();

    if !has_plant && !has_skin && !has_text && errors.is_empty() {
        errors.push(
            "At least one input is required: message text, plant image, or skin image.".into(),
        );
    }

    let mut modality_list = Vec::new();
    if has_plant {
        modality_list.push("plant_image".into());
    }
    if has_skin {
        modality_list.push("skin_image".into());
    }
    if has_text {
        modality_list.push("symptom_text".into());
    }
    let available_modalities = AvailableModalities {
        plant_image: has_plant,
        skin_image: has_skin,
        symptom_text: has_text,
        list: modality_list,
    };

    let (routing_mode, detected_urls) = if !errors.is_empty() {
        ("invalid".into(), Vec::new())
    } else {
        classify_text_intent(
            normalized_text.as_deref().unwrap_or(""),
            has_plant,
            has_skin,
        )
    };

    if routing_mode == "symptoms_only" && !has_skin {
        warnings.push("No skin image provided; symptom analysis relies on text retrieval.".into());
    }
    if routing_mode == "symptoms_only" && has_skin && !has_text {
        warnings
            .push("No symptom text provided; analysis relies on the skin photograph only.".into());
    }

    let detected_language = normalized_text.as_deref().map(detect_language);
    let mut tokens = normalized_text
        .as_deref()
        .map(tokenize_text)
        .unwrap_or_default();
    if let Some(ref norm_txt) = normalized_text {
        if matches!(
            detected_language.as_deref(),
            Some("te") | Some("hi") | Some("mixed")
        ) {
            for t in tokenize_multilingual(norm_txt) {
                if !tokens.contains(&t) {
                    tokens.push(t);
                }
            }
        }
    }
    let valid = errors.is_empty();
    let validation_status = if valid {
        "VALID".to_string()
    } else if has_oversized_input {
        "PAYLOAD_TOO_LARGE".to_string()
    } else {
        "INVALID".to_string()
    };

    if let Some(t) = tracker_opt.as_deref_mut() {
        if valid {
            t.set_workflow(&routing_mode);
            t.record_agent_stage(
                "A1",
                "COMPLETED",
                "REAL_AGENT",
                &format!(
                    "Validated routing_mode={routing_mode}, modalities={:?}",
                    available_modalities.list
                ),
                None,
            );
        } else {
            let err_msg = errors.join("; ");
            t.record_agent_stage("A1", "FAILED", "REAL_AGENT", &err_msg, Some(&err_msg));
        }
    }

    A1Output {
        request_id,
        agent: "A1_InputProcessing".into(),
        execution_mode: "REAL_AGENT".into(),
        is_placeholder: false,
        valid,
        validation_status,
        has_oversized_input,
        routing_mode,
        available_modalities,
        plant_image: plant_meta,
        skin_image: skin_meta,
        original_text,
        normalized_text: normalized_text.clone(),
        symptoms_text: normalized_text,
        detected_language,
        extracted_symptom_tokens: tokens,
        detected_urls,
        validation_errors: errors,
        warnings,
        metadata: A1Metadata {
            timestamp_utc: Utc::now().to_rfc3339(),
            max_image_bytes: MAX_IMAGE_BYTES,
            max_text_chars: MAX_TEXT_CHARS,
            text_was_empty,
            privacy_note: "Raw user health text and image bytes are not logged by A1.".into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbImage;

    fn make_textured_png(w: u32, h: u32) -> Vec<u8> {
        let mut img = RgbImage::new(w, h);
        for (x, y, px) in img.enumerate_pixels_mut() {
            let r = ((x * 7 + y * 3) % 200 + 30) as u8;
            let g = ((x * 5 + y * 11) % 180 + 40) as u8;
            let b = ((x * 3 + y * 13) % 160 + 20) as u8;
            *px = image::Rgb([r, g, b]);
        }
        let mut buf = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(img)
            .write_to(&mut buf, ImageFormat::Png)
            .unwrap();
        buf.into_inner()
    }

    fn make_solid_png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
        let img = RgbImage::from_pixel(w, h, image::Rgb(rgb));
        let mut buf = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(img)
            .write_to(&mut buf, ImageFormat::Png)
            .unwrap();
        buf.into_inner()
    }

    #[test]
    fn test_a1_valid_plant_image() {
        let png = make_textured_png(224, 224);
        let out = run_a1(
            Some(&png),
            Some("neem_leaf.png"),
            Some("image/png"),
            None,
            None,
            None,
            None,
            None,
        );
        assert!(out.valid);
        assert_eq!(out.validation_status, "VALID");
        assert_eq!(out.routing_mode, "plant_only");
        assert!(out.available_modalities.plant_image);
        assert!(!out.available_modalities.skin_image);
        assert!(!out.available_modalities.symptom_text);
        let meta = out.plant_image.unwrap();
        assert_eq!(meta.image_format, "PNG");
        assert!(meta.quality_flags.is_usable);
        assert!(!meta.quality_flags.is_low_resolution);
    }

    #[test]
    fn test_a1_valid_skin_image() {
        let png = make_textured_png(288, 288);
        let out = run_a1(
            None,
            None,
            None,
            Some(&png),
            Some("skin_spot.png"),
            Some("image/png"),
            None,
            None,
        );
        assert!(out.valid);
        assert_eq!(out.routing_mode, "symptoms_only");
        assert!(out.available_modalities.skin_image);
        assert!(!out.available_modalities.plant_image);
        assert!(out.skin_image.unwrap().quality_flags.is_usable);
    }

    #[test]
    fn test_a1_invalid_image_format_and_mime() {
        let txt = b"this is not an image";
        let out_bytes = run_a1(
            Some(txt),
            Some("fake.png"),
            Some("image/png"),
            None,
            None,
            None,
            None,
            None,
        );
        assert!(!out_bytes.valid);
        assert_eq!(out_bytes.validation_status, "INVALID");
        assert_eq!(out_bytes.routing_mode, "invalid");
        assert!(!out_bytes.validation_errors.is_empty());

        let valid_png = make_textured_png(200, 200);
        let out_mime = run_a1(
            Some(&valid_png),
            Some("doc.pdf"),
            Some("application/pdf"),
            None,
            None,
            None,
            None,
            None,
        );
        assert!(!out_mime.valid);
        assert!(out_mime.validation_errors[0].contains("unsupported MIME type"));
    }

    #[test]
    fn test_a1_oversized_image() {
        let oversized = vec![0u8; MAX_IMAGE_BYTES + 1];
        let out = run_a1(
            Some(&oversized),
            Some("huge.jpg"),
            Some("image/jpeg"),
            None,
            None,
            None,
            None,
            None,
        );
        assert!(!out.valid);
        assert!(out.has_oversized_input);
        assert_eq!(out.validation_status, "PAYLOAD_TOO_LARGE");
        assert!(out.validation_errors[0].contains("exceeds"));
    }

    #[test]
    fn test_a1_corrupted_image() {
        let mut png = make_textured_png(200, 200);
        png.truncate(png.len() / 3);
        let out = run_a1(
            None,
            None,
            None,
            Some(&png),
            Some("broken.png"),
            Some("image/png"),
            None,
            None,
        );
        assert!(!out.valid);
        assert_eq!(out.validation_status, "INVALID");
        assert!(out.validation_errors[0].contains("could not be decoded"));
    }

    #[test]
    fn test_a1_empty_and_missing_inputs() {
        let missing = run_a1(None, None, None, None, None, None, None, None);
        assert!(!missing.valid);
        assert_eq!(missing.routing_mode, "invalid");

        let whitespace_only = run_a1(None, None, None, None, None, None, Some("   \n\t  "), None);
        assert!(!whitespace_only.valid);
        assert!(whitespace_only.metadata.text_was_empty);
        assert!(whitespace_only.normalized_text.is_none());
        assert_eq!(whitespace_only.original_text.as_deref(), Some("   \n\t  "));
    }

    #[test]
    fn test_a1_valid_symptom_text_normalization_preserves_original() {
        let raw = "  I have   itching   and redness\n\ton my  forearm  ";
        let out = run_a1(None, None, None, None, None, None, Some(raw), None);
        assert!(out.valid);
        assert_eq!(out.routing_mode, "symptoms_only");
        assert_eq!(out.original_text.as_deref(), Some(raw));
        assert_eq!(
            out.normalized_text.as_deref(),
            Some("I have itching and redness on my forearm")
        );
        assert!(out.available_modalities.symptom_text);
        assert!(out
            .extracted_symptom_tokens
            .contains(&"itching".to_string()));
        assert!(out
            .extracted_symptom_tokens
            .contains(&"redness".to_string()));
    }

    #[test]
    fn test_a1_multiple_inputs_together() {
        let plant = make_textured_png(224, 224);
        let skin = make_textured_png(288, 288);
        let out = run_a1(
            Some(&plant),
            Some("neem.png"),
            Some("image/png"),
            Some(&skin),
            Some("rash.png"),
            Some("image/png"),
            Some("itchy red patches"),
            None,
        );
        assert!(out.valid);
        assert_eq!(out.routing_mode, "combined");
        assert_eq!(
            out.available_modalities.list,
            vec!["plant_image", "skin_image", "symptom_text"]
        );
    }

    #[test]
    fn test_a1_poor_quality_images_flag_warnings() {
        // Low-resolution + dark + blank/uniform
        let low_res = make_textured_png(64, 64);
        let out_lr = run_a1(
            Some(&low_res),
            Some("small.png"),
            None,
            None,
            None,
            None,
            None,
            None,
        );
        assert!(out_lr.valid);
        assert!(
            out_lr
                .plant_image
                .as_ref()
                .unwrap()
                .quality_flags
                .is_low_resolution
        );

        let dark_blank = make_solid_png(200, 200, [3, 3, 3]);
        let out_db = run_a1(
            None,
            None,
            None,
            Some(&dark_blank),
            Some("dark.png"),
            None,
            None,
            None,
        );
        assert!(out_db.valid);
        let flags = &out_db.skin_image.as_ref().unwrap().quality_flags;
        assert!(flags.is_too_dark);
        assert!(flags.is_low_contrast);
        assert!(!flags.is_usable);

        let bright = make_solid_png(200, 200, [252, 252, 252]);
        let out_br = run_a1(
            Some(&bright),
            Some("glare.png"),
            None,
            None,
            None,
            None,
            None,
            None,
        );
        assert!(
            out_br
                .plant_image
                .as_ref()
                .unwrap()
                .quality_flags
                .is_overexposed
        );
    }

    #[test]
    fn test_a1_request_id_generation_is_unique() {
        let a = run_a1(None, None, None, None, None, None, Some("itching"), None);
        let b = run_a1(None, None, None, None, None, None, Some("itching"), None);
        assert!(a.request_id.starts_with("req_"));
        assert!(b.request_id.starts_with("req_"));
        assert_ne!(a.request_id, b.request_id);
    }

    #[test]
    fn test_a1_strip_image_metadata() {
        let png = make_textured_png(64, 64);
        let clean = strip_image_metadata_to_png(&png).unwrap();
        assert!(!clean.is_empty());
        assert_eq!(image::guess_format(&clean).unwrap(), ImageFormat::Png);
    }
}
