//! Axum HTTP handlers for chat, analysis, research, health, catalog, artifacts, and logs.

use std::convert::Infallible;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::task::{Context as TaskContext, Poll};

use axum::extract::{DefaultBodyLimit, Multipart, Path as AxumPath, Query, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use futures_core::Stream;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::api::adapters::{
    desktop_ai_analyze, desktop_analyze_symptoms, desktop_chat, desktop_delete_report_path,
    desktop_delete_report_query, desktop_get_profile, desktop_identify_plant,
    desktop_knowledge_base, desktop_list_reports, desktop_logout, desktop_put_profile,
    desktop_save_report, mobile_analyze_multimodal, mobile_analyze_plant, mobile_analyze_skin,
    mobile_analyze_symptoms, mobile_get_plant, mobile_health, mobile_list_formulations,
    mobile_list_plants, mobile_search_plants,
};
use crate::api::schemas::{ChatAnalysisResponse, ChatJsonRequest, HealthResponse};
use crate::api::symptoms::{
    classify_symptoms_handler, get_symptom_ayurvedic_indications, get_symptom_by_id,
    get_symptom_conditions, get_symptom_translations, list_symptoms, search_symptoms,
};
use crate::logging::{read_logs_for_request, read_recent_logs};
use crate::orchestrator::{
    Orchestrator, OrchestratorError, StreamProgressEvent, UploadedRawImage, MAX_MULTI_IMAGES,
};

pub fn build_api_router(state: Arc<Orchestrator>) -> Router {
    Router::new()
        .route("/", get(serve_ui))
        .route("/docs", get(serve_docs_info))
        .route("/api/v1/health", get(health_check))
        .route("/api/v1/llm/status", get(llm_status))
        .route("/api/v1/tools/status", get(tools_status))
        .route("/api/v1/chat", post(chat_multipart))
        .route("/api/v1/chat/stream", post(chat_stream))
        .route("/api/v1/chat/cancel/{request_id}", post(chat_cancel))
        .route("/api/v1/chat/json", post(chat_json))
        .route("/api/v1/chat/history", get(chat_history))
        .route("/api/v1/chat/reset", post(chat_reset))
        .route("/api/v1/analyze", post(analyze_multipart))
        .route("/api/v1/knowledge/leaf-catalog", get(leaf_catalog))
        .route("/api/v1/knowledge/search", get(knowledge_search))
        .route(
            "/api/v1/knowledge/formulations",
            get(knowledge_formulations),
        )
        .route("/api/v1/knowledge/sample-leaf/{filename}", get(sample_leaf))
        .route("/api/v1/knowledge/species-image", get(species_image))
        .route("/api/v1/symptoms", get(list_symptoms))
        .route("/api/v1/symptoms/search", get(search_symptoms))
        .route("/api/v1/symptoms/classify", post(classify_symptoms_handler))
        .route("/api/v1/symptoms/{symptom_id}", get(get_symptom_by_id))
        .route(
            "/api/v1/symptoms/{symptom_id}/translations",
            get(get_symptom_translations),
        )
        .route(
            "/api/v1/symptoms/{symptom_id}/conditions",
            get(get_symptom_conditions),
        )
        .route(
            "/api/v1/symptoms/{symptom_id}/ayurvedic-indications",
            get(get_symptom_ayurvedic_indications),
        )
        .route("/api/v1/samples", get(list_samples))
        .route("/api/v1/samples/{sample_id}/{role}", get(get_sample_image))
        .route("/api/v1/artifacts/{artifact_id}", get(get_artifact))
        .route("/api/v1/logs/recent", get(logs_recent))
        .route("/api/v1/logs/errors", get(logs_errors))
        .route("/api/v1/logs/{request_id}", get(logs_by_request))
        // Mobile & shared `/api/*` compatibility routes
        .route("/api/health", get(mobile_health))
        .route("/api/plants", get(mobile_list_plants))
        .route("/api/plants/search", get(mobile_search_plants))
        .route("/api/plants/{id}", get(mobile_get_plant))
        .route("/api/formulations", get(mobile_list_formulations))
        .route("/api/analyze/plant", post(mobile_analyze_plant))
        .route("/api/analyze/skin", post(mobile_analyze_skin))
        .route("/api/analyze/multimodal", post(mobile_analyze_multimodal))
        .route("/api/analyze/symptoms", post(mobile_analyze_symptoms))
        .route("/api/recommendations", post(mobile_analyze_symptoms))
        // Desktop compatibility routes backed by SQLite + A1-A6 Orchestrator
        .route("/api/plants/identify", post(desktop_identify_plant))
        .route("/api/symptoms/analyze", post(desktop_analyze_symptoms))
        .route("/api/analyze", post(desktop_ai_analyze))
        .route("/api/ai/analyze", post(desktop_ai_analyze))
        .route("/api/chat", post(desktop_chat))
        .route("/api/knowledge-base", get(desktop_knowledge_base))
        .route(
            "/api/reports",
            get(desktop_list_reports)
                .post(desktop_save_report)
                .delete(desktop_delete_report_query),
        )
        .route("/api/reports/{id}", delete(desktop_delete_report_path))
        .route(
            "/api/user/profile",
            get(desktop_get_profile).put(desktop_put_profile),
        )
        .route("/api/auth/logout", post(desktop_logout))
        .layer(DefaultBodyLimit::max(45 * 1024 * 1024))
        .with_state(state)
}

async fn serve_ui(State(orch): State<Arc<Orchestrator>>) -> Response {
    let index_path = orch.config.frontend_dir.join("index.html");
    match tokio::fs::read_to_string(&index_path).await {
        Ok(html) => Html(html).into_response(),
        Err(_) => (
            StatusCode::OK,
            Json(json!({"status": "ok", "message": "Frontend not found. API endpoints are under /api/v1/."})),
        )
            .into_response(),
    }
}

async fn serve_docs_info() -> Json<Value> {
    Json(json!({
        "service": "AUSHIQ — Ayurvedic Reference Service",
        "endpoints": [
            "GET  /api/v1/health",
            "GET  /api/health",
            "GET  /api/plants?q=...&limit=...",
            "GET  /api/plants/search?q=...&lang=...&limit=...",
            "GET  /api/plants/{id}",
            "GET  /api/formulations?q=...&category=...&include_treatments=true",
            "GET  /api/v1/llm/status",
            "GET  /api/v1/tools/status",
            "POST /api/v1/chat (multipart/form-data)",
            "POST /api/v1/chat/stream (multipart/form-data -> text/event-stream)",
            "POST /api/v1/chat/cancel/{request_id}",
            "POST /api/v1/chat/json (application/json)",
            "GET  /api/v1/chat/history?conversation_id=...",
            "POST /api/v1/chat/reset?conversation_id=...",
            "POST /api/v1/analyze (multipart/form-data)",
            "POST /api/analyze (multipart/form-data)",
            "GET  /api/v1/knowledge/leaf-catalog",
            "GET  /api/v1/knowledge/sample-leaf/{filename}",
            "GET  /api/v1/symptoms",
            "GET  /api/v1/symptoms/search?q=...&lang=en|te|hi|all&limit=20",
            "POST /api/v1/symptoms/classify (application/json)",
            "GET  /api/v1/symptoms/{symptom_id}",
            "GET  /api/v1/symptoms/{symptom_id}/translations",
            "GET  /api/v1/symptoms/{symptom_id}/conditions",
            "GET  /api/v1/symptoms/{symptom_id}/ayurvedic-indications",
            "GET  /api/v1/artifacts/{artifact_id}",
            "GET  /api/v1/logs/recent",
            "GET  /api/v1/logs/errors",
            "GET  /api/v1/logs/{request_id}"
        ]
    }))
}

async fn health_check(State(orch): State<Arc<Orchestrator>>) -> Json<HealthResponse> {
    let zs_ready = orch
        .bioclip_engine
        .as_ref()
        .map(|e| e.has_zero_shot_1357())
        .unwrap_or(false);
    let zs_count = orch
        .bioclip_engine
        .as_ref()
        .map(|e| e.zero_shot_1357_count())
        .unwrap_or(0);
    Json(HealthResponse {
        status: "ok".into(),
        backend: "rust-axum".into(),
        service: "AUSHIQ — Ayurvedic Reference Service".into(),
        models_ready: json!({
            "plant_domain_net": orch.domain_engine.is_some(),
            "plant_bioclip_2_5": orch.bioclip_engine.is_some(),
            "plant_bioclip_zero_shot_1357": zs_ready,
            "skin_densenet201_onnx": orch.skin_engine.is_some(),
            "local_ood_vision": orch.bioclip_engine.is_some(),
        }),
        datasets_ready: json!({
            "plant_species": orch.kb.species.len(),
            "zero_shot_ayurveda_species": zs_count,
            "aurvedha_plants": orch.kb.aurvedha_plants.len(),
            "aurvedha_formulations": orch.kb.formulations.len(),
            "aurvedha_treatment_methods": orch.kb.treatment_methods.len(),
            "aurvedha_source_references": orch.kb.aurvedha_reference_count,
            "aurvedha_safety_records": orch.kb.herb_safety_interactions.len(),
            "aurvedha_vernacular_records": orch.kb.vernacular_names.len(),
            "aurvedha_chemical_markers": orch.kb.chemical_markers.len(),
            "skin_conditions": orch.kb.skin_condition_names.len(),
            "symptom_records": orch.kb.symptoms.len(),
            "multilingual_symptoms": orch.kb.symptom_catalog.len(),
        }),
        llm_status: serde_json::to_value(orch.gemini_client.status()).unwrap_or(Value::Null),
    })
}

async fn llm_status(State(orch): State<Arc<Orchestrator>>) -> Json<Value> {
    Json(serde_json::to_value(orch.gemini_client.status()).unwrap_or(Value::Null))
}

async fn tools_status() -> Json<Value> {
    Json(json!({
        "tools": [],
        "web_search_enabled": false,
        "local_rag_enabled": true,
        "summary": {
            "total": 0,
            "real_local": 0,
            "unavailable_or_mock": 0
        }
    }))
}

pub(crate) fn map_orch_error(err: OrchestratorError) -> (StatusCode, Json<Value>) {
    match err {
        OrchestratorError::Validation(msg) => (
            StatusCode::BAD_REQUEST,
            Json(json!({"detail": {"error": "validation_error", "message": msg}})),
        ),
        OrchestratorError::PayloadTooLarge(msg) => (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({"detail": {"error": "payload_too_large", "message": msg}})),
        ),
        OrchestratorError::ModelUnavailable(msg) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"detail": {"error": "service_unavailable", "message": msg}})),
        ),
        OrchestratorError::Cancelled(msg) => (
            StatusCode::from_u16(499).unwrap_or(StatusCode::CONFLICT),
            Json(json!({"detail": {"error": "cancelled", "message": msg}})),
        ),
        OrchestratorError::Internal(msg) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"detail": {"error": "internal_error", "message": msg}})),
        ),
    }
}

