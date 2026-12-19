//! Intelligent Rust orchestrator connecting A1-A6, ONNX models, Deterministic QA, WebTools, and SQLite.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use chrono::Utc;
use regex::Regex;
use serde::Serialize;
use serde_json::{json, Value};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::agents::a1::{precheck_uploaded_image, run_a1};
use crate::agents::a2::run_a2_with_context;
use crate::agents::a3::run_a3;
use crate::agents::a4::{run_a4, A4Result};
use crate::agents::a5::{run_a5, A5Result};
use crate::agents::a6::{run_a6, A6Output};
use crate::api::schemas::{ChatAnalysisResponse, ResearchResponse, SourceLink};
use crate::config::AppConfig;
use crate::context::{
    classify_plant_question_focus, resolve_conversation_references, FollowUpFocus, ResolvedContext,
};
use crate::db::{ChatMessage, Database, SessionAnalysisContext, UploadedImageRef};
use crate::knowledge::{tokenize_text, KnowledgeBase};
use crate::llm::gemini::{
    infer_image_mime, GeminiClient, GeminiError, GeminiImagePart, GeminiTurn,
};
use crate::logging::ExecutionTracker;
use crate::models::bioclip::BioClipEngine;
use crate::models::skin::SkinEngine;
use crate::multi_plant::DetectedPlantRegion;
use crate::ood_local::{route_uploaded_image_domain, AutoImageRoutingDecision, AutoImageTarget};
use crate::rag::{
    format_hybrid_rag_for_prompt, rag_metadata_json, retrieve_hybrid_botanical_rag, HybridRagResult,
};
use crate::tools::{PageExtractionOutput, SearchResultItem, WebTools};

#[derive(Debug, thiserror::Error)]
pub enum OrchestratorError {
    #[error("{0}")]
    Validation(String),
    #[error("{0}")]
    PayloadTooLarge(String),
    #[error("{0}")]
    ModelUnavailable(String),
    #[error("{0}")]
    Cancelled(String),
    #[error("{0}")]
    Internal(String),
}

