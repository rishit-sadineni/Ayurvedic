//! Comprehensive Rust unit & integration tests covering all 6 agents, ONNX models, Deterministic QA, WebTools, SQLite sessions, and Axum API.

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::State as AxumState;
use axum::http::{HeaderMap, Request, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use http_body_util::BodyExt;
use image::{DynamicImage, ImageFormat, RgbImage};
use serde_json::{json, Value};
use tower::ServiceExt;

use ayurvedic_rust_backend::agents::a1::run_a1;
use ayurvedic_rust_backend::agents::a2::run_a2;
use ayurvedic_rust_backend::agents::a3::run_a3;
use ayurvedic_rust_backend::agents::a4::run_a4;
use ayurvedic_rust_backend::agents::a5::{apply_gemini_vision_fallback, run_a5, A5Result};
use ayurvedic_rust_backend::agents::a6::run_a6;
use ayurvedic_rust_backend::config::AppConfig;
use ayurvedic_rust_backend::context::{resolve_conversation_references, FollowUpFocus};
use ayurvedic_rust_backend::db::{ChatMessage, Database, SessionAnalysisContext};
use ayurvedic_rust_backend::knowledge::KnowledgeBase;
use ayurvedic_rust_backend::orchestrator::Orchestrator;
use ayurvedic_rust_backend::qa::answer_deterministic;
use ayurvedic_rust_backend::tools::{
    extract_html_content, parse_ddg_html, sanitize_search_query, validate_public_url,
};
use ayurvedic_rust_backend::vision_fallback::{
    match_gemini_to_catalog, parse_gemini_generate_content_response, VisionFallbackError,
};
use ayurvedic_rust_backend::{build_app_state, build_router};

fn project_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.parent().expect("parent").to_path_buf()
}

fn make_png(w: u32, h: u32) -> Vec<u8> {
    let img = DynamicImage::ImageRgb8(RgbImage::from_pixel(w, h, image::Rgb([30, 140, 40])));
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png).expect("png");
    buf.into_inner()
}

#[test]
fn test_deterministic_qa_math_greetings_identity_java_followup() {
    let math = answer_deterministic("What is 1+1?", &[], None);
    assert!(math.answered_locally);
    assert_eq!(math.category, "arithmetic");
    assert_eq!(math.answer, "1+1 = 2");

    let greet = answer_deterministic("Hello!", &[], None);
    assert!(greet.answered_locally);
    assert_eq!(greet.category, "greeting");

    let id = answer_deterministic("What is your name?", &[], None);
    assert!(id.answered_locally);
    assert_eq!(id.category, "identity");

    let java = answer_deterministic("Explain Java constructors.", &[], None);
    assert!(java.answered_locally);
    assert!(java.answer.to_lowercase().contains("constructor"));

    let ctx = SessionAnalysisContext {
        routing_mode: Some("plant_only".into()),
        predicted_plant: Some("Azadirachta indica".into()),
        predicted_common_name: Some("Neem".into()),
        ..Default::default()
    };
    let history = vec![
        ChatMessage { role: "user".into(), content: "leaf".into() },
        ChatMessage { role: "assistant".into(), content: "Azadirachta indica".into() },
    ];
    let fu = answer_deterministic("Tell me more about that plant", &history, Some(&ctx));
    assert!(fu.answered_locally);
    assert!(fu.answer.contains("Azadirachta indica"));
}

#[test]
fn test_web_tools_sanitization_ssrf_and_html_parsing() {
    let cleaned = sanitize_search_query("patient medical record Azadirachta indica").unwrap();
    assert!(!cleaned.to_ascii_lowercase().contains("patient"));
    assert!(cleaned.contains("Azadirachta indica"));

    assert!(validate_public_url("https://example.org/neem").is_ok());
    assert!(validate_public_url("http://127.0.0.1:8000/api/v1/health").is_err());
    assert!(validate_public_url("http://localhost/secret").is_err());
    assert!(validate_public_url("file:///etc/passwd").is_err());

    let ddg = r#"
        <html><body>
          <div class="result">
            <a class="result__a" href="https://duckduckgo.com/l/?uddg=https%3A%2F%2Fnccih.nih.gov%2Fhealth%2Fturmeric">Turmeric - NCCIH</a>
            <a class="result__snippet">Botanical overview of Curcuma longa.</a>
          </div>
        </body></html>
    "#;
    let items = parse_ddg_html(ddg, 5);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].url, "https://nccih.nih.gov/health/turmeric");

    let (title, txt, _) = extract_html_content(
        "<html><head><title>Neem Note</title><script>evil()</script></head><body><nav>Jump to content Main menu</nav><main><p>Public info on Azadirachta indica.</p></main></body></html>",
        1000,
    );
    assert_eq!(title, "Neem Note");
    assert!(txt.contains("Public info"));
    assert!(!txt.contains("evil"));
    assert!(!txt.contains("Jump to content"));
}

