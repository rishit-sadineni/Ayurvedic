//! Serde request and response schemas matching frontend/index.html contracts.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::presentation::ResponsePresentation;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub backend: String,
    pub service: String,
    pub models_ready: Value,
    pub datasets_ready: Value,
    pub llm_status: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatJsonRequest {
    pub message: String,
    pub conversation_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceLink {
    pub title: String,
    pub url: Option<String>,
    pub source: Option<String>,
    pub snippet: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerImageAnalysisResult {
    pub image_index: usize,
    pub filename: String,
    pub detected_domain: String,
    pub model_used: String,
    pub confidence: Option<f32>,
    pub is_uncertain: bool,
    pub is_unsupported: bool,
    pub label: Option<String>,
    pub common_name: Option<String>,
    pub clinical_group: Option<String>,
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plant_identification: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skin_analysis: Option<Value>,
    #[serde(default)]
    pub quality_warnings: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limitations: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatAnalysisResponse {
    pub request_id: String,
    pub artifact_id: String,
    pub conversation_id: String,
    pub created_at: String,
    pub routing_mode: String,
    pub answer: String,
    #[serde(default)]
    pub image_analyses: Vec<PerImageAnalysisResult>,
    pub plant_identification: Option<Value>,
    pub symptom_analysis: Option<Value>,
    pub knowledge_mapping: Option<Value>,
    pub sources: Vec<SourceLink>,
    pub safety_notices: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presentation: Option<ResponsePresentation>,
    pub llm_provider: String,
    pub llm_configured: bool,
    pub execution_mode: String,
    pub execution_flow: Vec<String>,
    pub execution_trace: Value,
    pub agents: Value,
}
