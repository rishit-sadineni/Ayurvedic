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
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_core::Stream;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::api::schemas::{
    ChatAnalysisResponse, ChatJsonRequest, HealthResponse, ResearchRequest, ResearchResponse,
};
use crate::logging::{read_logs_for_request, read_recent_logs};
use crate::orchestrator::{Orchestrator, OrchestratorError, StreamProgressEvent};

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
        .route("/api/v1/research", post(external_research))
        .route("/api/v1/knowledge/leaf-catalog", get(leaf_catalog))
        .route("/api/v1/knowledge/sample-leaf/{filename}", get(sample_leaf))
        .route("/api/v1/samples", get(list_samples))
        .route("/api/v1/samples/{sample_id}/{role}", get(get_sample_image))
        .route("/api/v1/artifacts/{artifact_id}", get(get_artifact))
        .route("/api/v1/logs/recent", get(logs_recent))
        .route("/api/v1/logs/errors", get(logs_errors))
        .route("/api/v1/logs/{request_id}", get(logs_by_request))
        // Mobile / phone-compatible `/api/*` endpoints (processes scans on this PC and returns mobile + rich JSON)
        .route("/api/health", get(mobile_health))
        .route("/api/plants", get(mobile_list_plants))
        .route("/api/plants/{id}", get(mobile_get_plant))
        .route("/api/analyze/plant", post(mobile_analyze_plant))
        .route("/api/analyze/skin", post(mobile_analyze_skin))
        .route("/api/analyze/multimodal", post(mobile_analyze_multimodal))
        .route("/api/analyze/symptoms", post(mobile_analyze_symptoms))
        .route("/api/recommendations", post(mobile_analyze_symptoms))
        .layer(DefaultBodyLimit::max(25 * 1024 * 1024))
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
        "service": "Ayurvedic AI & Botanical Assistant (Rust Axum)",
        "endpoints": [
            "GET  /api/v1/health",
            "GET  /api/v1/llm/status",
            "GET  /api/v1/tools/status",
            "POST /api/v1/chat (multipart/form-data)",
            "POST /api/v1/chat/stream (multipart/form-data -> text/event-stream)",
            "POST /api/v1/chat/cancel/{request_id}",
            "POST /api/v1/chat/json (application/json)",
            "GET  /api/v1/chat/history?conversation_id=...",
            "POST /api/v1/chat/reset?conversation_id=...",
            "POST /api/v1/analyze (multipart/form-data)",
            "POST /api/v1/research (application/json)",
            "GET  /api/v1/knowledge/leaf-catalog",
            "GET  /api/v1/knowledge/sample-leaf/{filename}",
            "GET  /api/v1/artifacts/{artifact_id}",
            "GET  /api/v1/logs/recent",
            "GET  /api/v1/logs/errors",
            "GET  /api/v1/logs/{request_id}"
        ]
    }))
}

async fn health_check(State(orch): State<Arc<Orchestrator>>) -> Json<HealthResponse> {
    let agy_ok = crate::agy::is_agy_available();
    let port = orch.config.port;
    let lan_urls: Vec<String> = crate::agy::local_lan_ipv4_addrs()
        .into_iter()
        .map(|ip| format!("http://{ip}:{port}"))
        .collect();
    Json(HealthResponse {
        status: "ok".into(),
        backend: "rust-axum".into(),
        service: "Ayurvedic AI & Botanical Decision-Support Assistant (Rust)".into(),
        models_ready: json!({
            "plant_bioclip_2_5": orch.bioclip_engine.is_some(),
            "skin_densenet201_onnx": orch.skin_engine.is_some(),
            "local_ood_vision": orch.bioclip_engine.is_some(),
            "antigravity_host_agy": agy_ok,
        }),
        datasets_ready: json!({
            "plant_species": orch.kb.species.len(),
            "skin_conditions": orch.kb.skin_condition_names.len(),
            "symptom_records": orch.kb.symptoms.len(),
        }),
        llm_status: json!({
            "configured": agy_ok,
            "provider": if agy_ok { "antigravity_cli (agy)" } else { "deterministic_local_qa + web_search" },
            "model": if agy_ok { json!(crate::agy::DEFAULT_AGY_MODEL) } else { Value::Null },
            "message": if agy_ok {
                "Local ONNX vision models + Antigravity CLI (agy) host fallback are active."
            } else {
                "Deterministic local Q&A, BioCLIP 2.5 ONNX, Skin ONNX, and public web search are active."
            }
        }),
        lan_urls,
    })
}

