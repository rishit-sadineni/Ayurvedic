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
async fn test_llm_status_honestly_reports_disabled_external_llm_and_preserves_deterministic_qa() {
    let mut cfg = AppConfig::from_root(project_root());
    let tmp = tempfile::tempdir().unwrap();
    cfg.logs_dir = tmp.path().join("logs");
    cfg.artifacts_dir = tmp.path().join("artifacts");

    let state = build_app_state(cfg, true, false).await;
    let app = build_router(state);

    // 1. /api/v1/health must report external LLM disabled while preserving deterministic local QA flag
    let h_res = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(h_res.status(), StatusCode::OK);
    let h_json: Value = serde_json::from_slice(&h_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(h_json["status"], "ok");
    assert_eq!(h_json["llm_status"]["configured"], false);
    assert_eq!(h_json["llm_status"]["enabled"], false);
    assert_eq!(h_json["llm_status"]["operational"], false);
    assert_eq!(h_json["llm_status"]["provider"], "none");
    assert!(h_json["llm_status"]["model"].is_null());
    assert_eq!(h_json["llm_status"]["deterministic_local_qa"], true);
    assert_eq!(h_json["llm_status"]["web_search_fallback"], true);

    // 2. /api/v1/llm/status must match
    let l_res = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/llm/status").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(l_res.status(), StatusCode::OK);
    let l_json: Value = serde_json::from_slice(&l_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(l_json["configured"], false);
    assert_eq!(l_json["enabled"], false);
    assert_eq!(l_json["operational"], false);
    assert_eq!(l_json["provider"], "none");
    assert!(l_json["model"].is_null());
    assert_eq!(l_json["deterministic_local_qa"], true);

    // 3. Deterministic local QA still works and reports llm_configured=false, llm_provider="none"
    let r_math = app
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
    assert_eq!(r_math.status(), StatusCode::OK);
    let m_json: Value = serde_json::from_slice(&r_math.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(m_json["routing_mode"], "general_chat");
    assert_eq!(m_json["answer"], "2 + 3 = 5");
    assert_eq!(m_json["llm_configured"], false);
    assert_eq!(m_json["llm_provider"], "none");
    assert_eq!(m_json["execution_mode"], "REAL_AGENT");
    assert_eq!(m_json["execution_flow"], serde_json::json!(["A1", "DeterministicQA"]));
    assert_eq!(m_json["agents"]["deterministic_local_qa"]["active"], true);

    let r_java = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"message":"Explain Java constructors."}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_java.status(), StatusCode::OK);
    let j_json: Value = serde_json::from_slice(&r_java.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert!(j_json["answer"].as_str().unwrap().to_lowercase().contains("constructor"));
    assert_eq!(j_json["llm_configured"], false);
    assert_eq!(j_json["llm_provider"], "none");

    // 4. Botanical query also reports llm_configured=false, llm_provider="none"
    let r_bot = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"message":"What are the medicinal uses of Neem leaves?"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_bot.status(), StatusCode::OK);
    let b_json: Value = serde_json::from_slice(&r_bot.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(b_json["routing_mode"], "botanical_query");
    assert_eq!(b_json["llm_configured"], false);
    assert_eq!(b_json["llm_provider"], "none");
}

#[tokio::test]
async fn test_missing_onnx_graceful_degradation_text_analysis_and_frontend_contracts() {
    let mut cfg = AppConfig::from_root(project_root());
    let tmp = tempfile::tempdir().unwrap();
    cfg.logs_dir = tmp.path().join("logs");
    cfg.artifacts_dir = tmp.path().join("artifacts");
    // Point ONNX model directories to non-existent paths and run with load_models=true
    cfg.bioclip_onnx_dir = tmp.path().join("missing_bioclip_onnx");
    cfg.skin_onnx_dir = tmp.path().join("missing_skin_onnx");

    let state = build_app_state(cfg, true, true).await;
    assert!(state.bioclip_engine.is_none());
    assert!(state.skin_engine.is_none());
    let app = build_router(state);

    // 1. Health reports models unavailable cleanly without crashing
    let h_res = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(h_res.status(), StatusCode::OK);
    let h_json: Value = serde_json::from_slice(&h_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(h_json["models_ready"]["plant_bioclip_2_5"], false);
    assert_eq!(h_json["models_ready"]["skin_densenet201_onnx"], false);
    assert_eq!(h_json["models_ready"]["local_ood_vision"], false);
    assert_eq!(h_json["datasets_ready"]["plant_species"], 391);
    assert_eq!(h_json["datasets_ready"]["symptom_records"], 1700);

    // 2. Text-only symptom analysis works independently of ONNX availability
    let b_txt = "----TXTONLY1";
    let r_txt = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat")
                .header("content-type", format!("multipart/form-data; boundary={b_txt}"))
                .body(Body::from(build_multipart_body(
                    b_txt,
                    &[("message", "itchy red rash on my forearm for 5 days")],
                    &[],
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_txt.status(), StatusCode::OK);
    let txt_json: Value = serde_json::from_slice(&r_txt.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(txt_json["routing_mode"], "symptoms_only");
    assert_eq!(txt_json["execution_mode"], "REAL_AGENT");
    assert_eq!(txt_json["symptom_analysis"]["real_model_available"], false);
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
    let hist_json: Value = serde_json::from_slice(&hist_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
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
    let reset_json: Value = serde_json::from_slice(&reset_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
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
                .header("content-type", format!("multipart/form-data; boundary={b_plant}"))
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
    let p_err: Value = serde_json::from_slice(&r_plant.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(p_err["detail"]["error"], "service_unavailable");
    assert!(p_err["plant_identification"].is_null());

    let b_skin = "----SKIN503";
    let r_skin = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analyze")
                .header("content-type", format!("multipart/form-data; boundary={b_skin}"))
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
    let s_err: Value = serde_json::from_slice(&r_skin.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(s_err["detail"]["error"], "service_unavailable");
    assert!(s_err["symptom_analysis"].is_null());

    // 5. Leaf catalog & tools status remain operational without ONNX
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
    let lc_json: Value = serde_json::from_slice(&lc_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(lc_json["status"]["bioclip_live_inference_ready"], false);
    assert!(!lc_json["species_matches"].as_array().unwrap().is_empty());

    let tools_res = app
        .oneshot(Request::builder().uri("/api/v1/tools/status").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(tools_res.status(), StatusCode::OK);
}