pub(crate) struct ParsedMultipart {
    pub(crate) generic_images: Vec<UploadedRawImage>,
    pub(crate) plant_bytes: Option<Vec<u8>>,
    pub(crate) plant_filename: Option<String>,
    pub(crate) plant_ct: Option<String>,
    pub(crate) skin_bytes: Option<Vec<u8>>,
    pub(crate) skin_filename: Option<String>,
    pub(crate) skin_ct: Option<String>,
    pub(crate) text: Option<String>,
    pub(crate) context_json: Option<Value>,
    pub(crate) conversation_id: Option<String>,
    pub(crate) client_request_id: Option<String>,
}

async fn extract_multipart_fields(
    multipart: Multipart,
) -> Result<ParsedMultipart, (StatusCode, Json<Value>)> {
    extract_multipart_fields_with_role(multipart, "auto").await
}

pub(crate) async fn extract_multipart_fields_with_role(
    mut multipart: Multipart,
    default_file_role: &str,
) -> Result<ParsedMultipart, (StatusCode, Json<Value>)> {
    let mut language: Option<String> = None;
    let mut out = ParsedMultipart {
        generic_images: Vec::new(),
        plant_bytes: None,
        plant_filename: None,
        plant_ct: None,
        skin_bytes: None,
        skin_filename: None,
        skin_ct: None,
        text: None,
        context_json: None,
        conversation_id: None,
        client_request_id: None,
    };

    loop {
        let field = match multipart.next_field().await {
            Ok(Some(f)) => f,
            Ok(None) => break,
            Err(e) => {
                let code = if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
                    StatusCode::PAYLOAD_TOO_LARGE
                } else {
                    StatusCode::BAD_REQUEST
                };
                return Err((
                    code,
                    Json(json!({"detail": {"message": format!("Invalid multipart upload: {e}")}})),
                ));
            }
        };
        let raw_name = field.name().unwrap_or("").to_string();
        let resolved_name = if matches!(raw_name.as_str(), "image" | "file" | "photo") {
            match default_file_role {
                "plant" => "plant_image",
                "skin" => "skin_image",
                _ => raw_name.as_str(),
            }
        } else {
            raw_name.as_str()
        };
        match resolved_name {
            "image" | "images" | "file" | "files" | "photo" => {
                let fname = field.file_name().map(|s| s.to_string());
                let ctype = field.content_type().map(|s| s.to_string());
                let bytes = field.bytes().await.map_err(|e| {
                    let code = if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
                        StatusCode::PAYLOAD_TOO_LARGE
                    } else {
                        StatusCode::BAD_REQUEST
                    };
                    (
                        code,
                        Json(json!({"detail": {"message": format!("Invalid image upload: {e}")}})),
                    )
                })?;
                if !bytes.is_empty() {
                    if out.generic_images.len() >= MAX_MULTI_IMAGES {
                        return Err((
                            StatusCode::BAD_REQUEST,
                            Json(
                                json!({"detail": {"error": "validation_error", "message": format!("A maximum of {MAX_MULTI_IMAGES} images may be uploaded in a single message.")}}),
                            ),
                        ));
                    }
                    out.generic_images.push(UploadedRawImage {
                        bytes: bytes.to_vec(),
                        filename: fname,
                        content_type: ctype,
                    });
                }
            }
            "plant_image" | "leafImage" | "leaf_image" => {
                out.plant_filename = field.file_name().map(|s| s.to_string());
                out.plant_ct = field.content_type().map(|s| s.to_string());
                let bytes = field.bytes().await.map_err(|e| {
                    let code = if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
                        StatusCode::PAYLOAD_TOO_LARGE
                    } else {
                        StatusCode::BAD_REQUEST
                    };
                    (code, Json(json!({"detail": {"message": format!("Invalid plant_image upload: {e}")}})))
                })?;
                if !bytes.is_empty() {
                    out.plant_bytes = Some(bytes.to_vec());
                }
            }
            "skin_image" | "skinImage" => {
                out.skin_filename = field.file_name().map(|s| s.to_string());
                out.skin_ct = field.content_type().map(|s| s.to_string());
                let bytes = field.bytes().await.map_err(|e| {
                    let code = if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
                        StatusCode::PAYLOAD_TOO_LARGE
                    } else {
                        StatusCode::BAD_REQUEST
                    };
                    (code, Json(json!({"detail": {"message": format!("Invalid skin_image upload: {e}")}})))
                })?;
                if !bytes.is_empty() {
                    out.skin_bytes = Some(bytes.to_vec());
                }
            }
            "message" | "symptoms_text" | "symptom_text" | "symptomText" | "text" => {
                if let Ok(val) = field.text().await {
                    if !val.trim().is_empty() {
                        out.text = Some(val);
                    }
                }
            }
            "language" => {
                if let Ok(val) = field.text().await {
                    let t = val.trim();
                    if !t.is_empty() && !t.eq_ignore_ascii_case("auto") {
                        language = Some(t.to_string());
                    }
                }
            }
            "context_json" => {
                if let Ok(val) = field.text().await {
                    let trimmed = val.trim();
                    if !trimmed.is_empty() {
                        let parsed: Value = serde_json::from_str(trimmed).map_err(|e| {
                            (
                                StatusCode::BAD_REQUEST,
                                Json(json!({"detail": {"error": "validation_error", "message": format!("Invalid context_json payload: {e}")}})),
                            )
                        })?;
                        out.context_json = Some(parsed);
                    }
                }
            }
            "conversation_id" => {
                if let Ok(val) = field.text().await {
                    if !val.trim().is_empty() {
                        out.conversation_id = Some(val);
                    }
                }
            }
            "client_request_id" | "request_id" => {
                if let Ok(val) = field.text().await {
                    if !val.trim().is_empty() {
                        out.client_request_id = Some(val.trim().to_string());
                    }
                }
            }
            _ => {}
        }
    }

    if let Some(lang) = language {
        let mut obj = match out.context_json.take() {
            Some(Value::Object(m)) => m,
            _ => serde_json::Map::new(),
        };
        obj.insert("preferred_language".into(), Value::String(lang));
        out.context_json = Some(Value::Object(obj));
    }

    Ok(out)
}

