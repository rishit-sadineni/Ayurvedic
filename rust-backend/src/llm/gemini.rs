//! Official Google Gemini REST + SSE streaming client via Reqwest.
//!
//! Security & Reliability:
//! - Reads `GEMINI_API_KEY` from configuration (`.env` / environment variable).
//! - Authenticates using `x-goog-api-key` HTTP header (never query params, never logged).
//! - Retries transient failures (HTTP 429, 500, 502, 503, 504, timeouts/connect errors)
//!   with exponential backoff before failing cleanly.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::GenericImageView;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::mpsc;

use crate::config::AppConfig;

#[derive(Debug, thiserror::Error)]
pub enum GeminiError {
    #[error("GEMINI_API_KEY is not configured. Add GEMINI_API_KEY=your_key to a `.env` file in the repository root (or set the GEMINI_API_KEY environment variable) and restart the backend.")]
    NotConfigured,
    #[error("Request cancelled.")]
    Cancelled,
    #[error("Gemini API HTTP error ({status}): {message}")]
    Api { status: u16, message: String },
    #[error("Gemini API network/timeout error: {0}")]
    Transport(String),
    #[error("Failed to parse Gemini API response: {0}")]
    Parse(String),
}

#[derive(Debug, Clone)]
pub struct GeminiImagePart {
    pub mime_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct GeminiTurn {
    pub role: String, // "user" | "model"
    pub text: String,
    pub images: Vec<GeminiImagePart>,
}

#[derive(Clone)]
pub struct GeminiClient {
    http: Client,
    api_key: Option<String>,
    model: String,
    base_url: String,
    timeout_secs: u64,
}

impl std::fmt::Debug for GeminiClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GeminiClient")
            .field("configured", &self.api_key.is_some())
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .finish()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeminiStatus {
    pub configured: bool,
    pub provider: String,
    pub model: String,
    pub message: String,
}

pub fn infer_image_mime(bytes: &[u8], declared: Option<&str>) -> String {
    if let Ok(fmt) = image::guess_format(bytes) {
        return match fmt {
            image::ImageFormat::Png => "image/png".into(),
            image::ImageFormat::Jpeg => "image/jpeg".into(),
            image::ImageFormat::WebP => "image/webp".into(),
            image::ImageFormat::Bmp => "image/bmp".into(),
            _ => "image/png".into(),
        };
    }
    declared
        .map(|s| {
            s.split(';')
                .next()
                .unwrap_or("image/png")
                .trim()
                .to_ascii_lowercase()
        })
        .filter(|s| s.starts_with("image/"))
        .unwrap_or_else(|| "image/png".into())
}

/// Downscale oversized multi-megabyte uploads to <= 768px JPEG before sending to Gemini Vision,
/// slashing multimodal network/encode latency while BioCLIP & DenseNet201 keep raw full-res bytes.
pub fn prepare_image_part_for_gemini(bytes: &[u8], mime_hint: Option<&str>) -> GeminiImagePart {
    let raw_mime = infer_image_mime(bytes, mime_hint);
    const MAX_DIM: u32 = 768;
    const MAX_RAW_BYTES: usize = 160 * 1024;
    if let Ok(img) = image::load_from_memory(bytes) {
        let (w, h) = img.dimensions();
        if w > MAX_DIM || h > MAX_DIM || bytes.len() > MAX_RAW_BYTES {
            let resized = if w > MAX_DIM || h > MAX_DIM {
                img.resize(MAX_DIM, MAX_DIM, FilterType::Triangle)
            } else {
                img
            };
            let rgb = resized.to_rgb8();
            let mut out = Vec::with_capacity(64 * 1024);
            if JpegEncoder::new_with_quality(&mut out, 82)
                .encode(
                    rgb.as_raw(),
                    rgb.width(),
                    rgb.height(),
                    image::ExtendedColorType::Rgb8,
                )
                .is_ok()
                && !out.is_empty()
                && out.len() < bytes.len()
            {
                return GeminiImagePart {
                    mime_type: "image/jpeg".into(),
                    bytes: out,
                };
            }
        }
    }
    GeminiImagePart {
        mime_type: raw_mime,
        bytes: bytes.to_vec(),
    }
}

impl GeminiClient {
    pub fn from_config(cfg: &AppConfig) -> Self {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .pool_idle_timeout(Duration::from_secs(30))
            .pool_max_idle_per_host(4)
            .tcp_keepalive(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            http,
            api_key: cfg.gemini_api_key.clone(),
            model: cfg.gemini_model.clone(),
            base_url: cfg.gemini_api_base_url.clone(),
            timeout_secs: cfg.gemini_timeout_secs.max(15),
        }
    }