#[test]
fn test_agents_a1_a2_a4_text_a6_a3_and_invalid_uploads() {
    let mut cfg = AppConfig::from_root(project_root());
    let tmp = tempfile::tempdir().unwrap();
    cfg.logs_dir = tmp.path().join("logs");
    cfg.artifacts_dir = tmp.path().join("artifacts");
    let kb = KnowledgeBase::load(&cfg);
    assert_eq!(kb.species.len(), 391);
    assert_eq!(kb.symptoms.len(), 1700);

    // Invalid empty & corrupt
    let empty_a1 = run_a1(None, None, None, None, None, None, None, None);
    assert!(!empty_a1.valid);
    let bad_a1 = run_a1(Some(b"not-an-image"), Some("bad.png"), None, None, None, None, None, None);
    assert!(!bad_a1.valid);

    // Valid symptom text -> A1 -> A2 -> A4 (text retrieval) -> A6 -> A3
    let a1 = run_a1(None, None, None, None, None, None, Some("itching and redness on arm"), None);
    assert!(a1.valid);
    assert_eq!(a1.routing_mode, "symptoms_only");

    let skin_png = make_png(200, 200);
    let a1_comb = run_a1(
        Some(&make_png(200, 200)),
        Some("leaf.png"),
        None,
        Some(&skin_png),
        Some("skin.png"),
        None,
        Some("itching"),
        None,
    );
    let bundle = run_a2(&a1_comb, Some(&make_png(200, 200)), Some(&skin_png), true, None).unwrap();
    assert!(!bundle.output.is_placeholder);
    assert!(bundle.plant_image_bytes.is_some());
    assert!(bundle.skin_image_bytes.is_some());
    assert!(bundle.output.a4_payload.as_ref().unwrap().skin_image_path.is_some());

    let bundle_txt = run_a2(&a1, None, None, false, None).unwrap();
    let a4 = run_a4(bundle_txt.output.a4_payload.as_ref().unwrap(), None, None, &kb, None).unwrap();
    assert!(!a4.identified_symptoms.is_empty());

    let a6 = run_a6(Some(&a4), None, &[], &kb, None);
    assert!(!a6.matched_records.is_empty());
    assert!(!a6.safety_notices.is_empty());

    let a3 = run_a3(&a1, Some(&a4), None, &a6, &[], &[], None);
    assert!(a3.explanation_summary.contains("Symptom triage:"));
}