async fn parse_multipart_and_run(
    orch: Arc<Orchestrator>,
    multipart: Multipart,
) -> Result<Json<ChatAnalysisResponse>, (StatusCode, Json<Value>)> {
    let mp = extract_multipart_fields(multipart).await?;
    let req_key = mp
        .client_request_id
        .clone()
        .unwrap_or_else(|| format!("req_{}", &Uuid::new_v4().simple().to_string()[..12]));
    let cancel_flag = orch.register_execution(&req_key);

    let res = orch
        .run_analysis_multi_universal(
            mp.generic_images,
            mp.plant_bytes,
            mp.plant_filename,
            mp.plant_ct,
            mp.skin_bytes,
            mp.skin_filename,
            mp.skin_ct,
            mp.text,
            mp.context_json,
            mp.conversation_id,
            Some(req_key.clone()),
            Some(cancel_flag),
            None,
        )
        .await;
    orch.finish_execution(&req_key);
    res.map(Json).map_err(map_orch_error)
}

struct SseCancelStream {
    rx: mpsc::UnboundedReceiver<StreamProgressEvent>,
    cancel_flag: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
}

impl Stream for SseCancelStream {
    type Item = Result<Event, Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut TaskContext<'_>) -> Poll<Option<Self::Item>> {
        match Pin::new(&mut self.rx).poll_recv(cx) {
            Poll::Ready(Some(ev)) => {
                let data = serde_json::to_string(&ev).unwrap_or_else(|_| "{}".into());
                let item = Event::default().event(ev.event).data(data);
                Poll::Ready(Some(Ok(item)))
            }
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

impl Drop for SseCancelStream {
    fn drop(&mut self) {
        if !self.finished.load(Ordering::SeqCst) {
            self.cancel_flag.store(true, Ordering::SeqCst);
        }
    }
}

async fn chat_stream(
    State(orch): State<Arc<Orchestrator>>,
    multipart: Multipart,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, (StatusCode, Json<Value>)> {
    let mp = extract_multipart_fields(multipart).await?;
    let req_key = mp
        .client_request_id
        .clone()
        .unwrap_or_else(|| format!("req_{}", &Uuid::new_v4().simple().to_string()[..12]));
    let cancel_flag = orch.register_execution(&req_key);
    let finished = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::unbounded_channel();

    let orch_bg = orch.clone();
    let req_bg = req_key.clone();
    let flag_bg = cancel_flag.clone();
    let fin_bg = finished.clone();

    tokio::spawn(async move {
        let res = orch_bg
            .run_analysis_multi_universal(
                mp.generic_images,
                mp.plant_bytes,
                mp.plant_filename,
                mp.plant_ct,
                mp.skin_bytes,
                mp.skin_filename,
                mp.skin_ct,
                mp.text,
                mp.context_json,
                mp.conversation_id,
                Some(req_bg.clone()),
                Some(flag_bg),
                Some(tx.clone()),
            )
            .await;

        fin_bg.store(true, Ordering::SeqCst);
        orch_bg.finish_execution(&req_bg);

        match res {
            Ok(resp) => {
                let _ = tx.send(StreamProgressEvent {
                    event: "done".into(),
                    request_id: req_bg,
                    stage: "COMPLETE".into(),
                    message: "Analysis complete".into(),
                    data: serde_json::to_value(&resp).ok(),
                });
            }
            Err(OrchestratorError::Cancelled(msg)) => {
                let _ = tx.send(StreamProgressEvent {
                    event: "cancelled".into(),
                    request_id: req_bg,
                    stage: "CANCELLED".into(),
                    message: msg,
                    data: None,
                });
            }
            Err(err) => {
                let (code, body) = map_orch_error(err);
                let _ = tx.send(StreamProgressEvent {
                    event: "error".into(),
                    request_id: req_bg,
                    stage: "ERROR".into(),
                    message: body
                        .0
                        .pointer("/detail/message")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Request failed")
                        .to_string(),
                    data: Some(
                        json!({"status_code": code.as_u16(), "detail": body.0.get("detail")}),
                    ),
                });
            }
        }
    });

    Ok(Sse::new(SseCancelStream {
        rx,
        cancel_flag,
        finished,
    })
    .keep_alive(KeepAlive::default()))
}

async fn chat_cancel(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath(request_id): AxumPath<String>,
) -> Json<Value> {
    let cancelled = orch.cancel_execution(request_id.trim());
    Json(json!({
        "request_id": request_id.trim(),
        "cancelled": cancelled,
        "status": if cancelled { "cancelling" } else { "not_active_or_finished" },
    }))
}

async fn chat_multipart(
    State(orch): State<Arc<Orchestrator>>,
    multipart: Multipart,
) -> Result<Json<ChatAnalysisResponse>, (StatusCode, Json<Value>)> {
    parse_multipart_and_run(orch, multipart).await
}

async fn analyze_multipart(
    State(orch): State<Arc<Orchestrator>>,
    multipart: Multipart,
) -> Result<Json<ChatAnalysisResponse>, (StatusCode, Json<Value>)> {
    parse_multipart_and_run(orch, multipart).await
}

async fn chat_json(
    State(orch): State<Arc<Orchestrator>>,
    Json(payload): Json<ChatJsonRequest>,
) -> Result<Json<ChatAnalysisResponse>, (StatusCode, Json<Value>)> {
    orch.run_analysis(
        None,
        None,
        None,
        None,
        None,
        None,
        Some(payload.message),
        payload.conversation_id,
    )
    .await
    .map(Json)
    .map_err(map_orch_error)
}

#[derive(Deserialize)]
struct ResetQuery {
    conversation_id: String,
}

async fn chat_history(
    State(orch): State<Arc<Orchestrator>>,
    Query(q): Query<ResetQuery>,
) -> Json<Value> {
    let cid = q.conversation_id.trim().to_string();
    if cid.is_empty() {
        return Json(json!({"conversation_id": cid, "messages": [], "context": Value::Null}));
    }
    let rich = orch.db.get_rich_messages(&cid).await.unwrap_or_default();
    let messages: Vec<Value> = rich
        .into_iter()
        .map(|m| {
            let mut obj = serde_json::Map::new();
            obj.insert("role".into(), Value::String(m.role));
            obj.insert("content".into(), Value::String(m.content));
            obj.insert("created_at".into(), Value::String(m.created_at));
            if let Some(Value::Object(meta)) = m.metadata {
                for (k, v) in meta {
                    obj.insert(k, v);
                }
            }
            Value::Object(obj)
        })
        .collect();
    let ctx = orch
        .db
        .get_last_analysis_context(&cid)
        .await
        .unwrap_or(None);
    let clean_ctx = ctx.map(|c| {
        json!({
            "predicted_plant": c.predicted_plant,
            "predicted_common_name": c.predicted_common_name,
            "skin_top_prediction": c.skin_top_prediction,
            "identified_symptoms": c.identified_symptoms,
            "uploaded_images": c.uploaded_images,
        })
    });
    Json(json!({
        "conversation_id": cid,
        "messages": messages,
        "context": clean_ctx,
    }))
}

async fn chat_reset(
    State(orch): State<Arc<Orchestrator>>,
    Query(q): Query<ResetQuery>,
) -> Json<Value> {
    let _ = orch.db.clear_session(&q.conversation_id).await;
    Json(json!({"cleared": true, "conversation_id": q.conversation_id}))
}

#[derive(Deserialize)]
struct LeafQuery {
    q: Option<String>,
    image_id: Option<String>,
}

async fn leaf_catalog(
    State(orch): State<Arc<Orchestrator>>,
    Query(params): Query<LeafQuery>,
) -> Json<Value> {
    let image_match = params
        .image_id
        .as_deref()
        .and_then(|id| orch.kb.lookup_leaf_image(id));
    let species_matches = params
        .q
        .as_deref()
        .map(|q| orch.kb.lookup_species(q))
        .unwrap_or_default();
    Json(json!({
        "status": {
            "dataset_pulled": !orch.kb.species.is_empty(),
            "species_count": orch.kb.species.len(),
            "aurvedha_species_count": orch.kb.aurvedha_plants.len(),
            "leaf_image_metadata_count": orch.kb.unique_leaf_count,
            "formulations_count": orch.kb.formulations.len(),
            "treatment_methods_count": orch.kb.treatment_methods.len(),
            "aurvedha_source_references_count": orch.kb.aurvedha_reference_count,
            "bioclip_live_inference_ready": orch.bioclip_engine.is_some(),
        },
        "image_match": image_match,
        "species_matches": species_matches,
    }))
}

#[derive(Deserialize)]
struct KnowledgeSearchQuery {
    q: Option<String>,
    limit: Option<usize>,
}

async fn knowledge_search(
    State(orch): State<Arc<Orchestrator>>,
    Query(params): Query<KnowledgeSearchQuery>,
) -> Json<Value> {
    let q = params.q.as_deref().unwrap_or("");
    let limit = params.limit.unwrap_or(10).clamp(1, 30);
    let res = orch.kb.search_knowledge(q, limit);
    Json(serde_json::to_value(res).unwrap_or_else(|_| json!({"query": q})))
}

#[derive(Deserialize)]
struct FormulationQuery {
    q: Option<String>,
    plant: Option<String>,
    condition: Option<String>,
    limit: Option<usize>,
}

async fn knowledge_formulations(
    State(orch): State<Arc<Orchestrator>>,
    Query(params): Query<FormulationQuery>,
) -> Json<Value> {
    let plants: Vec<String> = params
        .plant
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| vec![s.to_string()])
        .unwrap_or_default();
    let conds: Vec<String> = params
        .condition
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| vec![s.to_string()])
        .unwrap_or_default();
    let limit = params.limit.unwrap_or(10).clamp(1, 30);
    let matched = orch
        .kb
        .lookup_formulations(&plants, &conds, params.q.as_deref(), limit);
    let list = if matched.is_empty()
        && plants.is_empty()
        && conds.is_empty()
        && params.q.as_deref().map(str::trim).unwrap_or("").is_empty()
    {
        orch.kb.formulations.iter().take(limit).cloned().collect()
    } else {
        matched
    };
    let dosages = orch.kb.extract_dosage_references(&plants, &list);
    Json(json!({
        "total_catalog_formulations": orch.kb.formulations.len(),
        "formulations": list,
        "dosage_references": dosages,
    }))
}

async fn sample_leaf(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath(filename): AxumPath<String>,
) -> Response {
    let Some(path) = orch.kb.find_sample_leaf_file(&filename) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({"detail": format!("Sample leaf '{filename}' not found.")})),
        )
            .into_response();
    };
    match tokio::fs::read(&path).await {
        Ok(bytes) => ([("content-type", "image/jpeg")], bytes).into_response(),
        Err(_) => (
            StatusCode::NOT_FOUND,
            Json(json!({"detail": "Unable to read image file."})),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
struct SpeciesImageQuery {
    species: String,
}

async fn species_image(
    State(orch): State<Arc<Orchestrator>>,
    Query(params): Query<SpeciesImageQuery>,
) -> Response {
    let Some(path) = orch.kb.find_species_image_file(&params.species) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({"detail": format!("Species image '{}' not found.", params.species)})),
        )
            .into_response();
    };
    let ct = match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    };
    match tokio::fs::read(&path).await {
        Ok(bytes) => ([("content-type", ct)], bytes).into_response(),
        Err(_) => (
            StatusCode::NOT_FOUND,
            Json(json!({"detail": "Unable to read species image file."})),
        )
            .into_response(),
    }
}

