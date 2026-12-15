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
use crate::agents::a5::{run_a5, A5Result};
use crate::agents::a6::run_a6;
use crate::api::schemas::{ChatAnalysisResponse, ResearchResponse, SourceLink};
use crate::config::AppConfig;
use crate::db::{Database, SessionAnalysisContext};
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

        // 1. General Questions (Deterministic Local QA + Web Search fallback, zero external API keys)
        if a1_out.routing_mode == "general_chat" {
            let user_q = a1_out.symptoms_text.clone().unwrap_or_default();
            let history = self.db.get_messages(&cid).await.unwrap_or_default();
            let last_ctx = self.db.get_last_analysis_context(&cid).await.unwrap_or(None);

            let qa = answer_deterministic(&user_q, &history, last_ctx.as_ref());
            let mut sources = Vec::new();
            let mut answer = qa.answer.clone();
            let mut flow = vec!["A1".to_string(), "DeterministicQA".to_string()];

            if !qa.answered_locally || use_web_search || a1_out.needs_web_search {
                tracker.record_agent_stage("WebSearch", "STARTED", "REAL_AGENT", "Searching public web", None);
                match self.web_tools.search(&user_q, 4).await {
                    Ok(sr) => {
                        for item in &sr.results {
                            sources.push(SourceLink {
                                title: item.title.clone(),
                                url: Some(item.url.clone()),
                                source: Some(item.domain.clone()),
                                snippet: Some(item.snippet.clone()),
                            });
                        }
                        if !qa.answered_locally {
                            if !sr.results.is_empty() {
                                flow.push("WebSearch".into());
                                let mut fetched_snippet = None;
                                if let Some(first) = sr.results.first() {
                                    if let Ok(page) = self.web_tools.fetch_page(&first.url).await {
                                        flow.push("WebsiteReader".into());
                                        fetched_snippet = Some(format!(
                                            "{} ({}):\n{}",
                                            page.title,
                                            page.final_url,
                                            page.extracted_text.chars().take(900).collect::<String>()
                                        ));
                                    }
                                }
                                let list_lines: Vec<String> = sr
                                    .results
                                    .iter()
                                    .map(|r| format!("- {}: {}", r.title, r.snippet))
                                    .collect();
                                answer = if let Some(ext) = fetched_snippet {
                                    format!(
                                        "No generative LLM is attached, so I retrieved public web sources for your question:\n\n{}\n\nTop search results:\n{}",
                                        ext,
                                        list_lines.join("\n")
                                    )
                                } else {
                                    format!(
                                        "No generative LLM is attached, so I retrieved these public web search results:\n\n{}",
                                        list_lines.join("\n")
                                    )
                                };
                            } else {
                                answer = "I do not have a predefined local answer for this open-ended question, and live public web search returned no results. (General chat uses deterministic local rules and public web retrieval without an external generative LLM API.)".into();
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
        if a1_out.routing_mode == "external_research" {
            let user_q = a1_out.symptoms_text.clone().unwrap_or_default();
            let (search_items, fetched_pages, sources, errors) = self
                .collect_external_context(&a1_out.detected_urls, if a1_out.detected_urls.is_empty() { Some(user_q.as_str()) } else { None }, &mut tracker, true)
                .await;
            let answer = if let Some(p0) = fetched_pages.first() {
                format!(
                    "**{}** ({})\n\n{}",
                    p0.title,
                    p0.final_url,
                    p0.extracted_text.chars().take(1800).collect::<String>()
                )
            } else if !search_items.is_empty() {
                search_items
                    .iter()
                    .map(|s| format!("- {}: {} — {}", s.title, s.url, s.snippet))
                    .collect::<Vec<_>>()
                    .join("\n")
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

        // 3. Text-only Botanical Query: A1 -> A6 -> A3
        if a1_out.routing_mode == "botanical_query" {
            let user_q = a1_out.symptoms_text.clone().unwrap_or_default();
            let q_low = user_q.to_ascii_lowercase();
            let hints = tokenize_text(&user_q);
            let is_followup = [
                "that plant",
                "this plant",
                "that herb",
                "this herb",
                "that species",
                "the plant",
                "more about",
                "tell me more",
                "what else",
                "its ",
            ]
            .iter()
            .any(|kw| q_low.contains(kw));
            let generic_words: &[&str] = &[
                "plant", "tree", "herb", "bush", "vine", "leaf", "leaves", "shrub", "wild",
                "indian", "common", "small", "large", "great", "false", "true", "sweet", "bitter",
                "white", "black", "green", "yellow", "purple", "flower", "root", "seed", "bark",
            ];
            let mut named_plants = Vec::new();
            for sp in &self.kb.species {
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
            if is_followup && named_plants.is_empty() {
                if let Ok(Some(last_ctx)) = self.db.get_last_analysis_context(&cid).await {
                    if let Some(p) = last_ctx.predicted_plant {
                        named_plants.push(p);
                    } else if !last_ctx.matched_species.is_empty() {
                        named_plants.extend(last_ctx.matched_species);
                    }
                }
            }
            let a6_out = run_a6(None, None, &named_plants, &self.kb, Some(&mut tracker));
            let (search_items, fetched_pages, ext_sources, _) = if use_web_search || a1_out.needs_web_search {
                self.collect_external_context(&a1_out.detected_urls, Some(&user_q), &mut tracker, false)
                    .await
            } else {
                (Vec::new(), Vec::new(), Vec::new(), Vec::new())
            };
            let a3_out = run_a3(&a1_out, None, None, &a6_out, &search_items, &fetched_pages, Some(&mut tracker));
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
            sources.extend(ext_sources);

            let _ = self.db.append_turn(&cid, "user", &user_q).await;
            let _ = self.db.append_turn(&cid, "assistant", &a3_out.explanation_summary).await;
            let _ = self
                .db
                .set_last_analysis_context(
                    &cid,
                    &SessionAnalysisContext {
                        routing_mode: Some("botanical_query".into()),
                        matched_species: a6_out.matched_records.iter().map(|r| r.scientific_name.clone()).collect(),
                        ..Default::default()
                    },
                )
                .await;

            tracker.finish("COMPLETED", "REAL_AGENT", "Completed botanical_query", None);
            let artifact_id = format!("run_{}", &Uuid::new_v4().simple().to_string()[..12]);
            let resp = ChatAnalysisResponse {
                request_id: tracker.request_id.clone(),
                artifact_id: artifact_id.clone(),
                conversation_id: cid,
                created_at: Utc::now().to_rfc3339(),
                routing_mode: "botanical_query".into(),
                answer: a3_out.explanation_summary.clone(),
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
                (None, Some(r5), vec!["A1".into(), "A2".into(), "A5".into(), "A6".into(), "A3".into()])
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
                (Some(r4), Some(r5), vec!["A1".into(), "A2".into(), "A4 + A5".into(), "A6".into(), "A3".into()])
            };

        let a6_out = run_a6(a4_res.as_ref(), a5_res.as_ref(), &[], &self.kb, Some(&mut tracker));

        let mut search_items = Vec::new();
        let mut fetched_pages = Vec::new();
        let mut ext_sources = Vec::new();
        if use_web_search || a1_out.needs_web_search {
            let safe_q = if let Some(ref p5) = a5_res {
                p5.predicted_botanical_name
                    .as_ref()
                    .map(|n| format!("{n} medicinal plant"))
            } else if let Some(ref p4) = a4_res {
                p4.skin_analysis
                    .as_ref()
                    .and_then(|s| s.top_prediction.as_ref())
                    .map(|n| format!("{n} dermatology overview"))
            } else {
                None
            };
            if safe_q.is_some() || !a1_out.detected_urls.is_empty() {
                let (si, fp, es, _) = self
                    .collect_external_context(&a1_out.detected_urls, safe_q.as_deref(), &mut tracker, false)
                    .await;
                search_items = si;
                fetched_pages = fp;
                ext_sources = es;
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
        sources.extend(ext_sources);

        let user_summary = a1_out.symptoms_text.clone().unwrap_or_else(|| {
            a1_out
                .plant_image
                .as_ref()
                .map(|m| format!("Uploaded plant image ({})", m.filename))
                .unwrap_or_else(|| "Uploaded skin image".into())
        });
        let _ = self.db.append_turn(&cid, "user", &user_summary).await;
        let _ = self.db.append_turn(&cid, "assistant", &a3_out.explanation_summary).await;
        let _ = self
            .db
            .set_last_analysis_context(
                &cid,
                &SessionAnalysisContext {
                    routing_mode: Some(a1_out.routing_mode.clone()),
                    predicted_plant: a5_res.as_ref().and_then(|r| r.predicted_botanical_name.clone()),
                    predicted_common_name: a5_res.as_ref().and_then(|r| r.predicted_common_name.clone()),
                    skin_top_prediction: a4_res
                        .as_ref()
                        .and_then(|r| r.skin_analysis.as_ref())
                        .and_then(|s| s.top_prediction.clone()),
                    identified_symptoms: a4_res.as_ref().map(|r| r.identified_symptoms.clone()).unwrap_or_default(),
                    matched_species: a6_out.matched_records.iter().map(|r| r.scientific_name.clone()).collect(),
                    last_sources: sources.iter().filter_map(|s| s.url.clone()).collect(),
                },
            )
            .await;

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
            answer: a3_out.explanation_summary.clone(),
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
            if let Some(first) = search_items.first() {
                target_urls.push(first.url.clone());
            }
        }

        for u in target_urls.into_iter().take(2) {
            tracker.record_agent_stage("WebsiteReader", "STARTED", "REAL_AGENT", &format!("Fetching {u}"), None);
            match self.web_tools.fetch_page(&u).await {
                Ok(page) => {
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