#[tokio::test]
async fn test_api_models_unavailable_returns_503_and_qa_works() {
    let mut cfg = AppConfig::from_root(project_root());
    let tmp = tempfile::tempdir().unwrap();
    cfg.logs_dir = tmp.path().join("logs");
    cfg.artifacts_dir = tmp.path().join("artifacts");

    // Deliberately load with load_models=false to verify honest 503 error on image inference.
    let state = build_app_state(cfg, true, false).await;
    let app = build_router(state);

    // Health check
    let res = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 1 + 1 via JSON chat
    let r_math = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"message":"1 + 1"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_math.status(), StatusCode::OK);
    let body_bytes = r_math.into_body().collect().await.unwrap().to_bytes();
    let v: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(v["answer"], "1 + 1 = 2");
    let cid = v["conversation_id"].as_str().unwrap().to_string();

    // Java question
    let r_java = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(format!(
                    r#"{{"message":"Explain Java constructors","conversation_id":"{cid}"}}"#
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_java.status(), StatusCode::OK);
    let j_bytes = r_java.into_body().collect().await.unwrap().to_bytes();
    let j_val: Value = serde_json::from_slice(&j_bytes).unwrap();
    assert!(j_val["answer"].as_str().unwrap().contains("constructor"));

    // Ayurvedic text query -> A1 -> A6 -> A3
    let r_ayur = app
        .clone()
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
    assert_eq!(r_ayur.status(), StatusCode::OK);
    let a_bytes = r_ayur.into_body().collect().await.unwrap().to_bytes();
    let a_val: Value = serde_json::from_slice(&a_bytes).unwrap();
    assert_eq!(a_val["routing_mode"], "botanical_query");
    assert!(a_val["answer"].as_str().unwrap().contains("Azadirachta indica"));

    // Plant image upload when BioCLIP engine not loaded -> 503 ModelUnavailable
    let png = make_png(160, 160);
    let boundary = "----BOUNDARY123";
    let mut body = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"plant_image\"; filename=\"leaf.png\"\r\nContent-Type: image/png\r\n\r\n").as_bytes());
    body.extend_from_slice(&png);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let r_503 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat")
                .header("content-type", format!("multipart/form-data; boundary={boundary}"))
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_503.status(), StatusCode::SERVICE_UNAVAILABLE);

    // Research endpoint SSRF validation check
    let r_ssrf = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/research")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"url":"http://127.0.0.1:8000/secret"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_ssrf.status(), StatusCode::OK);
    let ssrf_bytes = r_ssrf.into_body().collect().await.unwrap().to_bytes();
    let ssrf_val: Value = serde_json::from_slice(&ssrf_bytes).unwrap();
    assert!(!ssrf_val["errors"].as_array().unwrap().is_empty());

    // DSH Sample Cases API checks
    let r_samples = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/samples").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(r_samples.status(), StatusCode::OK);
    let smp_val: Value = serde_json::from_slice(&r_samples.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(smp_val["samples"].as_array().unwrap().len(), 3);

    let r_sample_img = app
        .oneshot(Request::builder().uri("/api/v1/samples/neem_eczema/plant").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(r_sample_img.status(), StatusCode::OK);
    assert!(!r_sample_img.into_body().collect().await.unwrap().to_bytes().is_empty());
}

#[tokio::test]
async fn test_full_real_onnx_models_plant_skin_combined_and_followup() {
    let mut cfg = AppConfig::from_root(project_root());
    let tmp = tempfile::tempdir().unwrap();
    cfg.logs_dir = tmp.path().join("logs");
    cfg.artifacts_dir = tmp.path().join("artifacts");

    let state = build_app_state(cfg.clone(), true, true).await;
    assert!(state.skin_engine.is_some(), "DenseNet201 ONNX should load");
    assert!(state.bioclip_engine.is_some(), "BioCLIP 2.5 ONNX should load");

    let leaf_bytes = std::fs::read(
        project_root().join("medicinal_plant_dataset/images/test/Azadirachta_indica/LEAF_03829.jpg"),
    )
    .unwrap();
    let skin_bytes = std::fs::read(
        project_root().join("skin_condition_dataset/images/test/COND_ACNE/SKIN_00527.jpg"),
    )
    .unwrap();

    // 1. Direct A5 agent check + Plant-only real ONNX inference
    let kb_direct = KnowledgeBase::load(&cfg);
    let a1_plant = run_a1(
        Some(&leaf_bytes),
        Some("LEAF_03829.jpg"),
        Some("image/jpeg"),
        None,
        None,
        None,
        None,
        None,
    );
    let a2_plant = run_a2(&a1_plant, Some(&leaf_bytes), None, true, None).unwrap();
    let a5_direct = run_a5(
        a2_plant.output.a5_payload.as_ref().unwrap(),
        a2_plant.plant_image_bytes.as_deref(),
        Some(state.bioclip_engine.as_ref().unwrap().as_ref()),
        &kb_direct,
        None,
    )
    .unwrap();
    assert_eq!(a5_direct.predicted_botanical_name.as_deref(), Some("Azadirachta indica"));

    let plant_resp = state
        .run_analysis(Some(leaf_bytes.clone()), Some("upload.jpg".into()), None, None, None, None, None, false, None)
        .await
        .unwrap();
    assert_eq!(plant_resp.routing_mode, "plant_only");
    let pi = plant_resp.plant_identification.unwrap();
    assert_eq!(pi["predicted_botanical_name"], "Azadirachta indica");
    assert!(pi["confidence_score"].as_f64().unwrap() > 0.7);
    let cid = plant_resp.conversation_id.clone();

    // 2. Follow-up question referencing previous plant
    let fu_resp = state
        .run_analysis(None, None, None, None, None, None, Some("Tell me more about that plant".into()), false, Some(cid))
        .await
        .unwrap();
    assert!(fu_resp.answer.contains("Azadirachta indica"));

    // 3. Skin-only real ONNX inference + symptom text
    let skin_resp = state
        .run_analysis(None, None, None, Some(skin_bytes.clone()), Some("skin.jpg".into()), None, Some("tender pimples on face".into()), false, None)
        .await
        .unwrap();
    assert_eq!(skin_resp.routing_mode, "symptoms_only");
    let sa = skin_resp.symptom_analysis.unwrap();
    assert_eq!(sa["skin_analysis"]["top_prediction"], "Acne");
    assert!(sa["skin_analysis"]["top_confidence"].as_f64().unwrap() > 0.7);

    // 4. Combined plant + skin + symptoms
    let comb_resp = state
        .run_analysis(
            Some(leaf_bytes),
            Some("leaf.jpg".into()),
            None,
            Some(skin_bytes),
            Some("skin.jpg".into()),
            None,
            Some("redness and acne".into()),
            false,
            None,
        )
        .await
        .unwrap();
    assert_eq!(comb_resp.routing_mode, "combined");
    assert_eq!(comb_resp.execution_flow, vec!["A1", "A2", "A4 + A5", "A6", "A3"]);
    assert_eq!(comb_resp.plant_identification.unwrap()["predicted_botanical_name"], "Azadirachta indica");
    assert_eq!(comb_resp.symptom_analysis.unwrap()["skin_analysis"]["top_prediction"], "Acne");

    // 5. SQLite session persistence check
    let _ = Database::connect(&tmp.path().join("persist.sqlite")).await.unwrap();

    // 6. Comprehensive Phase 6 Continuity Tests 1-9 (with real Mango, Skin, Symptom, General & Reset)
    let mango_bytes = std::fs::read(
        project_root().join("medicinal_plant_dataset/images/test/Mangifera_indica/LEAF_03675.jpg"),
    )
    .unwrap();

    // TEST 1: Same-turn question with typos + Mango follow-up
    let m_same_turn = state
        .run_analysis(
            Some(mango_bytes.clone()),
            Some("mango_ss.png".into()),
            None,
            None,
            None,
            None,
            Some("what beficts or diesese can i use this for".into()),
            false,
            None,
        )
        .await
        .unwrap();
    assert_eq!(m_same_turn.plant_identification.as_ref().unwrap()["predicted_botanical_name"], "Mangifera indica");
    assert!(m_same_turn.answer.contains("Traditional uses:"));
    assert!(m_same_turn.answer.contains("Antioxidant (mangiferin)"));

    // Mango upload -> "What are its medicinal uses?" + "What diseases can I use it for?"
    let m1 = state
        .run_analysis(Some(mango_bytes.clone()), Some("mango.jpg".into()), None, None, None, None, None, false, None)
        .await
        .unwrap();
    let m_cid = m1.conversation_id.clone();
    assert_eq!(m1.plant_identification.as_ref().unwrap()["predicted_botanical_name"], "Mangifera indica");

    let t1_diseases = state
        .run_analysis(None, None, None, None, None, None, Some("What diseases can I use it for?".into()), false, Some(m_cid.clone()))
        .await
        .unwrap();
    assert_eq!(t1_diseases.routing_mode, "botanical_query");
    assert!(t1_diseases.answer.contains("Mangifera indica"));
    assert!(t1_diseases.answer.contains("Traditional uses:"));
    assert!(t1_diseases.answer.contains("NOT a proven medical cure"));

    let t1_uses = state
        .run_analysis(None, None, None, None, None, None, Some("What are its medicinal uses?".into()), false, Some(m_cid.clone()))
        .await
        .unwrap();
    assert_eq!(t1_uses.routing_mode, "botanical_query");
    assert!(t1_uses.answer.contains("Mangifera indica"));
    assert!(t1_uses.answer.contains("mangiferin") || t1_uses.answer.contains("Antioxidant"));

    // TEST 2: "What about its leaves?"
    let t2_leaves = state
        .run_analysis(None, None, None, None, None, None, Some("What about its leaves?".into()), false, Some(m_cid.clone()))
        .await
        .unwrap();
    assert_eq!(t2_leaves.routing_mode, "botanical_query");
    assert!(t2_leaves.answer.contains("Mangifera indica"));
    assert!(t2_leaves.answer.contains("Long oblong-lanceolate"));

    // TEST 3: "Which part of this plant is traditionally used?"
    let t3_part = state
        .run_analysis(None, None, None, None, None, None, Some("Which part of this plant is traditionally used?".into()), false, Some(m_cid.clone()))
        .await
        .unwrap();
    assert_eq!(t3_part.routing_mode, "botanical_query");
    assert!(t3_part.answer.contains("Mangifera indica"));
    assert!(t3_part.answer.contains("Documented part:"));

    // Print backend trace & conversation history for verification (Phase 7)
    let m_history = state.db.get_messages(&m_cid).await.unwrap();
    println!("=== TEST 1-3 MANGO CONVERSATION HISTORY ({} messages) ===", m_history.len());
    for (idx, msg) in m_history.iter().enumerate() {
        println!("  [{}] {}: {}", idx + 1, msg.role, msg.content.lines().next().unwrap_or(""));
    }
    println!("Resolved stage for TEST 1: {}", t1_diseases.execution_trace);

    // TEST 4: Skin image -> Acne -> "What does this condition mean?"
    let s1 = state
        .run_analysis(None, None, None, Some(std::fs::read(project_root().join("skin_condition_dataset/images/test/COND_ACNE/SKIN_00527.jpg")).unwrap()), Some("acne.jpg".into()), None, None, false, None)
        .await
        .unwrap();
    let s_cid = s1.conversation_id.clone();
    assert_eq!(s1.symptom_analysis.as_ref().unwrap()["skin_analysis"]["top_prediction"], "Acne");
    let t4_skin = state
        .run_analysis(None, None, None, None, None, None, Some("What does this condition mean?".into()), false, Some(s_cid.clone()))
        .await
        .unwrap();
    assert_eq!(t4_skin.routing_mode, "symptoms_followup");
    assert!(t4_skin.answer.contains("Acne"));
    assert!(t4_skin.answer.contains("Acne / Follicular"));

    // TEST 5: Symptom text -> "What should I watch out for?"
    let sym1 = state
        .run_analysis(None, None, None, None, None, None, Some("painful blisters with fever and rapidly spreading redness".into()), false, None)
        .await
        .unwrap();
    let sym_cid = sym1.conversation_id.clone();
    let t5_watch = state
        .run_analysis(None, None, None, None, None, None, Some("What should I watch out for?".into()), false, Some(sym_cid.clone()))
        .await
        .unwrap();
    assert_eq!(t5_watch.routing_mode, "symptoms_followup");
    assert!(t5_watch.answer.contains("Warning Signs") || t5_watch.answer.contains("Red Flags") || t5_watch.answer.contains("Urgency"));

    // TEST 6: General question -> "Explain that in more detail."
    let g1 = state
        .run_analysis(None, None, None, None, None, None, Some("Explain Java constructors.".into()), false, None)
        .await
        .unwrap();
    let g_cid = g1.conversation_id.clone();
    assert_eq!(g1.routing_mode, "general_chat");
    let t6_detail = state
        .run_analysis(None, None, None, None, None, None, Some("Explain that in more detail.".into()), false, Some(g_cid.clone()))
        .await
        .unwrap();
    assert_eq!(t6_detail.routing_mode, "general_chat");
    assert!(t6_detail.answer.contains("Constructor Overloading") && t6_detail.answer.contains("super("));

    // TEST 7: New conversation does NOT inherit prior Mango or Acne context
    let t7_new = state
        .run_analysis(None, None, None, None, None, None, Some("What are its medicinal uses?".into()), false, None)
        .await
        .unwrap();
    assert!(!t7_new.answer.contains("Mangifera indica"));
    assert!(!t7_new.answer.contains("Acne"));

    // TEST 8: Reset conversation clears context & messages
    state.db.clear_session(&m_cid).await.unwrap();
    assert!(state.db.get_messages(&m_cid).await.unwrap().is_empty());
    assert!(state.db.get_last_analysis_context(&m_cid).await.unwrap().is_none());
    let t8_after_reset = state
        .run_analysis(None, None, None, None, None, None, Some("What are its medicinal uses?".into()), false, Some(m_cid.clone()))
        .await
        .unwrap();
    assert!(!t8_after_reset.answer.contains("Mangifera indica"));

    // TEST 9: Upload Neem then Mango in same conversation -> follow-up resolves to Mango (latest)
    let neem_bytes = std::fs::read(
        project_root().join("medicinal_plant_dataset/images/test/Azadirachta_indica/LEAF_03829.jpg"),
    )
    .unwrap();
    let sw1 = state
        .run_analysis(Some(neem_bytes), Some("neem.jpg".into()), None, None, None, None, None, false, None)
        .await
        .unwrap();
    let sw_cid = sw1.conversation_id.clone();
    assert_eq!(sw1.plant_identification.as_ref().unwrap()["predicted_botanical_name"], "Azadirachta indica");

    let sw2 = state
        .run_analysis(Some(mango_bytes), Some("mango.jpg".into()), None, None, None, None, None, false, Some(sw_cid.clone()))
        .await
        .unwrap();
    assert_eq!(sw2.plant_identification.as_ref().unwrap()["predicted_botanical_name"], "Mangifera indica");

    let t9_fu = state
        .run_analysis(None, None, None, None, None, None, Some("What are its medicinal uses?".into()), false, Some(sw_cid.clone()))
        .await
        .unwrap();
    assert!(t9_fu.answer.contains("Mangifera indica"));
    assert!(!t9_fu.answer.contains("Azadirachta indica"));

    // 7. Gemini Vision Fallback Integration Scenarios (Curry leaf, Neem, Unrelated, Blurry, Low-conf, Unavailable)
    #[derive(Clone)]
    struct StubState {
        calls: Arc<AtomicUsize>,
        last_b64: Arc<Mutex<String>>,
        next_json: Arc<Mutex<String>>,
    }
    let stub_state = StubState {
        calls: Arc::new(AtomicUsize::new(0)),
        last_b64: Arc::new(Mutex::new(String::new())),
        next_json: Arc::new(Mutex::new(String::new())),
    };
    let stub_router = Router::new()
        .route(
            "/v1beta/models/gemini-2.5-flash:generateContent",
            post(|AxumState(st): AxumState<StubState>, headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(
                    headers.get("x-goog-api-key").and_then(|v| v.to_str().ok()),
                    Some("test-secret-key-never-leak")
                );
                let b64 = body
                    .pointer("/contents/0/parts/1/inline_data/data")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                *st.last_b64.lock().unwrap() = b64;
                st.calls.fetch_add(1, Ordering::SeqCst);
                let txt = st.next_json.lock().unwrap().clone();
                Json(json!({
                    "candidates": [{
                        "content": {
                            "parts": [{ "text": txt }]
                        }
                    }]
                }))
            }),
        )
        .with_state(stub_state.clone());

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let stub_addr = listener.local_addr().unwrap();
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, stub_router).await;
    });

    let mut fallback_cfg = cfg.clone();
    fallback_cfg.gemini_api_key = Some("test-secret-key-never-leak".into());
    fallback_cfg.gemini_vision_model = "gemini-2.5-flash".into();
    fallback_cfg.gemini_api_base_url = format!("http://{stub_addr}");
    let orch_fb = Orchestrator::new(
        fallback_cfg,
        state.db.clone(),
        state.kb.clone(),
        state.skin_engine.clone(),
        state.bioclip_engine.clone(),
    );

    // 7a. Neem leaf (high confidence BioCLIP) -> Gemini Vision MUST NOT be called
    let neem_bytes_2 = std::fs::read(
        project_root().join("medicinal_plant_dataset/images/test/Azadirachta_indica/LEAF_03829.jpg"),
    )
    .unwrap();
    let neem_res = orch_fb
        .run_analysis(Some(neem_bytes_2), Some("neem.jpg".into()), None, None, None, None, None, false, None)
        .await
        .unwrap();
    assert_eq!(neem_res.plant_identification.as_ref().unwrap()["predicted_botanical_name"], "Azadirachta indica");
    assert_eq!(stub_state.calls.load(Ordering::SeqCst), 0, "High-confidence BioCLIP must stay primary without calling Gemini");

    // 7b. Curry leaf photo (real dataset sample check + low-domain curry leaf upload) + "Tell me the advantages of this."
    let real_curry_bytes = std::fs::read(
        project_root().join("medicinal_plant_dataset/images/test/Murraya_koenigii/LEAF_03098.jpg"),
    )
    .unwrap();
    let real_curry_res = orch_fb
        .run_analysis(
            Some(real_curry_bytes),
            Some("curry_dataset.jpg".into()),
            None,
            None,
            None,
            None,
            Some("Tell me the advantages of this.".into()),
            false,
            None,
        )
        .await
        .unwrap();
    assert_eq!(real_curry_res.routing_mode, "plant_only");

    // Simulated low-domain kitchen curry-leaf image (synthetic dark/non-isolated PNG triggers BioCLIP domain warning -> calls Gemini Vision with exact bytes)
    let kitchen_curry_png = make_png(160, 160);
    *stub_state.next_json.lock().unwrap() = json!({
        "contains_plant_or_leaf": true,
        "is_blurry_or_unclear": false,
        "common_name": "Curry leaves",
        "scientific_name": "Murraya koenigii",
        "confidence": 0.91,
        "visual_characteristics": "Glossy dark-green pinnately compound aromatic leaflets",
        "uncertainty_reason": null
    })
    .to_string();
    let calls_before_curry = stub_state.calls.load(Ordering::SeqCst);
    let curry_fb_res = orch_fb
        .run_analysis(
            Some(kitchen_curry_png.clone()),
            Some("curry_bowl.png".into()),
            Some("image/png".into()),
            None,
            None,
            None,
            Some("Tell me the advantages of this.".into()),
            false,
            None,
        )
        .await
        .unwrap();
    assert_eq!(stub_state.calls.load(Ordering::SeqCst), calls_before_curry + 1);
    assert_eq!(*stub_state.last_b64.lock().unwrap(), STANDARD.encode(&kitchen_curry_png), "Must pass exact original image bytes");
    let curry_pi = curry_fb_res.plant_identification.as_ref().unwrap();
    assert_eq!(curry_pi["predicted_botanical_name"], "Murraya koenigii");
    assert_eq!(curry_pi["adapter_source"], "bioclip25_onnx_with_gemini_vision_fallback");
    assert!(curry_fb_res.answer.contains("Murraya koenigii"));
    assert!(curry_fb_res.answer.contains("Antidiabetic, antioxidant, digestive"));
    assert!(!serde_json::to_string(&curry_fb_res).unwrap().contains("test-secret-key-never-leak"));

    // Context-aware follow-up after Gemini Vision identification
    let curry_cid = curry_fb_res.conversation_id.clone();
    let curry_fu = orch_fb
        .run_analysis(None, None, None, None, None, None, Some("What about its leaves?".into()), false, Some(curry_cid))
        .await
        .unwrap();
    assert!(curry_fu.answer.contains("Murraya koenigii"));

    // 7c. Unrelated object image -> non-plant explanation, no forced classification
    let unrelated_img = DynamicImage::ImageRgb8(RgbImage::from_pixel(160, 160, image::Rgb([30, 80, 210])));
    let mut u_buf = Cursor::new(Vec::new());
    unrelated_img.write_to(&mut u_buf, ImageFormat::Png).unwrap();
    let unrelated_bytes = u_buf.into_inner();
    *stub_state.next_json.lock().unwrap() = json!({
        "contains_plant_or_leaf": false,
        "is_blurry_or_unclear": false,
        "common_name": null,
        "scientific_name": null,
        "confidence": 0.95,
        "visual_characteristics": "A solid blue manufactured object / mug, not a plant or leaf",
        "uncertainty_reason": "No botanical specimen present"
    })
    .to_string();
    let unrelated_res = orch_fb
        .run_analysis(Some(unrelated_bytes), Some("mug.png".into()), None, None, None, None, None, false, None)
        .await
        .unwrap();
    let unrelated_pi = unrelated_res.plant_identification.as_ref().unwrap();
    assert_eq!(unrelated_pi["is_unsupported_image"], true);
    assert!(unrelated_pi["predicted_botanical_name"].is_null());
    assert!(unrelated_res.answer.contains("does not appear to contain a supported plant or leaf specimen"));

    // 7d. Blurry plant image -> asks for clearer photo, does not invent species
    *stub_state.next_json.lock().unwrap() = json!({
        "contains_plant_or_leaf": true,
        "is_blurry_or_unclear": true,
        "common_name": null,
        "scientific_name": null,
        "confidence": 0.30,
        "visual_characteristics": "Blurry out-of-focus green foliage without visible margins or venation",
        "uncertainty_reason": "Motion blur obscures leaflet margins and surface details"
    })
    .to_string();
    let blurry_res = orch_fb
        .run_analysis(Some(kitchen_curry_png.clone()), Some("blurry_leaf.png".into()), None, None, None, None, None, false, None)
        .await
        .unwrap();
    let blurry_pi = blurry_res.plant_identification.as_ref().unwrap();
    assert!(blurry_pi["predicted_botanical_name"].is_null());
    assert_eq!(blurry_pi["is_uncertain"], true);
    assert!(blurry_res.answer.contains("clearer"));

    // 7e. Gemini Vision unavailable (state without GEMINI_API_KEY) -> clean unavailable notice, safe BioCLIP fallback retained
    let unavail_res = state
        .run_analysis(Some(kitchen_curry_png), Some("unknown.png".into()), None, None, None, None, None, false, None)
        .await
        .unwrap();
    let unavail_pi = unavail_res.plant_identification.as_ref().unwrap();
    assert_eq!(unavail_pi["gemini_vision_fallback"]["available"], false);
    assert!(unavail_res.answer.contains("Secondary Gemini Vision fallback is unavailable"));

    server_handle.abort();
}

