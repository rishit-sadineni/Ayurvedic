//! Dedicated integration tests for the Rust agent pipeline:
//! A1 Input Processing, A2 Context & Evidence Separation, A4 Evidence Fusion,
//! M2 Option A interface, and `/api/v1/analyze` + `/api/v1/chat` API compatibility.

use std::io::Cursor;
use std::path::PathBuf;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use image::{DynamicImage, ImageFormat, RgbImage};
use serde_json::Value;
use tower::ServiceExt;

use ayurvedic_rust_backend::agents::a1::{run_a1, MAX_IMAGE_BYTES};
use ayurvedic_rust_backend::agents::a2::{run_a2_with_context, ExtractedContext};
use ayurvedic_rust_backend::agents::a4_fusion::{
    fuse_symptom_and_skin_evidence, DatasetSymptomFallbackProvider, SymptomEvidenceProvider,
};
use ayurvedic_rust_backend::config::AppConfig;
use ayurvedic_rust_backend::knowledge::KnowledgeBase;
use ayurvedic_rust_backend::{build_app_state, build_router};

fn project_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.parent().expect("parent").to_path_buf()
}

fn make_png(w: u32, h: u32) -> Vec<u8> {
    let mut img = RgbImage::new(w, h);
    for (x, y, px) in img.enumerate_pixels_mut() {
        *px = image::Rgb([((x * 3 + y * 5) % 200 + 25) as u8, 120, 70]);
    }
    let mut buf = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(img)
        .write_to(&mut buf, ImageFormat::Png)
        .unwrap();
    buf.into_inner()
}

