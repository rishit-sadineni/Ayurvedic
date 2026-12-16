//! Intelligent Rust orchestrator connecting A1-A6, ONNX models, Deterministic QA, WebTools, and SQLite.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::Utc;
use regex::Regex;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::agents::a1::run_a1;
use crate::agents::a2::run_a2;
use crate::agents::a3::run_a3;
use crate::agents::a4::{run_a4, A4Result};
use crate::agents::a5::{apply_gemini_vision_fallback, run_a5, A5Result};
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
use crate::vision_fallback::GeminiVisionClient;

#[derive(Debug, thiserror::Error)]
pub enum OrchestratorError {
    #[error("{0}")]
    Validation(String),
    #[error("{0}")]
    ModelUnavailable(String),
    #[error("{0}")]
    Internal(String),
}

#[derive(Clone)]
pub struct Orchestrator {
    pub config: AppConfig,
    pub db: Database,
    pub kb: Arc<KnowledgeBase>,
    pub skin_engine: Option<Arc<SkinEngine>>,
    pub bioclip_engine: Option<Arc<BioClipEngine>>,
    pub web_tools: WebTools,
    pub vision_client: GeminiVisionClient,
}

impl Orchestrator {
    pub fn new(
        config: AppConfig,
        db: Database,
        kb: Arc<KnowledgeBase>,
        skin_engine: Option<Arc<SkinEngine>>,
        bioclip_engine: Option<Arc<BioClipEngine>>,
    ) -> Self {
        let vision_client = GeminiVisionClient::from_config(&config);
        Self {
            config,
            db,
            kb,
            skin_engine,
            bioclip_engine,
            web_tools: WebTools::new(),
            vision_client,
        }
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
        let cid = self
            .db
            .ensure_session(conversation_id.as_deref())
            .await
            .map_err(|e| OrchestratorError::Internal(format!("SQLite session error: {e}")))?;
        let mut tracker = ExecutionTracker::new("pending_a1_routing", &self.config.logs_dir);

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
            return Err(OrchestratorError::Validation(err_msg));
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

        // 1. General Questions (Deterministic Local QA + Web Search fallback, zero external API keys)
        if effective_routing == "general_chat" {
            let user_q = raw_text.clone();
            let qa = answer_deterministic(&user_q, &history, last_ctx.as_ref());
            let mut sources = Vec::new();
            let mut answer = qa.answer.clone();
            let mut flow = vec!["A1".to_string(), "DeterministicQA".to_string()];

            if !qa.answered_locally || use_web_search || a1_out.needs_web_search {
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
                        if !qa.answered_locally {
                            answer = format!(
                                "I do not have a predefined local rule for this question, and web search could not complete ({e})."
                            );
                        }
                    }
                }
            }

            let _ = self.db.append_turn(&cid, "user", &user_q).await;
            let _ = self.db.append_turn(&cid, "assistant", &answer).await;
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

