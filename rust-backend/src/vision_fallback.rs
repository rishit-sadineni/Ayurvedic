//! Secondary Gemini Vision image-understanding client for low-confidence or out-of-domain BioCLIP inputs.
//! Reads GEMINI_API_KEY exclusively from environment configuration; never logs or exposes credentials.

use std::time::Duration;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use image::ImageFormat;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config::AppConfig;
use crate::knowledge::{KnowledgeBase, SpeciesRecord};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeminiVisionAnalysis {
    pub contains_plant_or_leaf: bool,
    #[serde(default)]
    pub is_blurry_or_unclear: bool,
    pub common_name: Option<String>,
    pub scientific_name: Option<String>,
    pub confidence: f32,
    pub visual_characteristics: String,
    pub uncertainty_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeminiFallbackMetadata {
    pub triggered: bool,
    pub available: bool,
    pub status: String,
    pub model: Option<String>,
    pub contains_plant_or_leaf: Option<bool>,
    pub is_blurry_or_unclear: Option<bool>,
    pub suggested_scientific_name: Option<String>,
    pub suggested_common_name: Option<String>,
    pub visual_characteristics: Option<String>,
    pub catalog_verified: bool,
    pub note: String,
}

#[derive(Debug, thiserror::Error)]
pub enum VisionFallbackError {
    #[error("GEMINI_API_KEY is not configured; secondary Gemini Vision fallback is unavailable.")]
    NotConfigured,
    #[error("Gemini Vision API request failed: {0}")]
    Http(String),
    #[error("Gemini Vision returned an unreadable response: {0}")]
    Parse(String),
}

pub fn detect_image_mime_type(image_bytes: &[u8], hinted_content_type: Option<&str>) -> String {
    if let Ok(fmt) = image::guess_format(image_bytes) {
        return match fmt {
            ImageFormat::Jpeg => "image/jpeg",
            ImageFormat::Png => "image/png",
            ImageFormat::WebP => "image/webp",
            ImageFormat::Bmp => "image/bmp",
            ImageFormat::Gif => "image/gif",
            _ => hinted_content_type.unwrap_or("image/jpeg"),
        }
        .to_string();
    }
    hinted_content_type
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| s.starts_with("image/"))
        .unwrap_or_else(|| "image/jpeg".to_string())
}

#[derive(Clone)]
pub struct GeminiVisionClient {
    client: Client,
    api_key: Option<String>,
    model: String,
    base_url: String,
}

impl GeminiVisionClient {
    pub fn from_config(cfg: &AppConfig) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(25))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            api_key: cfg.gemini_api_key.clone(),
            model: cfg.gemini_vision_model.clone(),
            base_url: cfg.gemini_api_base_url.clone(),
        }
    }

    pub fn is_configured(&self) -> bool {
        self.api_key
            .as_deref()
            .map(|k| !k.trim().is_empty())
            .unwrap_or(false)
    }

    pub fn model_name(&self) -> &str {
        &self.model
    }

    /// Sends the actual raw uploaded image bytes (base64 inline_data) to the official Gemini Vision API.
    pub async fn analyze_plant_image(
        &self,
        image_bytes: &[u8],
        hinted_content_type: Option<&str>,
        user_question: Option<&str>,
    ) -> Result<GeminiVisionAnalysis, VisionFallbackError> {
        let Some(ref api_key) = self.api_key else {
            return Err(VisionFallbackError::NotConfigured);
        };
        if image_bytes.is_empty() {
            return Err(VisionFallbackError::Parse("Uploaded image bytes are empty.".into()));
        }

        let mime_type = detect_image_mime_type(image_bytes, hinted_content_type);
        let b64 = STANDARD.encode(image_bytes);
        let q_context = user_question
            .map(|q| format!(" User's question: \"{}\".", q.trim()))
            .unwrap_or_default();

        let prompt = format!(
            "You are a cautious botanical image verification fallback when the primary local leaf classifier returned low confidence or an out-of-domain warning.{q_context}\n\
            Inspect the uploaded image and respond ONLY with a valid JSON object matching this exact schema:\n\
            {{\n\
              \"contains_plant_or_leaf\": boolean,\n\
              \"is_blurry_or_unclear\": boolean,\n\
              \"common_name\": string or null,\n\
              \"scientific_name\": string or null,\n\
              \"confidence\": number between 0.0 and 1.0,\n\
              \"visual_characteristics\": string describing visible leaves/plant traits or what the non-plant object is,\n\
              \"uncertainty_reason\": string or null\n\
            }}\n\
            Rules:\n\
            1. If the image does NOT depict a plant, leaf, herb, flower, bark, seed, or botanical specimen (e.g. a mug, car, laptop, person, screenshot of text), set contains_plant_or_leaf=false, common_name=null, scientific_name=null.\n\
            2. If it is a plant/leaf but is too blurry, dark, occluded, or ambiguous to identify reliably, set contains_plant_or_leaf=true, is_blurry_or_unclear=true, confidence < 0.5, common_name=null, scientific_name=null, and explain why in uncertainty_reason.\n\
            3. Never invent or guess a species when uncertain.\n\
            4. When reasonably confident, provide both common_name and scientific_name and cite visible botanical traits (leaf arrangement, pinnate leaflets, margin, venation, texture, color)."
        );

        let url = format!(
            "{}/v1beta/models/{}:generateContent",
            self.base_url.trim_end_matches('/'),
            self.model
        );

        let payload = json!({
            "contents": [{
                "parts": [
                    { "text": prompt },
                    { "inline_data": { "mime_type": mime_type, "data": b64 } }
                ]
            }],
            "generationConfig": {
                "temperature": 0.1,
                "responseMimeType": "application/json"
            }
        });

        let resp = self
            .client
            .post(&url)
            .header("x-goog-api-key", api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|e| VisionFallbackError::Http(sanitize_http_error(&e.to_string(), api_key)))?;

        let status = resp.status();
        let raw_body = resp
            .text()
            .await
            .map_err(|e| VisionFallbackError::Http(sanitize_http_error(&e.to_string(), api_key)))?;

        if !status.is_success() {
            return Err(VisionFallbackError::Http(format!(
                "HTTP {} from Gemini Vision API: {}",
                status.as_u16(),
                sanitize_http_error(&raw_body, api_key)
                    .chars()
                    .take(240)
                    .collect::<String>()
            )));
        }

        parse_gemini_generate_content_response(&raw_body)
    }
}