async fn llm_status() -> Json<Value> {
    let agy_ok = crate::agy::is_agy_available();
    Json(json!({
        "configured": agy_ok,
        "provider": if agy_ok { "antigravity_cli (agy)" } else { "deterministic_local_qa + web_search" },
        "model": if agy_ok { json!(crate::agy::DEFAULT_AGY_MODEL) } else { Value::Null },
        "agy_path": crate::agy::resolve_agy_executable().map(|p| p.display().to_string()),
        "message": if agy_ok {
            "Antigravity CLI (agy) host fallback is active for unknown queries and low-confidence vision cases."
        } else {
            "Antigravity CLI (agy) not found; using deterministic local Q&A and public web search."
        }
    }))
}

async fn tools_status() -> Json<Value> {
    Json(json!({
        "tools": [
            {
                "name": "web_search",
                "category": "web_search",
                "python_accessible": false,
                "rust_native": true,
                "execution_mode": "real_local",
                "is_mock": false,
                "purpose": "Public DuckDuckGo HTML & Wikipedia API search via Reqwest."
            },
            {
                "name": "website_reader",
                "category": "website_extraction",
                "python_accessible": false,
                "rust_native": true,
                "execution_mode": "real_local",
                "is_mock": false,
                "purpose": "SSRF-protected public webpage retrieval and HTML text extraction via Reqwest & Scraper."
            }
        ],
        "summary": {
            "total": 2,
            "real_local": 2,
            "unavailable_or_mock": 0
        }
    }))
}

