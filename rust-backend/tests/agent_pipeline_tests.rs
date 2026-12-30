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
            (
                "symptom_text",
                "  Severe   itchy red rash on my forearm for 5 days  ",
            ),
            (
                "context_json",
                r#"{"age_group":"adult","source":"frontend_form"}"#,
            ),
        ],
        &[],
    );

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analyze")
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let v: Value = serde_json::from_slice(&bytes).unwrap();

    assert_eq!(v["routing_mode"], "symptoms_only");
    assert_eq!(
        v["execution_flow"],
        serde_json::json!(["A1", "A2", "A4", "A6", "A3"])
    );

    // A1 checks
    let a1 = &v["agents"]["a1_input_processing"];
    assert!(a1["request_id"].as_str().unwrap().starts_with("req_"));
    assert_eq!(a1["validation_status"], "VALID");
    assert_eq!(
        a1["normalized_text"],
        "Severe itchy red rash on my forearm for 5 days"
    );

    // A2 evidence separation & context extraction checks
    let a2 = &v["agents"]["a2_detail_analysis"];
    assert_eq!(
        a2["evidence_layers"]["derived_information"]["extracted_context"]["reported_duration"],
        "for 5 days"
    );
    assert_eq!(
        a2["evidence_layers"]["derived_information"]["extracted_context"]
            ["user_supplied_context_json"]["age_group"],
        "adult"
    );
    assert_eq!(
        a2["evidence_layers"]["inferred_information"]["status"],
        "NOT_YET_RUN"
    );

    // A4 fusion & non-diagnostic disclaimer checks
    let a4 = &v["symptom_analysis"];
    assert_eq!(
        a4["fusion_report"]["modality_evidence"]["symptom_text_used"],
        true
    );
    assert_eq!(
        a4["fusion_report"]["modality_evidence"]["skin_image_used"],
        false
    );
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
    let ui_html = String::from_utf8_lossy(&ui_res.into_body().collect().await.unwrap().to_bytes())
        .to_string();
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
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={b_empty}"),
                )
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
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={b_bad_ctx}"),
                )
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
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={b_mime}"),
                )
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
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={b_big}"),
                )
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
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={b_503}"),
                )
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
    assert_eq!(
        payload.extracted_context.reported_duration.as_deref(),
        Some("for 2 days")
    );
    assert_eq!(
        payload.extracted_context.reported_severity.as_deref(),
        Some("painful")
    );

    let provider = DatasetSymptomFallbackProvider { kb: &kb };
    let sym_ev = provider
        .extract_symptoms(payload.symptoms_text.as_deref().unwrap())
        .unwrap();
    assert_eq!(sym_ev.provider_mode, "DATASET_FALLBACK");
    assert!(!sym_ev.llm_configured);

    let fusion =
        fuse_symptom_and_skin_evidence(Some(&sym_ev), None, None, &ExtractedContext::default());
    assert!(fusion
        .missing_modalities
        .contains(&"skin_image".to_string()));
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
    assert!(
        a1_oct.valid,
        "application/octet-stream should fall back to magic bytes"
    );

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
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={b_stream}"),
                )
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
    assert!(
        ct.contains("text/event-stream"),
        "Expected SSE content-type, got {ct}"
    );
    let sse_text = String::from_utf8(
        r_stream
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(sse_text.contains("event: started"));
    assert!(sse_text.contains("event: stage"));
    assert!(sse_text.contains("event: done"));
    assert!(sse_text.contains("Azadirachta indica"));

    // Extract conversation_id from done frame and verify GET /api/v1/chat/history returns rich cards
    let done_line = sse_text
        .lines()
        .rfind(|l| l.starts_with("data:") && l.contains("\"stage\":\"COMPLETE\""))
        .expect("done SSE frame");
    let done_val: Value =
        serde_json::from_str(done_line.trim_start_matches("data:").trim()).unwrap();
    let cid = done_val["data"]["conversation_id"]
        .as_str()
        .unwrap()
        .to_string();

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
    let hist_val: Value =
        serde_json::from_slice(&r_hist.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let msgs = hist_val["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[1]["role"], "assistant");
    assert_eq!(msgs[1]["routing_mode"], "botanical_query");
    assert!(!msgs[1]["knowledge_mapping"]["matched_records"]
        .as_array()
        .unwrap()
        .is_empty());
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
    let c_val: Value =
        serde_json::from_slice(&r_cancel.into_body().collect().await.unwrap().to_bytes()).unwrap();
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
            Some(cid.clone()),
            Some("cancel_req_42".into()),
            Some(cancel_flag),
            None,
        )
        .await;
    state.finish_execution("cancel_req_42");
    assert!(matches!(
        cancelled_res,
        Err(OrchestratorError::Cancelled(_))
    ));
    let after_cancel_msgs = state.db.get_rich_messages(&cid).await.unwrap();
    assert_eq!(
        after_cancel_msgs.len(),
        2,
        "Cancelled run must not append messages to SQLite"
    );
}

#[tokio::test]
async fn test_honest_llm_status_and_deterministic_qa_preserved() {
    let mut cfg = AppConfig::from_root(project_root());
    cfg.gemini_api_key = None;
    let tmp = tempfile::tempdir().unwrap();
    cfg.logs_dir = tmp.path().join("logs");
    cfg.artifacts_dir = tmp.path().join("artifacts");

    let state = build_app_state(cfg, true, false).await;
    let app = build_router(state);

    // 1. GET /api/v1/health reports Gemini status honestly when unconfigured
    let health_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health_res.status(), StatusCode::OK);
    let health_json: Value =
        serde_json::from_slice(&health_res.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    assert_eq!(health_json["llm_status"]["configured"], false);
    assert_eq!(health_json["llm_status"]["provider"], "google_gemini");

    // 2. GET /api/v1/llm/status matches health llm_status identically
    let llm_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/llm/status")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(llm_res.status(), StatusCode::OK);
    let llm_json: Value =
        serde_json::from_slice(&llm_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(llm_json, health_json["llm_status"]);

    // 3. Unconfigured GEMINI_API_KEY on in-domain general health query returns 503 (out-of-domain math is declined cleanly)
    let ood_math_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"message":"What is 2 + 3?"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ood_math_res.status(), StatusCode::OK);
    let ood_math_json: Value =
        serde_json::from_slice(&ood_math_res.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    assert_eq!(ood_math_json["routing_mode"], "out_of_domain_declined");
    assert!(ood_math_json["answer"]
        .as_str()
        .unwrap_or("")
        .contains("specialized in Ayurvedic healthcare"));

    let health_503_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"message":"What are general preventive health checkups?"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health_503_res.status(), StatusCode::SERVICE_UNAVAILABLE);
    let math_json: Value =
        serde_json::from_slice(&health_503_res.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    assert!(math_json["detail"]["message"]
        .as_str()
        .unwrap_or("")
        .contains("GEMINI_API_KEY"));

    // 4. Botanical query falls back cleanly to grounded A6/A3 output with llm_configured=false
    let bot_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"message":"What are the medicinal uses of Neem?"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bot_res.status(), StatusCode::OK);
    let bot_json: Value =
        serde_json::from_slice(&bot_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(bot_json["routing_mode"], "botanical_query");
    assert_eq!(bot_json["llm_configured"], false);
    assert_eq!(
        bot_json["llm_provider"],
        "google_gemini (unconfigured_fallback_a3)"
    );
    assert!(bot_json["answer"]
        .as_str()
        .unwrap()
        .contains("Azadirachta indica"));

    // 5. Multipart /api/v1/chat and SSE /api/v1/chat/stream also preserve unconfigured fallback metadata
    let b_chat = "----LLMHONESTCHAT1";
    let chat_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat")
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={b_chat}"),
                )
                .body(Body::from(build_multipart_body(
                    b_chat,
                    &[("message", "What are the medicinal uses of Neem?")],
                    &[],
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(chat_res.status(), StatusCode::OK);
    let chat_json: Value =
        serde_json::from_slice(&chat_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(chat_json["llm_configured"], false);
    assert!(chat_json["answer"]
        .as_str()
        .unwrap()
        .contains("Azadirachta indica"));

    let b_stream = "----LLMHONESTSTREAM1";
    let stream_res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/stream")
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={b_stream}"),
                )
                .body(Body::from(build_multipart_body(
                    b_stream,
                    &[("message", "What are the medicinal uses of Neem?")],
                    &[],
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(stream_res.status(), StatusCode::OK);
    let sse_text = String::from_utf8(
        stream_res
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    let done_line = sse_text
        .lines()
        .rfind(|l| l.starts_with("data:") && l.contains("\"stage\":\"COMPLETE\""))
        .expect("done SSE frame");
    let done_val: Value =
        serde_json::from_str(done_line.trim_start_matches("data:").trim()).unwrap();
    assert!(done_val["data"]["answer"]
        .as_str()
        .unwrap()
        .contains("Azadirachta indica"));
    assert_eq!(done_val["data"]["llm_configured"], false);
}

#[tokio::test]
async fn test_missing_onnx_runtime_graceful_degradation_and_text_independence() {
    use ayurvedic_rust_backend::models::{
        check_cached_ort_env_compatibility, get_or_init_ort_env_with_override,
        resolve_ort_dylib_path, OrtDylibResolution,
    };

    let mut cfg = AppConfig::from_root(project_root());
    let tmp = tempfile::tempdir().unwrap();
    cfg.logs_dir = tmp.path().join("logs");
    cfg.artifacts_dir = tmp.path().join("artifacts");
    // Point both model dirs to nonexistent paths and run with load_models=true
    cfg.bioclip_onnx_dir = tmp.path().join("missing_bioclip_onnx");
    cfg.skin_onnx_dir = tmp.path().join("missing_skin_onnx");

    // Deterministic explicit ORT_DYLIB_PATH validation without mutating process-wide env vars.
    let isolated_dir = tmp.path().join("isolated_model_dir");
    std::fs::create_dir_all(&isolated_dir).unwrap();
    let fallback_dll_name = if cfg!(target_os = "windows") {
        "onnxruntime.dll"
    } else if cfg!(target_os = "macos") {
        "libonnxruntime.dylib"
    } else {
        "libonnxruntime.so"
    };
    let discovered_dll = isolated_dir.join(fallback_dll_name);
    std::fs::write(&discovered_dll, b"placeholder").unwrap();

    let missing_dll = tmp.path().join("nonexistent_onnxruntime.dll");
    let resolve_missing =
        resolve_ort_dylib_path(&isolated_dir, Some(missing_dll.to_str().unwrap()));
    assert!(
        resolve_missing.is_err(),
        "Explicit missing ORT_DYLIB_PATH must fail without falling back to discovered runtime"
    );

    let ort_err =
        get_or_init_ort_env_with_override(&isolated_dir, Some(missing_dll.to_str().unwrap()));
    assert!(
        ort_err.is_err(),
        "Missing explicit ORT_DYLIB_PATH must return Err, not panic"
    );

    let ort_dir_err =
        get_or_init_ort_env_with_override(&isolated_dir, Some(isolated_dir.to_str().unwrap()));
    assert!(
        ort_dir_err.is_err(),
        "Directory passed as ORT_DYLIB_PATH must return Err"
    );

    let invalid_dll = tmp.path().join("corrupt_ort.dll");
    std::fs::write(&invalid_dll, b"not-a-valid-shared-library").unwrap();
    let ort_invalid_err =
        get_or_init_ort_env_with_override(&isolated_dir, Some(invalid_dll.to_str().unwrap()));
    assert!(
        ort_invalid_err.is_err(),
        "Invalid explicit ORT_DYLIB_PATH must return Err cleanly"
    );

    // Empty override preserves automatic runtime discovery; cached mismatch is rejected.
    assert_eq!(
        resolve_ort_dylib_path(&isolated_dir, Some("  ")).unwrap(),
        OrtDylibResolution::Discovered(discovered_dll.clone())
    );
    assert!(check_cached_ort_env_compatibility(
        Some(&discovered_dll),
        &OrtDylibResolution::Explicit(invalid_dll),
    )
    .is_err());

    let state = build_app_state(cfg, true, true).await;

    assert!(
        state.skin_engine.is_none(),
        "SkinEngine should gracefully be None when ONNX artifacts/runtime are missing"
    );
    assert!(
        state.bioclip_engine.is_none(),
        "BioClipEngine should gracefully be None when ONNX artifacts/runtime are missing"
    );

    let app = build_router(state);

    // 1. Health endpoint reports models unavailable cleanly without crashing
    let h_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(h_res.status(), StatusCode::OK);
    let h_json: Value =
        serde_json::from_slice(&h_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(h_json["models_ready"]["plant_bioclip_2_5"], false);
    assert_eq!(h_json["models_ready"]["skin_densenet201_onnx"], false);
    assert_eq!(h_json["models_ready"]["local_ood_vision"], false);
    assert_eq!(h_json["llm_status"]["configured"], false);

    // 2. Text-only symptom analysis remains fully operational independently of ONNX
    let b_txt = "----TXTONLY1";
    let r_txt = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analyze")
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={b_txt}"),
                )
                .body(Body::from(build_multipart_body(
                    b_txt,
                    &[("symptom_text", "itchy red rash on my arm for 3 days")],
                    &[],
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_txt.status(), StatusCode::OK);
    let txt_json: Value =
        serde_json::from_slice(&r_txt.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(txt_json["routing_mode"], "symptoms_only");
    assert_eq!(txt_json["execution_mode"], "REAL_AGENT");
    assert_eq!(txt_json["symptom_analysis"]["real_model_available"], false);
    assert_eq!(
        txt_json["symptom_analysis"]["adapter_source"],
        "m2_optional_interface + a4_fusion"
    );
    assert_eq!(txt_json["llm_configured"], false);
    let cid = txt_json["conversation_id"].as_str().unwrap().to_string();

    // 3. Frontend session history & reset endpoints work cleanly
    let hist_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/chat/history?conversation_id={cid}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hist_res.status(), StatusCode::OK);
    let hist_json: Value =
        serde_json::from_slice(&hist_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(hist_json["messages"].as_array().unwrap().len(), 2);

    let reset_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/chat/reset?conversation_id={cid}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reset_res.status(), StatusCode::OK);
    let reset_json: Value =
        serde_json::from_slice(&reset_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(reset_json["cleared"], true);

    // 4. Plant & skin image uploads return controlled 503 error without fabricating predictions
    let png = make_png(160, 160);
    let b_plant = "----PLANT503";
    let r_plant = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analyze")
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={b_plant}"),
                )
                .body(Body::from(build_multipart_body(
                    b_plant,
                    &[],
                    &[("plant_image", "leaf.png", "image/png", &png)],
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_plant.status(), StatusCode::SERVICE_UNAVAILABLE);
    let p_err: Value =
        serde_json::from_slice(&r_plant.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(p_err["detail"]["error"], "service_unavailable");
    assert!(p_err["plant_identification"].is_null());

    let b_skin = "----SKIN503";
    let r_skin = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analyze")
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={b_skin}"),
                )
                .body(Body::from(build_multipart_body(
                    b_skin,
                    &[("symptom_text", "itchy rash")],
                    &[("skin_image", "skin.png", "image/png", &png)],
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_skin.status(), StatusCode::SERVICE_UNAVAILABLE);
    let s_err: Value =
        serde_json::from_slice(&r_skin.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(s_err["detail"]["error"], "service_unavailable");
    assert!(s_err["symptom_analysis"].is_null());

    // 5. SSE stream also reports a controlled error event on missing ONNX instead of hanging or crashing
    let b_sse = "----SSE503";
    let r_sse = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/stream")
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={b_sse}"),
                )
                .body(Body::from(build_multipart_body(
                    b_sse,
                    &[],
                    &[("plant_image", "leaf.png", "image/png", &png)],
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_sse.status(), StatusCode::OK);
    let sse_body = String::from_utf8(
        r_sse
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(sse_body.contains("event: error"));
    assert!(sse_body.contains("503"));

    // 6. Error logs recorded the unavailable model errors cleanly
    let err_logs_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/logs/errors")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(err_logs_res.status(), StatusCode::OK);
    let err_logs_json: Value =
        serde_json::from_slice(&err_logs_res.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    assert!(err_logs_json["count"].as_u64().unwrap() >= 2);

    // 7. Leaf catalog, samples & tools status remain operational without ONNX
    let lc_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/knowledge/leaf-catalog?q=Azadirachta")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(lc_res.status(), StatusCode::OK);
    let lc_json: Value =
        serde_json::from_slice(&lc_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(lc_json["status"]["bioclip_live_inference_ready"], false);
    assert!(!lc_json["species_matches"].as_array().unwrap().is_empty());

    let tools_res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/tools/status")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tools_res.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_ayurvedic_kb_formulations_safety_and_api_optimization() {
    use ayurvedic_rust_backend::agents::a6::run_a6_with_query;
    use ayurvedic_rust_backend::db::Database;
    use ayurvedic_rust_backend::tools::{
        classify_evidence_tier, parse_europepmc_json, PubMedArticle,
    };
    use std::sync::{Arc, Mutex};

    let root = project_root();
    let cfg = AppConfig::from_root(root.clone());
    let kb = KnowledgeBase::load(&cfg);

    // Task 1: Structured KB search across Ayurvedic name, scientific name, condition, and preparation
    assert_eq!(kb.species.len(), 391);
    assert!(
        kb.formulations.len() >= 14,
        "Expected classical Ayurvedic formulations loaded"
    );
    let nimba_hits = kb.search_knowledge("Nimba", 5);
    assert!(nimba_hits
        .matched_plants
        .iter()
        .any(|p| p.scientific_name == "Azadirachta indica"));
    let karanja_hits = kb.search_knowledge("Karanja", 5);
    assert!(karanja_hits
        .matched_plants
        .iter()
        .any(|p| p.scientific_name == "Pongamia pinnata"
            && p.verification_status == "verified_reference_monograph"));
    assert!(karanja_hits
        .matched_formulations
        .iter()
        .any(|f| f.formulation_name.contains("Karanja Taila")));

    // Task 2: Formulations across Churna, Kwatha, Taila, Ghrita, Lepa, Swarasa & Drug Rash suppression
    let cats: std::collections::HashSet<&str> = kb
        .formulations
        .iter()
        .map(|f| f.category.as_str())
        .collect();
    for expected in ["Churna", "Kwatha", "Taila", "Ghrita", "Lepa", "Swarasa"] {
        assert!(
            cats.contains(expected),
            "Missing classical formulation category: {expected}"
        );
    }
    let urt_forms = kb.lookup_formulations(&[], &["COND_URTICARIA".into()], None, 5);
    assert!(
        urt_forms
            .iter()
            .any(|f| f.formulation_name.contains("Haridra Khanda")
                && f.classification == "classical_ayurvedic_reference"),
        "Expected Haridra Khanda for Urticaria"
    );
    let rash_forms = kb.lookup_formulations(&[], &["COND_DRUG_RASH".into()], None, 5);
    assert!(
        rash_forms.is_empty(),
        "Drug Rash must NOT auto-recommend herbal formulations"
    );

    // Task 3: Dosage references (traceable vs unverified) + 9-axis Safety Validation
    let a6_preg = run_a6_with_query(
        None,
        None,
        &["Azadirachta indica".into(), "Pelargonium graveolens".into()],
        Some("I am pregnant and taking warfarin. What is the dosage?"),
        &kb,
        None,
    );
    assert!(a6_preg
        .dosage_references
        .iter()
        .any(|d| d.entity_name.contains("Azadirachta indica") && d.is_established));
    assert!(a6_preg.dosage_references.iter().any(|d| d
        .entity_name
        .contains("Pelargonium graveolens")
        && !d.is_established
        && d.dosage_value_and_unit.contains("Not established")));
    assert!(!a6_preg.safety_validation.pregnancy_and_lactation.is_empty());
    assert!(!a6_preg.safety_validation.patient_context_flags.is_empty());
    assert!(a6_preg
        .safety_validation
        .patient_context_flags
        .iter()
        .any(|f| f.contains("Pregnancy") || f.contains("Medication Interactions")));

    // Task 4 & 6: Disease -> Formulation mapping & Suitability Verdict for unsuitable plant vs condition
    let a6_fungal = run_a6_with_query(
        None,
        None,
        &["Hibiscus rosa-sinensis".into()],
        Some("Can Hibiscus help fungal infection tinea?"),
        &kb,
        None,
    );
    let _ = a6_fungal;
    let fake_a4_tinea = ayurvedic_rust_backend::agents::a4::A4Result {
        agent: "A4".into(),
        execution_mode: "REAL_MODEL".into(),
        is_mock: false,
        real_model_available: true,
        adapter_source: "test".into(),
        identified_symptoms: vec!["itching".into(), "scaling".into()],
        confidence_scores: Default::default(),
        skin_analysis: None,
        ood_assessment: None,
        symptom_text_analysis: None,
        structured_symptom_classification: None,
        skin_condition_ids: vec!["COND_FUNGAL_TINEA".into()],
        urgency_levels: vec![],
        red_flags: vec![],
        candidate_categories: vec![],
        fusion_report: None,
        notes: String::new(),
    };
    let a6_hib_tinea = run_a6_with_query(
        Some(&fake_a4_tinea),
        None,
        &["Hibiscus rosa-sinensis".into()],
        Some("Can Hibiscus help tinea?"),
        &kb,
        None,
    );
    let verdict = a6_hib_tinea
        .plant_evaluation_verdict
        .as_ref()
        .expect("suitability verdict");
    assert_eq!(verdict.suitability_status, "Unsupported for This Condition");
    assert!(
        !verdict.alternative_candidates.is_empty(),
        "Expected condition-relevant antifungal alternative candidates (e.g. Neem/Karanja)"
    );
    assert!(!a6_hib_tinea.disease_condition_chains.is_empty());

    // Task 5: Evidence tier classification + Authors/DOI parsing + SQLite Research Cache
    assert_eq!(
        classify_evidence_tier(
            "Clinical Trial / Study",
            "randomized controlled trial in patients"
        ),
        "Human Clinical Trial"
    );
    assert_eq!(
        classify_evidence_tier("Peer-Reviewed Research", "antimicrobial mic assay in vitro"),
        "Laboratory / In-Vitro Research"
    );
    let epmc_raw = serde_json::json!({
        "resultList": {
            "result": [{
                "pmid": "99887766",
                "doi": "10.1016/j.jaim.2024.01",
                "authorString": "Sharma A, Patel R.",
                "title": "Randomized controlled clinical trial of Pongamia pinnata extract in tinea corporis",
                "journalInfo": {"journal": {"title": "Journal of Ayurveda and Integrative Medicine"}},
                "pubYear": "2024",
                "pubTypeList": {"pubType": ["Clinical Trial"]},
                "abstractText": "Patients with fungal tinea were evaluated in a clinical trial."
            }]
        }
    })
    .to_string();
    let parsed_epmc = parse_europepmc_json(
        &epmc_raw,
        &["Pongamia pinnata".into()],
        &["tinea".into()],
        true,
        3,
    );
    assert_eq!(parsed_epmc.len(), 1);
    assert_eq!(parsed_epmc[0].authors, "Sharma A, Patel R");
    assert_eq!(parsed_epmc[0].doi, "10.1016/j.jaim.2024.01");
    assert_eq!(parsed_epmc[0].evidence_tier, "Human Clinical Trial");

    let db = Database::connect_in_memory().await.unwrap();
    let cached_payload = serde_json::to_string(&parsed_epmc).unwrap();
    db.upsert_cached_research(
        "p=[pongamia pinnata]|c=[tinea]|t=[]|self=true",
        &cached_payload,
    )
    .await
    .unwrap();
    let hit = db
        .get_cached_research("p=[pongamia pinnata]|c=[tinea]|t=[]|self=true", 24)
        .await
        .unwrap()
        .expect("SQLite research cache hit");
    let decoded: Vec<PubMedArticle> = serde_json::from_str(&hit).unwrap();
    assert_eq!(decoded[0].doi, "10.1016/j.jaim.2024.01");

    // Task 8 & 1: HTTP /api/v1/knowledge/search + formulations + Level 1 zero-Gemini-call optimization
    let gemini_calls = Arc::new(Mutex::new(0usize));
    let gc_srv = gemini_calls.clone();
    let stub_app = axum::Router::new().route(
        "/v1beta/models/{model_and_action}",
        axum::routing::post(move || {
            let gc_srv = gc_srv.clone();
            async move {
                *gc_srv.lock().unwrap() += 1;
                axum::Json(serde_json::json!({
                    "candidates": [{"content": {"parts": [{"text": "Stub Gemini synthesis"}]}}]
                }))
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, stub_app).await;
    });

    let tmp = tempfile::tempdir().unwrap();
    let mut cfg_api = AppConfig::from_root(root);
    cfg_api.sqlite_path = tmp.path().join("level1.sqlite");
    cfg_api.artifacts_dir = tmp.path().join("artifacts");
    cfg_api.logs_dir = tmp.path().join("logs");
    cfg_api.gemini_api_key = Some("TEST_LEVEL1_OPT".into());
    cfg_api.gemini_api_base_url = format!("http://{addr}");

    let state = build_app_state(cfg_api, false, false).await;
    let app = build_router(state);

    let ks_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/knowledge/search?q=Kwatha")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ks_res.status(), StatusCode::OK);
    let ks_json: Value =
        serde_json::from_slice(&ks_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert!(!ks_json["matched_formulations"]
        .as_array()
        .unwrap()
        .is_empty());

    let kf_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/knowledge/formulations?condition=COND_URTICARIA")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(kf_res.status(), StatusCode::OK);
    let kf_json: Value =
        serde_json::from_slice(&kf_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert!(!kf_json["formulations"].as_array().unwrap().is_empty());
    assert!(!kf_json["dosage_references"].as_array().unwrap().is_empty());

    // Greetings and Ayurvedic identity run locally with 0 Gemini API calls!
    for q in ["Hello!", "What is your name?"] {
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/chat/json")
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::json!({"message": q}).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        let rv: Value =
            serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(rv["llm_provider"], "local_level1_deterministic");
    }

    // Strict Ayurvedic Domain Restriction: out-of-domain queries are declined BEFORE calling Gemini (0 API calls)
    for ood_q in [
        "What is 1+1?",
        "Explain Java constructors.",
        "What is photosynthesis?",
        "What is the capital of France and who was Napoleon?",
        "Write a poem about outer space.",
        "Recommend top sci-fi movies on Netflix.",
    ] {
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/chat/json")
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::json!({"message": ood_q}).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        let rv: Value =
            serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(
            rv["routing_mode"], "out_of_domain_declined",
            "Expected decline for OOD query: {ood_q}"
        );
        assert!(rv["answer"]
            .as_str()
            .unwrap_or("")
            .contains("specialized in Ayurvedic healthcare"));
    }
    assert_eq!(
        *gemini_calls.lock().unwrap(),
        0,
        "Expected 0 Gemini API calls for greetings, identity, and all out-of-domain declined queries"
    );

    // Health vs Science distinction & Mixed Queries:
    // "What is diabetes?", "What is the Ayurvedic perspective on diabetes?", "What is the medicinal importance of Tulsi?" MUST answer;
    // Mixed queries must answer ONLY the healthcare part and decline the off-topic part.
    for (q, expected_mode) in [
        ("What is diabetes?", "symptoms_only"),
        ("What is the Ayurvedic perspective on diabetes?", "botanical_query"),
        ("What is the medicinal importance of Tulsi?", "botanical_query"),
    ] {
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/chat/json")
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::json!({"message": q}).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        let rv: Value =
            serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(rv["routing_mode"], expected_mode, "Failed query: {q}");
    }

    let mixed_r = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "message": "What is the medicinal importance of Tulsi and also explain Java constructors?"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mixed_r.status(), StatusCode::OK);
    let mixed_v: Value =
        serde_json::from_slice(&mixed_r.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(mixed_v["routing_mode"], "botanical_query");
    let mixed_ans = mixed_v["answer"].as_str().unwrap_or("");
    assert!(
        mixed_ans.contains("Stub Gemini synthesis")
            && mixed_ans.contains("specialized in Ayurvedic healthcare"),
        "Mixed query must answer healthcare portion AND decline unrelated part: {mixed_ans}"
    );
}