    pub fn is_configured(&self) -> bool {
        self.api_key
            .as_ref()
            .map(|k| !k.is_empty())
            .unwrap_or(false)
    }

    pub fn model_name(&self) -> &str {
        &self.model
    }

    pub fn status(&self) -> GeminiStatus {
        let configured = self.is_configured();
        GeminiStatus {
            configured,
            provider: "google_gemini".into(),
            model: self.model.clone(),
            message: if configured {
                format!(
                    "Google Gemini ({}) is active alongside BioCLIP 2.5 ONNX, DenseNet201 ONNX, SQLite history, and web search.",
                    self.model
                )
            } else {
                "GEMINI_API_KEY is not configured. Set GEMINI_API_KEY in `.env` or environment variables to enable generative ChatGPT-style responses.".into()
            },
        }
    }

    fn build_request_body(
        system_instruction: Option<&str>,
        turns: &[GeminiTurn],
        temperature: f32,
        max_output_tokens: u32,
    ) -> Value {
        let contents: Vec<Value> = turns
            .iter()
            .filter(|t| !t.text.trim().is_empty() || !t.images.is_empty())
            .map(|t| {
                let mut parts: Vec<Value> = Vec::new();
                if !t.text.trim().is_empty() {
                    parts.push(json!({ "text": t.text }));
                }
                for img in &t.images {
                    parts.push(json!({
                        "inline_data": {
                            "mime_type": img.mime_type,
                            "data": STANDARD.encode(&img.bytes),
                        }
                    }));
                }
                let role = if t.role == "model" || t.role == "assistant" {
                    "model"
                } else {
                    "user"
                };
                json!({ "role": role, "parts": parts })
            })
            .collect();

        let mut body = json!({
            "contents": contents,
            "generationConfig": {
                "temperature": temperature,
                "maxOutputTokens": max_output_tokens,
            }
        });
        if let Some(sys) = system_instruction.map(str::trim).filter(|s| !s.is_empty()) {
            body["systemInstruction"] = json!({
                "parts": [{ "text": sys }]
            });
        }
        body
    }

    fn extract_text_from_payload(val: &Value) -> Result<String, GeminiError> {
        let mut out = String::new();
        if let Some(cands) = val.get("candidates").and_then(|v| v.as_array()) {
            if let Some(first) = cands.first() {
                if let Some(parts) = first.pointer("/content/parts").and_then(|v| v.as_array()) {
                    for p in parts {
                        if let Some(t) = p.get("text").and_then(|v| v.as_str()) {
                            out.push_str(t);
                        }
                    }
                }
            }
        }
        if out.is_empty() {
            if let Some(reason) = val
                .pointer("/promptFeedback/blockReason")
                .and_then(|v| v.as_str())
            {
                return Err(GeminiError::Api {
                    status: 400,
                    message: format!("Response blocked by Gemini safety filter ({reason})."),
                });
            }
            if let Some(err_msg) = val.pointer("/error/message").and_then(|v| v.as_str()) {
                return Err(GeminiError::Api {
                    status: val
                        .pointer("/error/code")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(500) as u16,
                    message: err_msg.to_string(),
                });
            }
        }
        Ok(out)
    }