            tracker.finish("COMPLETED", "REAL_AGENT", "Completed deterministic general_chat", None);
            let artifact_id = format!("chat_{}", &Uuid::new_v4().simple().to_string()[..12]);
            let resp = ChatAnalysisResponse {
                request_id: tracker.request_id.clone(),
                artifact_id: artifact_id.clone(),
                conversation_id: cid,
                created_at: Utc::now().to_rfc3339(),
                routing_mode: "general_chat".into(),
                answer,
                plant_identification: None,
                symptom_analysis: None,
                knowledge_mapping: None,
                sources,
                safety_notices: Vec::new(),
                llm_provider: "deterministic_local_qa".into(),
                llm_configured: true,
                execution_mode: "REAL_AGENT".into(),
                execution_flow: flow,
                execution_trace: tracker.to_value(),
                agents: json!({"a1_input_processing": a1_out}),
            };
            self.save_artifact(&artifact_id, &resp);
            return Ok(resp);
        }

        // 2. External Research (Public URL or explicit web research)
        if effective_routing == "external_research" {
            let user_q = a1_out.symptoms_text.clone().unwrap_or_default();
            let (search_items, fetched_pages, sources, errors) = self
                .collect_external_context(&a1_out.detected_urls, if a1_out.detected_urls.is_empty() { Some(user_q.as_str()) } else { None }, &mut tracker, true)
                .await;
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
            let _ = self.db.append_turn(&cid, "user", &user_q).await;
            let _ = self.db.append_turn(&cid, "assistant", &answer).await;
            tracker.finish("COMPLETED", "REAL_AGENT", "Completed external_research", None);
            let artifact_id = format!("res_{}", &Uuid::new_v4().simple().to_string()[..12]);
            let resp = ChatAnalysisResponse {
                request_id: tracker.request_id.clone(),
                artifact_id: artifact_id.clone(),
                conversation_id: cid,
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
            self.save_artifact(&artifact_id, &resp);
            return Ok(resp);
        }

        // 3. Text-only Botanical Query & Plant Follow-ups: A1 -> A6 -> A3
        if effective_routing == "botanical_query" {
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

            let a3_out = run_a3(&a1_out, None, None, &a6_out, &search_items, &fetched_pages, Some(&mut tracker));
            let answer = build_context_aware_botanical_answer(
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

            let _ = self.db.append_turn(&cid, "user", &user_q).await;
            let _ = self.db.append_turn(&cid, "assistant", &answer).await;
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
            let artifact_id = format!("run_{}", &Uuid::new_v4().simple().to_string()[..12]);
            let resp = ChatAnalysisResponse {
                request_id: tracker.request_id.clone(),
                artifact_id: artifact_id.clone(),
                conversation_id: cid,
                created_at: Utc::now().to_rfc3339(),
                routing_mode: "botanical_query".into(),
                answer,
                plant_identification: None,
                symptom_analysis: None,
                knowledge_mapping: Some(serde_json::to_value(&a6_out).unwrap_or(Value::Null)),
                sources,
                safety_notices: a3_out.safety_notices.clone(),
                llm_provider: "none".into(),
                llm_configured: false,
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
            self.save_artifact(&artifact_id, &resp);
            return Ok(resp);
        }

        // 3b. Skin & Symptom Follow-up Questions (using stored session analysis + A6/A3)
        if effective_routing == "symptoms_followup" {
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
                symptom_text_analysis: None,
                skin_condition_ids: c
                    .skin_top_condition_id
                    .clone()
                    .into_iter()
                    .collect(),
                urgency_levels: c.urgency_levels.clone(),
                red_flags: c.red_flags.clone(),
                candidate_categories: Vec::new(),
                notes: "Resolved from stored session context".into(),
            });
            let a6_out = run_a6(dummy_a4.as_ref(), None, &[], &self.kb, Some(&mut tracker));
            let a3_out = run_a3(&a1_out, dummy_a4.as_ref(), None, &a6_out, &[], &[], Some(&mut tracker));
            let answer = build_context_aware_symptom_answer(&user_q, &resolved, ctx_ref, &a6_out);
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

            let _ = self.db.append_turn(&cid, "user", &user_q).await;
            let _ = self.db.append_turn(&cid, "assistant", &answer).await;
            let mut next_ctx = last_ctx.clone().unwrap_or_default();
            next_ctx.routing_mode = Some("symptoms_followup".into());
            next_ctx.previous_intent = Some("symptoms_followup".into());
            next_ctx.last_assistant_answer = Some(answer.clone());
            let _ = self.db.set_last_analysis_context(&cid, &next_ctx).await;

            tracker.finish("COMPLETED", "REAL_AGENT", "Completed context-aware symptoms_followup", None);
            let artifact_id = format!("run_{}", &Uuid::new_v4().simple().to_string()[..12]);
            let resp = ChatAnalysisResponse {
                request_id: tracker.request_id.clone(),
                artifact_id: artifact_id.clone(),
                conversation_id: cid,
                created_at: Utc::now().to_rfc3339(),
                routing_mode: "symptoms_followup".into(),
                answer,
                plant_identification: None,
                symptom_analysis: None,
                knowledge_mapping: Some(serde_json::to_value(&a6_out).unwrap_or(Value::Null)),
                sources,
                safety_notices: a3_out.safety_notices.clone(),
                llm_provider: "none".into(),
                llm_configured: false,
                execution_mode: "REAL_AGENT".into(),
                execution_flow: vec!["A1".into(), "A6".into(), "A3".into()],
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
            self.save_artifact(&artifact_id, &resp);
            return Ok(resp);
        }

        // 4. Multimodal Ayurvedic Pipeline: A1 -> A2 -> (A4 / A5 / A4+A5) -> A6 -> A3
        let a2_bundle = run_a2(
            &a1_out,
            plant_bytes.as_deref(),
            skin_bytes.as_deref(),
            true,
            Some(&mut tracker),
        )
        .map_err(OrchestratorError::Internal)?;

        let (a4_res, a5_res, flow): (Option<A4Result>, Option<A5Result>, Vec<String>) =
            if a1_out.routing_mode == "plant_only" {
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
                let mut f = vec!["A1".into(), "A2".into(), "A5".into(), "A6".into(), "A3".into()];
                let r5_checked = self
                    .maybe_run_gemini_vision_fallback(
                        r5,
                        a2_bundle.plant_image_bytes.as_deref(),
                        plant_content_type.as_deref(),
                        a1_out.symptoms_text.as_deref(),
                        &mut tracker,
                        &mut f,
                    )
                    .await;
                (None, Some(r5_checked), f)
            } else if a1_out.routing_mode == "symptoms_only" {
                let payload = a2_bundle.output.a4_payload.clone().expect("a4 payload");
                let bytes = a2_bundle.skin_image_bytes.clone();
                let engine = self.skin_engine.clone();
                let kb = self.kb.clone();
                let r4 = tokio::task::spawn_blocking(move || {
                    run_a4(&payload, bytes.as_deref(), engine.as_deref(), &kb, None)
                })
                .await
                .map_err(|e| OrchestratorError::Internal(e.to_string()))?
                .map_err(OrchestratorError::ModelUnavailable)?;
                tracker.record_agent_stage("A4", "COMPLETED", &r4.execution_mode, &r4.notes, None);
                tracker.record_agent_stage("A5", "COMPLETED", "SKIPPED", "Skipped A5 for symptoms_only", None);
                (Some(r4), None, vec!["A1".into(), "A2".into(), "A4".into(), "A6".into(), "A3".into()])
            } else {
                let p4 = a2_bundle.output.a4_payload.clone().expect("a4 payload");
                let b4 = a2_bundle.skin_image_bytes.clone();
                let e4 = self.skin_engine.clone();
                let kb4 = self.kb.clone();

                let p5 = a2_bundle.output.a5_payload.clone().expect("a5 payload");
                let b5 = a2_bundle.plant_image_bytes.clone();
                let e5 = self.bioclip_engine.clone();
                let kb5 = self.kb.clone();

                let h4 = tokio::task::spawn_blocking(move || {
                    run_a4(&p4, b4.as_deref(), e4.as_deref(), &kb4, None)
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
                let mut f = vec!["A1".into(), "A2".into(), "A4 + A5".into(), "A6".into(), "A3".into()];
                let r5_checked = self
                    .maybe_run_gemini_vision_fallback(
                        r5,
                        a2_bundle.plant_image_bytes.as_deref(),
                        plant_content_type.as_deref(),
                        a1_out.symptoms_text.as_deref(),
                        &mut tracker,
                        &mut f,
                    )
                    .await;
                (Some(r4), Some(r5_checked), f)
            };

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

        let a3_out = run_a3(
            &a1_out,
            a4_res.as_ref(),
            a5_res.as_ref(),
            &a6_out,
            &search_items,
            &fetched_pages,
            Some(&mut tracker),
        );

        let final_answer = if a1_out.routing_mode == "plant_only" {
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
        let _ = self.db.append_turn(&cid, "user", &user_summary).await;
        let _ = self.db.append_turn(&cid, "assistant", &final_answer).await;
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
            conversation_id: cid,
            created_at: Utc::now().to_rfc3339(),
            routing_mode: a1_out.routing_mode.clone(),
            answer: final_answer,
            plant_identification: a5_res.as_ref().map(|v| serde_json::to_value(v).unwrap_or(Value::Null)),
            symptom_analysis: a4_res.as_ref().map(|v| serde_json::to_value(v).unwrap_or(Value::Null)),
            knowledge_mapping: Some(serde_json::to_value(&a6_out).unwrap_or(Value::Null)),
            sources,
            safety_notices: a3_out.safety_notices.clone(),
            llm_provider: "none".into(),
            llm_configured: false,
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

    async fn maybe_run_gemini_vision_fallback(
        &self,
        r5: A5Result,
        plant_bytes: Option<&[u8]>,
        plant_ct: Option<&str>,
        user_q: Option<&str>,
        tracker: &mut ExecutionTracker,
        flow: &mut Vec<String>,
    ) -> A5Result {
        let low_conf = r5.confidence_score.unwrap_or(0.0) < 0.55;
        if !(r5.is_unsupported_image || r5.is_uncertain || low_conf) {
            return r5;
        }
        let Some(bytes) = plant_bytes.filter(|b| !b.is_empty()) else {
            return r5;
        };

        tracker.record_agent_stage(
            "GeminiVisionFallback",
            "STARTED",
            "REAL_AGENT",
            "BioCLIP low confidence/domain; invoking secondary Gemini Vision analysis with original image bytes",
            None,
        );
        let vis_res = self
            .vision_client
            .analyze_plant_image(bytes, plant_ct, user_q)
            .await;
        let updated = apply_gemini_vision_fallback(
            r5,
            vis_res,
            self.vision_client.model_name(),
            &self.kb,
        );
        if let Some(ref meta) = updated.gemini_vision_fallback {
            let status_label = if meta.available { "COMPLETED" } else { "FAILED" };
            let err_opt = if meta.available { None } else { Some(meta.note.as_str()) };
            tracker.record_agent_stage(
                "GeminiVisionFallback",
                status_label,
                if meta.available { "REAL_MODEL" } else { "UNAVAILABLE" },
                &meta.note,
                err_opt,
            );
            if let Some(pos) = flow.iter().position(|s| s == "A6") {
                flow.insert(pos, "GeminiVisionFallback".into());
            } else {
                flow.push("GeminiVisionFallback".into());
            }
        }
        updated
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
            .map(|s| format!(" [identified at {:.1}% confidence]", s * 100.0))
            .unwrap_or_default()
    } else {
        last_ctx
            .and_then(|c| c.plant_identification.as_ref())
            .and_then(|v| {
                let b = v.get("predicted_botanical_name").and_then(|x| x.as_str())?;
                if b.eq_ignore_ascii_case(&rec.scientific_name) {
                    let s = v.get("confidence_score").and_then(|x| x.as_f64())?;
                    Some(format!(" [from prior BioCLIP identification at {:.1}% confidence]", s * 100.0))
                } else {
                    None
                }
            })
            .unwrap_or_default()
    };

    sections.push(format!(
        "Plant Context: {plant_label} — Family: {}.{conf_note}",
        if rec.botanical_family.is_empty() { "Unlisted" } else { &rec.botanical_family }
    ));

    match resolved.focus {
        FollowUpFocus::PlantLeaves => {
            let color = leaf_meta
                .map(|m| m.leaf_color.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Not recorded in leaf metadata");
            sections.push(format!(
                "Leaf Characteristics (species_catalog.csv & metadata.csv):\n- Leaf shape: {}\n- Leaf margin: {}\n- Leaf texture: {}\n- Leaf color/notes: {}",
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
                .unwrap_or("Leaf / botanical specimen (documented in image dataset)");
            sections.push(format!(
                "Documented Plant Part in Catalog:\n- Recorded dataset part: {part}\n- Cataloged traditional properties: {}\n- Note on parts & usage: Our local dataset verifies leaf specimens and high-level traditional associations; specific preparation methods (bark, root, fruit, or extract) are outside local catalog scope and do not constitute dosing or ingestion advice.",
                if rec.medicinal_uses.is_empty() { "None listed" } else { &rec.medicinal_uses },
            ));
        }
        FollowUpFocus::PlantMedicinalUses => {
            sections.push(format!(
                "Traditional Medicinal Uses & Documented Associations:\n- Traditional catalog entry: {}\n- Catalog condition tag: {}",
                if rec.medicinal_uses.is_empty() { "No medicinal-use summary recorded locally" } else { &rec.medicinal_uses },
                if rec.health_conditions.is_empty() { "General specimen" } else { &rec.health_conditions },
            ));
            sections.push(
                "Evidence & Safety Distinction:\n- Scientific evidence vs. claims: Brief catalog tags reflect traditional literature and phytochemical notes (e.g., documented antioxidant or supportive properties) and do NOT prove that the plant cures, treats, or prevents any disease.\n- Clinical caution: Do not ingest or apply herbal preparations based solely on automated plant identification; consult a qualified healthcare or Ayurvedic practitioner."
                    .into(),
            );
        }
        _ => {
            sections.push(format!(
                "Botanical Summary:\n- Traditional uses: {}\n- Leaf traits: shape={}, margin={}, texture={}",
                if rec.medicinal_uses.is_empty() { "Unlisted" } else { &rec.medicinal_uses },
                if rec.leaf_shape.is_empty() { "Unlisted" } else { &rec.leaf_shape },
                if rec.leaf_margin.is_empty() { "Unlisted" } else { &rec.leaf_margin },
                if rec.leaf_texture.is_empty() { "Unlisted" } else { &rec.leaf_texture },
            ));
        }
    }

    let clean_page = fetched_pages
        .iter()
        .find(|p| is_relevant_to_species(&p.title, &p.extracted_text, &rec.scientific_name, &rec.common_name));
    if let Some(page0) = clean_page {
        let page_txt = summarize_concise(&page0.extracted_text, 400);
        if !page_txt.is_empty() {
            sections.push(format!(
                "External Public Source Context ({}):\n{}",
                page0.title, page_txt
            ));
        }
    } else if let Some(first_ext) = search_items
        .iter()
        .find(|s| is_relevant_to_species(&s.title, &s.snippet, &rec.scientific_name, &rec.common_name))
    {
        let ext_snip = summarize_concise(&first_ext.snippet, 280);
        if !ext_snip.is_empty() {
            sections.push(format!(
                "External Public Source Context ({}):\n{}",
                first_ext.title, ext_snip
            ));
        }
    }

    sections.join("\n\n")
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
