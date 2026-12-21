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

use crate::agents::a1::run_a1;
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
use crate::db::{Database, SessionAnalysisContext, UploadedImageRef};
use crate::knowledge::{tokenize_text, KnowledgeBase};
use crate::logging::ExecutionTracker;
use crate::models::bioclip::BioClipEngine;
use crate::models::skin::SkinEngine;
use crate::qa::answer_deterministic;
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
        Self {
            config,
            db,
            kb,
            skin_engine,
            bioclip_engine,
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
        let mut tracker = ExecutionTracker::new("pending_a1_routing", &self.config.logs_dir);
        let stream_req_id = client_request_id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| tracker.request_id.clone());

        if is_cancelled(cancel_flag.as_ref()) {
            tracker.finish("CANCELLED", "REAL_AGENT", "Request cancelled before start", None);
            return Err(OrchestratorError::Cancelled("Analysis request cancelled.".into()));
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
            tracker.finish("CANCELLED", "REAL_AGENT", "Cancelled after input validation", None);
            return Err(OrchestratorError::Cancelled("Analysis request cancelled.".into()));
        }

        let history = self.db.get_messages(&cid).await.unwrap_or_default();
        let last_ctx = self.db.get_last_analysis_context(&cid).await.unwrap_or(None);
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
                    resolved.resolved_entity_kind.as_deref().unwrap_or("unknown"),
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
        let preferred_lang_hint = context_json
            .as_ref()
            .and_then(|v| v.get("preferred_language"))
            .and_then(|v| v.as_str());
        let reply_lang = match preferred_lang_hint {
            Some("Telugu") | Some("te") | Some("telugu") => "Telugu",
            Some("Hindi") | Some("hi") | Some("hindi") => "Hindi",
            Some("English") | Some("en") | Some("english") => "English",
            _ => crate::agy::detect_user_language(&raw_text),
        };
        let wants_prep = crate::agy::is_preparation_or_treatment_query(&raw_text);
        let lang_rule = match reply_lang {
            "Telugu" => "IMPORTANT: Reply cleanly and naturally in Telugu (తెలుగు script). You may include botanical Latin names in parentheses.",
            "Hindi" => "IMPORTANT: Reply cleanly and naturally in Hindi (देवनागरी script). You may include botanical Latin names in parentheses.",
            _ => "Reply cleanly and concisely in English.",
        };

        // 1. General Questions (Deterministic Local QA -> Antigravity Host `agy` fallback)
        if effective_routing == "general_chat" {
            emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "DeterministicQA", "Checking local knowledge base...", None);
            let user_q = raw_text.clone();
            let qa = answer_deterministic(&user_q, &history, last_ctx.as_ref());
            let mut sources = Vec::new();
            let mut answer = qa.answer.clone();
            let mut flow = vec!["A1".to_string(), "DeterministicQA".to_string()];
            let mut used_agy = false;

            if (!qa.answered_locally || wants_prep || reply_lang != "English") && crate::agy::is_agy_available() {
                emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "AntigravityHost", "Asking Antigravity host (agy)...", None);
                tracker.record_agent_stage("AntigravityHost", "STARTED", "REAL_AGENT", "Escalating general_chat/multilingual/preparation query to Antigravity host (agy)", None);
                let recent_hist = history
                    .iter()
                    .rev()
                    .take(6)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .map(|m| format!("{}: {}", m.role, m.content))
                    .collect::<Vec<_>>()
                    .join("\n");
                let ctx_summary = last_ctx.as_ref().map(|c| format!(
                    "Active session plant: {:?} ({:?}), skin prediction: {:?}, symptoms: {:?}",
                    c.predicted_plant, c.predicted_common_name, c.skin_top_prediction, c.identified_symptoms
                )).unwrap_or_default();
                let prompt = format!(
                    "You are AUSHIQ (Nature Meets Intelligence), an AI-Powered Ayurvedic Intelligence host. Answer the user's question directly, accurately, and concisely.\n\
                    {lang_rule}\n\
                    If the user asks how to treat a disease or prepare an herb (paste/lepa, grinding, juice/swarasa, decoction/kashayam, drinking vs external use), explain traditional Ayurvedic preparation and usage clearly along with explicit patch-test, toxicity, and medical safety precautions.\n\
                    Session context: {ctx_summary}\n\nRecent conversation:\n{recent_hist}\n\nUser question: {user_q}"
                );
                match crate::agy::ask_antigravity(&prompt, &[], &self.config.project_root, None, 45).await {
                    Ok(agy_res) => {
                        answer = agy_res.response;
                        used_agy = true;
                        flow.push("AntigravityHost".into());
                        tracker.record_agent_stage("AntigravityHost", "COMPLETED", "REAL_AGENT", "Antigravity host answered general query", None);
                    }
                    Err(e) => {
                        tracker.record_agent_stage("AntigravityHost", "FAILED", "REAL_AGENT", &e, Some(&e));
                    }
                }
            }

            if (!qa.answered_locally && !used_agy) || use_web_search || a1_out.needs_web_search {
                let search_q = if qa.category == "general_followup_web" {
                    format!(
                        "{} details overview",
                        qa.topic.as_deref().unwrap_or(&user_q)
                    )
                } else {
                    user_q.clone()
                };
                tracker.record_agent_stage("WebSearch", "STARTED", "REAL_AGENT", "Searching public web", None);
                match self.web_tools.search(&search_q, 4).await {
                    Ok(sr) => {
                        for item in sr.results.iter().take(3) {
                            sources.push(SourceLink {
                                title: item.title.clone(),
                                url: Some(item.url.clone()),
                                source: Some(item.domain.clone()),
                                snippet: Some(summarize_concise(&item.snippet, 140)),
                            });
                        }
                        if !qa.answered_locally {
                            if !sr.results.is_empty() {
                                flow.push("WebSearch".into());
                                let mut fetched_summary = None;
                                if let Some(first) = sr.results.first() {
                                    if let Ok(page) = self.web_tools.fetch_page(&first.url).await {
                                        flow.push("WebsiteReader".into());
                                        let char_cap = if matches!(resolved.focus, FollowUpFocus::GeneralDetail) {
                                            520
                                        } else {
                                            320
                                        };
                                        let short_txt = summarize_concise(&page.extracted_text, char_cap);
                                        if !short_txt.is_empty() {
                                            fetched_summary = Some((page.title, short_txt));
                                        }
                                    }
                                }
                                answer = if let Some((title, summary)) = fetched_summary {
                                    format!("{title}\n{summary}")
                                } else if let Some(first) = sr.results.first() {
                                    let short_snip = summarize_concise(&first.snippet, 260);
                                    format!("{}\n{}", first.title, short_snip)
                                } else {
                                    "No concise web summary could be extracted.".into()
                                };
                            } else {
                                answer = "No local rule matched this question and web search returned no results.".into();
                            }
                        }
                        tracker.record_agent_stage("WebSearch", "COMPLETED", "REAL_AGENT", &format!("Found {} results", sr.results.len()), None);
                    }
                    Err(e) => {
                        tracker.record_agent_stage("WebSearch", "FAILED", "REAL_AGENT", &e.to_string(), Some(&e.to_string()));
                        if !qa.answered_locally && !used_agy {
                            answer = format!(
                                "I do not have a predefined local rule for this question, and web search could not complete ({e})."
                            );
                        }
                    }
                }
            }

            if is_cancelled(cancel_flag.as_ref()) {
                tracker.finish("CANCELLED", "REAL_AGENT", "Cancelled during general_chat", None);
                return Err(OrchestratorError::Cancelled("Analysis request cancelled.".into()));
            }
            let mut next_ctx = last_ctx.clone().unwrap_or_default();
            next_ctx.routing_mode = Some("general_chat".into());
            next_ctx.previous_intent = Some("general_chat".into());
            if let Some(t) = qa.topic.clone() {
                if t != "arithmetic" {
                    next_ctx.last_general_topic = Some(t.clone());
                    if !next_ctx.entities.contains(&t) {
                        next_ctx.entities.insert(0, t);
                    }
                }
            } else if !user_q.is_empty() && !next_ctx.last_general_topic.is_some() {
                next_ctx.last_general_topic = Some(user_q.clone());
            }
            next_ctx.last_assistant_answer = Some(answer.clone());
            if !sources.is_empty() {
                next_ctx.last_sources = sources.iter().filter_map(|s| s.url.clone()).collect();
            }
            let _ = self.db.set_last_analysis_context(&cid, &next_ctx).await;

            tracker.finish("COMPLETED", "REAL_AGENT", "Completed general_chat", None);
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
                llm_provider: if used_agy { "antigravity_cli (agy)".into() } else { "deterministic_local_qa".into() },
                llm_configured: true,
                execution_mode: "REAL_AGENT".into(),
                execution_flow: flow,
                execution_trace: tracker.to_value(),
                agents: json!({"a1_input_processing": a1_out}),
            };
            self.persist_turn_with_cards(&cid, &user_q, &a1_out, &resp).await;
            self.save_artifact(&artifact_id, &resp);
            return Ok(resp);
        }

        // 2. External Research (Public URL or explicit web research)
        if effective_routing == "external_research" {
            emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "WebSearch", "Retrieving public web sources...", None);
            let user_q = a1_out.symptoms_text.clone().unwrap_or_default();
            let (search_items, fetched_pages, sources, errors) = self
                .collect_external_context(&a1_out.detected_urls, if a1_out.detected_urls.is_empty() { Some(user_q.as_str()) } else { None }, &mut tracker, true)
                .await;
            if is_cancelled(cancel_flag.as_ref()) {
                tracker.finish("CANCELLED", "REAL_AGENT", "Cancelled during external_research", None);
                return Err(OrchestratorError::Cancelled("Analysis request cancelled.".into()));
            }
            let answer = if let Some(p0) = fetched_pages.first() {
                format!(
                    "{}\n{}",
                    p0.title,
                    summarize_concise(&p0.extracted_text, 480)
                )
            } else if let Some(s0) = search_items.first() {
                format!("{}\n{}", s0.title, summarize_concise(&s0.snippet, 280))
            } else {
                format!("No public webpage content could be retrieved. Errors: {}", errors.join("; "))
            };
            tracker.finish("COMPLETED", "REAL_AGENT", "Completed external_research", None);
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
                llm_provider: "none".into(),
                llm_configured: false,
                execution_mode: "REAL_AGENT".into(),
                execution_flow: vec!["A1".into(), if a1_out.detected_urls.is_empty() { "WebSearch".into() } else { "WebsiteReader".into() }],
                execution_trace: tracker.to_value(),
                agents: json!({"a1_input_processing": a1_out}),
            };
            self.persist_turn_with_cards(&cid, &user_q, &a1_out, &resp).await;
            self.save_artifact(&artifact_id, &resp);
            return Ok(resp);
        }

        // 3. Text-only Botanical Query & Plant Follow-ups: A1 -> A6 -> A3
        if effective_routing == "botanical_query" {
            emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "A6", "Querying botanical catalog...", None);
            let user_q = raw_text.clone();
            let mut named_plants = explicit_named_plants.clone();
            if named_plants.is_empty() && !resolved.target_plants.is_empty() {
                named_plants = resolved.target_plants.clone();
            }
            if named_plants.is_empty() {
                if let Some(ref lc) = last_ctx {
                    if let Some(ref p) = lc.predicted_plant {
                        named_plants.push(p.clone());
                    } else if !lc.matched_species.is_empty() {
                        named_plants.extend(lc.matched_species.clone());
                    }
                }
            }

            let a6_out = run_a6(None, None, &named_plants, &self.kb, Some(&mut tracker));
            let need_ext_for_plant = use_web_search
                || a1_out.needs_web_search
                || (resolved.is_followup && !named_plants.is_empty());

            let (search_items, fetched_pages, ext_sources, _) = if need_ext_for_plant && !named_plants.is_empty() {
                let primary_sci = &named_plants[0];
                let common = a6_out
                    .matched_records
                    .first()
                    .map(|r| r.common_name.as_str())
                    .unwrap_or("");
                let clean_bot_q = build_plant_external_query(primary_sci, common, resolved.focus, &user_q);
                self.collect_species_external_context(&a1_out.detected_urls, primary_sci, common, &clean_bot_q, &mut tracker)
                    .await
            } else if use_web_search || a1_out.needs_web_search {
                self.collect_external_context(&a1_out.detected_urls, Some(&user_q), &mut tracker, true)
                    .await
            } else {
                (Vec::new(), Vec::new(), Vec::new(), Vec::new())
            };

            if is_cancelled(cancel_flag.as_ref()) {
            tracker.finish("CANCELLED", "REAL_AGENT", "Cancelled prior to final assembly", None);
            return Err(OrchestratorError::Cancelled("Analysis request cancelled.".into()));
        }

        emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "A3", "Assembling grounded explanation...", None);
        let a3_out = run_a3(&a1_out, None, None, &a6_out, &search_items, &fetched_pages, Some(&mut tracker));
            let mut answer = build_context_aware_botanical_answer(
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
            let mut used_agy_bot = false;
            if (a6_out.matched_records.is_empty() || wants_prep || reply_lang != "English") && crate::agy::is_agy_available() {
                emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "AntigravityHost", "Asking Antigravity host (agy) for botanical & preparation guidance...", None);
                tracker.record_agent_stage("AntigravityHost", "STARTED", "REAL_AGENT", "Consulting Antigravity host (agy) for botanical/preparation/multilingual response", None);
                let local_kb_summary = a6_out
                    .matched_records
                    .iter()
                    .take(3)
                    .map(|r| format!("{} ({}): uses={}, conditions={}", r.scientific_name, r.common_name, r.medicinal_uses, r.health_conditions))
                    .collect::<Vec<_>>()
                    .join("\n");
                let prior_skin = last_ctx
                    .as_ref()
                    .and_then(|c| c.skin_top_prediction.as_deref())
                    .unwrap_or("none");
                let prior_syms = last_ctx
                    .as_ref()
                    .map(|c| c.identified_symptoms.join(", "))
                    .unwrap_or_default();
                let prompt = format!(
                    "You are the Ayurvedic & Botanical AI Assistant.\n\
                    {lang_rule}\n\
                    User question: {user_q}\n\
                    Matched local 391-species catalog records:\n{local_kb_summary}\n\
                    Session skin condition / symptoms: {prior_skin} | {prior_syms}\n\
                    Answer thoroughly yet concisely: cover traditional Ayurvedic preparation methods when asked (such as grinding fresh leaves into a soothing topical paste/lepa, extracting juice/swarasa, or decoction/kashayam), distinguish external skin application vs oral use clearly, state toxic/contraindicated parts clearly (e.g. never ingest castor/ricinus seeds or irritate open wounds), and include a brief medical safety notice."
                );
                if let Ok(agy_res) = crate::agy::ask_antigravity(&prompt, &[], &self.config.project_root, None, 45).await {
                    if reply_lang != "English" || a6_out.matched_records.is_empty() {
                        answer = agy_res.response;
                    } else {
                        answer = format!("{}\n\n---\n**Ayurvedic Preparation & Treatment Guidance (`agy`):**\n{}", answer, agy_res.response);
                    }
                    used_agy_bot = true;
                    tracker.record_agent_stage("AntigravityHost", "COMPLETED", "REAL_AGENT", "Antigravity host answered botanical/preparation query", None);
                }
            }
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

            if is_cancelled(cancel_flag.as_ref()) {
                tracker.finish("CANCELLED", "REAL_AGENT", "Cancelled during botanical_query", None);
                return Err(OrchestratorError::Cancelled("Analysis request cancelled.".into()));
            }
            let mut next_ctx = last_ctx.clone().unwrap_or_default();
            next_ctx.routing_mode = Some("botanical_query".into());
            next_ctx.previous_intent = Some("botanical_query".into());
            let new_species: Vec<String> = a6_out
                .matched_records
                .iter()
                .map(|r| r.scientific_name.clone())
                .collect();
            if !new_species.is_empty() {
                next_ctx.matched_species = new_species.clone();
                for s in new_species {
                    if !next_ctx.entities.contains(&s) {
                        next_ctx.entities.insert(0, s);
                    }
                }
            }
            next_ctx.last_assistant_answer = Some(answer.clone());
            let _ = self.db.set_last_analysis_context(&cid, &next_ctx).await;

            tracker.finish("COMPLETED", "REAL_AGENT", "Completed botanical_query", None);
            let mut flow = vec!["A1".into(), "A6".into(), "A3".into()];
            if !search_items.is_empty() {
                flow.insert(2, "WebSearch".into());
            }
            if used_agy_bot {
                flow.push("AntigravityHost".into());
            }
            let artifact_id = format!("run_{}", &Uuid::new_v4().simple().to_string()[..12]);
            let resp = ChatAnalysisResponse {
                request_id: tracker.request_id.clone(),
                artifact_id: artifact_id.clone(),
                conversation_id: cid.clone(),
                created_at: Utc::now().to_rfc3339(),
                routing_mode: "botanical_query".into(),
                answer,
                plant_identification: None,
                symptom_analysis: None,
                knowledge_mapping: Some(serde_json::to_value(&a6_out).unwrap_or(Value::Null)),
                sources,
                safety_notices: a3_out.safety_notices.clone(),
                llm_provider: if used_agy_bot { "antigravity_cli (agy)".into() } else { "none".into() },
                llm_configured: used_agy_bot,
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
            self.persist_turn_with_cards(&cid, &user_q, &a1_out, &resp).await;
            self.save_artifact(&artifact_id, &resp);
            return Ok(resp);
        }

        // 3b. Skin & Symptom Follow-up Questions (using stored session analysis + A6/A3)
        if effective_routing == "symptoms_followup" {
            emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "A6", "Resolving symptom context & safety notes...", None);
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
                skin_condition_ids: c
                    .skin_top_condition_id
                    .clone()
                    .into_iter()
                    .collect(),
                urgency_levels: c.urgency_levels.clone(),
                red_flags: c.red_flags.clone(),
                candidate_categories: Vec::new(),
                fusion_report: None,
                notes: "Resolved from stored session context".into(),
            });
            let a6_out = run_a6(dummy_a4.as_ref(), None, &[], &self.kb, Some(&mut tracker));
            if is_cancelled(cancel_flag.as_ref()) {
            tracker.finish("CANCELLED", "REAL_AGENT", "Cancelled prior to final assembly", None);
            return Err(OrchestratorError::Cancelled("Analysis request cancelled.".into()));
        }

        emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "A3", "Assembling grounded explanation...", None);
        let a3_out = run_a3(&a1_out, dummy_a4.as_ref(), None, &a6_out, &[], &[], Some(&mut tracker));
            let mut answer = build_context_aware_symptom_answer(&user_q, &resolved, ctx_ref, &a6_out);
            let mut used_agy_sym = false;
            if (wants_prep || reply_lang != "English" || a6_out.matched_records.is_empty()) && crate::agy::is_agy_available() {
                emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "AntigravityHost", "Asking Antigravity host (agy) for treatment & preparation guidance...", None);
                tracker.record_agent_stage("AntigravityHost", "STARTED", "REAL_AGENT", "Consulting Antigravity host (agy) for symptoms follow-up", None);
                let ctx_plant = ctx_ref.and_then(|c| c.predicted_plant.as_deref()).unwrap_or("none");
                let ctx_skin = ctx_ref.and_then(|c| c.skin_top_prediction.as_deref()).unwrap_or("none");
                let ctx_syms = ctx_ref.map(|c| c.identified_symptoms.join(", ")).unwrap_or_default();
                let kb_refs = a6_out
                    .matched_records
                    .iter()
                    .take(3)
                    .map(|r| format!("{} ({}): uses={}, conditions={}", r.scientific_name, r.common_name, r.medicinal_uses, r.health_conditions))
                    .collect::<Vec<_>>()
                    .join("\n");
                let prompt = format!(
                    "You are the Ayurvedic & Clinical Assistant.\n\
                    {lang_rule}\n\
                    User follow-up question: {user_q}\n\
                    Session context: Identified plant={ctx_plant}, Skin condition={ctx_skin}, Symptoms={ctx_syms}\n\
                    Catalog herbal notes:\n{kb_refs}\n\n\
                    Give clear, practical educational guidance covering traditional Ayurvedic preparations (e.g. grinding herb into fresh paste/lepa for topical relief vs juice/decoction precautions), patch-testing, toxic parts/red-flag warnings, and when to consult a dermatologist/doctor."
                );
                if let Ok(agy_res) = crate::agy::ask_antigravity(&prompt, &[], &self.config.project_root, None, 45).await {
                    if reply_lang != "English" || wants_prep {
                        answer = agy_res.response;
                    } else {
                        answer = format!("{}\n\n---\n**Antigravity Host Guidance (`agy`):**\n{}", answer, agy_res.response);
                    }
                    used_agy_sym = true;
                    tracker.record_agent_stage("AntigravityHost", "COMPLETED", "REAL_AGENT", "Antigravity host answered symptoms follow-up", None);
                }
            }
            let sources: Vec<SourceLink> = a6_out
                .source_references
                .iter()
                .map(|r| SourceLink {
                    title: r.clone(),
                    url: None,
                    source: Some("dataset_catalog".into()),
                    snippet: None,
                })
                .collect();

            if is_cancelled(cancel_flag.as_ref()) {
                tracker.finish("CANCELLED", "REAL_AGENT", "Cancelled during symptoms_followup", None);
                return Err(OrchestratorError::Cancelled("Analysis request cancelled.".into()));
            }
            let mut next_ctx = last_ctx.clone().unwrap_or_default();
            next_ctx.routing_mode = Some("symptoms_followup".into());
            next_ctx.previous_intent = Some("symptoms_followup".into());
            next_ctx.last_assistant_answer = Some(answer.clone());
            let _ = self.db.set_last_analysis_context(&cid, &next_ctx).await;

            tracker.finish("COMPLETED", "REAL_AGENT", "Completed context-aware symptoms_followup", None);
            let mut sym_flow = vec!["A1".into(), "A6".into(), "A3".into()];
            if used_agy_sym {
                sym_flow.push("AntigravityHost".into());
            }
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
                llm_provider: if used_agy_sym { "antigravity_cli (agy)".into() } else { "none".into() },
                llm_configured: used_agy_sym,
                execution_mode: "REAL_AGENT".into(),
                execution_flow: sym_flow,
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
            self.persist_turn_with_cards(&cid, &user_q, &a1_out, &resp).await;
            self.save_artifact(&artifact_id, &resp);
            return Ok(resp);
        }

        // 4. Multimodal Ayurvedic Pipeline: A1 -> A2 -> (A4 / A5 / A4+A5) -> A6 -> A3
        emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "A2", "Preprocessing image tensors and extracting context...", None);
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
            tracker.finish("CANCELLED", "REAL_AGENT", "Cancelled after A2 preprocessing", None);
            return Err(OrchestratorError::Cancelled("Analysis request cancelled.".into()));
        }

        let (a4_res, a5_res, flow): (Option<A4Result>, Option<A5Result>, Vec<String>) =
            if a1_out.routing_mode == "plant_only" {
                emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "A5", "Identifying plant with BioCLIP 2.5...", None);
                tracker.record_agent_stage("A4", "COMPLETED", "SKIPPED", "Skipped A4 for plant_only", None);
                let payload = a2_bundle.output.a5_payload.clone().expect("a5 payload");
                let bytes = a2_bundle.plant_image_bytes.clone();
                let engine = self.bioclip_engine.clone();
                let kb = self.kb.clone();
                let r5 = tokio::task::spawn_blocking(move || {
                    run_a5(&payload, bytes.as_deref(), engine.as_deref(), &kb, None)
                })
                .await
                .map_err(|e| OrchestratorError::Internal(e.to_string()))?
                .map_err(OrchestratorError::ModelUnavailable)?;
                tracker.record_agent_stage("A5", "COMPLETED", "REAL_MODEL", &r5.notes, None);
                (None, Some(r5), vec!["A1".into(), "A2".into(), "A5".into(), "A6".into(), "A3".into()])
            } else if a1_out.routing_mode == "symptoms_only" {
                emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "A4", "Analyzing symptoms & skin features (DenseNet201 + OOD)...", None);
                let payload = a2_bundle.output.a4_payload.clone().expect("a4 payload");
                let bytes = a2_bundle.skin_image_bytes.clone();
                let engine = self.skin_engine.clone();
                let bio = self.bioclip_engine.clone();
                let kb = self.kb.clone();
                let r4 = tokio::task::spawn_blocking(move || {
                    let skin_obs = bytes
                        .as_deref()
                        .zip(bio.as_deref())
                        .and_then(|(b, be)| be.observe_domain_bytes(b).ok());
                    run_a4(&payload, bytes.as_deref(), engine.as_deref(), skin_obs.as_ref(), &kb, None)
                })
                .await
                .map_err(|e| OrchestratorError::Internal(e.to_string()))?
                .map_err(OrchestratorError::ModelUnavailable)?;
                tracker.record_agent_stage("A4", "COMPLETED", &r4.execution_mode, &r4.notes, None);
                tracker.record_agent_stage("A5", "COMPLETED", "SKIPPED", "Skipped A5 for symptoms_only", None);
                (Some(r4), None, vec!["A1".into(), "A2".into(), "A4".into(), "A6".into(), "A3".into()])
            } else {
                emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "A4+A5", "Running BioCLIP 2.5 plant & DenseNet201 skin models...", None);
                let p4 = a2_bundle.output.a4_payload.clone().expect("a4 payload");
                let b4 = a2_bundle.skin_image_bytes.clone();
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
                    run_a4(&p4, b4.as_deref(), e4.as_deref(), skin_obs.as_ref(), &kb4, None)
                });
                let h5 = tokio::task::spawn_blocking(move || {
                    run_a5(&p5, b5.as_deref(), e5.as_deref(), &kb5, None)
                });
                let (res4, res5) = tokio::join!(h4, h5);
                let r4 = res4
                    .map_err(|e| OrchestratorError::Internal(e.to_string()))?
                    .map_err(OrchestratorError::ModelUnavailable)?;
                let r5 = res5
                    .map_err(|e| OrchestratorError::Internal(e.to_string()))?
                    .map_err(OrchestratorError::ModelUnavailable)?;
                tracker.record_agent_stage("A4", "COMPLETED", &r4.execution_mode, &r4.notes, None);
                tracker.record_agent_stage("A5", "COMPLETED", "REAL_MODEL", &r5.notes, None);
                (Some(r4), Some(r5), vec!["A1".into(), "A2".into(), "A4 + A5".into(), "A6".into(), "A3".into()])
            };

        if is_cancelled(cancel_flag.as_ref()) {
            tracker.finish("CANCELLED", "REAL_AGENT", "Cancelled after model inference", None);
            return Err(OrchestratorError::Cancelled("Analysis request cancelled.".into()));
        }

        emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "A6", "Cross-checking botanical catalog & safety rules...", None);
        let a6_out = run_a6(a4_res.as_ref(), a5_res.as_ref(), &[], &self.kb, Some(&mut tracker));

        let mut flow = flow;
        let user_question_opt = a1_out
            .symptoms_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let valid_plant_name = a5_res
            .as_ref()
            .filter(|p| !p.is_unsupported_image)
            .and_then(|p| p.predicted_botanical_name.as_ref());

        let mut search_items = Vec::new();
        let mut fetched_pages = Vec::new();
        let mut ext_sources = Vec::new();
        let auto_research_for_question = user_question_opt.is_some()
            && (valid_plant_name.is_some()
                || (a4_res
                    .as_ref()
                    .and_then(|r| r.skin_analysis.as_ref())
                    .is_some()
                    && user_question_opt
                        .map(|q| q.contains('?') || q.to_ascii_lowercase().contains("what ") || q.to_ascii_lowercase().contains("how "))
                        .unwrap_or(false)));

        if use_web_search || a1_out.needs_web_search || auto_research_for_question {
            emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "WebSearch", "Checking public scientific/botanical sources...", None);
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
                    .collect_species_external_context(&a1_out.detected_urls, sci, common, &plant_q, &mut tracker)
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
                        .collect_external_context(&a1_out.detected_urls, safe_q.as_deref(), &mut tracker, auto_research_for_question)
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
            tracker.finish("CANCELLED", "REAL_AGENT", "Cancelled prior to final assembly", None);
            return Err(OrchestratorError::Cancelled("Analysis request cancelled.".into()));
        }

        emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "A3", "Assembling grounded explanation...", None);
        let a3_out = run_a3(
            &a1_out,
            a4_res.as_ref(),
            a5_res.as_ref(),
            &a6_out,
            &search_items,
            &fetched_pages,
            Some(&mut tracker),
        );

        let mut final_answer = if a1_out.routing_mode == "plant_only" {
            if let (Some(uq), Some(sci), Some(ref p5)) = (user_question_opt, valid_plant_name, a5_res.as_ref()) {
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

        // Escalate uncertain / out-of-domain plant or skin images, preparation/treatment questions, or Telugu/Hindi queries to Antigravity host (`agy`)
        let plant_needs_agy = a5_res
            .as_ref()
            .map(|p5| p5.is_uncertain || p5.is_unsupported_image || p5.predicted_botanical_name.is_none() || p5.confidence_score.unwrap_or(0.0) < 0.55)
            .unwrap_or(false);
        let skin_needs_agy = a4_res
            .as_ref()
            .and_then(|r4| r4.skin_analysis.as_ref())
            .map(|sa| sa.top_prediction.is_none() || sa.top_confidence < 0.55)
            .unwrap_or(false);
        let symptom_text_needs_agy = user_question_opt.is_some()
            && a5_res.is_none()
            && a4_res.as_ref().and_then(|r4| r4.skin_analysis.as_ref()).is_none()
            && a4_res
                .as_ref()
                .and_then(|r4| r4.symptom_text_analysis.as_ref())
                .map(|sta| sta.matched_records.is_empty())
                .unwrap_or(true)
            && a6_out.matched_records.is_empty();

        let mut used_agy_vision = false;
        if (plant_needs_agy || skin_needs_agy || symptom_text_needs_agy || wants_prep || reply_lang != "English") && crate::agy::is_agy_available() {
            emit_stream_event(progress_tx.as_ref(), "stage", &stream_req_id, "AntigravityHost", "Consulting Antigravity host (agy)...", None);
            tracker.record_agent_stage("AntigravityHost", "STARTED", "REAL_AGENT", "Escalating uncertain/preparation/multilingual case to Antigravity host (agy)", None);
            let mut staged_imgs: Vec<(&str, &[u8])> = Vec::new();
            if plant_needs_agy {
                if let Some(ref b) = a2_bundle.plant_image_bytes {
                    staged_imgs.push((a1_out.plant_image.as_ref().map(|m| m.filename.as_str()).unwrap_or("plant.jpg"), b.as_slice()));
                }
            }
            if skin_needs_agy {
                if let Some(ref b) = a2_bundle.skin_image_bytes {
                    staged_imgs.push((a1_out.skin_image.as_ref().map(|m| m.filename.as_str()).unwrap_or("skin.jpg"), b.as_slice()));
                }
            }
            let plant_cands = a5_res
                .as_ref()
                .map(|p| {
                    p.candidate_plants
                        .iter()
                        .take(3)
                        .map(|c| format!("{} ({}, {:.1}%)", c.botanical_name, c.common_name, c.confidence * 100.0))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let skin_cands = a4_res
                .as_ref()
                .and_then(|r| r.skin_analysis.as_ref())
                .map(|s| {
                    s.differential_predictions
                        .iter()
                        .take(3)
                        .map(|c| format!("{} ({:.1}%)", c.condition_name, c.confidence * 100.0))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let kb_notes = a6_out
                .matched_records
                .iter()
                .take(3)
                .map(|r| format!("{} ({}): uses={}, conditions={}", r.scientific_name, r.common_name, r.medicinal_uses, r.health_conditions))
                .collect::<Vec<_>>()
                .join("\n");
            let agy_prompt = if staged_imgs.is_empty() {
                format!(
                    "You are the Antigravity Ayurvedic & Clinical specialist host.\n\
                    {lang_rule}\n\
                    User message/symptoms: {}\n\
                    Identified plant candidates: {}\n\
                    Identified skin candidates: {}\n\
                    Verified catalog notes:\n{}\n\n\
                    Provide a clear, practical response addressing the user's question (including traditional Ayurvedic preparation such as grinding into external paste/lepa vs juice/decoction when asked, patch-testing, toxic parts/red-flag warnings, and medical safety disclaimer).",
                    user_question_opt.unwrap_or("(none)"),
                    if plant_cands.is_empty() { "N/A" } else { &plant_cands },
                    if skin_cands.is_empty() { "N/A" } else { &skin_cands },
                    if kb_notes.is_empty() { "N/A" } else { &kb_notes },
                )
            } else {
                format!(
                    "You are the Antigravity host specialist backing the AUSHIQ local models when local confidence is low or uncertain.\n\
                    {lang_rule}\n\
                    User message/symptoms: {}\n\
                    Local Plant Model top candidates: {}\n\
                    Local Skin Model top candidates: {}\n\n\
                    Carefully inspect the uploaded image(s) using read_file. Identify the plant species or visible skin condition (or clearly state if the image is not a plant/skin or is too blurry). If the user asked how to prepare/apply it to treat a condition (paste/lepa, juice, decoction), explain safe traditional guidance and include clear red-flag & medical safety precautions.",
                    user_question_opt.unwrap_or("(none)"),
                    if plant_cands.is_empty() { "N/A" } else { &plant_cands },
                    if skin_cands.is_empty() { "N/A" } else { &skin_cands },
                )
            };
            match crate::agy::ask_antigravity(&agy_prompt, &staged_imgs, &self.config.project_root, None, 60).await {
                Ok(agy_res) => {
                    used_agy_vision = true;
                    flow.push("AntigravityHost".into());
                    if reply_lang != "English" && !plant_needs_agy && !skin_needs_agy {
                        final_answer = agy_res.response;
                    } else {
                        final_answer = format!(
                            "{}\n\n---\n**Antigravity Host Assessment (`agy`):**\n{}",
                            final_answer,
                            agy_res.response
                        );
                    }
                    tracker.record_agent_stage("AntigravityHost", "COMPLETED", "REAL_AGENT", "Antigravity host provided assessment", None);
                }
                Err(e) => {
                    tracker.record_agent_stage("AntigravityHost", "FAILED", "REAL_AGENT", &e, Some(&e));
                }
            }
        }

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
                next_ctx.skin_identification = Some(serde_json::to_value(sa).unwrap_or(Value::Null));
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
        let new_urls: Vec<String> = sources.iter().filter_map(|s| s.url.clone()).collect();
        if !new_urls.is_empty() {
            next_ctx.last_sources = new_urls;
        }
        next_ctx.last_assistant_answer = Some(final_answer.clone());
        let _ = self.db.set_last_analysis_context(&cid, &next_ctx).await;

        let overall_mode = if a5_res.is_some() || a4_res.as_ref().and_then(|r| r.skin_analysis.as_ref()).is_some() {
            "REAL_MODEL"
        } else {
            "REAL_AGENT"
        };
        tracker.finish("COMPLETED", overall_mode, &format!("Completed {} pipeline", a1_out.routing_mode), None);

        let artifact_id = format!("run_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let resp = ChatAnalysisResponse {
            request_id: tracker.request_id.clone(),
            artifact_id: artifact_id.clone(),
            conversation_id: cid.clone(),
            created_at: Utc::now().to_rfc3339(),
            routing_mode: a1_out.routing_mode.clone(),
            answer: final_answer,
            plant_identification: a5_res.as_ref().map(|v| serde_json::to_value(v).unwrap_or(Value::Null)),
            symptom_analysis: a4_res.as_ref().map(|v| serde_json::to_value(v).unwrap_or(Value::Null)),
            knowledge_mapping: Some(serde_json::to_value(&a6_out).unwrap_or(Value::Null)),
            sources,
            safety_notices: a3_out.safety_notices.clone(),
            llm_provider: if used_agy_vision { "antigravity_cli (agy)".into() } else { "none".into() },
            llm_configured: used_agy_vision,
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
            }),
        };
        self.persist_turn_with_cards(&cid, &user_summary, &a1_out, &resp).await;
        self.save_artifact(&artifact_id, &resp);
        Ok(resp)
    }

    async fn collect_external_context(
        &self,
        urls: &[String],
        search_query: Option<&str>,
        tracker: &mut ExecutionTracker,
        fetch_top_search_page: bool,
    ) -> (Vec<SearchResultItem>, Vec<PageExtractionOutput>, Vec<SourceLink>, Vec<String>) {
        let mut search_items = Vec::new();
        let mut fetched_pages = Vec::new();
        let mut sources = Vec::new();
        let mut errors = Vec::new();

        if let Some(q) = search_query {
            tracker.record_agent_stage("WebSearch", "STARTED", "REAL_AGENT", "Running public web search", None);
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
                    tracker.record_agent_stage("WebSearch", "COMPLETED", "REAL_AGENT", &format!("Found {} results", search_items.len()), None);
                }
                Err(e) => {
                    let msg = format!("Web search failed: {e}");
                    errors.push(msg.clone());
                    tracker.record_agent_stage("WebSearch", "FAILED", "REAL_AGENT", &msg, Some(&msg));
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
            tracker.record_agent_stage("WebsiteReader", "STARTED", "REAL_AGENT", &format!("Fetching {u}"), None);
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
                    if !sources.iter().any(|s| s.url.as_deref() == Some(page.final_url.as_str())) {
                        sources.push(SourceLink {
                            title: page.title.clone(),
                            url: Some(page.final_url.clone()),
                            source: Some("webpage".into()),
                            snippet: Some(page.extracted_text.chars().take(240).collect()),
                        });
                    }
                    tracker.record_agent_stage("WebsiteReader", "COMPLETED", "REAL_AGENT", &format!("Fetched '{}'", page.title), None);
                    fetched_pages.push(page);
                }
                Err(e) => {
                    let msg = format!("Website fetch failed: {e}");
                    errors.push(msg.clone());
                    tracker.record_agent_stage("WebsiteReader", "FAILED", "REAL_AGENT", &msg, Some(&msg));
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
    ) -> (Vec<SearchResultItem>, Vec<PageExtractionOutput>, Vec<SourceLink>, Vec<String>) {
        let (mut si, mut fp, mut es, mut errs) = self
            .collect_external_context(urls, Some(primary_q), tracker, true)
            .await;

        si.retain(|s| is_relevant_to_species(&s.title, &s.snippet, sci, common));
        fp.retain(|p| is_relevant_to_species(&p.title, &p.extracted_text, sci, common));
        es.retain(|s| is_relevant_to_species(&s.title, s.snippet.as_deref().unwrap_or(""), sci, common));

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
                .filter(|s| is_relevant_to_species(&s.title, s.snippet.as_deref().unwrap_or(""), sci, common))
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
        let clean_url = url.map(|s| s.trim()).filter(|s| !s.is_empty()).map(|s| s.to_string());
        let clean_query = query.map(|s| s.trim()).filter(|s| !s.is_empty()).map(|s| s.to_string());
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

        tracker.finish("COMPLETED", "REAL_AGENT", "External research completed", None);

        Ok(ResearchResponse {
            request_id: tracker.request_id,
            verified: false,
            verification_label: "EXTERNAL_PUBLIC_WEB".into(),
            privacy_notice: "No private health data or uploaded images were sent to external sites.".into(),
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
        let path: PathBuf = self.config.artifacts_dir.join(format!("{artifact_id}.json"));
        if let Ok(text) = serde_json::to_string_pretty(resp) {
            let _ = fs::write(path, text);
        }
    }

    pub fn get_artifact(&self, artifact_id: &str) -> Result<Value, String> {
        let re = Regex::new(r"^[A-Za-z0-9_-]{4,64}$").expect("valid");
        if !re.is_match(artifact_id) {
            return Err("Invalid artifact ID format.".into());
        }
        let path = self.config.artifacts_dir.join(format!("{artifact_id}.json"));
        if !path.is_file() {
            return Err(format!("Artifact '{artifact_id}' not found."));
        }
        let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }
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
        "plant", "tree", "herb", "bush", "vine", "leaf", "leaves", "shrub", "wild",
        "indian", "common", "small", "large", "great", "false", "true", "sweet", "bitter",
        "white", "black", "green", "yellow", "purple", "flower", "root", "seed", "bark",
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
                if rec.leaf_shape.is_empty() { "Unlisted" } else { &rec.leaf_shape },
                if rec.leaf_margin.is_empty() { "Unlisted" } else { &rec.leaf_margin },
                if rec.leaf_texture.is_empty() { "Unlisted" } else { &rec.leaf_texture },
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
            sections.push(format!("{plant_label}{conf_note} — Traditional uses: {uses}."));
            sections.push(
                "• Disease cure note: It is NOT a proven medical cure; studies look only at supportive/traditional roles.\n• Emergency warning: For severe or urgent symptoms (chest pain, breathing trouble, high fever, rapid worsening), seek immediate medical care rather than herbal remedies."
                    .into(),
            );
        }
        _ => {
            sections.push(format!(
                "{plant_label}{conf_note} — Traditional uses: {uses}. Leaves: {}, {}.",
                if rec.leaf_shape.is_empty() { "Unlisted" } else { &rec.leaf_shape },
                if rec.leaf_texture.is_empty() { "Unlisted" } else { &rec.leaf_texture },
            ));
        }
    }

    let clean_page = fetched_pages
        .iter()
        .find(|p| is_relevant_to_species(&p.title, &p.extracted_text, &rec.scientific_name, &rec.common_name));
    if let Some(page0) = clean_page {
        let page_txt = summarize_concise(&page0.extracted_text, 220);
        if !page_txt.is_empty() {
            sections.push(format!("• Research note ({}): {page_txt}", page0.title));
        }
    } else if let Some(first_ext) = search_items
        .iter()
        .find(|s| is_relevant_to_species(&s.title, &s.snippet, &rec.scientific_name, &rec.common_name))
    {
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
                let name = sa.get("top_prediction").and_then(|v| v.as_str()).unwrap_or("Unknown");
                let conf = sa.get("top_confidence").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let group = sa.get("clinical_group").and_then(|v| v.as_str()).unwrap_or("Unlisted");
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
                    .map(|r| format!("- {} ({}): {}", r.scientific_name, r.common_name, r.medicinal_uses))
                    .collect();
                sections.push(format!(
                    "Traditional Catalog Entries (non-curative research references):\n{}",
                    items.join("\n")
                ));
            } else {
                sections.push("No direct botanical catalog match was found for this condition.".into());
            }
        }
        _ => {
            if !ctx.identified_symptoms.is_empty() {
                sections.push(format!(
                    "Active Symptom Context: {}. Urgency: {}.",
                    ctx.identified_symptoms.join(", "),
                    if ctx.urgency_levels.is_empty() { "unspecified".into() } else { ctx.urgency_levels.join(", ") }
                ));
            }
            if !ctx.red_flags.is_empty() {
                sections.push(format!("Red flags: {}", ctx.red_flags.join("; ")));
            }
        }
    }

    sections.join("\n\n")
}