    fn should_retry_status(status: u16) -> bool {
        matches!(status, 429 | 500 | 502 | 503 | 504)
    }

    fn should_retry_transport(err: &reqwest::Error) -> bool {
        err.is_timeout() || err.is_connect() || err.is_request() || err.is_body()
    }

    fn retry_delay(attempt: usize, retry_after_hdr: Option<&str>) -> Duration {
        if let Some(secs) = retry_after_hdr.and_then(|v| v.trim().parse::<u64>().ok()) {
            return Duration::from_secs(secs.clamp(1, 3));
        }
        let exp_ms = 250u64.saturating_mul(1u64 << attempt.min(2));
        let sub_ms = (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_millis() as u64)
            .unwrap_or(0))
            % 120;
        Duration::from_millis((exp_ms + sub_ms).min(1500))
    }

    async fn sleep_cancellable(delay: Duration, cancel_flag: Option<&Arc<AtomicBool>>) -> bool {
        let mut remaining = delay;
        while !remaining.is_zero() {
            if cancel_flag
                .map(|f| f.load(Ordering::SeqCst))
                .unwrap_or(false)
            {
                return false;
            }
            let step = remaining.min(Duration::from_millis(100));
            tokio::time::sleep(step).await;
            remaining = remaining.saturating_sub(step);
        }
        !cancel_flag
            .map(|f| f.load(Ordering::SeqCst))
            .unwrap_or(false)
    }

    /// Call official `:generateContent` with bounded exponential-backoff retries on 429/503 and transient transport resets.
    pub async fn generate_chat(
        &self,
        system_instruction: Option<&str>,
        turns: &[GeminiTurn],
        temperature: f32,
        max_output_tokens: u32,
        cancel_flag: Option<&Arc<AtomicBool>>,
    ) -> Result<String, GeminiError> {
        let api_key = self
            .api_key
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or(GeminiError::NotConfigured)?;

        let url = format!(
            "{}/v1beta/models/{}:generateContent",
            self.base_url, self.model
        );
        let body =
            Self::build_request_body(system_instruction, turns, temperature, max_output_tokens);

        let max_attempts = 3usize;
        for attempt in 0..max_attempts {
            if cancel_flag
                .map(|f| f.load(Ordering::SeqCst))
                .unwrap_or(false)
            {
                return Err(GeminiError::Cancelled);
            }

            let req = self
                .http
                .post(&url)
                .timeout(Duration::from_secs(self.timeout_secs))
                .header("x-goog-api-key", api_key)
                .header("content-type", "application/json")
                .json(&body);

            match req.send().await {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    let retry_after = resp
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .map(|s| s.to_string());
                    let text = resp.text().await.unwrap_or_default();
                    if status >= 200 && status < 300 {
                        let val: Value = serde_json::from_str(&text).map_err(|e| {
                            GeminiError::Parse(format!("Invalid JSON from Gemini API: {e}"))
                        })?;
                        let extracted = Self::extract_text_from_payload(&val)?;
                        if extracted.trim().is_empty() {
                            return Err(GeminiError::Parse(
                                "Gemini returned empty text output.".into(),
                            ));
                        }
                        return Ok(extracted);
                    }
                    let api_msg = serde_json::from_str::<Value>(&text)
                        .ok()
                        .and_then(|v| {
                            v.pointer("/error/message")
                                .and_then(|m| m.as_str())
                                .map(|s| s.to_string())
                        })
                        .unwrap_or_else(|| text.chars().take(240).collect());

                    if Self::should_retry_status(status) && attempt + 1 < max_attempts {
                        let delay = Self::retry_delay(attempt, retry_after.as_deref());
                        tracing::warn!(
                            status,
                            attempt = attempt + 1,
                            max_attempts,
                            wait_ms = delay.as_millis() as u64,
                            "Transient Gemini HTTP error; retrying with exponential backoff"
                        );
                        if !Self::sleep_cancellable(delay, cancel_flag).await {
                            return Err(GeminiError::Cancelled);
                        }
                        continue;
                    }
                    return Err(GeminiError::Api {
                        status,
                        message: api_msg,
                    });
                }
                Err(e) => {
                    if attempt + 1 < max_attempts && Self::should_retry_transport(&e) {
                        let delay = Self::retry_delay(attempt, None);
                        tracing::warn!(
                            attempt = attempt + 1,
                            max_attempts,
                            wait_ms = delay.as_millis() as u64,
                            err = %e,
                            "Transient Gemini transport error; retrying with exponential backoff"
                        );
                        if !Self::sleep_cancellable(delay, cancel_flag).await {
                            return Err(GeminiError::Cancelled);
                        }
                        continue;
                    }
                    return Err(GeminiError::Transport(e.to_string()));
                }
            }
        }