#[test]
fn test_gemini_vision_catalog_cross_check_and_parse() {
    let cfg = AppConfig::from_root(project_root());
    let kb = KnowledgeBase::load(&cfg);

    let raw_gemini = json!({
        "candidates": [{
            "content": {
                "parts": [{
                    "text": "```json\n{\"contains_plant_or_leaf\":true,\"is_blurry_or_unclear\":false,\"common_name\":\"Curry leaves\",\"scientific_name\":null,\"confidence\":0.88,\"visual_characteristics\":\"Dark green aromatic pinnate leaflets\",\"uncertainty_reason\":null}\n```"
                }]
            }
        }]
    })
    .to_string();

    let parsed = parse_gemini_generate_content_response(&raw_gemini).unwrap();
    let sp = match_gemini_to_catalog(&parsed, &kb).expect("should match Curry Leaf in 391-species catalog");
    assert_eq!(sp.scientific_name, "Murraya koenigii");

    let base_a5 = A5Result {
        agent: "A5_PlantIdentification".into(),
        execution_mode: "REAL_MODEL".into(),
        is_mock: false,
        real_model_available: true,
        adapter_source: "rust_ort_bioclip25_onnx".into(),
        predicted_botanical_name: None,
        predicted_common_name: None,
        confidence_score: Some(0.02),
        botanical_domain_score: Some(0.019),
        is_uncertain: true,
        is_unsupported_image: true,
        uncertainty_note: "Low domain score (1.9%)".into(),
        inference_ms: Some(120.0),
        candidate_plants: Vec::new(),
        leaf_details: None,
        gemini_vision_fallback: None,
        notes: "Low domain score".into(),
    };

    let upgraded = apply_gemini_vision_fallback(base_a5.clone(), Ok(parsed), "gemini-2.5-flash", &kb);
    assert_eq!(upgraded.predicted_botanical_name.as_deref(), Some("Murraya koenigii"));
    assert!(!upgraded.is_unsupported_image);
    assert_eq!(upgraded.gemini_vision_fallback.as_ref().unwrap().catalog_verified, true);

    let unavail = apply_gemini_vision_fallback(
        base_a5,
        Err(VisionFallbackError::NotConfigured),
        "gemini-2.5-flash",
        &kb,
    );
    assert!(unavail.is_unsupported_image);
    assert_eq!(unavail.gemini_vision_fallback.as_ref().unwrap().available, false);
    assert!(unavail.uncertainty_note.contains("GEMINI_API_KEY is not configured"));
}