fn map_orch_error(err: OrchestratorError) -> (StatusCode, Json<Value>) {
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

struct ParsedMultipart {
    plant_bytes: Option<Vec<u8>>,
    plant_filename: Option<String>,
    plant_ct: Option<String>,
    skin_bytes: Option<Vec<u8>>,
    skin_filename: Option<String>,
    skin_ct: Option<String>,
    text: Option<String>,
    language: Option<String>,
    context_json: Option<Value>,
    conversation_id: Option<String>,
    client_request_id: Option<String>,
    use_web_search: bool,
}

async fn extract_multipart_fields(
    multipart: Multipart,
) -> Result<ParsedMultipart, (StatusCode, Json<Value>)> {
    extract_multipart_fields_with_role(multipart, "plant").await
}

async fn extract_multipart_fields_with_role(
    mut multipart: Multipart,
    default_file_role: &str,
) -> Result<ParsedMultipart, (StatusCode, Json<Value>)> {
    let mut out = ParsedMultipart {
        plant_bytes: None,
        plant_filename: None,
        plant_ct: None,
        skin_bytes: None,
        skin_filename: None,
        skin_ct: None,
        text: None,
        language: None,
        context_json: None,
        conversation_id: None,
        client_request_id: None,
        use_web_search: false,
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
                return Err((code, Json(json!({"detail": {"message": format!("Invalid multipart upload: {e}")}}))));
            }
        };
        let name = field.name().unwrap_or("").to_string();
        let resolved_name = if name == "file" {
            if default_file_role == "skin" { "skin_image" } else { "plant_image" }
        } else {
            name.as_str()
        };
        match resolved_name {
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
                        out.language = Some(t.to_string());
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
            "use_web_search" => {
                if let Ok(val) = field.text().await {
                    out.use_web_search = val.trim().eq_ignore_ascii_case("true") || val.trim() == "1";
                }
            }
            _ => {}
        }
    }

    if let Some(ref lang) = out.language {
        let mut obj = match out.context_json.take() {
            Some(Value::Object(m)) => m,
            _ => serde_json::Map::new(),
        };
        obj.insert("preferred_language".into(), Value::String(lang.clone()));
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
        .run_analysis_streamable(
            mp.plant_bytes,
            mp.plant_filename,
            mp.plant_ct,
            mp.skin_bytes,
            mp.skin_filename,
            mp.skin_ct,
            mp.text,
            mp.context_json,
            mp.use_web_search,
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
            .run_analysis_streamable(
                mp.plant_bytes,
                mp.plant_filename,
                mp.plant_ct,
                mp.skin_bytes,
                mp.skin_filename,
                mp.skin_ct,
                mp.text,
                mp.context_json,
                mp.use_web_search,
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
                    data: Some(json!({"status_code": code.as_u16(), "detail": body.0.get("detail")})),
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
        payload.use_web_search,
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
    let ctx = orch.db.get_last_analysis_context(&cid).await.unwrap_or(None);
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

async fn external_research(
    State(orch): State<Arc<Orchestrator>>,
    Json(payload): Json<ResearchRequest>,
) -> Result<Json<ResearchResponse>, (StatusCode, Json<Value>)> {
    orch.run_external_research(payload.url.as_deref(), payload.query.as_deref())
        .await
        .map(Json)
        .map_err(map_orch_error)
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
    let image_match = params.image_id.as_deref().and_then(|id| orch.kb.lookup_leaf_image(id));
    let species_matches = params.q.as_deref().map(|q| orch.kb.lookup_species(q)).unwrap_or_default();
    Json(json!({
        "status": {
            "dataset_pulled": !orch.kb.species.is_empty(),
            "species_count": orch.kb.species.len(),
            "leaf_image_metadata_count": orch.kb.unique_leaf_count,
            "bioclip_live_inference_ready": orch.bioclip_engine.is_some(),
        },
        "image_match": image_match,
        "species_matches": species_matches,
    }))
}

async fn sample_leaf(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath(filename): AxumPath<String>,
) -> Response {
    let Some(path) = orch.kb.find_sample_leaf_file(&filename) else {
        return (StatusCode::NOT_FOUND, Json(json!({"detail": format!("Sample leaf '{filename}' not found.")}))).into_response();
    };
    match tokio::fs::read(&path).await {
        Ok(bytes) => ([("content-type", "image/jpeg")], bytes).into_response(),
        Err(_) => (StatusCode::NOT_FOUND, Json(json!({"detail": "Unable to read image file."}))).into_response(),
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
        return (StatusCode::NOT_FOUND, Json(json!({"detail": format!("Sample '{sample_id}' not found.")}))).into_response();
    };
    let filename = match role.as_str() {
        "plant" => spec.plant_filename,
        "skin" => spec.skin_filename,
        _ => return (StatusCode::BAD_REQUEST, Json(json!({"detail": "Role must be 'plant' or 'skin'."}))).into_response(),
    };
    let path = orch.config.samples_dir.join(filename);
    match tokio::fs::read(&path).await {
        Ok(bytes) => ([("content-type", "image/jpeg")], bytes).into_response(),
        Err(_) => (StatusCode::NOT_FOUND, Json(json!({"detail": format!("Sample file '{filename}' missing on disk.")}))).into_response(),
    }
}

async fn get_artifact(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath(artifact_id): AxumPath<String>,
) -> Response {
    match orch.get_artifact(&artifact_id) {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) if e.contains("Invalid") => (StatusCode::BAD_REQUEST, Json(json!({"detail": e}))).into_response(),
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
    let entries = read_recent_logs(&orch.config.logs_dir, q.limit.unwrap_or(50).min(500), Some("errors.log"));
    Json(json!({"count": entries.len(), "entries": entries}))
}

async fn logs_by_request(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath(request_id): AxumPath<String>,
) -> Json<Value> {
    let entries = read_logs_for_request(&orch.config.logs_dir, &request_id);
    Json(json!({"request_id": request_id, "count": entries.len(), "entries": entries}))
}

async fn mobile_health(State(orch): State<Arc<Orchestrator>>) -> Json<Value> {
    let agy_ok = crate::agy::is_agy_available();
    let port = orch.config.port;
    let lan_urls: Vec<String> = crate::agy::local_lan_ipv4_addrs()
        .into_iter()
        .map(|ip| format!("http://{ip}:{port}"))
        .collect();
    Json(json!({
        "status": "ok",
        "backend": "rust-axum",
        "database": "rust-sqlite",
        "antigravity_host_agy": agy_ok,
        "models_ready": {
            "plant_bioclip_2_5": orch.bioclip_engine.is_some(),
            "skin_densenet201_onnx": orch.skin_engine.is_some(),
        },
        "lan_urls": lan_urls,
        "timestamp": chrono::Utc::now().to_rfc3339(),
    }))
}

#[derive(Deserialize)]
struct MobilePlantsQuery {
    search: Option<String>,
    q: Option<String>,
}

async fn mobile_list_plants(
    State(orch): State<Arc<Orchestrator>>,
    Query(query): Query<MobilePlantsQuery>,
) -> Json<Value> {
    let term = query.search.or(query.q).unwrap_or_default().trim().to_ascii_lowercase();
    let items: Vec<Value> = orch
        .kb
        .species
        .iter()
        .filter(|s| {
            term.is_empty()
                || s.common_name.to_ascii_lowercase().contains(&term)
                || s.scientific_name.to_ascii_lowercase().contains(&term)
                || s.medicinal_uses.to_ascii_lowercase().contains(&term)
                || s.health_conditions.to_ascii_lowercase().contains(&term)
        })
        .take(100)
        .map(|s| {
            json!({
                "_id": s.plant_id,
                "plant_id": s.plant_id,
                "commonName": s.common_name,
                "scientificName": s.scientific_name,
                "family": s.botanical_family,
                "genus": s.genus,
                "medicinalUses": s.medicinal_uses,
                "healthConditions": s.health_conditions,
                "leafShape": s.leaf_shape,
                "leafTexture": s.leaf_texture,
            })
        })
        .collect();
    Json(json!({"count": items.len(), "plants": items}))
}

async fn mobile_get_plant(
    State(orch): State<Arc<Orchestrator>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let id_low = id.trim().to_ascii_lowercase();
    let found = orch.kb.species.iter().find(|s| {
        s.plant_id.eq_ignore_ascii_case(id.trim())
            || s.scientific_name.to_ascii_lowercase() == id_low
            || s.common_name.to_ascii_lowercase() == id_low
    });
    match found {
        Some(s) => Json(json!({
            "plant": {
                "_id": s.plant_id,
                "plant_id": s.plant_id,
                "commonName": s.common_name,
                "scientificName": s.scientific_name,
                "family": s.botanical_family,
                "genus": s.genus,
                "medicinalUses": s.medicinal_uses,
                "healthConditions": s.health_conditions,
                "leafShape": s.leaf_shape,
                "leafMargin": s.leaf_margin,
                "leafTexture": s.leaf_texture,
                "sources": s.sources,
            }
        }))
        .into_response(),
        None => (StatusCode::NOT_FOUND, Json(json!({"detail": "Plant not found"}))).into_response(),
    }
}

fn to_mobile_analysis_json(resp: ChatAnalysisResponse, analysis_type: &str) -> Value {
    let plant_val = resp.plant_identification.clone().unwrap_or(Value::Null);
    let sym_val = resp.symptom_analysis.clone().unwrap_or(Value::Null);
    let kb_val = resp.knowledge_mapping.clone().unwrap_or(Value::Null);

    let top_plant_preds: Vec<Value> = plant_val
        .get("candidate_plants")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|c| {
                    json!({
                        "scientificName": c.get("botanical_name").cloned().unwrap_or(Value::Null),
                        "commonName": c.get("common_name").cloned().unwrap_or(Value::Null),
                        "confidence": c.get("confidence").cloned().unwrap_or(json!(0.0)),
                        "family": c.get("botanical_family").cloned().unwrap_or(Value::Null),
                        "medicinalUses": c.get("medicinal_uses").cloned().unwrap_or(Value::Null),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let skin_preds: Vec<Value> = sym_val
        .get("skin_analysis")
        .and_then(|s| s.get("differential_predictions"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|c| {
                    json!({
                        "condition_id": c.get("condition_id").cloned().unwrap_or(Value::Null),
                        "condition_label": c.get("condition_name").cloned().unwrap_or(Value::Null),
                        "confidence": c.get("confidence").cloned().unwrap_or(json!(0.0)),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    json!({
        "analysisType": analysis_type,
        "phase": "rust-local-plus-agy",
        "isMock": false,
        "request_id": resp.request_id,
        "conversation_id": resp.conversation_id,
        "routing_mode": resp.routing_mode,
        "answer": resp.answer,
        "llm_provider": resp.llm_provider,
        "disclaimer": resp.safety_notices.first().cloned().unwrap_or_else(|| "Educational reference only — consult a qualified clinician before treatment.".to_string()),
        "plantIdentification": {
            "skipped": plant_val.is_null(),
            "topPredictions": top_plant_preds,
            "raw": plant_val,
        },
        "symptomIdentification": {
            "skipped": sym_val.is_null(),
            "skinAnalysis": {
                "predictions": skin_preds,
                "raw": sym_val.get("skin_analysis").cloned().unwrap_or(Value::Null),
            },
            "symptomAnalysis": sym_val.get("symptom_text_analysis").cloned().unwrap_or(Value::Null),
        },
        "symptomPlantMapping": {
            "supportedMappings": kb_val.get("matched_records").cloned().unwrap_or(json!([])),
            "raw": kb_val,
        },
        "detailAnalysis": {
            "summary": resp.answer,
            "isMockComposite": false,
        },
        "explainableAi": {
            "summary": resp.answer,
            "limitations": resp.safety_notices,
            "sources": resp.sources,
        },
        "agentTrace": resp.execution_flow,
        "timestamp": resp.created_at,
    })
}

async fn run_mobile_multipart(
    orch: Arc<Orchestrator>,
    multipart: Multipart,
    default_role: &str,
    analysis_type: &str,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let mp = extract_multipart_fields_with_role(multipart, default_role).await?;
    let req_key = mp
        .client_request_id
        .clone()
        .unwrap_or_else(|| format!("mob_{}", &Uuid::new_v4().simple().to_string()[..12]));
    let cancel_flag = orch.register_execution(&req_key);
    let res = orch
        .run_analysis_streamable(
            mp.plant_bytes,
            mp.plant_filename,
            mp.plant_ct,
            mp.skin_bytes,
            mp.skin_filename,
            mp.skin_ct,
            mp.text,
            mp.context_json,
            mp.use_web_search,
            mp.conversation_id,
            Some(req_key.clone()),
            Some(cancel_flag),
            None,
        )
        .await;
    orch.finish_execution(&req_key);
    match res {
        Ok(r) => Ok(Json(to_mobile_analysis_json(r, analysis_type))),
        Err(e) => Err(map_orch_error(e)),
    }
}

async fn mobile_analyze_plant(
    State(orch): State<Arc<Orchestrator>>,
    multipart: Multipart,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    run_mobile_multipart(orch, multipart, "plant", "plant").await
}

async fn mobile_analyze_skin(
    State(orch): State<Arc<Orchestrator>>,
    multipart: Multipart,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    run_mobile_multipart(orch, multipart, "skin", "skin").await
}

async fn mobile_analyze_multimodal(
    State(orch): State<Arc<Orchestrator>>,
    multipart: Multipart,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    run_mobile_multipart(orch, multipart, "plant", "multimodal").await
}

#[derive(Deserialize)]
struct MobileSymptomsPayload {
    #[serde(alias = "symptomText")]
    symptom_text: Option<String>,
    text: Option<String>,
    language: Option<String>,
    conversation_id: Option<String>,
}

async fn mobile_analyze_symptoms(
    State(orch): State<Arc<Orchestrator>>,
    Json(payload): Json<MobileSymptomsPayload>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let text = payload.symptom_text.or(payload.text).unwrap_or_default();
    let ctx_json = payload
        .language
        .filter(|l| !l.trim().is_empty() && !l.trim().eq_ignore_ascii_case("auto"))
        .map(|l| json!({"preferred_language": l}));
    let req_key = format!("mob_{}", &Uuid::new_v4().simple().to_string()[..12]);
    let cancel_flag = orch.register_execution(&req_key);
    let res = orch
        .run_analysis_streamable(
            None,
            None,
            None,
            None,
            None,
            None,
            Some(text),
            ctx_json,
            false,
            payload.conversation_id,
            Some(req_key.clone()),
            Some(cancel_flag),
            None,
        )
        .await;
    orch.finish_execution(&req_key);
    match res {
        Ok(r) => Ok(Json(to_mobile_analysis_json(r, "symptoms"))),
        Err(e) => Err(map_orch_error(e)),
    }
}
