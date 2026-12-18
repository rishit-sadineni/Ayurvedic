//! Serde request and response schemas matching frontend/index.html contracts.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub backend: String,
    pub service: String,
    pub models_ready: Value,
    pub datasets_ready: Value,
    pub llm_status: Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lan_urls: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatJsonRequest {
    pub message: String,
    pub conversation_id: Option<String>,
    #[serde(default)]
    pub use_web_search: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceLink {
    pub title: String,
    pub url: Option<String>,
    pub source: Option<String>,
    pub snippet: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatAnalysisResponse {
    pub request_id: String,
    pub artifact_id: String,
    pub conversation_id: String,
    pub created_at: String,
    pub routing_mode: String,
    pub answer: String,
    pub plant_identification: Option<Value>,
    pub symptom_analysis: Option<Value>,
    pub knowledge_mapping: Option<Value>,
    pub sources: Vec<SourceLink>,
    pub safety_notices: Vec<String>,
    pub llm_provider: String,
    pub llm_configured: bool,
    pub execution_mode: String,
    pub execution_flow: Vec<String>,
    pub execution_trace: Value,
    pub agents: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchRequest {
    pub url: Option<String>,
    pub query: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchResponse {
    pub request_id: String,
    pub verified: bool,
    pub verification_label: String,
    pub privacy_notice: String,
    pub retrieved_at: String,
    pub query: Option<String>,
    pub requested_url: Option<String>,
    pub summary: Option<String>,
    pub search_result: Option<Value>,
    pub page_extraction: Option<Value>,
    pub sources: Vec<SourceLink>,
    pub errors: Vec<String>,
}