struct SampleSpec {
    id: &'static str,
    title: &'static str,
    plant_filename: &'static str,
    skin_filename: &'static str,
    description: &'static str,
}

const SAMPLE_CASES: &[SampleSpec] = &[
    SampleSpec {
        id: "neem_eczema",
        title: "Sample 1: Neem Leaf + Eczema Rash",
        plant_filename: "neem_leaf_LEAF_03829.jpg",
        skin_filename: "eczema_skin_SKIN_00007.jpg",
        description: "I have an itchy red scaly rash on my elbow crease for 5 days. I attached the skin photo and a Neem leaf photo — can Azadirachta indica be used safely?",
    },
    SampleSpec {
        id: "aloe_acne_te_en",
        title: "Sample 2: Aloe Vera + Facial Acne",
        plant_filename: "aloe_leaf_LEAF_02501.jpg",
        skin_filename: "acne_skin_SKIN_00527.jpg",
        description: "Painful pimples and redness on my face for 1 week. I attached the skin photo and Aloe vera leaf photo — is it safe to apply?",
    },
    SampleSpec {
        id: "ricinus_toxicity_safety",
        title: "Sample 3: Ricinus + Psoriasis Safety Check",
        plant_filename: "ricinus_leaf_LEAF_03051.jpg",
        skin_filename: "psoriasis_skin_SKIN_00343.jpg",
        description: "Painful spreading lesions with burning and fever for 2 days. Can I use Ricinus communis leaves or seeds for this?",
    },
];