/// Real-time execution progress event emitted over Server-Sent Events (`/api/v1/chat/stream`).
#[derive(Debug, Clone, Serialize)]
pub struct StreamProgressEvent {
    pub event: String,
    pub request_id: String,
    pub stage: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

fn emit_stream_event(
    tx: Option<&mpsc::UnboundedSender<StreamProgressEvent>>,
    event: &str,
    request_id: &str,
    stage: &str,
    message: &str,
    data: Option<Value>,
) {
    if let Some(sender) = tx {
        let _ = sender.send(StreamProgressEvent {
            event: event.into(),
            request_id: request_id.into(),
            stage: stage.into(),
            message: message.into(),
            data,
        });
    }
}

fn is_cancelled(flag: Option<&Arc<AtomicBool>>) -> bool {
    flag.map(|f| f.load(Ordering::SeqCst)).unwrap_or(false)
}

#[derive(Clone)]
pub struct Orchestrator {
    pub config: AppConfig,
    pub db: Database,
    pub kb: Arc<KnowledgeBase>,
    pub skin_engine: Option<Arc<SkinEngine>>,
    pub bioclip_engine: Option<Arc<BioClipEngine>>,
    pub gemini_client: GeminiClient,
    pub web_tools: WebTools,
    pub active_runs: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
}

impl Orchestrator {
    pub fn new(
        config: AppConfig,
        db: Database,
        kb: Arc<KnowledgeBase>,
        skin_engine: Option<Arc<SkinEngine>>,
        bioclip_engine: Option<Arc<BioClipEngine>>,
    ) -> Self {
        let gemini_client = GeminiClient::from_config(&config);
        Self {
            config,
            db,
            kb,
            skin_engine,
            bioclip_engine,
            gemini_client,
            web_tools: WebTools::new(),
            active_runs: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn register_execution(&self, request_key: &str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut map) = self.active_runs.lock() {
            map.insert(request_key.to_string(), flag.clone());
        }
        flag
    }

    pub fn finish_execution(&self, request_key: &str) {
        if let Ok(mut map) = self.active_runs.lock() {
            map.remove(request_key);
        }
    }

    pub fn cancel_execution(&self, request_key: &str) -> bool {
        if let Ok(map) = self.active_runs.lock() {
            if let Some(flag) = map.get(request_key) {
                flag.store(true, Ordering::SeqCst);
                return true;
            }
        }
        false
    }

    pub fn active_execution_count(&self) -> usize {
        self.active_runs.lock().map(|m| m.len()).unwrap_or(0)
    }

    async fn persist_turn_with_cards(
        &self,
        cid: &str,
        user_text: &str,
        a1_out: &crate::agents::a1::A1Output,
        resp: &ChatAnalysisResponse,
    ) {
        let mut atts = Vec::new();
        if let Some(ref pm) = a1_out.plant_image {
            atts.push(json!({"kind": "Leaf", "name": pm.filename}));
        }
        if let Some(ref sm) = a1_out.skin_image {
            atts.push(json!({"kind": "Skin", "name": sm.filename}));
        }
        let user_meta = if atts.is_empty() {
            None
        } else {
            Some(json!({ "attachments": atts }))
        };
        let _ = self
            .db
            .append_turn_with_metadata(cid, "user", user_text, user_meta.as_ref())
            .await;

        let assistant_meta = json!({
            "artifact_id": resp.artifact_id,
            "routing_mode": resp.routing_mode,
            "plant_identification": resp.plant_identification,
            "symptom_analysis": resp.symptom_analysis,
            "knowledge_mapping": resp.knowledge_mapping,
            "sources": resp.sources,
            "safety_notices": resp.safety_notices,
        });
        let _ = self
            .db
            .append_turn_with_metadata(cid, "assistant", &resp.answer, Some(&assistant_meta))
            .await;
    }

    pub async fn run_analysis(
        &self,
        plant_bytes: Option<Vec<u8>>,
        plant_filename: Option<String>,
        plant_content_type: Option<String>,
        skin_bytes: Option<Vec<u8>>,
        skin_filename: Option<String>,
        skin_content_type: Option<String>,
        text: Option<String>,
        use_web_search: bool,
        conversation_id: Option<String>,
    ) -> Result<ChatAnalysisResponse, OrchestratorError> {
        self.run_analysis_with_context(
            plant_bytes,
            plant_filename,
            plant_content_type,
            skin_bytes,
            skin_filename,
            skin_content_type,
            text,
            None,
            use_web_search,
            conversation_id,
        )
        .await
    }

    pub async fn run_analysis_with_context(
        &self,
        plant_bytes: Option<Vec<u8>>,
        plant_filename: Option<String>,
        plant_content_type: Option<String>,
        skin_bytes: Option<Vec<u8>>,
        skin_filename: Option<String>,
        skin_content_type: Option<String>,
        text: Option<String>,
        context_json: Option<Value>,
        use_web_search: bool,
        conversation_id: Option<String>,
    ) -> Result<ChatAnalysisResponse, OrchestratorError> {
        self.run_analysis_streamable(
            plant_bytes,
            plant_filename,
            plant_content_type,
            skin_bytes,
            skin_filename,
            skin_content_type,
            text,
            context_json,
            use_web_search,
            conversation_id,
            None,
            None,
            None,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn run_analysis_streamable(
        &self,
        plant_bytes: Option<Vec<u8>>,
        plant_filename: Option<String>,
        plant_content_type: Option<String>,
        skin_bytes: Option<Vec<u8>>,
        skin_filename: Option<String>,
        skin_content_type: Option<String>,
        text: Option<String>,
        context_json: Option<Value>,
        use_web_search: bool,
        conversation_id: Option<String>,
        client_request_id: Option<String>,
        cancel_flag: Option<Arc<AtomicBool>>,
        progress_tx: Option<mpsc::UnboundedSender<StreamProgressEvent>>,
    ) -> Result<ChatAnalysisResponse, OrchestratorError> {
        self.run_analysis_universal(
            None,
            None,
            None,
            plant_bytes,
            plant_filename,
            plant_content_type,
            skin_bytes,
            skin_filename,
            skin_content_type,
            text,
            context_json,
            use_web_search,
            conversation_id,
            client_request_id,
            cancel_flag,
            progress_tx,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn run_analysis_universal(
        &self,
        generic_bytes: Option<Vec<u8>>,
        generic_filename: Option<String>,
        generic_content_type: Option<String>,
        mut plant_bytes: Option<Vec<u8>>,
        mut plant_filename: Option<String>,
        mut plant_content_type: Option<String>,
        mut skin_bytes: Option<Vec<u8>>,
        mut skin_filename: Option<String>,
        mut skin_content_type: Option<String>,
        text: Option<String>,
        context_json: Option<Value>,
        use_web_search: bool,
        conversation_id: Option<String>,
        client_request_id: Option<String>,
        cancel_flag: Option<Arc<AtomicBool>>,
        progress_tx: Option<mpsc::UnboundedSender<StreamProgressEvent>>,
    ) -> Result<ChatAnalysisResponse, OrchestratorError> {
        let mut tracker = ExecutionTracker::new("pending_a1_routing", &self.config.logs_dir);
        let stream_req_id = client_request_id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| tracker.request_id.clone());

        if is_cancelled(cancel_flag.as_ref()) {
            tracker.finish(
                "CANCELLED",
                "REAL_AGENT",
                "Request cancelled before start",
                None,
            );
            return Err(OrchestratorError::Cancelled(
                "Analysis request cancelled.".into(),
            ));
        }

        emit_stream_event(
            progress_tx.as_ref(),
            "started",
            &stream_req_id,
            "A1",
            "Validating inputs and preparing session...",
            None,
        );

        let cid = self
            .db
            .ensure_session(conversation_id.as_deref())
            .await
            .map_err(|e| OrchestratorError::Internal(format!("SQLite session error: {e}")))?;

        // Automatic domain detection when a single untyped `"image"` field is uploaded
        let mut auto_image_routing: Option<AutoImageRoutingDecision> = None;
        if plant_bytes.is_none() && skin_bytes.is_none() {
            if let Some(g_bytes) = generic_bytes {
                let (pre_meta, _) = precheck_uploaded_image(
                    &g_bytes,
                    generic_filename.as_deref(),
                    generic_content_type.as_deref(),
                )
                .map_err(|(msg, is_big)| {
                    tracker.finish("FAILED", "REAL_AGENT", &msg, Some(&msg));
                    if is_big {
                        OrchestratorError::PayloadTooLarge(msg)
                    } else {
                        OrchestratorError::Validation(msg)
                    }
                })?;

                emit_stream_event(
                    progress_tx.as_ref(),
                    "stage",
                    &stream_req_id,
                    "DomainRouter",
                    "Detecting image domain (Plant vs Human skin vs Other)...",
                    None,
                );
                let bio = self.bioclip_engine.clone().ok_or_else(|| {
                    let msg = "Image domain router (BioCLIP 2.5 ONNX) is not loaded.".to_string();
                    tracker.record_agent_stage(
                        "DomainRouter",
                        "FAILED",
                        "REAL_MODEL",
                        &msg,
                        Some(&msg),
                    );
                    tracker.finish("FAILED", "REAL_MODEL", &msg, Some(&msg));
                    OrchestratorError::ModelUnavailable(msg)
                })?;
                let bytes_for_dom = g_bytes.clone();
                let obs =
                    tokio::task::spawn_blocking(move || bio.observe_domain_bytes(&bytes_for_dom))
                        .await
                        .map_err(|e| OrchestratorError::Internal(e.to_string()))?
                        .map_err(|e| {
                            OrchestratorError::Validation(format!(
                                "Unable to analyze image domain: {e}"
                            ))
                        })?;

                let decision = route_uploaded_image_domain(&obs);
                tracker.record_agent_stage(
                    "DomainRouter",
                    "COMPLETED",
                    "REAL_MODEL",
                    &decision.user_message,
                    None,
                );

                match decision.target {
                    AutoImageTarget::Plant => {
                        auto_image_routing = Some(decision);
                        plant_bytes = Some(g_bytes);
                        plant_filename = generic_filename;
                        plant_content_type = generic_content_type;
                    }
                    AutoImageTarget::HumanSkin => {
                        auto_image_routing = Some(decision);
                        skin_bytes = Some(g_bytes);
                        skin_filename = generic_filename;
                        skin_content_type = generic_content_type;
                    }
                    AutoImageTarget::UnsupportedOther | AutoImageTarget::UnclearOrAmbiguous => {
                        let a1_rejected = run_a1(
                            None,
                            None,
                            None,
                            None,
                            None,
                            None,
                            Some(
                                text.as_deref()
                                    .filter(|t| !t.trim().is_empty())
                                    .unwrap_or("Uploaded image"),
                            ),
                            Some(&mut tracker),
                        );
                        let mut full_msg = decision.user_message.clone();
                        if !pre_meta.quality_warnings.is_empty() {
                            full_msg.push_str(&format!(
                                "\n\nTechnical quality notes: {}",
                                pre_meta.quality_warnings.join(" ")
                            ));
                        }
                        let mut safety = vec![
                            "Automated image domain checks refused to force a plant or skin classification on an unclear or unrelated photo.".into(),
                        ];
                        if decision.target == AutoImageTarget::UnsupportedOther {
                            safety.push(
                                "Upload a clear botanical leaf/flower/plant specimen or an affected human skin photograph for specialist screening.".into(),
                            );
                        }
                        tracker.finish(
                            "COMPLETED",
                            "REAL_MODEL",
                            "Rejected unsupported or ambiguous uploaded image safely",
                            None,
                        );
                        let artifact_id =
                            format!("run_{}", &Uuid::new_v4().simple().to_string()[..12]);
                        let flow = vec!["A1".into(), "DomainRouter".into(), "A3".into()];
                        let ds_status = if decision.target == AutoImageTarget::UnsupportedOther {
                            "non_plant_non_skin_domain"
                        } else {
                            "unclear_or_ambiguous_domain"
                        };
                        let resp = ChatAnalysisResponse {
                            request_id: tracker.request_id.clone(),
                            artifact_id: artifact_id.clone(),
                            conversation_id: cid.clone(),
                            created_at: Utc::now().to_rfc3339(),
                            routing_mode: "unsupported_or_unclear_image".into(),
                            answer: full_msg,
                            plant_identification: Some(json!({
                                "agent": "A5_PlantIdentification",
                                "is_unsupported_image": true,
                                "is_uncertain": true,
                                "uncertainty_note": decision.user_message,
                                "ood_assessment": {
                                    "image_domain": decision.domain_label,
                                    "identification_result": decision.domain_label,
                                    "identification_method": "Automatic BioCLIP zero-shot domain router (local ONNX)",
                                    "dataset_status": ds_status,
                                    "visible_characteristics": decision.visible_characteristics,
                                    "limitations": "Image rejected safely by domain router before running BioCLIP 391-species or DenseNet201 12-class heads.",
                                }
                            })),
                            symptom_analysis: None,
                            knowledge_mapping: None,
                            sources: Vec::new(),
                            safety_notices: safety,
                            llm_provider: "domain_router_guard".into(),
                            llm_configured: self.gemini_client.is_configured(),
                            execution_mode: "REAL_MODEL".into(),
                            execution_flow: flow,
                            execution_trace: tracker.to_value(),
                            agents: json!({
                                "a1_input_processing": a1_rejected,
                                "image_precheck": pre_meta,
                                "image_domain_router": decision,
                            }),
                        };
                        let user_desc = text
                            .as_deref()
                            .filter(|s| !s.trim().is_empty())
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| format!("Uploaded image ({})", pre_meta.filename));
                        self.persist_turn_with_cards(&cid, &user_desc, &a1_rejected, &resp)
                            .await;
                        self.save_artifact(&artifact_id, &resp);
                        return Ok(resp);
                    }
                }
            }
        }

        let a1_out = run_a1(
            plant_bytes.as_deref(),
            plant_filename.as_deref(),
            plant_content_type.as_deref(),
            skin_bytes.as_deref(),
            skin_filename.as_deref(),
            skin_content_type.as_deref(),
            text.as_deref(),
            Some(&mut tracker),
        );

        if !a1_out.valid {
            let err_msg = a1_out.validation_errors.join("; ");
            tracker.finish("FAILED", "REAL_AGENT", &err_msg, Some(&err_msg));
            if a1_out.has_oversized_input {
                return Err(OrchestratorError::PayloadTooLarge(err_msg));
            }
            return Err(OrchestratorError::Validation(err_msg));
        }

        if is_cancelled(cancel_flag.as_ref()) {
            tracker.finish(
                "CANCELLED",
                "REAL_AGENT",
                "Cancelled after input validation",
                None,
            );
            return Err(OrchestratorError::Cancelled(
                "Analysis request cancelled.".into(),
            ));
        }

        let history = self.db.get_messages(&cid).await.unwrap_or_default();
        let last_ctx = self
            .db
            .get_last_analysis_context(&cid)
            .await
            .unwrap_or(None);
        let raw_text = a1_out.symptoms_text.clone().unwrap_or_default();
        let explicit_named_plants = if raw_text.is_empty() {
            Vec::new()
        } else {
            find_explicit_species(&raw_text, &self.kb)
        };
        let resolved = resolve_conversation_references(
            &raw_text,
            &history,
            last_ctx.as_ref(),
            &explicit_named_plants,
            a1_out.plant_image.is_some(),
            a1_out.skin_image.is_some(),
        );
        if resolved.is_followup {
            tracker.record_agent_stage(
                "ContextResolver",
                "COMPLETED",
                "REAL_AGENT",
                &format!(
                    "Resolved reference to '{}' ({}) [focus={:?}] | expanded='{}'",
                    resolved.resolved_entity.as_deref().unwrap_or("none"),
                    resolved
                        .resolved_entity_kind
                        .as_deref()
                        .unwrap_or("unknown"),
                    resolved.focus,
                    resolved.expanded_query,
                ),
                None,
            );
        }
        let effective_routing = resolved
            .override_routing_mode
            .clone()
            .unwrap_or_else(|| a1_out.routing_mode.clone());

        // 1. General Questions -> A1 -> Google Gemini (ChatGPT-style generative AI, optional web search) -> User
        if effective_routing == "general_chat" {
            if !self.gemini_client.is_configured() {
                let err_msg = "Google Gemini API key (GEMINI_API_KEY) is not configured. Set GEMINI_API_KEY in .env (see .env.example) or as an environment variable and restart the backend to enable ChatGPT-style generative AI answers.".to_string();
                tracker.record_agent_stage(
                    "Gemini",
                    "FAILED",
                    "CONFIGURATION_ERROR",
                    &err_msg,
                    Some(&err_msg),
                );
                tracker.finish("FAILED", "CONFIGURATION_ERROR", &err_msg, Some(&err_msg));
                return Err(OrchestratorError::ModelUnavailable(err_msg));
            }

            let user_q = raw_text.clone();
            let mut sources = Vec::new();
            let mut flow = vec!["A1".to_string()];
            let mut web_context_lines = Vec::new();

            if use_web_search || a1_out.needs_web_search {
                emit_stream_event(
                    progress_tx.as_ref(),
                    "stage",
                    &stream_req_id,
                    "WebSearch",
                    "Searching public web sources...",
                    None,
                );
                let search_q = if resolved.is_followup
                    && resolved.resolved_entity_kind.as_deref() == Some("general_topic")
                {
                    format!(
                        "{} {}",
                        resolved.resolved_entity.as_deref().unwrap_or(""),
                        user_q
                    )
                    .trim()
                    .to_string()
                } else {
                    user_q.clone()
                };
                tracker.record_agent_stage(
                    "WebSearch",
                    "STARTED",
                    "REAL_AGENT",
                    "Searching public web",
                    None,
                );
                match self.web_tools.search(&search_q, 4).await {
                    Ok(sr) => {
                        for item in sr.results.iter().take(3) {
                            let snip = summarize_concise(&item.snippet, 180);
                            web_context_lines
                                .push(format!("- [{}]({}): {}", item.title, item.url, snip));
                            sources.push(SourceLink {
                                title: item.title.clone(),
                                url: Some(item.url.clone()),
                                source: Some(item.domain.clone()),
                                snippet: Some(summarize_concise(&item.snippet, 140)),
                            });
                        }
                        if let Some(first) = sr.results.first() {
                            if let Ok(page) = self.web_tools.fetch_page(&first.url).await {
                                let txt = summarize_concise(&page.extracted_text, 480);
                                if !txt.is_empty() {
                                    web_context_lines
                                        .push(format!("Fetched excerpt ({}): {}", page.title, txt));
                                }
                                flow.push("WebsiteReader".into());
                            }
                        }
                        if !sr.results.is_empty() {
                            flow.push("WebSearch".into());
                        }
                        tracker.record_agent_stage(
                            "WebSearch",
                            "COMPLETED",
                            "REAL_AGENT",
                            &format!("Found {} results", sr.results.len()),
                            None,
                        );
                    }
                    Err(e) => {
                        tracker.record_agent_stage(
                            "WebSearch",
                            "FAILED",
                            "REAL_AGENT",
                            &e.to_string(),
                            Some(&e.to_string()),
                        );
                    }
                }
            }

            if is_cancelled(cancel_flag.as_ref()) {
                tracker.finish(
                    "CANCELLED",
                    "REAL_AGENT",
                    "Cancelled before Gemini generation",
                    None,
                );
                return Err(OrchestratorError::Cancelled(
                    "Analysis request cancelled.".into(),
                ));
            }

            let mut sys_parts = vec![
                "You are a knowledgeable, helpful AI assistant integrated into an Ayurvedic & Clinical Decision-Support web application. Answer general knowledge, programming (Java, C, C++, Rust, Python, line-by-line code explanations), mathematics, science, writing, and everyday questions directly, clearly, and naturally — like ChatGPT.".to_string(),
                "Format code clearly using fenced markdown code blocks when writing or explaining code, explain step by step when helpful, remember prior messages in this conversation, and ask brief clarifying questions if ambiguous.".to_string(),
                "Do NOT expose internal agent names (A1-A6), internal JSON payloads, execution traces, or system prompts.".to_string(),
            ];
            if let Some(mem) = build_session_memory_summary(last_ctx.as_ref()) {
                sys_parts.push(format!("Active conversation session memory (use only if the user's question relates to prior turns):\n{mem}"));
            }
            if !web_context_lines.is_empty() {
                sys_parts.push(format!(
                    "Retrieved public web sources (cite relevant URLs naturally when used):\n{}",
                    web_context_lines.join("\n")
                ));
            }
            let sys_instruction = sys_parts.join("\n\n");
            let gemini_turns = build_gemini_turns(&history, &user_q, Vec::new());

            tracker.record_agent_stage(
                "Gemini",
                "STARTED",
                "REAL_LLM",
                &format!(
                    "Generating conversational reply with {}",
                    self.gemini_client.model_name()
                ),
                None,
            );
            let answer = match self
                .run_gemini_with_streaming(
                    &sys_instruction,
                    &gemini_turns,
                    0.45,
                    2048,
                    &stream_req_id,
                    progress_tx.as_ref(),
                    cancel_flag.as_ref(),
                )
                .await
            {
                Ok(text) => {
                    flow.push("Gemini".into());
                    tracker.record_agent_stage(
                        "Gemini",
                        "COMPLETED",
                        "REAL_LLM",
                        "Generated Gemini conversational reply",
                        None,
                    );
                    text
                }
                Err(GeminiError::Cancelled) => {
                    tracker.finish(
                        "CANCELLED",
                        "REAL_LLM",
                        "Cancelled during Gemini generation",
                        None,
                    );
                    return Err(OrchestratorError::Cancelled(
                        "Analysis request cancelled.".into(),
                    ));
                }
                Err(err) => {
                    let msg = err.to_string();
                    tracker.record_agent_stage("Gemini", "FAILED", "REAL_LLM", &msg, Some(&msg));
                    tracker.finish("FAILED", "REAL_LLM", &msg, Some(&msg));
                    return Err(OrchestratorError::ModelUnavailable(msg));
                }
            };

            let mut next_ctx = last_ctx.clone().unwrap_or_default();
            next_ctx.routing_mode = Some("general_chat".into());
            next_ctx.previous_intent = Some("general_chat".into());
            if !user_q.is_empty() && !resolved.is_followup {
                next_ctx.last_general_topic = Some(summarize_concise(&user_q, 120));
            }
            next_ctx.last_assistant_answer = Some(answer.clone());
            if !sources.is_empty() {
                next_ctx.last_sources = sources.iter().filter_map(|s| s.url.clone()).collect();
            }
            let _ = self.db.set_last_analysis_context(&cid, &next_ctx).await;

            tracker.finish(
                "COMPLETED",
                "REAL_LLM",
                "Completed Gemini general_chat",
                None,
            );
            let artifact_id = format!("chat_{}", &Uuid::new_v4().simple().to_string()[..12]);
            let resp = ChatAnalysisResponse {
                request_id: tracker.request_id.clone(),
                artifact_id: artifact_id.clone(),
                conversation_id: cid.clone(),
                created_at: Utc::now().to_rfc3339(),
                routing_mode: "general_chat".into(),
                answer,
                plant_identification: None,
                symptom_analysis: None,
                knowledge_mapping: None,
                sources,
                safety_notices: Vec::new(),
                llm_provider: format!("google_gemini ({})", self.gemini_client.model_name()),
                llm_configured: true,
                execution_mode: "REAL_LLM".into(),
                execution_flow: flow,
                execution_trace: tracker.to_value(),
                agents: json!({"a1_input_processing": a1_out}),
            };
            self.persist_turn_with_cards(&cid, &user_q, &a1_out, &resp)
                .await;
            self.save_artifact(&artifact_id, &resp);
            return Ok(resp);
        }

        // 2. External Research (Public URL or explicit web research)
        if effective_routing == "external_research" {
            emit_stream_event(
                progress_tx.as_ref(),
                "stage",
                &stream_req_id,
                "WebSearch",
                "Retrieving public web sources...",
                None,
            );
            let user_q = a1_out.symptoms_text.clone().unwrap_or_default();
            let (search_items, fetched_pages, sources, errors) = self
                .collect_external_context(
                    &a1_out.detected_urls,
                    if a1_out.detected_urls.is_empty() {
                        Some(user_q.as_str())
                    } else {
                        None
                    },
                    &mut tracker,
                    true,
                )
                .await;
            if is_cancelled(cancel_flag.as_ref()) {
                tracker.finish(
                    "CANCELLED",
                    "REAL_AGENT",
                    "Cancelled during external_research",
                    None,
                );
                return Err(OrchestratorError::Cancelled(
                    "Analysis request cancelled.".into(),
                ));
            }
            let fallback_ext = if let Some(p0) = fetched_pages.first() {
                format!(
                    "{}\n{}",
                    p0.title,
                    summarize_concise(&p0.extracted_text, 480)
                )
            } else if let Some(s0) = search_items.first() {
                format!("{}\n{}", s0.title, summarize_concise(&s0.snippet, 280))
            } else {
                format!(
                    "No public webpage content could be retrieved. Errors: {}",
                    errors.join("; ")
                )
            };
            let mut flow = vec![
                "A1".into(),
                if a1_out.detected_urls.is_empty() {
                    "WebSearch".into()
                } else {
                    "WebsiteReader".into()
                },
            ];
            let (answer, llm_provider, llm_configured) = if self.gemini_client.is_configured()
                && (!fetched_pages.is_empty() || !search_items.is_empty())
            {
                let mut web_lines = Vec::new();
                for s in search_items.iter().take(4) {
                    web_lines.push(format!(
                        "- [{}]({}): {}",
                        s.title,
                        s.url,
                        summarize_concise(&s.snippet, 200)
                    ));
                }
                for p in fetched_pages.iter().take(2) {
                    web_lines.push(format!(
                        "Page '{} ({})': {}",
                        p.title,
                        p.final_url,
                        summarize_concise(&p.extracted_text, 1200)
                    ));
                }
                let sys = format!(
                    "You are a helpful AI research assistant. Answer the user's question clearly and conversationally using ONLY the retrieved public web sources below, citing source links inline.\n\nRetrieved sources:\n{}",
                    web_lines.join("\n")
                );
                let turns = build_gemini_turns(&history, &user_q, Vec::new());
                match self
                    .run_gemini_with_streaming(
                        &sys,
                        &turns,
                        0.3,
                        1600,
                        &stream_req_id,
                        progress_tx.as_ref(),
                        cancel_flag.as_ref(),
                    )
                    .await
                {
                    Ok(gen) => {
                        flow.push("Gemini".into());
                        (
                            gen,
                            format!("google_gemini ({})", self.gemini_client.model_name()),
                            true,
                        )
                    }
                    Err(GeminiError::Cancelled) => {
                        tracker.finish(
                            "CANCELLED",
                            "REAL_AGENT",
                            "Cancelled during external_research Gemini",
                            None,
                        );
                        return Err(OrchestratorError::Cancelled(
                            "Analysis request cancelled.".into(),
                        ));
                    }
                    Err(_) => (fallback_ext, "none".into(), false),
                }
            } else {
                (fallback_ext, "none".into(), false)
            };

            tracker.finish(
                "COMPLETED",
                "REAL_AGENT",
                "Completed external_research",
                None,
            );
            let artifact_id = format!("res_{}", &Uuid::new_v4().simple().to_string()[..12]);
            let resp = ChatAnalysisResponse {
                request_id: tracker.request_id.clone(),
                artifact_id: artifact_id.clone(),
                conversation_id: cid.clone(),
                created_at: Utc::now().to_rfc3339(),
                routing_mode: "external_research".into(),
                answer,
                plant_identification: None,
                symptom_analysis: None,
                knowledge_mapping: None,
                sources,
                safety_notices: Vec::new(),
                llm_provider,
                llm_configured,
                execution_mode: "REAL_AGENT".into(),
                execution_flow: flow,
                execution_trace: tracker.to_value(),
                agents: json!({"a1_input_processing": a1_out}),
            };
            self.persist_turn_with_cards(&cid, &user_q, &a1_out, &resp)
                .await;
            self.save_artifact(&artifact_id, &resp);
            return Ok(resp);
        }

        // 3. Text-only Botanical Query, Open-World Plants & Condition-Specific Plant Follow-ups:
        //    A1 -> (Context Resolution) -> A6 + Hybrid RAG (Dataset 4 + 391 KB + SQLite + GBIF/Wikipedia/PubMed) -> Gemini -> A3
        if effective_routing == "botanical_query" {
            emit_stream_event(
                progress_tx.as_ref(),
                "stage",
                &stream_req_id,
                "A6",
                "Querying botanical catalog & Hybrid RAG...",
                None,
            );
            let user_q = raw_text.clone();
            let mut named_plants = explicit_named_plants.clone();
            if named_plants.is_empty() && !resolved.target_plants.is_empty() {
                named_plants = resolved.target_plants.clone();
            }
            if named_plants.is_empty() {
                named_plants = extract_open_world_plant_terms(&user_q);
            }
            if named_plants.is_empty() {
                if let Some(ref lc) = last_ctx {
                    if let Some(ref p) = lc.predicted_plant {
                        named_plants.push(p.clone());
                    } else if !lc.matched_species.is_empty() {
                        named_plants.extend(lc.matched_species.clone());
                    } else if let Some(ref c) = lc.predicted_common_name {
                        if !c.starts_with("Plant outside 391-species catalog") {
                            named_plants.push(c.clone());
                        }
                    }
                }
            }

            let a6_out = run_a6(None, None, &named_plants, &self.kb, Some(&mut tracker));
            let in_391_catalog = !named_plants.is_empty()
                && named_plants
                    .iter()
                    .any(|p| !self.kb.lookup_species(p).is_empty());
            let allow_live_rag = use_web_search || a1_out.needs_web_search;

            let common_hints: Vec<String> = named_plants
                .iter()
                .map(|p| {
                    a6_out
                        .matched_records
                        .iter()
                        .find(|r| r.scientific_name.eq_ignore_ascii_case(p))
                        .map(|r| r.common_name.clone())
                        .unwrap_or_else(|| p.clone())
                })
                .collect();

            emit_stream_event(
                progress_tx.as_ref(),
                "stage",
                &stream_req_id,
                "HybridRAG",
                "Retrieving local KB, Dataset 4 & botanical literature...",
                None,
            );
            let rag = retrieve_hybrid_botanical_rag(
                &named_plants,
                &common_hints,
                &[],
                Some(&user_q),
                &self.kb,
                &self.db,
                &self.web_tools,
                allow_live_rag,
            )
            .await;

            let (search_items, fetched_pages, ext_sources) = if !rag.sources.is_empty() {
                (Vec::new(), Vec::new(), rag.sources.clone())
            } else if use_web_search || a1_out.needs_web_search {
                let (si, fp, es, _) = self
                    .collect_external_context(
                        &a1_out.detected_urls,
                        Some(&user_q),
                        &mut tracker,
                        true,
                    )
                    .await;
                (si, fp, es)
            } else {
                (Vec::new(), Vec::new(), Vec::new())
            };

            if is_cancelled(cancel_flag.as_ref()) {
                tracker.finish(
                    "CANCELLED",
                    "REAL_AGENT",
                    "Cancelled prior to final assembly",
                    None,
                );
                return Err(OrchestratorError::Cancelled(
                    "Analysis request cancelled.".into(),
                ));
            }

            emit_stream_event(
                progress_tx.as_ref(),
                "stage",
                &stream_req_id,
                "A3",
                "Assembling grounded explanation...",
                None,
            );
            let a3_out = run_a3(
                &a1_out,
                None,
                None,
                &a6_out,
                &search_items,
                &fetched_pages,
                Some(&mut tracker),
            );
            let base_fallback = build_context_aware_botanical_answer(
                &user_q,
                &resolved,
                &a6_out,
                &self.kb,
                last_ctx.as_ref(),
                None,
                &search_items,
                &fetched_pages,
                &a3_out.explanation_summary,
            );
            let rag_dossier = format_hybrid_rag_for_prompt(&rag);
            let fallback_answer = if !in_391_catalog && !rag_dossier.trim().is_empty() {
                if base_fallback.starts_with(
                    "No matching traditional entries found in the 391-species catalog.",
                ) {
                    rag_dossier
                } else {
                    format!("{base_fallback}\n\n{rag_dossier}")
                }
            } else {
                base_fallback
            };

            let mut flow = vec!["A1".into(), "A6".into(), "HybridRAG".into()];
            let (answer, llm_provider, llm_configured) = if self.gemini_client.is_configured() {
                let grounded_prompt = build_ayurvedic_system_prompt(
                    last_ctx.as_ref(),
                    None,
                    None,
                    Some(&a6_out),
                    Some(&rag),
                    &a3_out.explanation_summary,
                    &search_items,
                    &fetched_pages,
                    resolved
                        .resolved_entity
                        .as_deref()
                        .or_else(|| named_plants.first().map(String::as_str)),
                );
                let user_prompt = if resolved.is_followup {
                    resolved.expanded_query.clone()
                } else {
                    user_q.clone()
                };
                let turns = build_gemini_turns(&history, &user_prompt, Vec::new());
                match self
                    .run_gemini_with_streaming(
                        &grounded_prompt,
                        &turns,
                        0.35,
                        2048,
                        &stream_req_id,
                        progress_tx.as_ref(),
                        cancel_flag.as_ref(),
                    )
                    .await
                {
                    Ok(gen) => {
                        flow.push("Gemini".into());
                        flow.push("A3".into());
                        (
                            gen,
                            format!("google_gemini ({})", self.gemini_client.model_name()),
                            true,
                        )
                    }
                    Err(GeminiError::Cancelled) => {
                        tracker.finish(
                            "CANCELLED",
                            "REAL_AGENT",
                            "Cancelled during botanical Gemini synthesis",
                            None,
                        );
                        return Err(OrchestratorError::Cancelled(
                            "Analysis request cancelled.".into(),
                        ));
                    }
                    Err(err) => {
                        flow.push("A3".into());
                        (
                            format!("{fallback_answer}\n\n(Note: Gemini synthesis failed: {err}. Showing grounded catalog & Hybrid RAG summary.)"),
                            format!("google_gemini_error ({})", self.gemini_client.model_name()),
                            false,
                        )
                    }
                }
            } else {
                flow.push("A3".into());
                (
                    format!("{fallback_answer}\n\n(GEMINI_API_KEY is not configured; showing grounded local botanical & Hybrid RAG output.)"),
                    "google_gemini (unconfigured_fallback_a3)".into(),
                    false,
                )
            };

            let mut sources: Vec<SourceLink> = a6_out
                .source_references
                .iter()
                .map(|r| SourceLink {
                    title: r.clone(),
                    url: None,
                    source: Some("dataset_catalog".into()),
                    snippet: None,
                })
                .collect();
            for s in ext_sources.into_iter().take(6) {
                if !sources.iter().any(|x| x.url.is_some() && x.url == s.url) {
                    sources.push(s);
                }
            }

            if is_cancelled(cancel_flag.as_ref()) {
                tracker.finish(
                    "CANCELLED",
                    "REAL_AGENT",
                    "Cancelled during botanical_query",
                    None,
                );
                return Err(OrchestratorError::Cancelled(
                    "Analysis request cancelled.".into(),
                ));
            }
            let mut next_ctx = last_ctx.clone().unwrap_or_default();
            next_ctx.routing_mode = Some("botanical_query".into());
            next_ctx.previous_intent = Some("botanical_query".into());
            let mut new_species: Vec<String> = a6_out
                .matched_records
                .iter()
                .map(|r| r.scientific_name.clone())
                .collect();
            for p in &rag.plant_profiles {
                if !p.scientific_name.is_empty()
                    && !new_species
                        .iter()
                        .any(|s| s.eq_ignore_ascii_case(&p.scientific_name))
                {
                    new_species.push(p.scientific_name.clone());
                }
            }
            if !new_species.is_empty() {
                next_ctx.matched_species = new_species.clone();
                if !explicit_named_plants.is_empty()
                    || !extract_open_world_plant_terms(&user_q).is_empty()
                {
                    next_ctx.predicted_plant = new_species.first().cloned();
                    next_ctx.predicted_common_name = a6_out
                        .matched_records
                        .first()
                        .map(|r| r.common_name.clone())
                        .or_else(|| {
                            rag.plant_profiles
                                .first()
                                .and_then(|p| p.common_names.first().cloned())
                        });
                }
                for s in new_species {
                    if !next_ctx.entities.contains(&s) {
                        next_ctx.entities.insert(0, s);
                    }
                }
            }
            if let Some(ref sym4) = rag.symptom_dataset4 {
                if !sym4.extracted_symptoms.is_empty() {
                    next_ctx.identified_symptoms = sym4.extracted_symptoms.clone();
                    next_ctx.urgency_levels = sym4.urgency_levels.clone();
                    next_ctx.red_flags = sym4.red_flags.clone();
                }
            }
            next_ctx.last_assistant_answer = Some(answer.clone());
            let _ = self.db.set_last_analysis_context(&cid, &next_ctx).await;

            let mut km_val = serde_json::to_value(&a6_out).unwrap_or(Value::Null);
            if let Some(obj) = km_val.as_object_mut() {
                let extra = rag_metadata_json(&rag);
                if let Some(ex_obj) = extra.as_object() {
                    for (k, v) in ex_obj {
                        obj.insert(k.clone(), v.clone());
                    }
                }
            }
            let sym_val = rag.symptom_dataset4.as_ref().map(|d4| {
                json!({
                    "symptom_text_analysis": d4,
                    "identified_symptoms": d4.extracted_symptoms,
                    "urgency_levels": d4.urgency_levels,
                    "red_flags": d4.red_flags,
                })
            });

            tracker.finish(
                "COMPLETED",
                "REAL_AGENT",
                "Completed open-world botanical Hybrid RAG query",
                None,
            );
            let artifact_id = format!("run_{}", &Uuid::new_v4().simple().to_string()[..12]);
            let resp = ChatAnalysisResponse {
                request_id: tracker.request_id.clone(),
                artifact_id: artifact_id.clone(),
                conversation_id: cid.clone(),
                created_at: Utc::now().to_rfc3339(),
                routing_mode: "botanical_query".into(),
                answer,
                plant_identification: None,
                symptom_analysis: sym_val,
                knowledge_mapping: Some(km_val),
                sources,
                safety_notices: a3_out.safety_notices.clone(),
                llm_provider,
                llm_configured,
                execution_mode: "REAL_AGENT".into(),
                execution_flow: flow,
                execution_trace: tracker.to_value(),
                agents: json!({
                    "a1_input_processing": a1_out,
                    "a2_detail_analysis": Value::Null,
                    "a4_symptom_identification": Value::Null,
                    "a5_plant_identification": Value::Null,
                    "a6_symptom_plant_mapping": a6_out,
                    "hybrid_rag": rag,
                    "a3_explainable_ai": a3_out,
                }),
            };
            self.persist_turn_with_cards(&cid, &user_q, &a1_out, &resp)
                .await;
            self.save_artifact(&artifact_id, &resp);
            return Ok(resp);
        }

        // 3b. Skin & Symptom Follow-up Questions (using stored session analysis + A6/Gemini/A3)
        if effective_routing == "symptoms_followup" {
            emit_stream_event(
                progress_tx.as_ref(),
                "stage",
                &stream_req_id,
                "A6",
                "Resolving symptom context & safety notes...",
                None,
            );
            let user_q = raw_text.clone();
            let ctx_ref = last_ctx.as_ref();
            let dummy_a4 = ctx_ref.map(|c| A4Result {
                agent: "A4_SymptomIdentification".into(),
                execution_mode: "SESSION_CONTEXT".into(),
                is_mock: false,
                real_model_available: c.skin_identification.is_some(),
                adapter_source: "sqlite_session_context".into(),
                identified_symptoms: c.identified_symptoms.clone(),
                confidence_scores: Default::default(),
                skin_analysis: None,
                ood_assessment: None,
                symptom_text_analysis: None,
                skin_condition_ids: c.skin_top_condition_id.clone().into_iter().collect(),
                urgency_levels: c.urgency_levels.clone(),
                red_flags: c.red_flags.clone(),
                candidate_categories: Vec::new(),
                fusion_report: None,
                notes: "Resolved from stored session context".into(),
            });
            let a6_out = run_a6(dummy_a4.as_ref(), None, &[], &self.kb, Some(&mut tracker));
            if is_cancelled(cancel_flag.as_ref()) {
                tracker.finish(
                    "CANCELLED",
                    "REAL_AGENT",
                    "Cancelled prior to final assembly",
                    None,
                );
                return Err(OrchestratorError::Cancelled(
                    "Analysis request cancelled.".into(),
                ));
            }

            emit_stream_event(
                progress_tx.as_ref(),
                "stage",
                &stream_req_id,
                "A3",
                "Assembling grounded explanation...",
                None,
            );
            let a3_out = run_a3(
                &a1_out,
                dummy_a4.as_ref(),
                None,
                &a6_out,
                &[],
                &[],
                Some(&mut tracker),
            );
            let mut ext_search_items = Vec::new();
            let mut ext_fetched_pages = Vec::new();
            let mut ext_web_sources = Vec::new();
            let mut flow = vec!["A1".to_string(), "A6".into()];
            if use_web_search || a1_out.needs_web_search {
                let sym_q = resolved
                    .resolved_entity
                    .as_deref()
                    .map(|e| format!("{e} dermatology symptoms guidance {user_q}"))
                    .unwrap_or_else(|| user_q.clone());
                let (si, fp, es, _) = self
                    .collect_external_context(
                        &a1_out.detected_urls,
                        Some(&sym_q),
                        &mut tracker,
                        true,
                    )
                    .await;
                if !si.is_empty() {
                    flow.push("WebSearch".into());
                }
                ext_search_items = si;
                ext_fetched_pages = fp;
                ext_web_sources = es;
            }
            let fallback_answer =
                build_context_aware_symptom_answer(&user_q, &resolved, ctx_ref, &a6_out);
            let (answer, llm_provider, llm_configured) = if self.gemini_client.is_configured() {
                let grounded_prompt = build_ayurvedic_system_prompt(
                    last_ctx.as_ref(),
                    dummy_a4.as_ref(),
                    None,
                    Some(&a6_out),
                    None,
                    &fallback_answer,
                    &ext_search_items,
                    &ext_fetched_pages,
                    resolved.resolved_entity.as_deref(),
                );
                let user_prompt = if resolved.is_followup {
                    resolved.expanded_query.clone()
                } else {
                    user_q.clone()
                };
                let turns = build_gemini_turns(&history, &user_prompt, Vec::new());
                match self
                    .run_gemini_with_streaming(
                        &grounded_prompt,
                        &turns,
                        0.3,
                        1600,
                        &stream_req_id,
                        progress_tx.as_ref(),
                        cancel_flag.as_ref(),
                    )
                    .await
                {
                    Ok(gen) => {
                        flow.push("Gemini".into());
                        flow.push("A3".into());
                        (
                            gen,
                            format!("google_gemini ({})", self.gemini_client.model_name()),
                            true,
                        )
                    }
                    Err(GeminiError::Cancelled) => {
                        tracker.finish(
                            "CANCELLED",
                            "REAL_AGENT",
                            "Cancelled during symptom Gemini synthesis",
                            None,
                        );
                        return Err(OrchestratorError::Cancelled(
                            "Analysis request cancelled.".into(),
                        ));
                    }
                    Err(err) => {
                        flow.push("A3".into());
                        (
                            format!("{fallback_answer}\n\n(Note: Gemini synthesis failed: {err}. Showing grounded symptom guidance.)"),
                            format!("google_gemini_error ({})", self.gemini_client.model_name()),
                            false,
                        )
                    }
                }
            } else {
                flow.push("A3".into());
                (
                    format!("{fallback_answer}\n\n(GEMINI_API_KEY is not configured; showing grounded local clinical guidance.)"),
                    "google_gemini (unconfigured_fallback_a3)".into(),
                    false,
                )
            };
            let mut sources: Vec<SourceLink> = a6_out
                .source_references
                .iter()
                .map(|r| SourceLink {
                    title: r.clone(),
                    url: None,
                    source: Some("dataset_catalog".into()),
                    snippet: None,
                })
                .collect();
            sources.extend(ext_web_sources.into_iter().take(4));

            if is_cancelled(cancel_flag.as_ref()) {
                tracker.finish(
                    "CANCELLED",
                    "REAL_AGENT",
                    "Cancelled during symptoms_followup",
                    None,
                );
                return Err(OrchestratorError::Cancelled(
                    "Analysis request cancelled.".into(),
                ));
            }
            let mut next_ctx = last_ctx.clone().unwrap_or_default();
            next_ctx.routing_mode = Some("symptoms_followup".into());
            next_ctx.previous_intent = Some("symptoms_followup".into());
            next_ctx.last_assistant_answer = Some(answer.clone());
            let _ = self.db.set_last_analysis_context(&cid, &next_ctx).await;

            tracker.finish(
                "COMPLETED",
                "REAL_AGENT",
                "Completed context-aware symptoms_followup",
                None,
            );
            let artifact_id = format!("run_{}", &Uuid::new_v4().simple().to_string()[..12]);
            let resp = ChatAnalysisResponse {
                request_id: tracker.request_id.clone(),
                artifact_id: artifact_id.clone(),
                conversation_id: cid.clone(),
                created_at: Utc::now().to_rfc3339(),
                routing_mode: "symptoms_followup".into(),
                answer,
                plant_identification: None,
                symptom_analysis: None,
                knowledge_mapping: Some(serde_json::to_value(&a6_out).unwrap_or(Value::Null)),
                sources,
                safety_notices: a3_out.safety_notices.clone(),
                llm_provider,
                llm_configured,
                execution_mode: "REAL_AGENT".into(),
                execution_flow: flow,
                execution_trace: tracker.to_value(),
                agents: json!({
                    "a1_input_processing": a1_out,
                    "a2_detail_analysis": Value::Null,
                    "a4_symptom_identification": Value::Null,
                    "a5_plant_identification": Value::Null,
                    "a6_symptom_plant_mapping": a6_out,
                    "a3_explainable_ai": a3_out,
                }),
            };
            self.persist_turn_with_cards(&cid, &user_q, &a1_out, &resp)
                .await;
            self.save_artifact(&artifact_id, &resp);
            return Ok(resp);
        }

        // 4. Multimodal Ayurvedic Pipeline: A1 -> A2 -> (A4 / A5 / A4+A5) -> A6 -> A3
        emit_stream_event(
            progress_tx.as_ref(),
            "stage",
            &stream_req_id,
            "A2",
            "Preprocessing image tensors and extracting context...",
            None,
        );
        let a2_bundle = run_a2_with_context(
            &a1_out,
            plant_bytes.as_deref(),
            skin_bytes.as_deref(),
            context_json.as_ref(),
            true,
            Some(&mut tracker),
        )
        .map_err(OrchestratorError::Internal)?;

        if is_cancelled(cancel_flag.as_ref()) {
            tracker.finish(
                "CANCELLED",
                "REAL_AGENT",
                "Cancelled after A2 preprocessing",
                None,
            );
            return Err(OrchestratorError::Cancelled(
                "Analysis request cancelled.".into(),
            ));
        }

        let (a4_res, a5_res, flow): (Option<A4Result>, Option<A5Result>, Vec<String>) =
            if a1_out.routing_mode == "plant_only" {
                emit_stream_event(
                    progress_tx.as_ref(),
                    "stage",
                    &stream_req_id,
                    "A5",
                    "Identifying plant with BioCLIP 2.5...",
                    None,
                );
                tracker.record_agent_stage(
                    "A4",
                    "COMPLETED",
                    "SKIPPED",
                    "Skipped A4 for plant_only",
                    None,
                );
                let payload = a2_bundle.output.a5_payload.clone().expect("a5 payload");
                let bytes = a2_bundle.plant_image_bytes.clone();
                let engine = self.bioclip_engine.clone();
                let kb = self.kb.clone();
                let r5 = match tokio::task::spawn_blocking(move || {
                    run_a5(&payload, bytes.as_deref(), engine.as_deref(), &kb, None)
                })
                .await
                .map_err(|e| OrchestratorError::Internal(e.to_string()))?
                {
                    Ok(r) => r,
                    Err(msg) => {
                        tracker.record_agent_stage("A5", "FAILED", "REAL_MODEL", &msg, Some(&msg));
                        tracker.finish("FAILED", "REAL_MODEL", &msg, Some(&msg));
                        return Err(OrchestratorError::ModelUnavailable(msg));
                    }
                };
                tracker.record_agent_stage("A5", "COMPLETED", "REAL_MODEL", &r5.notes, None);
                (
                    None,
                    Some(r5),
                    vec![
                        "A1".into(),
                        "A2".into(),
                        "A5".into(),
                        "A6".into(),
                        "A3".into(),
                    ],
                )
            } else if a1_out.routing_mode == "symptoms_only" {
                emit_stream_event(
                    progress_tx.as_ref(),
                    "stage",
                    &stream_req_id,
                    "A4",
                    "Analyzing symptoms & skin features (DenseNet201 + OOD)...",
                    None,
                );
                let payload = a2_bundle.output.a4_payload.clone().expect("a4 payload");
                let bytes = a2_bundle.skin_image_bytes.clone();
                let fail_mode = if bytes.is_some() {
                    "REAL_MODEL"
                } else {
                    "REAL_AGENT"
                };
                let engine = self.skin_engine.clone();
                let bio = self.bioclip_engine.clone();
                let kb = self.kb.clone();
                let r4 = match tokio::task::spawn_blocking(move || {
                    let skin_obs = bytes
                        .as_deref()
                        .zip(bio.as_deref())
                        .and_then(|(b, be)| be.observe_domain_bytes(b).ok());
                    run_a4(
                        &payload,
                        bytes.as_deref(),
                        engine.as_deref(),
                        skin_obs.as_ref(),
                        &kb,
                        None,
                    )
                })
                .await
                .map_err(|e| OrchestratorError::Internal(e.to_string()))?
                {
                    Ok(r) => r,
                    Err(msg) => {
                        tracker.record_agent_stage("A4", "FAILED", fail_mode, &msg, Some(&msg));
                        tracker.finish("FAILED", fail_mode, &msg, Some(&msg));
                        return Err(OrchestratorError::ModelUnavailable(msg));
                    }
                };
                tracker.record_agent_stage("A4", "COMPLETED", &r4.execution_mode, &r4.notes, None);
                tracker.record_agent_stage(
                    "A5",
                    "COMPLETED",
                    "SKIPPED",
                    "Skipped A5 for symptoms_only",
                    None,
                );
                (
                    Some(r4),
                    None,
                    vec![
                        "A1".into(),
                        "A2".into(),
                        "A4".into(),
                        "A6".into(),
                        "A3".into(),
                    ],
                )
            } else {
                emit_stream_event(
                    progress_tx.as_ref(),
                    "stage",
                    &stream_req_id,
                    "A4+A5",
                    "Running BioCLIP 2.5 plant & DenseNet201 skin models...",
                    None,
                );
                let p4 = a2_bundle.output.a4_payload.clone().expect("a4 payload");
                let b4 = a2_bundle.skin_image_bytes.clone();
                let fail_mode_a4 = if b4.is_some() {
                    "REAL_MODEL"
                } else {
                    "REAL_AGENT"
                };
                let e4 = self.skin_engine.clone();
                let bio4 = self.bioclip_engine.clone();
                let kb4 = self.kb.clone();

                let p5 = a2_bundle.output.a5_payload.clone().expect("a5 payload");
                let b5 = a2_bundle.plant_image_bytes.clone();
                let e5 = self.bioclip_engine.clone();
                let kb5 = self.kb.clone();

                let h4 = tokio::task::spawn_blocking(move || {
                    let skin_obs = b4
                        .as_deref()
                        .zip(bio4.as_deref())
                        .and_then(|(b, be)| be.observe_domain_bytes(b).ok());
                    run_a4(
                        &p4,
                        b4.as_deref(),
                        e4.as_deref(),
                        skin_obs.as_ref(),
                        &kb4,
                        None,
                    )
                });
                let h5 = tokio::task::spawn_blocking(move || {
                    run_a5(&p5, b5.as_deref(), e5.as_deref(), &kb5, None)
                });
                let (res4, res5) = tokio::join!(h4, h5);
                let r4 = match res4.map_err(|e| OrchestratorError::Internal(e.to_string()))? {
                    Ok(r) => r,
                    Err(msg) => {
                        tracker.record_agent_stage("A4", "FAILED", fail_mode_a4, &msg, Some(&msg));
                        tracker.finish("FAILED", fail_mode_a4, &msg, Some(&msg));
                        return Err(OrchestratorError::ModelUnavailable(msg));
                    }
                };
                let r5 = match res5.map_err(|e| OrchestratorError::Internal(e.to_string()))? {
                    Ok(r) => r,
                    Err(msg) => {
                        tracker.record_agent_stage("A5", "FAILED", "REAL_MODEL", &msg, Some(&msg));
                        tracker.finish("FAILED", "REAL_MODEL", &msg, Some(&msg));
                        return Err(OrchestratorError::ModelUnavailable(msg));
                    }
                };
                tracker.record_agent_stage("A4", "COMPLETED", &r4.execution_mode, &r4.notes, None);
                tracker.record_agent_stage("A5", "COMPLETED", "REAL_MODEL", &r5.notes, None);
                (
                    Some(r4),
                    Some(r5),
                    vec![
                        "A1".into(),
                        "A2".into(),
                        "A4 + A5".into(),
                        "A6".into(),
                        "A3".into(),
                    ],
                )
            };

        if is_cancelled(cancel_flag.as_ref()) {
            tracker.finish(
                "CANCELLED",
                "REAL_AGENT",
                "Cancelled after model inference",
                None,
            );
            return Err(OrchestratorError::Cancelled(
                "Analysis request cancelled.".into(),
            ));
        }

        // Open-World Botanical Vision enrichment when BioCLIP detects an out-of-catalog / uncertain plant
        // or a multi-plant photo containing regions absent from the 391 Ayurvedic classes.
        let mut flow = flow;
        let a5_res = if let Some(r5) = a5_res {
            let mime_hint = a1_out
                .plant_image
                .as_ref()
                .and_then(|m| m.content_type.as_deref());
            let q_hint = a1_out
                .symptoms_text
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let enriched = self
                .enrich_a5_with_open_world_vision(
                    a2_bundle.plant_image_bytes.as_deref(),
                    mime_hint,
                    q_hint,
                    r5,
                    &stream_req_id,
                    progress_tx.as_ref(),
                    cancel_flag.as_ref(),
                    &mut tracker,
                )
                .await?;
            if enriched.adapter_source.contains("open_world")
                && !flow.iter().any(|s| s == "OpenWorldVision")
            {
                if let Some(pos) = flow.iter().position(|s| s == "A6") {
                    flow.insert(pos, "OpenWorldVision".into());
                }
            }
            Some(enriched)
        } else {
            None
        };

        emit_stream_event(
            progress_tx.as_ref(),
            "stage",
            &stream_req_id,
            "A6",
            "Cross-checking botanical catalog, Hybrid RAG & safety rules...",
            None,
        );
        let a6_out = run_a6(
            a4_res.as_ref(),
            a5_res.as_ref(),
            &[],
            &self.kb,
            Some(&mut tracker),
        );

        let user_question_opt = a1_out
            .symptoms_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let valid_plant_name = a5_res
            .as_ref()
            .filter(|p| !p.is_unsupported_image)
            .and_then(|p| p.predicted_botanical_name.as_ref());

        // Gather all identified open-world / in-catalog plant names for Hybrid RAG
        let mut rag_plants = Vec::new();
        let mut rag_commons = Vec::new();
        let mut rag_growths = Vec::new();
        if let Some(ref p5) = a5_res {
            if !p5.is_unsupported_image {
                if p5.detected_plants.len() >= 2 {
                    for dp in &p5.detected_plants {
                        if let Some(ref sci) = dp.predicted_botanical_name {
                            rag_plants.push(sci.clone());
                            rag_commons.push(dp.predicted_common_name.clone().unwrap_or_default());
                            rag_growths.push(dp.taxonomic_group.clone().unwrap_or_default());
                        } else if let Some(ref comm) = dp.predicted_common_name {
                            if !comm.trim().is_empty() && !comm.starts_with("Plant outside") {
                                rag_plants.push(comm.clone());
                                rag_commons.push(comm.clone());
                                rag_growths.push(dp.taxonomic_group.clone().unwrap_or_default());
                            }
                        }
                    }
                }
                if rag_plants.is_empty() {
                    if let Some(ref sci) = p5.predicted_botanical_name {
                        rag_plants.push(sci.clone());
                        rag_commons.push(p5.predicted_common_name.clone().unwrap_or_default());
                        let gf = p5
                            .leaf_details
                            .as_ref()
                            .and_then(|d| d.get("growth_form").or_else(|| d.get("taxonomic_group")))
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        rag_growths.push(gf);
                    }
                }
            }
        }
        let is_open_world_outside_391 = a5_res
            .as_ref()
            .and_then(|p| p.ood_assessment.as_ref())
            .map(|o| o.dataset_status.contains("open_world"))
            .unwrap_or(false);

        let auto_research_for_question = user_question_opt.is_some()
            && (valid_plant_name.is_some()
                || (a4_res
                    .as_ref()
                    .and_then(|r| r.skin_analysis.as_ref())
                    .is_some()
                    && user_question_opt
                        .map(|q| {
                            q.contains('?')
                                || q.to_ascii_lowercase().contains("what ")
                                || q.to_ascii_lowercase().contains("how ")
                        })
                        .unwrap_or(false)));

        let rag_result = if !rag_plants.is_empty() {
            let allow_live = use_web_search || a1_out.needs_web_search;
            let _ = is_open_world_outside_391;
            if allow_live {
                emit_stream_event(
                    progress_tx.as_ref(),
                    "stage",
                    &stream_req_id,
                    "HybridRAG",
                    "Retrieving GBIF taxonomy, PubMed studies & botanical knowledge...",
                    None,
                );
            }
            let r = retrieve_hybrid_botanical_rag(
                &rag_plants,
                &rag_commons,
                &rag_growths,
                user_question_opt,
                &self.kb,
                &self.db,
                &self.web_tools,
                allow_live,
            )
            .await;
            if !r.plant_profiles.is_empty() || !r.pubmed_papers.is_empty() {
                if let Some(pos) = flow.iter().position(|s| s == "A3") {
                    flow.insert(pos, "HybridRAG".into());
                } else {
                    flow.push("HybridRAG".into());
                }
            }
            Some(r)
        } else {
            None
        };

        let mut search_items = Vec::new();
        let mut fetched_pages = Vec::new();
        let mut ext_sources = rag_result
            .as_ref()
            .map(|r| r.sources.clone())
            .unwrap_or_default();

        if ext_sources.is_empty() && (use_web_search || a1_out.needs_web_search) {
            emit_stream_event(
                progress_tx.as_ref(),
                "stage",
                &stream_req_id,
                "WebSearch",
                "Checking public scientific/botanical sources...",
                None,
            );
            if let Some(sci) = valid_plant_name {
                let common = a5_res
                    .as_ref()
                    .and_then(|p| p.predicted_common_name.as_deref())
                    .unwrap_or("");
                let plant_q = if let Some(uq) = user_question_opt {
                    let q_focus = classify_plant_question_focus(uq);
                    build_plant_external_query(sci, common, q_focus, uq)
                } else {
                    format!("{sci} {common} medicinal plant")
                };
                let (si, fp, es, _) = self
                    .collect_species_external_context(
                        &a1_out.detected_urls,
                        sci,
                        common,
                        &plant_q,
                        &mut tracker,
                    )
                    .await;
                if !si.is_empty() {
                    if let Some(pos) = flow.iter().position(|s| s == "A3") {
                        flow.insert(pos, "WebSearch".into());
                    } else {
                        flow.push("WebSearch".into());
                    }
                }
                search_items = si;
                fetched_pages = fp;
                ext_sources = es;
            } else {
                let safe_q = a4_res
                    .as_ref()
                    .and_then(|p4| p4.skin_analysis.as_ref())
                    .and_then(|s| s.top_prediction.as_ref())
                    .map(|n| format!("{n} dermatology overview"));
                if safe_q.is_some() || !a1_out.detected_urls.is_empty() {
                    let (si, fp, es, _) = self
                        .collect_external_context(
                            &a1_out.detected_urls,
                            safe_q.as_deref(),
                            &mut tracker,
                            auto_research_for_question,
                        )
                        .await;
                    if !si.is_empty() {
                        if let Some(pos) = flow.iter().position(|s| s == "A3") {
                            flow.insert(pos, "WebSearch".into());
                        } else {
                            flow.push("WebSearch".into());
                        }
                    }
                    search_items = si;
                    fetched_pages = fp;
                    ext_sources = es;
                }
            }
        }

        if is_cancelled(cancel_flag.as_ref()) {
            tracker.finish(
                "CANCELLED",
                "REAL_AGENT",
                "Cancelled prior to final assembly",
                None,
            );
            return Err(OrchestratorError::Cancelled(
                "Analysis request cancelled.".into(),
            ));
        }

        emit_stream_event(
            progress_tx.as_ref(),
            "stage",
            &stream_req_id,
            "A3",
            "Assembling grounded explanation...",
            None,
        );
        let a3_out = run_a3(
            &a1_out,
            a4_res.as_ref(),
            a5_res.as_ref(),
            &a6_out,
            &search_items,
            &fetched_pages,
            Some(&mut tracker),
        );

        let deterministic_answer = if a1_out.routing_mode == "plant_only"
            && a5_res
                .as_ref()
                .map(|p| p.detected_plants.len() < 2)
                .unwrap_or(true)
        {
            if let (Some(uq), Some(sci), Some(ref p5)) =
                (user_question_opt, valid_plant_name, a5_res.as_ref())
            {
                let same_turn_resolved = ResolvedContext {
                    is_followup: false,
                    resolved_entity: Some(sci.clone()),
                    resolved_entity_kind: Some("plant".into()),
                    focus: classify_plant_question_focus(uq),
                    expanded_query: format!("{uq} [identified plant: {sci}]"),
                    override_routing_mode: None,
                    target_plants: vec![sci.clone()],
                    ..Default::default()
                };
                build_context_aware_botanical_answer(
                    uq,
                    &same_turn_resolved,
                    &a6_out,
                    &self.kb,
                    None,
                    Some(p5),
                    &search_items,
                    &fetched_pages,
                    &a3_out.explanation_summary,
                )
            } else {
                a3_out.explanation_summary.clone()
            }
        } else {
            a3_out.explanation_summary.clone()
        };

        let (final_answer, llm_provider, llm_configured) = if self.gemini_client.is_configured() {
            let mut img_parts = Vec::new();
            if let Some(ref b) = a2_bundle.plant_image_bytes {
                img_parts.push(GeminiImagePart {
                    mime_type: infer_image_mime(
                        b,
                        a1_out
                            .plant_image
                            .as_ref()
                            .and_then(|m| m.content_type.as_deref()),
                    ),
                    bytes: b.clone(),
                });
            }
            if let Some(ref b) = a2_bundle.skin_image_bytes {
                img_parts.push(GeminiImagePart {
                    mime_type: infer_image_mime(
                        b,
                        a1_out
                            .skin_image
                            .as_ref()
                            .and_then(|m| m.content_type.as_deref()),
                    ),
                    bytes: b.clone(),
                });
            }
            let grounded_prompt = build_ayurvedic_system_prompt(
                last_ctx.as_ref(),
                a4_res.as_ref(),
                a5_res.as_ref(),
                Some(&a6_out),
                rag_result.as_ref(),
                &deterministic_answer,
                &search_items,
                &fetched_pages,
                valid_plant_name.map(|s| s.as_str()),
            );
            let turn_prompt = user_question_opt
                .map(|s| s.to_string())
                .unwrap_or_else(|| "Analyze the uploaded image(s) using the specialist model predictions and safety rules above.".into());
            let turns = build_gemini_turns(&history, &turn_prompt, img_parts);
            match self
                .run_gemini_with_streaming(
                    &grounded_prompt,
                    &turns,
                    0.3,
                    2048,
                    &stream_req_id,
                    progress_tx.as_ref(),
                    cancel_flag.as_ref(),
                )
                .await
            {
                Ok(gen) => {
                    if let Some(pos) = flow.iter().position(|s| s == "A3") {
                        flow.insert(pos, "Gemini".into());
                    } else {
                        flow.push("Gemini".into());
                    }
                    (gen, format!("google_gemini ({})", self.gemini_client.model_name()), true)
                }
                Err(GeminiError::Cancelled) => {
                    tracker.finish("CANCELLED", "REAL_AGENT", "Cancelled during multimodal Gemini synthesis", None);
                    return Err(OrchestratorError::Cancelled("Analysis request cancelled.".into()));
                }
                Err(err) => (
                    format!("{deterministic_answer}\n\n(Note: Gemini synthesis failed: {err}. Showing verified model and dataset findings.)"),
                    format!("google_gemini_error ({})", self.gemini_client.model_name()),
                    false,
                ),
            }
        } else {
            (
                deterministic_answer,
                "google_gemini (unconfigured_fallback_a3)".into(),
                false,
            )
        };

        let mut sources: Vec<SourceLink> = a6_out
            .source_references
            .iter()
            .map(|r| SourceLink {
                title: r.clone(),
                url: None,
                source: Some("dataset_catalog".into()),
                snippet: None,
            })
            .collect();
        sources.extend(ext_sources.into_iter().take(3));

        let user_summary = a1_out.symptoms_text.clone().unwrap_or_else(|| {
            a1_out
                .plant_image
                .as_ref()
                .map(|m| format!("Uploaded plant image ({})", m.filename))
                .unwrap_or_else(|| "Uploaded skin image".into())
        });
        let mut next_ctx = last_ctx.clone().unwrap_or_default();
        next_ctx.routing_mode = Some(a1_out.routing_mode.clone());
        next_ctx.previous_intent = Some(a1_out.routing_mode.clone());
        let now_str = Utc::now().to_rfc3339();
        if let Some(ref pm) = a1_out.plant_image {
            next_ctx.uploaded_images.push(UploadedImageRef {
                image_type: "plant".into(),
                filename: pm.filename.clone(),
                sha256_prefix: pm.sha256_prefix.clone(),
                width: pm.width,
                height: pm.height,
                uploaded_at: now_str.clone(),
            });
        }
        if let Some(ref sm) = a1_out.skin_image {
            next_ctx.uploaded_images.push(UploadedImageRef {
                image_type: "skin".into(),
                filename: sm.filename.clone(),
                sha256_prefix: sm.sha256_prefix.clone(),
                width: sm.width,
                height: sm.height,
                uploaded_at: now_str,
            });
        }
        if let Some(ref r5) = a5_res {
            next_ctx.predicted_plant = r5.predicted_botanical_name.clone();
            next_ctx.predicted_common_name = r5.predicted_common_name.clone();
            next_ctx.plant_identification = Some(serde_json::to_value(r5).unwrap_or(Value::Null));
            for dp in r5.detected_plants.iter().rev() {
                if let Some(ref sci) = dp.predicted_botanical_name {
                    next_ctx.entities.retain(|e| e != sci);
                    next_ctx.entities.insert(0, sci.clone());
                }
            }
            if let Some(ref sci) = r5.predicted_botanical_name {
                next_ctx.entities.retain(|e| e != sci);
                next_ctx.entities.insert(0, sci.clone());
            }
        }
        if let Some(ref r4) = a4_res {
            next_ctx.symptom_analysis = Some(serde_json::to_value(r4).unwrap_or(Value::Null));
            next_ctx.identified_symptoms = r4.identified_symptoms.clone();
            next_ctx.red_flags = r4.red_flags.clone();
            next_ctx.urgency_levels = r4.urgency_levels.clone();
            if let Some(ref sa) = r4.skin_analysis {
                next_ctx.skin_top_prediction = sa.top_prediction.clone();
                next_ctx.skin_top_condition_id = sa.top_condition_id.clone();
                next_ctx.skin_identification =
                    Some(serde_json::to_value(sa).unwrap_or(Value::Null));
                if let Some(ref spred) = sa.top_prediction {
                    next_ctx.entities.retain(|e| e != spred);
                    next_ctx.entities.insert(0, spred.clone());
                }
            }
        }
        let mapped_names: Vec<String> = a6_out
            .matched_records
            .iter()
            .map(|r| r.scientific_name.clone())
            .collect();
        if !mapped_names.is_empty() {
            next_ctx.matched_species = mapped_names;
        }
        if let Some(ref r) = rag_result {
            for p in &r.plant_profiles {
                if !p.scientific_name.is_empty()
                    && !next_ctx
                        .matched_species
                        .iter()
                        .any(|s| s.eq_ignore_ascii_case(&p.scientific_name))
                {
                    next_ctx.matched_species.push(p.scientific_name.clone());
                }
            }
        }
        let new_urls: Vec<String> = sources.iter().filter_map(|s| s.url.clone()).collect();
        if !new_urls.is_empty() {
            next_ctx.last_sources = new_urls;
        }
        next_ctx.last_assistant_answer = Some(final_answer.clone());
        let _ = self.db.set_last_analysis_context(&cid, &next_ctx).await;

        let mut km_val = serde_json::to_value(&a6_out).unwrap_or(Value::Null);
        if let (Some(ref r), Some(obj)) = (rag_result.as_ref(), km_val.as_object_mut()) {
            let extra = rag_metadata_json(r);
            if let Some(ex_obj) = extra.as_object() {
                for (k, v) in ex_obj {
                    obj.insert(k.clone(), v.clone());
                }
            }
        }

        let overall_mode = if a5_res.is_some()
            || a4_res
                .as_ref()
                .and_then(|r| r.skin_analysis.as_ref())
                .is_some()
        {
            "REAL_MODEL"
        } else {
            "REAL_AGENT"
        };
        tracker.finish(
            "COMPLETED",
            overall_mode,
            &format!("Completed {} pipeline", a1_out.routing_mode),
            None,
        );

        let artifact_id = format!("run_{}", &Uuid::new_v4().simple().to_string()[..12]);
        if auto_image_routing.is_some() {
            if let Some(pos) = flow.iter().position(|s| s == "A2") {
                flow.insert(pos, "DomainRouter".into());
            } else {
                flow.insert(1.min(flow.len()), "DomainRouter".into());
            }
        }
        let resp = ChatAnalysisResponse {
            request_id: tracker.request_id.clone(),
            artifact_id: artifact_id.clone(),
            conversation_id: cid.clone(),
            created_at: Utc::now().to_rfc3339(),
            routing_mode: a1_out.routing_mode.clone(),
            answer: final_answer,
            plant_identification: a5_res
                .as_ref()
                .map(|v| serde_json::to_value(v).unwrap_or(Value::Null)),
            symptom_analysis: a4_res
                .as_ref()
                .map(|v| serde_json::to_value(v).unwrap_or(Value::Null)),
            knowledge_mapping: Some(km_val),
            sources,
            safety_notices: a3_out.safety_notices.clone(),
            llm_provider,
            llm_configured,
            execution_mode: overall_mode.into(),
            execution_flow: flow,
            execution_trace: tracker.to_value(),
            agents: json!({
                "a1_input_processing": a1_out,
                "a2_detail_analysis": a2_bundle.output,
                "a4_symptom_identification": a4_res,
                "a5_plant_identification": a5_res,
                "a6_symptom_plant_mapping": a6_out,
                "a3_explainable_ai": a3_out,
                "image_domain_router": auto_image_routing,
            }),
        };
        self.persist_turn_with_cards(&cid, &user_summary, &a1_out, &resp)
            .await;
        self.save_artifact(&artifact_id, &resp);
        Ok(resp)
    }

    async fn collect_external_context(
        &self,
        urls: &[String],
        search_query: Option<&str>,
        tracker: &mut ExecutionTracker,
        fetch_top_search_page: bool,
    ) -> (
        Vec<SearchResultItem>,
        Vec<PageExtractionOutput>,
        Vec<SourceLink>,
        Vec<String>,
    ) {
        let mut search_items = Vec::new();
        let mut fetched_pages = Vec::new();
        let mut sources = Vec::new();
        let mut errors = Vec::new();

        if let Some(q) = search_query {
            tracker.record_agent_stage(
                "WebSearch",
                "STARTED",
                "REAL_AGENT",
                "Running public web search",
                None,
            );
            match self.web_tools.search(q, 5).await {
                Ok(sr) => {
                    for item in &sr.results {
                        sources.push(SourceLink {
                            title: item.title.clone(),
                            url: Some(item.url.clone()),
                            source: Some(item.domain.clone()),
                            snippet: Some(item.snippet.clone()),
                        });
                    }
                    search_items = sr.results;
                    tracker.record_agent_stage(
                        "WebSearch",
                        "COMPLETED",
                        "REAL_AGENT",
                        &format!("Found {} results", search_items.len()),
                        None,
                    );
                }
                Err(e) => {
                    let msg = format!("Web search failed: {e}");
                    errors.push(msg.clone());
                    tracker.record_agent_stage(
                        "WebSearch",
                        "FAILED",
                        "REAL_AGENT",
                        &msg,
                        Some(&msg),
                    );
                }
            }
        }

        let mut target_urls = urls.to_vec();
        if fetch_top_search_page && target_urls.is_empty() {
            for item in search_items.iter().take(2) {
                target_urls.push(item.url.clone());
            }
        }

        for u in target_urls.into_iter().take(2) {
            tracker.record_agent_stage(
                "WebsiteReader",
                "STARTED",
                "REAL_AGENT",
                &format!("Fetching {u}"),
                None,
            );
            match self.web_tools.fetch_page(&u).await {
                Ok(page) => {
                    if is_bot_challenge_text(&page.title, &page.extracted_text) {
                        tracker.record_agent_stage(
                            "WebsiteReader",
                            "COMPLETED",
                            "SKIPPED",
                            "Skipped anti-bot interstitial webpage",
                            None,
                        );
                        continue;
                    }
                    if !sources
                        .iter()
                        .any(|s| s.url.as_deref() == Some(page.final_url.as_str()))
                    {
                        sources.push(SourceLink {
                            title: page.title.clone(),
                            url: Some(page.final_url.clone()),
                            source: Some("webpage".into()),
                            snippet: Some(page.extracted_text.chars().take(240).collect()),
                        });
                    }
                    tracker.record_agent_stage(
                        "WebsiteReader",
                        "COMPLETED",
                        "REAL_AGENT",
                        &format!("Fetched '{}'", page.title),
                        None,
                    );
                    fetched_pages.push(page);
                }
                Err(e) => {
                    let msg = format!("Website fetch failed: {e}");
                    errors.push(msg.clone());
                    tracker.record_agent_stage(
                        "WebsiteReader",
                        "FAILED",
                        "REAL_AGENT",
                        &msg,
                        Some(&msg),
                    );
                }
            }
        }

        (search_items, fetched_pages, sources, errors)
    }

    async fn collect_species_external_context(
        &self,
        urls: &[String],
        sci: &str,
        common: &str,
        primary_q: &str,
        tracker: &mut ExecutionTracker,
    ) -> (
        Vec<SearchResultItem>,
        Vec<PageExtractionOutput>,
        Vec<SourceLink>,
        Vec<String>,
    ) {
        let (mut si, mut fp, mut es, mut errs) = self
            .collect_external_context(urls, Some(primary_q), tracker, true)
            .await;

        si.retain(|s| is_relevant_to_species(&s.title, &s.snippet, sci, common));
        fp.retain(|p| is_relevant_to_species(&p.title, &p.extracted_text, sci, common));
        es.retain(|s| {
            is_relevant_to_species(&s.title, s.snippet.as_deref().unwrap_or(""), sci, common)
        });

        // If targeted query hit throttling/irrelevant results, fall back to clean species-name lookup.
        if si.is_empty() && fp.is_empty() {
            let (si2, fp2, es2, errs2) = self
                .collect_external_context(urls, Some(sci), tracker, true)
                .await;
            si = si2
                .into_iter()
                .filter(|s| is_relevant_to_species(&s.title, &s.snippet, sci, common))
                .collect();
            fp = fp2
                .into_iter()
                .filter(|p| is_relevant_to_species(&p.title, &p.extracted_text, sci, common))
                .collect();
            es = es2
                .into_iter()
                .filter(|s| {
                    is_relevant_to_species(
                        &s.title,
                        s.snippet.as_deref().unwrap_or(""),
                        sci,
                        common,
                    )
                })
                .collect();
            errs.extend(errs2);
        }

        (si, fp, es, errs)
    }

    pub async fn run_external_research(
        &self,
        url: Option<&str>,
        query: Option<&str>,
    ) -> Result<ResearchResponse, OrchestratorError> {
        let clean_url = url
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let clean_query = query
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        if clean_url.is_none() && clean_query.is_none() {
            return Err(OrchestratorError::Validation(
                "Provide either a public website URL or a research search query.".into(),
            ));
        }

        let mut tracker = ExecutionTracker::new("external_research", &self.config.logs_dir);
        let mut search_output = None;
        let mut page_output = None;
        let mut sources = Vec::new();
        let mut errors = Vec::new();

        if let Some(ref q) = clean_query {
            match self.web_tools.search(q, 5).await {
                Ok(sr) => {
                    for item in &sr.results {
                        sources.push(SourceLink {
                            title: item.title.clone(),
                            url: Some(item.url.clone()),
                            source: Some(item.domain.clone()),
                            snippet: Some(item.snippet.clone()),
                        });
                    }
                    search_output = Some(serde_json::to_value(sr).unwrap_or(Value::Null));
                }
                Err(e) => errors.push(format!("Web search failed: {e}")),
            }
        }

        if let Some(ref u) = clean_url {
            match self.web_tools.fetch_page(u).await {
                Ok(page) => {
                    sources.push(SourceLink {
                        title: page.title.clone(),
                        url: Some(page.final_url.clone()),
                        source: Some("webpage".into()),
                        snippet: Some(page.extracted_text.chars().take(240).collect()),
                    });
                    page_output = Some(serde_json::to_value(page).unwrap_or(Value::Null));
                }
                Err(e) => errors.push(format!("Website fetch failed: {e}")),
            }
        }

        tracker.finish(
            "COMPLETED",
            "REAL_AGENT",
            "External research completed",
            None,
        );

        Ok(ResearchResponse {
            request_id: tracker.request_id,
            verified: false,
            verification_label: "EXTERNAL_PUBLIC_WEB".into(),
            privacy_notice:
                "No private health data or uploaded images were sent to external sites.".into(),
            retrieved_at: Utc::now().to_rfc3339(),
            query: clean_query,
            requested_url: clean_url,
            summary: None,
            search_result: search_output,
            page_extraction: page_output,
            sources,
            errors,
        })
    }

    fn save_artifact(&self, artifact_id: &str, resp: &ChatAnalysisResponse) {
        if fs::create_dir_all(&self.config.artifacts_dir).is_err() {
            return;
        }
        let path: PathBuf = self
            .config
            .artifacts_dir
            .join(format!("{artifact_id}.json"));
        if let Ok(text) = serde_json::to_string_pretty(resp) {
            let _ = fs::write(path, text);
        }
    }

    async fn run_gemini_with_streaming(
        &self,
        system_instruction: &str,
        turns: &[GeminiTurn],
        temperature: f32,
        max_output_tokens: u32,
        stream_req_id: &str,
        progress_tx: Option<&mpsc::UnboundedSender<StreamProgressEvent>>,
        cancel_flag: Option<&Arc<AtomicBool>>,
    ) -> Result<String, GeminiError> {
        if let Some(tx) = progress_tx {
            emit_stream_event(
                Some(tx),
                "stage",
                stream_req_id,
                "Gemini",
                "Generating response with Google Gemini...",
                None,
            );
            let (delta_tx, mut delta_rx) = mpsc::unbounded_channel::<String>();
            let tx_fwd = tx.clone();
            let req_id_fwd = stream_req_id.to_string();
            let fwd_handle = tokio::spawn(async move {
                while let Some(delta) = delta_rx.recv().await {
                    emit_stream_event(
                        Some(&tx_fwd),
                        "chunk",
                        &req_id_fwd,
                        "Gemini",
                        "",
                        Some(json!({ "delta": delta })),
                    );
                }
            });
            let res = self
                .gemini_client
                .stream_chat(
                    Some(system_instruction),
                    turns,
                    temperature,
                    max_output_tokens,
                    &delta_tx,
                    cancel_flag,
                )
                .await;
            drop(delta_tx);
            let _ = fwd_handle.await;
            res
        } else {
            self.gemini_client
                .generate_chat(
                    Some(system_instruction),
                    turns,
                    temperature,
                    max_output_tokens,
                    cancel_flag,
                )
                .await
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn enrich_a5_with_open_world_vision(
        &self,
        plant_bytes: Option<&[u8]>,
        mime_hint: Option<&str>,
        user_question: Option<&str>,
        mut r5: A5Result,
        stream_req_id: &str,
        progress_tx: Option<&mpsc::UnboundedSender<StreamProgressEvent>>,
        cancel_flag: Option<&Arc<AtomicBool>>,
        tracker: &mut ExecutionTracker,
    ) -> Result<A5Result, OrchestratorError> {
        let Some(bytes) = plant_bytes else {
            return Ok(r5);
        };
        if r5.is_unsupported_image || !self.gemini_client.is_configured() {
            return Ok(r5);
        }

        let in_391_single = r5.detected_plants.len() < 2
            && r5
                .ood_assessment
                .as_ref()
                .map(|o| o.dataset_status == "in_391_species_catalog")
                .unwrap_or(false);
        let has_uncertain_multi = r5.detected_plants.len() >= 2
            && r5
                .detected_plants
                .iter()
                .any(|p| p.is_uncertain || p.dataset_status != "in_391_species_catalog");

        if in_391_single || (r5.detected_plants.len() >= 2 && !has_uncertain_multi) {
            return Ok(r5);
        }

        emit_stream_event(
            progress_tx,
            "stage",
            stream_req_id,
            "OpenWorldVision",
            "Identifying open-world plant species with Gemini Vision...",
            None,
        );
        let broad_hint = r5
            .ood_assessment
            .as_ref()
            .and_then(|o| o.taxonomic_or_clinical_group.as_deref());

        let ow = match self
            .gemini_client
            .identify_open_world_plants(bytes, mime_hint, user_question, broad_hint, cancel_flag)
            .await
        {
            Ok(res) => res,
            Err(GeminiError::Cancelled) => {
                return Err(OrchestratorError::Cancelled(
                    "Analysis request cancelled.".into(),
                ));
            }
            Err(err) => {
                tracker.record_agent_stage(
                    "OpenWorldVision",
                    "FAILED",
                    "REAL_LLM",
                    &err.to_string(),
                    Some(&err.to_string()),
                );
                return Ok(r5);
            }
        };

        if !ow.contains_plant || ow.plants.is_empty() {
            if !ow.contains_plant {
                r5.is_unsupported_image = true;
                r5.predicted_botanical_name = None;
                r5.predicted_common_name = None;
                r5.uncertainty_note = if ow.overall_note.is_empty() {
                    "Open-world visual check indicates this image does not appear to show a plant specimen.".into()
                } else {
                    ow.overall_note.clone()
                };
            }
            tracker.record_agent_stage(
                "OpenWorldVision",
                "COMPLETED",
                "REAL_LLM",
                "No plant confirmed by open-world vision",
                None,
            );
            return Ok(r5);
        }

        let primary = &ow.plants[0];
        let best_sci = primary.scientific_name.trim().to_string();
        let best_sci_opt = if !best_sci.is_empty() {
            Some(best_sci.clone())
        } else if !primary.genus.trim().is_empty() {
            Some(format!("{} sp.", primary.genus.trim()))
        } else {
            None
        };
        let best_common_opt = if !primary.common_name.trim().is_empty() {
            Some(primary.common_name.trim().to_string())
        } else if !primary.growth_form.trim().is_empty() {
            Some(primary.growth_form.trim().to_string())
        } else {
            r5.predicted_common_name.clone()
        };

        if ow.plants.len() >= 2 {
            let mut merged = Vec::new();
            for (idx, item) in ow.plants.iter().enumerate() {
                let sci_i = if !item.scientific_name.trim().is_empty() {
                    Some(item.scientific_name.trim().to_string())
                } else if !item.genus.trim().is_empty() {
                    Some(format!("{} sp.", item.genus.trim()))
                } else {
                    None
                };
                let uncertain = item.taxonomic_certainty == "uncertain"
                    || item.taxonomic_certainty == "broad_group"
                    || sci_i.is_none();
                let in_cat = sci_i
                    .as_deref()
                    .map(|s| !self.kb.lookup_species(s).is_empty())
                    .unwrap_or(false);
                merged.push(DetectedPlantRegion {
                    plant_index: idx + 1,
                    region_label: if item.region_hint.trim().is_empty() {
                        format!("Region {}", idx + 1)
                    } else {
                        item.region_hint.clone()
                    },
                    bbox_normalized: [0.0, 0.0, 1.0, 1.0],
                    predicted_botanical_name: sci_i,
                    predicted_common_name: if item.common_name.trim().is_empty() {
                        Some(item.growth_form.clone())
                    } else {
                        Some(item.common_name.clone())
                    },
                    confidence_score: Some(item.confidence.clamp(0.05, 0.99)),
                    botanical_domain_score: r5.botanical_domain_score,
                    is_uncertain: uncertain,
                    dataset_status: if in_cat {
                        "in_391_species_catalog".into()
                    } else {
                        "outside_391_species_catalog_open_world".into()
                    },
                    taxonomic_group: if !item.family.trim().is_empty() {
                        Some(format!("Family: {} ({})", item.family, item.growth_form))
                    } else {
                        Some(item.growth_form.clone())
                    },
                    uncertainty_note: item.uncertainty_note.clone(),
                    botanical_family: if item.family.trim().is_empty() {
                        None
                    } else {
                        Some(item.family.clone())
                    },
                    medicinal_uses: None,
                    candidate_plants: Vec::new(),
                });
            }
            r5.detected_plants = merged;
        }

        if r5.predicted_botanical_name.is_none() || r5.is_uncertain {
            r5.predicted_botanical_name = best_sci_opt.clone();
            r5.predicted_common_name = best_common_opt.clone();
            r5.confidence_score = Some(primary.confidence.clamp(0.05, 0.99));
            r5.is_uncertain = primary.taxonomic_certainty == "uncertain"
                || primary.taxonomic_certainty == "broad_group";
            r5.adapter_source = "bioclip25_open_set + gemini_vision_open_world".into();
            r5.leaf_details = Some(json!({
                "matched_from": "open_world_gemini_vision + bioclip25_domain_guard",
                "dataset_status": "outside_391_species_catalog_open_world",
                "scientific_name": best_sci_opt.as_deref().unwrap_or(""),
                "common_name": best_common_opt.as_deref().unwrap_or(""),
                "botanical_family": primary.family,
                "genus": primary.genus,
                "growth_form": primary.growth_form,
                "taxonomic_group": format!("{} / {}", primary.family, primary.growth_form),
                "visible_characteristics": primary.visible_features,
                "taxonomic_certainty": primary.taxonomic_certainty,
            }));
            if let Some(ref mut ood) = r5.ood_assessment {
                ood.scientific_name = best_sci_opt.clone();
                ood.identification_result = match (&best_sci_opt, &best_common_opt) {
                    (Some(s), Some(c)) if !c.is_empty() => format!("{s} ({c})"),
                    (Some(s), _) => s.clone(),
                    (None, Some(c)) => c.clone(),
                    _ => ood.identification_result.clone(),
                };
                ood.taxonomic_or_clinical_group = Some(format!(
                    "{} ({})",
                    primary.growth_form,
                    if primary.family.is_empty() {
                        "Open-world Flora"
                    } else {
                        &primary.family
                    }
                ));
                ood.identification_method =
                    "BioCLIP 2.5 open-set domain detection + Gemini Vision open-world botanical ID"
                        .into();
                ood.dataset_status = "outside_391_species_catalog_open_world".into();
                ood.confidence_or_uncertainty = format!(
                    "Open-world vision certainty: {} ({:.1}%)",
                    primary.taxonomic_certainty,
                    primary.confidence * 100.0
                );
                if !primary.visible_features.is_empty() {
                    ood.visible_characteristics
                        .extend(primary.visible_features.clone());
                }
                if !primary.uncertainty_note.is_empty() {
                    r5.uncertainty_note = primary.uncertainty_note.clone();
                    r5.notes = primary.uncertainty_note.clone();
                } else {
                    r5.uncertainty_note = format!(
                        "Identified via open-world vision outside the 391-species catalog as {:?} ({:.1}%).",
                        best_sci_opt.as_deref().or(best_common_opt.as_deref()).unwrap_or("Unknown"),
                        primary.confidence * 100.0
                    );
                }
            }
        }
        tracker.record_agent_stage(
            "OpenWorldVision",
            "COMPLETED",
            "REAL_LLM",
            &format!(
                "Open-world ID: {:?} ({} plant region(s))",
                r5.predicted_botanical_name,
                ow.plants.len()
            ),
            None,
        );
        Ok(r5)
    }

    pub fn get_artifact(&self, artifact_id: &str) -> Result<Value, String> {
        let re = Regex::new(r"^[A-Za-z0-9_-]{4,64}$").expect("valid");
        if !re.is_match(artifact_id) {
            return Err("Invalid artifact ID format.".into());
        }
        let path = self
            .config
            .artifacts_dir
            .join(format!("{artifact_id}.json"));
        if !path.is_file() {
            return Err(format!("Artifact '{artifact_id}' not found."));
        }
        let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }
}

fn build_session_memory_summary(last_ctx: Option<&SessionAnalysisContext>) -> Option<String> {
    let ctx = last_ctx?;
    let mut lines = Vec::new();
    if let Some(ref sci) = ctx.predicted_plant {
        let common = ctx.predicted_common_name.as_deref().unwrap_or("");
        if common.is_empty() {
            lines.push(format!("Latest identified plant in session: {sci}"));
        } else {
            lines.push(format!(
                "Latest identified plant in session: {sci} ({common})"
            ));
        }
    }
    if !ctx.matched_species.is_empty() {
        lines.push(format!(
            "Catalog-matched species in session: {}",
            ctx.matched_species.join(", ")
        ));
    }
    if let Some(ref skin) = ctx.skin_top_prediction {
        lines.push(format!("Latest skin classification in session: {skin}"));
    }
    if !ctx.identified_symptoms.is_empty() {
        lines.push(format!(
            "Reported symptoms in session: {}",
            ctx.identified_symptoms.join(", ")
        ));
    }
    if !ctx.urgency_levels.is_empty() {
        lines.push(format!(
            "Triage urgency levels: {}",
            ctx.urgency_levels.join(", ")
        ));
    }
    if !ctx.red_flags.is_empty() {
        lines.push(format!(
            "Red-flag alerts recorded: {}",
            ctx.red_flags.join(", ")
        ));
    }
    if let Some(ref topic) = ctx.last_general_topic {
        lines.push(format!("Previous general conversation topic: {topic}"));
    }
    if lines.is_empty() {
        None
    } else {
        Some(lines.join("\n"))
    }
}

fn build_gemini_turns(
    history: &[ChatMessage],
    current_user_text: &str,
    current_images: Vec<GeminiImagePart>,
) -> Vec<GeminiTurn> {
    let mut prior: Vec<&ChatMessage> = history
        .iter()
        .filter(|m| !m.content.trim().is_empty())
        .rev()
        .take(14)
        .collect();
    prior.reverse();

    let mut turns = Vec::with_capacity(prior.len() + 1);
    for msg in prior {
        let role = if msg.role.eq_ignore_ascii_case("user") {
            "user".to_string()
        } else {
            "model".to_string()
        };
        let clipped = if msg.content.chars().count() > 2400 {
            let cut: String = msg.content.chars().take(2400).collect();
            format!("{cut}...")
        } else {
            msg.content.clone()
        };
        turns.push(GeminiTurn {
            role,
            text: clipped,
            images: Vec::new(),
        });
    }

    turns.push(GeminiTurn {
        role: "user".to_string(),
        text: current_user_text.trim().to_string(),
        images: current_images,
    });
    turns
}

#[allow(clippy::too_many_arguments)]
fn build_ayurvedic_system_prompt(
    last_ctx: Option<&SessionAnalysisContext>,
    a4_res: Option<&A4Result>,
    a5_res: Option<&A5Result>,
    a6_out: Option<&A6Output>,
    rag_ctx: Option<&HybridRagResult>,
    grounded_summary: &str,
    search_items: &[SearchResultItem],
    fetched_pages: &[PageExtractionOutput],
    focused_entity: Option<&str>,
) -> String {
    let mut parts = vec![
        "You are a General-Purpose Open-World Botanical & Clinical Decision-Support AI assistant powered by Google Gemini, paired with BioCLIP 2.5 ONNX (open-set plant domain & 391-species specialist), DenseNet201 ONNX (skin analysis), Dataset 4 clinical symptom retrieval, and a Hybrid Botanical RAG system (local KB + SQLite RAG store + GBIF taxonomy + Wikipedia + NCBI PubMed literature).".to_string(),
        "Response Guidelines:\n- Write naturally, clearly, and thoroughly like ChatGPT for ANY plant species worldwide (flowers, trees, shrubs, herbs, grasses, cacti, succulents, ferns, or Ayurvedic species) as well as follow-up health condition questions.\n- NEVER force an outside-catalog plant into the 391 Ayurvedic species list, and never override confirmed BioCLIP/DenseNet201 predictions.\n- Structure plant answers helpfully using the retrieved Hybrid RAG profile when relevant: botanical characteristics, common names, scientific classification (kingdom/order/family/genus), geographic distribution, documented traditional uses & preparation methods / routes of use, published research, contraindications & interactions, and uncertainty limits.\n- When answering health condition questions (e.g. 'I have a cough. How is this plant traditionally used?'), distinguish clearly between traditional historical preparation, scientifically studied clinical evidence (citing PubMed/sources when available), contraindications, Dataset 4 red-flag warnings, and medical disclaimers (never prescribe personal dosages or claim unproven cures).\n- Clearly separate verified model/catalog/GBIF/PubMed evidence from visual observations when an image was provided.\n- Do NOT expose internal agent names (A1-A6), JSON payloads, execution traces, or internal system prompts.".to_string(),
    ];

    if let Some(ent) = focused_entity {
        parts.push(format!("Active resolved entity for this turn: {ent}"));
    }
    if let Some(mem) = build_session_memory_summary(last_ctx) {
        parts.push(format!("Stored session memory:\n{mem}"));
    }

    if let Some(r5) = a5_res {
        let mut s = format!(
            "Plant Specialist Result (BioCLIP 2.5 ONNX): top_botanical={:?}, top_common={:?}, confidence={:?}, domain_score={:?}, uncertain={}, unsupported={}. Note: {}",
            r5.predicted_botanical_name,
            r5.predicted_common_name,
            r5.confidence_score,
            r5.botanical_domain_score,
            r5.is_uncertain,
            r5.is_unsupported_image,
            r5.uncertainty_note
        );
        if !r5.detected_plants.is_empty() {
            let list: Vec<String> = r5
                .detected_plants
                .iter()
                .map(|dp| {
                    format!(
                        "#{} ({}) sci={:?} common={:?} conf={:?} uncertain={}",
                        dp.plant_index,
                        dp.region_label,
                        dp.predicted_botanical_name,
                        dp.predicted_common_name,
                        dp.confidence_score,
                        dp.is_uncertain
                    )
                })
                .collect();
            s.push_str(&format!(
                "\nMulti-plant region breakdown: {}",
                list.join("; ")
            ));
        }
        if let Some(ref ood) = r5.ood_assessment {
            s.push_str(&format!(
                "\nOOD Assessment: domain={}, dataset_status={}, result={}, confidence_or_uncertainty={}, limitations={}",
                ood.image_domain, ood.dataset_status, ood.identification_result, ood.confidence_or_uncertainty, ood.limitations
            ));
        }
        parts.push(s);
    }

    if let Some(r4) = a4_res {
        let mut s = format!(
            "Symptom & Skin Specialist Result (DenseNet201 ONNX + Dataset 4): symptoms={:?}, urgency={:?}, red_flags={:?}. Notes: {}",
            r4.identified_symptoms, r4.urgency_levels, r4.red_flags, r4.notes
        );
        if let Some(ref sa) = r4.skin_analysis {
            s.push_str(&format!(
                "\nDenseNet201 skin result: top_prediction={:?}, condition_id={:?}, top_confidence={:.3}, note={}",
                sa.top_prediction, sa.top_condition_id, sa.top_confidence, sa.uncertainty_note
            ));
        }
        if let Some(ref ood) = r4.ood_assessment {
            s.push_str(&format!(
                "\nSkin OOD Assessment: domain={}, dataset_status={}, result={}, visible_features={:?}, confidence_or_uncertainty={}, limitations={}",
                ood.image_domain, ood.dataset_status, ood.identification_result, ood.visible_characteristics, ood.confidence_or_uncertainty, ood.limitations
            ));
        }
        parts.push(s);
    }

    if let Some(r6) = a6_out {
        if !r6.per_plant_mappings.is_empty() {
            let mut mlines = Vec::new();
            for p in &r6.per_plant_mappings {
                mlines.push(format!(
                    "- Plant #{} {:?} ({:?}): traditional_uses={} | evidence_status={} | contraindications={} | precautions={}",
                    p.plant_index,
                    p.scientific_name,
                    p.common_name,
                    p.traditional_uses,
                    p.evidence_status,
                    p.contraindications,
                    p.precautions.join("; ")
                ));
            }
            parts.push(format!(
                "Botanical Monograph & Safety Mapping:\n{}",
                mlines.join("\n")
            ));
        }
        if !r6.safety_notices.is_empty() {
            parts.push(format!(
                "Required Safety Notices:\n{}",
                r6.safety_notices.join("\n")
            ));
        }
    }

    if !grounded_summary.trim().is_empty() {
        parts.push(format!(
            "Verified Grounded Facts Summary:\n{}",
            summarize_concise(grounded_summary, 2000)
        ));
    }

    if !search_items.is_empty() || !fetched_pages.is_empty() {
        let mut wlines = Vec::new();
        for item in search_items.iter().take(4) {
            wlines.push(format!(
                "- [{}]({}): {}",
                item.title,
                item.url,
                summarize_concise(&item.snippet, 180)
            ));
        }
        for page in fetched_pages.iter().take(2) {
            wlines.push(format!(
                "Page '{} ({})': {}",
                page.title,
                page.final_url,
                summarize_concise(&page.extracted_text, 700)
            ));
        }
        parts.push(format!(
            "Retrieved Public Scientific/Web Sources:\n{}",
            wlines.join("\n")
        ));
    }

    if let Some(rag) = rag_ctx {
        let rag_text = format_hybrid_rag_for_prompt(rag);
        if !rag_text.trim().is_empty() {
            parts.push(format!(
                "Hybrid RAG Open-World Botanical & Clinical Dossier:\n{rag_text}"
            ));
        }
        if let Some(ref d4) = rag.symptom_dataset4 {
            if !d4.extracted_symptoms.is_empty() || !d4.red_flags.is_empty() {
                parts.push(format!(
                    "Dataset 4 Condition & Safety Screen: extracted_symptoms={:?}, urgency={:?}, red_flags={:?}",
                    d4.extracted_symptoms, d4.urgency_levels, d4.red_flags
                ));
            }
        }
    }

    parts.join("\n\n")
}

fn extract_open_world_plant_terms(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let latin_re = Regex::new(
        r"\b([A-Z][a-z]{2,}\s+(?:[a-z-]+(?:folia|flora|indica|sativa|sativum|officinalis|angustifolia|chamomilla|vulgaris|purpurea|biloba|deliciosa|sinensis|verum|globulus|canina|rubiginosa|alba|nigra|rubra|piperita|rosmarinus|nucifera|chinensis|asiatica|tenuiflorum)|sp\.|spp\.))\b",
    )
    .expect("valid");
    for cap in latin_re.captures_iter(text) {
        if let Some(m) = cap.get(1) {
            let s = m.as_str().to_string();
            if !found.contains(&s) {
                found.push(s);
            }
        }
    }

    let known_common_map: &[(&str, &str)] = &[
        ("lavender", "Lavandula angustifolia"),
        ("chamomile", "Matricaria chamomilla"),
        ("echinacea", "Echinacea purpurea"),
        ("ginkgo", "Ginkgo biloba"),
        ("ginseng", "Panax ginseng"),
        ("dandelion", "Taraxacum officinale"),
        ("valerian", "Valeriana officinalis"),
        ("elderberry", "Sambucus nigra"),
        ("peppermint", "Mentha piperita"),
        ("rosemary", "Salvia rosmarinus"),
        ("thyme", "Thymus vulgaris"),
        ("sage", "Salvia officinalis"),
        ("oregano", "Origanum vulgare"),
        ("marigold", "Calendula officinalis"),
        ("calendula", "Calendula officinalis"),
        ("sunflower", "Helianthus annuus"),
        ("rose", "Rosa"),
        ("tulip", "Tulipa"),
        ("orchid", "Orchidaceae"),
        ("cactus", "Cactaceae"),
        ("succulent", "Crassulaceae"),
        ("monstera", "Monstera deliciosa"),
        ("eucalyptus", "Eucalyptus globulus"),
        ("bamboo", "Bambusoideae"),
        ("oak", "Quercus"),
        ("maple", "Acer"),
        ("pine", "Pinus"),
        ("jasmine", "Jasminum"),
        ("lotus", "Nelumbo nucifera"),
        ("garlic", "Allium sativum"),
        ("cinnamon", "Cinnamomum verum"),
    ];
    let low = text.to_ascii_lowercase();
    for (kw, sci) in known_common_map {
        let pat = format!(r"(?i)\b{}\b", regex::escape(kw));
        if Regex::new(&pat).map(|r| r.is_match(&low)).unwrap_or(false) {
            let s = (*sci).to_string();
            if !found.iter().any(|x| x.eq_ignore_ascii_case(&s)) {
                found.push(s);
            }
        }
    }
    found
}

fn summarize_concise(raw: &str, max_chars: usize) -> String {
    let re_cite = Regex::new(r"\[\d+\]").expect("valid");
    let cleaned = re_cite.replace_all(raw, "");
    let compact: String = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.chars().count() <= max_chars {
        return compact;
    }
    let slice: String = compact.chars().take(max_chars).collect();
    if let Some(pos) = slice.rfind(". ") {
        if pos >= max_chars / 2 {
            return slice[..=pos].to_string();
        }
    }
    if let Some(pos) = slice.rfind(' ') {
        return format!("{}...", &slice[..pos]);
    }
    format!("{slice}...")
}

fn find_explicit_species(text: &str, kb: &KnowledgeBase) -> Vec<String> {
    let q_low = text.to_ascii_lowercase();
    let hints = tokenize_text(text);
    let generic_words: &[&str] = &[
        "plant", "tree", "herb", "bush", "vine", "leaf", "leaves", "shrub", "wild", "indian",
        "common", "small", "large", "great", "false", "true", "sweet", "bitter", "white", "black",
        "green", "yellow", "purple", "flower", "root", "seed", "bark",
    ];
    let mut named_plants = Vec::new();
    for sp in &kb.species {
        let name_tokens: Vec<String> = format!("{} {}", sp.scientific_name, sp.common_name)
            .to_ascii_lowercase()
            .replace(['(', ')', ','], " ")
            .split_whitespace()
            .filter(|w| w.len() >= 4 && !generic_words.contains(w))
            .map(|w| w.to_string())
            .collect();
        if q_low.contains(&sp.scientific_name.to_ascii_lowercase())
            || name_tokens.iter().any(|nt| hints.contains(nt))
        {
            if !named_plants.contains(&sp.scientific_name) {
                named_plants.push(sp.scientific_name.clone());
            }
        }
    }
    named_plants
}

fn build_plant_external_query(
    sci: &str,
    common: &str,
    focus: FollowUpFocus,
    user_q: &str,
) -> String {
    match focus {
        FollowUpFocus::PlantMedicinalUses => {
            let stop_re = Regex::new(
                r"(?i)\b(?:what|which|when|how|does|can|i|you|we|the|a|an|for|this|that|it|its|use|used|benefits?|benifits?|beficts?|advantages?|medicinal|diseases?|dieseses?|diseses?|ailments?|cure|treat|remedy|remedies|help|with|good|tell|me|of|are|is|about|any)\b",
            )
            .expect("valid");
            let specific_terms = stop_re
                .replace_all(user_q, " ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if specific_terms.len() >= 3 {
                format!("{sci} {specific_terms} medicinal properties")
            } else {
                format!("{sci} {common} medicinal uses benefits NIH")
            }
        }
        FollowUpFocus::PlantPart => {
            format!("{sci} {common} plant parts leaves bark fruit traditional uses")
        }
        FollowUpFocus::PlantLeaves => {
            format!("{sci} {common} leaf morphology botanical characteristics")
        }
        FollowUpFocus::PlantGeneral => {
            let deictic_re = Regex::new(
                r"(?i)\b(?:this|that|it|its|these|those|the\s+plant|this\s+plant|that\s+plant|tell\s+me\s+more|about)\b",
            )
            .expect("valid");
            let cleaned = deictic_re
                .replace_all(user_q, " ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if cleaned.len() >= 4 {
                format!("{sci} {common} {cleaned}")
            } else {
                format!("{sci} {common} botanical overview traditional uses")
            }
        }
        _ => format!("{sci} {common} botanical overview"),
    }
}

#[allow(clippy::too_many_arguments)]
fn is_bot_challenge_text(title: &str, text: &str) -> bool {
    let hay = format!("{title} {text}").to_ascii_lowercase();
    [
        "checking your browser",
        "recaptcha",
        "verify you are human",
        "just a moment",
        "enable javascript and cookies",
        "cloudflare",
        "access denied",
        "attention required",
    ]
    .iter()
    .any(|p| hay.contains(p))
}

fn is_relevant_to_species(title: &str, text: &str, sci: &str, common: &str) -> bool {
    if is_bot_challenge_text(title, text) {
        return false;
    }
    let hay = format!("{title} {text}").to_ascii_lowercase();
    let sci_low = sci.to_ascii_lowercase();
    let genus = sci_low.split_whitespace().next().unwrap_or("");
    let common_word = common
        .to_ascii_lowercase()
        .replace(['(', ')', ','], " ")
        .split_whitespace()
        .find(|w| w.len() >= 4)
        .unwrap_or("")
        .to_string();
    hay.contains(&sci_low)
        || (!genus.is_empty() && hay.contains(genus))
        || (!common_word.is_empty() && hay.contains(&common_word))
}

fn build_context_aware_botanical_answer(
    _user_q: &str,
    resolved: &ResolvedContext,
    a6: &A6Output,
    kb: &KnowledgeBase,
    last_ctx: Option<&SessionAnalysisContext>,
    live_a5: Option<&A5Result>,
    search_items: &[SearchResultItem],
    fetched_pages: &[PageExtractionOutput],
    fallback_summary: &str,
) -> String {
    let Some(rec) = a6.matched_records.first() else {
        return fallback_summary.to_string();
    };
    let leaf_meta = kb.lookup_leaf_by_species(&rec.scientific_name);
    let plant_label = if rec.common_name.is_empty() {
        rec.scientific_name.clone()
    } else {
        format!("{} ({})", rec.scientific_name, rec.common_name)
    };

    let mut sections: Vec<String> = Vec::new();
    let conf_note = if let Some(p5) = live_a5 {
        p5.confidence_score
            .map(|s| format!(" ({:.1}%)", s * 100.0))
            .unwrap_or_default()
    } else {
        last_ctx
            .and_then(|c| c.plant_identification.as_ref())
            .and_then(|v| {
                let b = v.get("predicted_botanical_name").and_then(|x| x.as_str())?;
                if b.eq_ignore_ascii_case(&rec.scientific_name) {
                    let s = v.get("confidence_score").and_then(|x| x.as_f64())?;
                    Some(format!(" ({:.1}%)", s * 100.0))
                } else {
                    None
                }
            })
            .unwrap_or_default()
    };

    let uses = if rec.medicinal_uses.is_empty() {
        "No medicinal uses recorded locally"
    } else {
        rec.medicinal_uses.as_str()
    };

    match resolved.focus {
        FollowUpFocus::PlantLeaves => {
            let color = leaf_meta
                .map(|m| m.leaf_color.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Not listed");
            sections.push(format!(
                "{plant_label}{conf_note} — Leaves: shape: {}; margin: {}; texture: {}; color: {}.",
                if rec.leaf_shape.is_empty() {
                    "Unlisted"
                } else {
                    &rec.leaf_shape
                },
                if rec.leaf_margin.is_empty() {
                    "Unlisted"
                } else {
                    &rec.leaf_margin
                },
                if rec.leaf_texture.is_empty() {
                    "Unlisted"
                } else {
                    &rec.leaf_texture
                },
                color,
            ));
        }
        FollowUpFocus::PlantPart => {
            let part = leaf_meta
                .map(|m| m.plant_part.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Leaves");
            sections.push(format!(
                "{plant_label}{conf_note} — Documented part: {part}.\nTraditional uses: {uses} (educational reference only, no dosing/ingestion advice)."
            ));
        }
        FollowUpFocus::PlantMedicinalUses => {
            sections.push(format!(
                "{plant_label}{conf_note} — Traditional uses: {uses}."
            ));
            sections.push(
                "• Disease cure note: It is NOT a proven medical cure; studies look only at supportive/traditional roles.\n• Emergency warning: For severe or urgent symptoms (chest pain, breathing trouble, high fever, rapid worsening), seek immediate medical care rather than herbal remedies."
                    .into(),
            );
        }
        _ => {
            sections.push(format!(
                "{plant_label}{conf_note} — Traditional uses: {uses}. Leaves: {}, {}.",
                if rec.leaf_shape.is_empty() {
                    "Unlisted"
                } else {
                    &rec.leaf_shape
                },
                if rec.leaf_texture.is_empty() {
                    "Unlisted"
                } else {
                    &rec.leaf_texture
                },
            ));
        }
    }

    let clean_page = fetched_pages.iter().find(|p| {
        is_relevant_to_species(
            &p.title,
            &p.extracted_text,
            &rec.scientific_name,
            &rec.common_name,
        )
    });
    if let Some(page0) = clean_page {
        let page_txt = summarize_concise(&page0.extracted_text, 220);
        if !page_txt.is_empty() {
            sections.push(format!("• Research note ({}): {page_txt}", page0.title));
        }
    } else if let Some(first_ext) = search_items.iter().find(|s| {
        is_relevant_to_species(&s.title, &s.snippet, &rec.scientific_name, &rec.common_name)
    }) {
        let ext_snip = summarize_concise(&first_ext.snippet, 200);
        if !ext_snip.is_empty() {
            sections.push(format!("• Research note ({}): {ext_snip}", first_ext.title));
        }
    }

    sections.join("\n")
}

fn build_context_aware_symptom_answer(
    _user_q: &str,
    resolved: &ResolvedContext,
    last_ctx: Option<&SessionAnalysisContext>,
    a6: &A6Output,
) -> String {
    let mut sections: Vec<String> = Vec::new();
    let Some(ctx) = last_ctx else {
        return "No active skin or symptom context found in this session.".into();
    };

    match resolved.focus {
        FollowUpFocus::SkinConditionMeaning => {
            if let Some(ref sa) = ctx.skin_identification {
                let name = sa
                    .get("top_prediction")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Unknown");
                let conf = sa
                    .get("top_confidence")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                let group = sa
                    .get("clinical_group")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Unlisted");
                let features = sa
                    .get("differential_predictions")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|d| d.get("typical_visible_features"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("See dermatologist for visual evaluation");
                let clarif = sa
                    .get("differential_predictions")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|d| d.get("clarifying_symptom_question"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                sections.push(format!(
                    "Condition Context (from your uploaded skin image): {name} ({:.1}% visual match; clinical group: {group}).",
                    conf * 100.0
                ));
                sections.push(format!(
                    "What This Category Represents:\n- Typical visible features in the 12-class DenseNet201 catalog: {features}{}",
                    if clarif.is_empty() { String::new() } else { format!("\n- Clinical assessment question: {clarif}") }
                ));
            }
            sections.push("Safety Note: Visual model outputs are decision-support only and not a confirmed medical diagnosis. Please consult a clinician for evaluation.".into());
        }
        FollowUpFocus::SkinRedFlags | FollowUpFocus::SymptomRedFlags => {
            let cond = ctx
                .skin_top_prediction
                .as_deref()
                .map(|s| format!("Skin condition context: {s}"))
                .unwrap_or_else(|| {
                    format!(
                        "Symptom context: {}",
                        if ctx.identified_symptoms.is_empty() {
                            "reported symptoms".into()
                        } else {
                            ctx.identified_symptoms.join(", ")
                        }
                    )
                });
            sections.push(cond);
            if !ctx.urgency_levels.is_empty() {
                sections.push(format!(
                    "Dataset Triage Urgency Indicators: {}.",
                    ctx.urgency_levels.join(", ")
                ));
            }
            if !ctx.red_flags.is_empty() {
                sections.push(format!(
                    "Warning Signs / Red Flags to Watch Out For (from 1,700-record symptom dataset):\n- {}",
                    ctx.red_flags.join("\n- ")
                ));
            } else {
                sections.push(
                    "General Warning Signs to Watch Out For:\n- Rapidly spreading redness, severe pain, warmth, pus/oozing, fever, swelling of face/lips, difficulty breathing, or symptoms worsening despite rest.\n- Seek prompt clinical or urgent medical evaluation if any of these occur."
                        .into(),
                );
            }
        }
        FollowUpFocus::SkinBotanicalSupport => {
            if let Some(ref spred) = ctx.skin_top_prediction {
                sections.push(format!("Follow-up Botanical Reference for {spred}:"));
            }
            if !a6.matched_records.is_empty() {
                let items: Vec<String> = a6
                    .matched_records
                    .iter()
                    .take(3)
                    .map(|r| {
                        format!(
                            "- {} ({}): {}",
                            r.scientific_name, r.common_name, r.medicinal_uses
                        )
                    })
                    .collect();
                sections.push(format!(
                    "Traditional Catalog Entries (non-curative research references):\n{}",
                    items.join("\n")
                ));
            } else {
                sections
                    .push("No direct botanical catalog match was found for this condition.".into());
            }
        }
        _ => {
            if !ctx.identified_symptoms.is_empty() {
                sections.push(format!(
                    "Active Symptom Context: {}. Urgency: {}.",
                    ctx.identified_symptoms.join(", "),
                    if ctx.urgency_levels.is_empty() {
                        "unspecified".into()
                    } else {
                        ctx.urgency_levels.join(", ")
                    }
                ));
            }
            if !ctx.red_flags.is_empty() {
                sections.push(format!("Red flags: {}", ctx.red_flags.join("; ")));
            }
        }
    }

    sections.join("\n\n")
}