fn sanitize_http_error(msg: &str, secret: &str) -> String {
    if secret.is_empty() {
        return msg.to_string();
    }
    msg.replace(secret, "[REDACTED]")
}

pub fn parse_gemini_generate_content_response(raw_body: &str) -> Result<GeminiVisionAnalysis, VisionFallbackError> {
    let val: Value =
        serde_json::from_str(raw_body).map_err(|e| VisionFallbackError::Parse(e.to_string()))?;

    let text_part = val
        .pointer("/candidates/0/content/parts/0/text")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            VisionFallbackError::Parse("Missing candidates[0].content.parts[0].text in Gemini response".into())
        })?;

    let trimmed = text_part.trim();
    let json_slice = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .map(|s| s.trim().trim_end_matches("```").trim())
        .unwrap_or(trimmed);

    let mut parsed: GeminiVisionAnalysis = serde_json::from_str(json_slice)
        .map_err(|e| VisionFallbackError::Parse(format!("Invalid JSON payload: {e}")))?;
    parsed.confidence = parsed.confidence.clamp(0.0, 1.0);
    parsed.common_name = parsed
        .common_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    parsed.scientific_name = parsed
        .scientific_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Ok(parsed)
}

/// Cross-check a Gemini Vision suggestion against the 391-species local catalog (`species_catalog.csv`).
pub fn match_gemini_to_catalog(
    vis: &GeminiVisionAnalysis,
    kb: &KnowledgeBase,
) -> Option<SpeciesRecord> {
    if !vis.contains_plant_or_leaf {
        return None;
    }

    if let Some(ref sci) = vis.scientific_name {
        let sci_norm = sci.trim().to_ascii_lowercase();
        if let Some(exact) = kb
            .species
            .iter()
            .find(|sp| sp.scientific_name.to_ascii_lowercase() == sci_norm)
        {
            return Some(exact.clone());
        }
        // Handle subspecies / author suffix e.g. "Murraya koenigii (L.) Spreng."
        if let Some(prefix_hit) = kb.species.iter().find(|sp| {
            let s_low = sp.scientific_name.to_ascii_lowercase();
            sci_norm.contains(&s_low) || s_low.contains(&sci_norm)
        }) {
            return Some(prefix_hit.clone());
        }
    }

    if let Some(ref cname) = vis.common_name {
        let c_norm = normalize_common_name(cname);
        if c_norm.len() >= 3 {
            if let Some(hit) = kb.species.iter().find(|sp| {
                let sp_c = normalize_common_name(&sp.common_name);
                sp_c == c_norm
                    || sp_c.contains(&c_norm)
                    || c_norm.contains(&sp_c)
            }) {
                return Some(hit.clone());
            }
            // Token-overlap check (e.g. "indian curry leaf plant" -> "curry leaf")
            let q_tokens: Vec<&str> = c_norm
                .split_whitespace()
                .filter(|w| w.len() >= 4 && !matches!(*w, "plant" | "tree" | "herb" | "leaf"))
                .collect();
            if !q_tokens.is_empty() {
                if let Some(tok_hit) = kb.species.iter().find(|sp| {
                    let sp_c = normalize_common_name(&sp.common_name);
                    q_tokens.iter().all(|t| sp_c.contains(t))
                }) {
                    return Some(tok_hit.clone());
                }
            }
        }
    }

    None
}

fn normalize_common_name(s: &str) -> String {
    s.to_ascii_lowercase()
        .replace("leaves", "leaf")
        .replace(['(', ')', ',', '/'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