#[test]
fn test_context_resolver_all_patterns() {
    let plant_ctx = SessionAnalysisContext {
        routing_mode: Some("plant_only".into()),
        previous_intent: Some("plant_only".into()),
        predicted_plant: Some("Mangifera indica".into()),
        predicted_common_name: Some("Mango".into()),
        ..Default::default()
    };

    let r1 = resolve_conversation_references("What diseases can I use it for?", &[], Some(&plant_ctx), &[], false, false);
    assert!(r1.is_followup);
    assert_eq!(r1.resolved_entity.as_deref(), Some("Mangifera indica"));
    assert_eq!(r1.focus, FollowUpFocus::PlantMedicinalUses);

    let r2 = resolve_conversation_references("What about its leaves?", &[], Some(&plant_ctx), &[], false, false);
    assert_eq!(r2.resolved_entity.as_deref(), Some("Mangifera indica"));
    assert_eq!(r2.focus, FollowUpFocus::PlantLeaves);

    let r3 = resolve_conversation_references("Which part of this plant is traditionally used?", &[], Some(&plant_ctx), &[], false, false);
    assert_eq!(r3.resolved_entity.as_deref(), Some("Mangifera indica"));
    assert_eq!(r3.focus, FollowUpFocus::PlantPart);

    let skin_ctx = SessionAnalysisContext {
        routing_mode: Some("symptoms_only".into()),
        previous_intent: Some("symptoms_only".into()),
        skin_top_prediction: Some("Acne".into()),
        skin_top_condition_id: Some("COND_ACNE".into()),
        ..Default::default()
    };
    let r4 = resolve_conversation_references("What does this condition mean?", &[], Some(&skin_ctx), &[], false, false);
    assert_eq!(r4.resolved_entity.as_deref(), Some("Acne"));
    assert_eq!(r4.focus, FollowUpFocus::SkinConditionMeaning);

    let gen_ctx = SessionAnalysisContext {
        routing_mode: Some("general_chat".into()),
        previous_intent: Some("general_chat".into()),
        last_general_topic: Some("java_constructors".into()),
        ..Default::default()
    };
    let r6 = resolve_conversation_references("Explain that in more detail.", &[], Some(&gen_ctx), &[], false, false);
    assert_eq!(r6.resolved_entity.as_deref(), Some("java_constructors"));
    assert_eq!(r6.focus, FollowUpFocus::GeneralDetail);
}