fn build_multipart_body(
    boundary: &str,
    fields: &[(&str, &str)],
    files: &[(&str, &str, &str, &[u8])],
) -> Vec<u8> {
    let mut body = Vec::new();
    for (k, v) in fields {
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    for (field, filename, mime, bytes) in files {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{filename}\"\r\nContent-Type: {mime}\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    body
}

#[tokio::test]
async fn test_api_analyze_with_symptom_text_context_json_and_artifact_retrieval() {
    let mut cfg = AppConfig::from_root(project_root());
    let tmp = tempfile::tempdir().unwrap();
    cfg.logs_dir = tmp.path().join("logs");
    cfg.artifacts_dir = tmp.path().join("artifacts");

    let state = build_app_state(cfg, true, false).await;
    let app = build_router(state);

    let boundary = "----AGENTPIPELINEANALYZE1";
    let body = build_multipart_body(
        boundary,
        &[
            ("symptom_text", "  Severe   itchy red rash on my forearm for 5 days  "),
            ("context_json", r#"{"age_group":"adult","source":"frontend_form"}"#),
        ],
        &[],
    );

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analyze")
                .header("content-type", format!("multipart/form-data; boundary={boundary}"))
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let v: Value = serde_json::from_slice(&bytes).unwrap();

    assert_eq!(v["routing_mode"], "symptoms_only");
    assert_eq!(v["execution_flow"], serde_json::json!(["A1", "A2", "A4", "A6", "A3"]));

    // A1 checks
    let a1 = &v["agents"]["a1_input_processing"];
    assert!(a1["request_id"].as_str().unwrap().starts_with("req_"));
    assert_eq!(a1["validation_status"], "VALID");
    assert_eq!(a1["normalized_text"], "Severe itchy red rash on my forearm for 5 days");

    // A2 evidence separation & context extraction checks
    let a2 = &v["agents"]["a2_detail_analysis"];
    assert_eq!(
        a2["evidence_layers"]["derived_information"]["extracted_context"]["reported_duration"],
        "for 5 days"
    );
    assert_eq!(
        a2["evidence_layers"]["derived_information"]["extracted_context"]["user_supplied_context_json"]["age_group"],
        "adult"
    );
    assert_eq!(
        a2["evidence_layers"]["inferred_information"]["status"],
        "NOT_YET_RUN"
    );

    // A4 fusion & non-diagnostic disclaimer checks
    let a4 = &v["symptom_analysis"];
    assert_eq!(a4["fusion_report"]["modality_evidence"]["symptom_text_used"], true);
    assert_eq!(a4["fusion_report"]["modality_evidence"]["skin_image_used"], false);
    assert!(a4["fusion_report"]["disclaimer"]
        .as_str()
        .unwrap()
        .contains("NOT a medical diagnosis"));

    // Artifact retrieval endpoint check
    let artifact_id = v["artifact_id"].as_str().unwrap();
    let art_res = app
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/artifacts/{artifact_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(art_res.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_api_status_codes_400_413_503_and_frontend_served() {
    let mut cfg = AppConfig::from_root(project_root());
    let tmp = tempfile::tempdir().unwrap();
    cfg.logs_dir = tmp.path().join("logs");
    cfg.artifacts_dir = tmp.path().join("artifacts");

    let state = build_app_state(cfg, true, false).await;
    let app = build_router(state);

    // 1. Frontend HTML served at GET /
    let ui_res = app
        .clone()
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(ui_res.status(), StatusCode::OK);
    let ui_html = String::from_utf8_lossy(&ui_res.into_body().collect().await.unwrap().to_bytes()).to_string();
    assert!(ui_html.contains("/api/v1/chat"));
    assert!(ui_html.contains("Ayurvedic AI"));

    // 2. Empty multipart -> 400 Bad Request
    let b_empty = "----EMPTY1";
    let r_empty = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analyze")
                .header("content-type", format!("multipart/form-data; boundary={b_empty}"))
                .body(Body::from(build_multipart_body(b_empty, &[], &[])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_empty.status(), StatusCode::BAD_REQUEST);

    // 3. Invalid context_json -> 400 Bad Request
    let b_bad_ctx = "----BADCTX1";
    let r_bad_ctx = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analyze")
                .header("content-type", format!("multipart/form-data; boundary={b_bad_ctx}"))
                .body(Body::from(build_multipart_body(
                    b_bad_ctx,
                    &[("symptom_text", "itching"), ("context_json", "{not-json}")],
                    &[],
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_bad_ctx.status(), StatusCode::BAD_REQUEST);

    // 4. Unsupported MIME type -> 400 Bad Request
    let b_mime = "----BADMIME1";
    let png = make_png(160, 160);
    let r_mime = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analyze")
                .header("content-type", format!("multipart/form-data; boundary={b_mime}"))
                .body(Body::from(build_multipart_body(
                    b_mime,
                    &[],
                    &[("skin_image", "notes.pdf", "application/pdf", &png)],
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_mime.status(), StatusCode::BAD_REQUEST);

    // 5. Oversized image (> 10 MB) -> 413 Payload Too Large
    let b_big = "----BIGFILE1";
    let oversized = vec![0u8; MAX_IMAGE_BYTES + 1024];
    let r_413 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analyze")
                .header("content-type", format!("multipart/form-data; boundary={b_big}"))
                .body(Body::from(build_multipart_body(
                    b_big,
                    &[],
                    &[("skin_image", "huge.png", "image/png", &oversized)],
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_413.status(), StatusCode::PAYLOAD_TOO_LARGE);

    // 6. Valid skin image when ONNX model unavailable -> 503 Service Unavailable (no fabricated prediction)
    let b_503 = "----NOONNX1";
    let r_503 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat")
                .header("content-type", format!("multipart/form-data; boundary={b_503}"))
                .body(Body::from(build_multipart_body(
                    b_503,
                    &[("message", "itchy rash")],
                    &[("skin_image", "skin.png", "image/png", &png)],
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_503.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[test]
fn test_a1_a2_a4_dataset_fallback_end_to_end_pipeline() {
    let cfg = AppConfig::from_root(project_root());
    let kb = KnowledgeBase::load(&cfg);

    let a1 = run_a1(
        None,
        None,
        None,
        None,
        None,
        None,
        Some("  painful   blisters with fever for 2 days  "),
        None,
    );
    assert!(a1.valid);

    let bundle = run_a2_with_context(&a1, None, None, None, false, None).unwrap();
    let payload = bundle.output.a4_payload.as_ref().unwrap();
    assert_eq!(payload.extracted_context.reported_duration.as_deref(), Some("for 2 days"));
    assert_eq!(payload.extracted_context.reported_severity.as_deref(), Some("painful"));

    let provider = DatasetSymptomFallbackProvider { kb: &kb };
    let sym_ev = provider
        .extract_symptoms(payload.symptoms_text.as_deref().unwrap())
        .unwrap();
    assert_eq!(sym_ev.provider_mode, "DATASET_FALLBACK");
    assert!(!sym_ev.llm_configured);

    let fusion = fuse_symptom_and_skin_evidence(
        Some(&sym_ev),
        None,
        None,
        &ExtractedContext::default(),
    );
    assert!(fusion.missing_modalities.contains(&"skin_image".to_string()));
    assert!(!fusion.possible_conditions.is_empty());
}

#[tokio::test]
async fn test_sse_streaming_cancellation_rich_history_and_octet_stream_mime() {
    use ayurvedic_rust_backend::orchestrator::OrchestratorError;

    // 1. application/octet-stream MIME fallback works for valid PNG bytes
    let png = make_png(128, 128);
    let a1_oct = run_a1(
        Some(&png),
        Some("leaf.png"),
        Some("application/octet-stream"),
        None,
        None,
        None,
        None,
        None,
    );
    assert!(a1_oct.valid, "application/octet-stream should fall back to magic bytes");

    let mut cfg = AppConfig::from_root(project_root());
    let tmp = tempfile::tempdir().unwrap();
    cfg.logs_dir = tmp.path().join("logs");
    cfg.artifacts_dir = tmp.path().join("artifacts");
    let state = build_app_state(cfg, true, false).await;
    let app = build_router(state.clone());

    // 2. POST /api/v1/chat/stream emits SSE started, stage, and done events + persists rich history
    let b_stream = "----SSEBOUNDARY1";
    let r_stream = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/stream")
                .header("content-type", format!("multipart/form-data; boundary={b_stream}"))
                .body(Body::from(build_multipart_body(
                    b_stream,
                    &[
                        ("message", "What are the medicinal uses of Neem leaves?"),
                        ("client_request_id", "test_sse_req_1"),
                    ],
                    &[],
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_stream.status(), StatusCode::OK);
    let ct = r_stream
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ct.contains("text/event-stream"), "Expected SSE content-type, got {ct}");
    let sse_text = String::from_utf8(r_stream.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(sse_text.contains("event: started"));
    assert!(sse_text.contains("event: stage"));
    assert!(sse_text.contains("event: done"));
    assert!(sse_text.contains("Azadirachta indica"));

    // Extract conversation_id from done frame and verify GET /api/v1/chat/history returns rich cards
    let done_line = sse_text
        .lines()
        .rfind(|l| l.starts_with("data:") && l.contains("\"stage\":\"COMPLETE\""))
        .expect("done SSE frame");
    let done_val: Value = serde_json::from_str(done_line.trim_start_matches("data:").trim()).unwrap();
    let cid = done_val["data"]["conversation_id"].as_str().unwrap().to_string();

    let r_hist = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/chat/history?conversation_id={cid}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_hist.status(), StatusCode::OK);
    let hist_val: Value = serde_json::from_slice(&r_hist.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let msgs = hist_val["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[1]["role"], "assistant");
    assert_eq!(msgs[1]["routing_mode"], "botanical_query");
    assert!(!msgs[1]["knowledge_mapping"]["matched_records"].as_array().unwrap().is_empty());
    assert!(!msgs[1]["safety_notices"].as_array().unwrap().is_empty());

    // 3. Cancellation endpoint + run_analysis_streamable pre-cancelled run does not save stale history
    let cancel_flag = state.register_execution("cancel_req_42");
    let r_cancel = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/cancel/cancel_req_42")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_cancel.status(), StatusCode::OK);
    let c_val: Value = serde_json::from_slice(&r_cancel.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(c_val["cancelled"], true);

    let cancelled_res = state
        .run_analysis_streamable(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("1 + 1".into()),
            None,
            false,
            Some(cid.clone()),
            Some("cancel_req_42".into()),
            Some(cancel_flag),
            None,
        )
        .await;
    state.finish_execution("cancel_req_42");
    assert!(matches!(cancelled_res, Err(OrchestratorError::Cancelled(_))));
    let after_cancel_msgs = state.db.get_rich_messages(&cid).await.unwrap();
    assert_eq!(after_cancel_msgs.len(), 2, "Cancelled run must not append messages to SQLite");
}