async fn list_samples() -> Json<Value> {
    let list: Vec<Value> = SAMPLE_CASES
        .iter()
        .map(|s| {
            json!({
                "id": s.id,
                "title": s.title,
                "plant_filename": s.plant_filename,
                "skin_filename": s.skin_filename,
                "description": s.description,
            })
        })
        .collect();
    Json(json!({"samples": list}))
}

async fn get_sample_image(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath((sample_id, role)): AxumPath<(String, String)>,
) -> Response {
    let Some(spec) = SAMPLE_CASES.iter().find(|s| s.id == sample_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({"detail": format!("Sample '{sample_id}' not found.")})),
        )
            .into_response();
    };
    let filename = match role.as_str() {
        "plant" => spec.plant_filename,
        "skin" => spec.skin_filename,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"detail": "Role must be 'plant' or 'skin'."})),
            )
                .into_response()
        }
    };
    let path = orch.config.samples_dir.join(filename);
    match tokio::fs::read(&path).await {
        Ok(bytes) => ([("content-type", "image/jpeg")], bytes).into_response(),
        Err(_) => (
            StatusCode::NOT_FOUND,
            Json(json!({"detail": format!("Sample file '{filename}' missing on disk.")})),
        )
            .into_response(),
    }
}

async fn get_artifact(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath(artifact_id): AxumPath<String>,
) -> Response {
    match orch.get_artifact(&artifact_id) {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) if e.contains("Invalid") => {
            (StatusCode::BAD_REQUEST, Json(json!({"detail": e}))).into_response()
        }
        Err(e) => (StatusCode::NOT_FOUND, Json(json!({"detail": e}))).into_response(),
    }
}

#[derive(Deserialize)]
struct LogLimitQuery {
    limit: Option<usize>,
}

async fn logs_recent(
    State(orch): State<Arc<Orchestrator>>,
    Query(q): Query<LogLimitQuery>,
) -> Json<Value> {
    let entries = read_recent_logs(&orch.config.logs_dir, q.limit.unwrap_or(50).min(500), None);
    Json(json!({"count": entries.len(), "entries": entries}))
}

async fn logs_errors(
    State(orch): State<Arc<Orchestrator>>,
    Query(q): Query<LogLimitQuery>,
) -> Json<Value> {
    let entries = read_recent_logs(
        &orch.config.logs_dir,
        q.limit.unwrap_or(50).min(500),
        Some("errors.log"),
    );
    Json(json!({"count": entries.len(), "entries": entries}))
}

async fn logs_by_request(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath(request_id): AxumPath<String>,
) -> Json<Value> {
    let entries = read_logs_for_request(&orch.config.logs_dir, &request_id);
    Json(json!({"request_id": request_id, "count": entries.len(), "entries": entries}))
}