        Err(GeminiError::Transport(
            "Exhausted retries contacting Gemini API.".into(),
        ))
    }

    /// Stream tokens via official `:streamGenerateContent?alt=sse`, retrying before first chunk on 429/503 or reset.
    pub async fn stream_chat(
        &self,
        system_instruction: Option<&str>,
        turns: &[GeminiTurn],
        temperature: f32,
        max_output_tokens: u32,
        chunk_tx: &mpsc::UnboundedSender<String>,
        cancel_flag: Option<&Arc<AtomicBool>>,
    ) -> Result<String, GeminiError> {
        let api_key = self
            .api_key
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or(GeminiError::NotConfigured)?;

        let url = format!(
            "{}/v1beta/models/{}:streamGenerateContent?alt=sse",
            self.base_url, self.model
        );
        let body =
            Self::build_request_body(system_instruction, turns, temperature, max_output_tokens);

        let max_attempts = 3usize;
        for attempt in 0..max_attempts {
            if cancel_flag
                .map(|f| f.load(Ordering::SeqCst))
                .unwrap_or(false)
            {
                return Err(GeminiError::Cancelled);
            }
            let req = self
                .http
                .post(&url)
                .timeout(Duration::from_secs(self.timeout_secs.max(90)))
                .header("x-goog-api-key", api_key)
                .header("content-type", "application/json")
                .json(&body);

            let mut resp = match req.send().await {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    if !(200..300).contains(&status) {
                        let retry_after = resp
                            .headers()
                            .get("retry-after")
                            .and_then(|v| v.to_str().ok())
                            .map(|s| s.to_string());
                        let err_txt = resp.text().await.unwrap_or_default();
                        let api_msg = serde_json::from_str::<Value>(&err_txt)
                            .ok()
                            .and_then(|v| {
                                v.pointer("/error/message")
                                    .and_then(|m| m.as_str())
                                    .map(|s| s.to_string())
                            })
                            .unwrap_or_else(|| err_txt.chars().take(240).collect());

                        if Self::should_retry_status(status) && attempt + 1 < max_attempts {
                            let delay = Self::retry_delay(attempt, retry_after.as_deref());
                            tracing::warn!(
                                status,
                                attempt = attempt + 1,
                                max_attempts,
                                wait_ms = delay.as_millis() as u64,
                                "Transient Gemini SSE error; retrying with exponential backoff"
                            );
                            if !Self::sleep_cancellable(delay, cancel_flag).await {
                                return Err(GeminiError::Cancelled);
                            }
                            continue;
                        }
                        return Err(GeminiError::Api {
                            status,
                            message: api_msg,
                        });
                    }
                    resp
                }
                Err(e) => {
                    if attempt + 1 < max_attempts && Self::should_retry_transport(&e) {
                        let delay = Self::retry_delay(attempt, None);
                        if !Self::sleep_cancellable(delay, cancel_flag).await {
                            return Err(GeminiError::Cancelled);
                        }
                        continue;
                    }
                    return Err(GeminiError::Transport(e.to_string()));
                }
            };

            let mut full_text = String::new();
            let mut sse_buf = String::new();
            let mut stream_err: Option<reqwest::Error> = None;

            loop {
                match resp.chunk().await {
                    Ok(Some(bytes)) => {
                        if cancel_flag
                            .map(|f| f.load(Ordering::SeqCst))
                            .unwrap_or(false)
                        {
                            return Err(GeminiError::Cancelled);
                        }
                        sse_buf.push_str(&String::from_utf8_lossy(&bytes));
                        let normalized = sse_buf.replace("\r\n", "\n");
                        let mut parts: Vec<&str> = normalized.split("\n\n").collect();
                        let remainder = parts.pop().unwrap_or("").to_string();

                        for frame in parts {
                            let mut data_lines = Vec::new();
                            for line in frame.lines() {
                                if let Some(rest) = line.strip_prefix("data:") {
                                    data_lines.push(rest.trim());
                                }
                            }
                            if data_lines.is_empty() {
                                continue;
                            }
                            let raw_json = data_lines.join("\n");
                            if raw_json == "[DONE]" {
                                continue;
                            }
                            if let Ok(val) = serde_json::from_str::<Value>(&raw_json) {
                                if let Ok(chunk_text) = Self::extract_text_from_payload(&val) {
                                    if !chunk_text.is_empty() {
                                        let delta = if chunk_text.starts_with(&full_text)
                                            && !full_text.is_empty()
                                        {
                                            chunk_text[full_text.len()..].to_string()
                                        } else {
                                            chunk_text
                                        };
                                        if !delta.is_empty() {
                                            full_text.push_str(&delta);
                                            let _ = chunk_tx.send(delta);
                                        }
                                    }
                                }
                            }
                        }
                        sse_buf = remainder;
                    }
                    Ok(None) => break,
                    Err(e) => {
                        stream_err = Some(e);
                        break;
                    }
                }
            }

            if let Some(e) = stream_err {
                if full_text.is_empty() && attempt + 1 < max_attempts {
                    let delay = Self::retry_delay(attempt, None);
                    if !Self::sleep_cancellable(delay, cancel_flag).await {
                        return Err(GeminiError::Cancelled);
                    }
                    continue;
                }
                return Err(GeminiError::Transport(e.to_string()));
            }

            // Flush any final SSE frame without trailing double newline
            for line in sse_buf.lines() {
                if let Some(rest) = line.strip_prefix("data:") {
                    let raw_json = rest.trim();
                    if raw_json != "[DONE]" {
                        if let Ok(val) = serde_json::from_str::<Value>(raw_json) {
                            if let Ok(chunk_text) = Self::extract_text_from_payload(&val) {
                                let delta = if chunk_text.starts_with(&full_text)
                                    && !full_text.is_empty()
                                {
                                    chunk_text[full_text.len()..].to_string()
                                } else {
                                    chunk_text
                                };
                                if !delta.is_empty() {
                                    full_text.push_str(&delta);
                                    let _ = chunk_tx.send(delta);
                                }
                            }
                        }
                    }
                }
            }

            if !full_text.trim().is_empty() {
                return Ok(full_text);
            }
            if attempt + 1 < max_attempts {
                let delay = Self::retry_delay(attempt, None);
                if !Self::sleep_cancellable(delay, cancel_flag).await {
                    return Err(GeminiError::Cancelled);
                }
                continue;
            }
            return Err(GeminiError::Parse(
                "Gemini SSE stream yielded empty output.".into(),
            ));
        }

        Err(GeminiError::Transport(
            "Exhausted retries contacting Gemini stream API.".into(),
        ))
    }

    /// Perform structured open-world botanical identification when BioCLIP detects an out-of-catalog
    /// or ambiguous plant/multi-plant image. Uses the original uploaded image bytes.
    pub async fn identify_open_world_plants(
        &self,
        image_bytes: &[u8],
        mime_hint: Option<&str>,
        user_question: Option<&str>,
        bioclip_broad_hint: Option<&str>,
        cancel_flag: Option<&Arc<AtomicBool>>,
    ) -> Result<OpenWorldVisionResult, GeminiError> {
        let sys = "You are an expert systematic botanist performing open-world plant visual identification. \
Examine ALL distinguishable plants in the image (flowers, trees, shrubs, herbs, grasses, cacti, succulents, ferns, vines, aquatic plants, etc.). \
Respond with STRICT valid JSON matching this schema and no markdown prose:\n\
{\"contains_plant\": true/false, \"plants\": [{\"common_name\": \"string\", \"scientific_name\": \"Genus species or Genus sp. or empty\", \"genus\": \"string\", \"family\": \"string\", \"growth_form\": \"flower|tree|shrub|herb|grass|cactus|succulent|fern|vine|other\", \"taxonomic_certainty\": \"species|genus|family|broad_group|uncertain\", \"confidence\": 0.0-1.0, \"region_hint\": \"Left|Center|Right|Upper|Lower|Full frame\", \"visible_features\": [\"...\"], \"uncertainty_note\": \"...\"}], \"overall_note\": \"string\"}.\n\
Rules: \
1) Do NOT invent a specific species name if visual features only support genus, family, or broad growth form — set scientific_name to genus or empty and state uncertainty clearly in taxonomic_certainty/uncertainty_note. \
2) If multiple distinct plants are visible, list each separately without duplicates. \
3) If the image contains NO plant, set contains_plant=false and plants=[].";

        let prompt = format!(
            "Identify every visible botanical specimen in this photo.{}{}",
            bioclip_broad_hint
                .map(|b| format!(" Local BioCLIP broad morphology hint: {b}."))
                .unwrap_or_default(),
            user_question
                .map(|q| format!(" User note: {q}"))
                .unwrap_or_default()
        );

        let img_part = prepare_image_part_for_gemini(image_bytes, mime_hint);
        let turns = vec![GeminiTurn {
            role: "user".into(),
            text: prompt,
            images: vec![img_part],
        }];

        let raw = self
            .generate_chat(Some(sys), &turns, 0.15, 1024, cancel_flag)
            .await?;
        parse_open_world_json(&raw)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OpenWorldPlantCandidate {
    #[serde(default)]
    pub common_name: String,
    #[serde(default)]
    pub scientific_name: String,
    #[serde(default)]
    pub genus: String,
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub growth_form: String,
    #[serde(default)]
    pub taxonomic_certainty: String,
    #[serde(default)]
    pub confidence: f32,
    #[serde(default)]
    pub region_hint: String,
    #[serde(default)]
    pub visible_features: Vec<String>,
    #[serde(default)]
    pub uncertainty_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OpenWorldVisionResult {
    #[serde(default)]
    pub contains_plant: bool,
    #[serde(default)]
    pub plants: Vec<OpenWorldPlantCandidate>,
    #[serde(default)]
    pub overall_note: String,
}

fn parse_open_world_json(raw: &str) -> Result<OpenWorldVisionResult, GeminiError> {
    let trimmed = raw.trim();
    let cleaned = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .map(|s| s.trim())
        .and_then(|s| s.strip_suffix("```").or(Some(s)))
        .unwrap_or(trimmed)
        .trim();

    if let Ok(parsed) = serde_json::from_str::<OpenWorldVisionResult>(cleaned) {
        return Ok(parsed);
    }
    if let (Some(start), Some(end)) = (cleaned.find('{'), cleaned.rfind('}')) {
        if start < end {
            if let Ok(parsed) = serde_json::from_str::<OpenWorldVisionResult>(&cleaned[start..=end])
            {
                return Ok(parsed);
            }
        }
    }
    Err(GeminiError::Parse(format!(
        "Could not parse open-world botanical JSON from Gemini output: {}",
        trimmed.chars().take(180).collect::<String>()
    )))
}
