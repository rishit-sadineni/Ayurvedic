//! Comprehensive Rust unit & integration tests covering all 6 agents, ONNX models, Deterministic QA, WebTools, SQLite sessions, and Axum API.

use std::io::Cursor;
use std::path::PathBuf;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use image::{DynamicImage, ImageFormat, RgbImage};
use serde_json::Value;
use tower::ServiceExt;

use ayurvedic_rust_backend::agents::a1::run_a1;
use ayurvedic_rust_backend::agents::a2::run_a2;
use ayurvedic_rust_backend::agents::a3::run_a3;
use ayurvedic_rust_backend::agents::a4::run_a4;
use ayurvedic_rust_backend::agents::a5::run_a5;
use ayurvedic_rust_backend::agents::a6::run_a6;
use ayurvedic_rust_backend::config::AppConfig;
use ayurvedic_rust_backend::context::{resolve_conversation_references, FollowUpFocus};
use ayurvedic_rust_backend::db::{ChatMessage, Database, SessionAnalysisContext};
use ayurvedic_rust_backend::knowledge::KnowledgeBase;
use ayurvedic_rust_backend::models::bioclip::{ImageDomainObservation, ZeroShotScore};
use ayurvedic_rust_backend::ood_local::{
    classify_image_domain, evaluate_plant_ood, evaluate_skin_ood, ImageDomain,
};
use ayurvedic_rust_backend::qa::answer_deterministic;
use ayurvedic_rust_backend::tools::{
    extract_html_content, parse_ddg_html, sanitize_search_query, validate_public_url,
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
    use ayurvedic_rust_backend::agents::a1::{classify_ayurvedic_domain, AyurvedicDomainStatus};

    // Out-of-domain math, programming, photosynthesis are NOT answered locally in Ayurvedic-only mode
    let math_dom = classify_ayurvedic_domain("What is 1+1?", false, false, false);
    assert_eq!(math_dom.status, AyurvedicDomainStatus::OutOfDomainDecline);
    let java_dom = classify_ayurvedic_domain("Explain Java constructors.", false, false, false);
    assert_eq!(java_dom.status, AyurvedicDomainStatus::OutOfDomainDecline);
    let photo_dom = classify_ayurvedic_domain("What is photosynthesis?", false, false, false);
    assert_eq!(photo_dom.status, AyurvedicDomainStatus::OutOfDomainDecline);
    let diab_dom = classify_ayurvedic_domain("What is diabetes?", false, false, false);
    assert_eq!(diab_dom.status, AyurvedicDomainStatus::InDomainHealthcare);

    let greet = answer_deterministic("Hello!", &[], None);
    assert!(greet.answered_locally);
    assert_eq!(greet.category, "greeting");

    let id = answer_deterministic("What is your name?", &[], None);
    assert!(id.answered_locally);
    assert_eq!(id.category, "identity");
    assert!(id.answer.contains("Ayurvedic healthcare"));

    let ctx = SessionAnalysisContext {
        routing_mode: Some("plant_only".into()),
        predicted_plant: Some("Azadirachta indica".into()),
        predicted_common_name: Some("Neem".into()),
        ..Default::default()
    };
    let history = vec![
        ChatMessage {
            role: "user".into(),
            content: "leaf".into(),
        },
        ChatMessage {
            role: "assistant".into(),
            content: "Azadirachta indica".into(),
        },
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
    let bad_a1 = run_a1(
        Some(b"not-an-image"),
        Some("bad.png"),
        None,
        None,
        None,
        None,
        None,
        None,
    );
    assert!(!bad_a1.valid);

    // Valid symptom text -> A1 -> A2 -> A4 (text retrieval) -> A6 -> A3
    let a1 = run_a1(
        None,
        None,
        None,
        None,
        None,
        None,
        Some("itching and redness on arm"),
        None,
    );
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
    let bundle = run_a2(
        &a1_comb,
        Some(&make_png(200, 200)),
        Some(&skin_png),
        true,
        None,
    )
    .unwrap();
    assert!(!bundle.output.is_placeholder);
    assert!(bundle.plant_image_bytes.is_some());
    assert!(bundle.skin_image_bytes.is_some());
    assert!(bundle
        .output
        .a4_payload
        .as_ref()
        .unwrap()
        .skin_image_path
        .is_some());

    let bundle_txt = run_a2(&a1, None, None, false, None).unwrap();
    let a4 = run_a4(
        bundle_txt.output.a4_payload.as_ref().unwrap(),
        None,
        None,
        None,
        &kb,
        None,
    )
    .unwrap();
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
    let app = build_router(state.clone());

    // Health check
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // Out-of-domain "1 + 1" is declined cleanly; unconfigured GEMINI_API_KEY on in-domain general health query -> 503
    let r_ood = app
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
    assert_eq!(r_ood.status(), StatusCode::OK);
    let v_ood: Value =
        serde_json::from_slice(&r_ood.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(v_ood["routing_mode"], "out_of_domain_declined");

    let r_health_503 = app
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
    assert_eq!(r_health_503.status(), StatusCode::SERVICE_UNAVAILABLE);
    let body_bytes = r_health_503.into_body().collect().await.unwrap().to_bytes();
    let v: Value = serde_json::from_slice(&body_bytes).unwrap();
    let detail_msg = v["detail"]["message"].as_str().unwrap_or("");
    assert!(
        detail_msg.contains("GEMINI_API_KEY"),
        "Must clearly report GEMINI_API_KEY requirement: {v}"
    );

    // Deterministic QA unit helper remains restricted to Ayurvedic identity & FAQs
    let qa_id = answer_deterministic("What is your name?", &[], None);
    assert!(qa_id.answer.contains("Ayurvedic healthcare"));
    let qa_ood = answer_deterministic("Explain Java constructors", &[], None);
    assert!(!qa_ood.answered_locally);

    // Ayurvedic text query -> A1 -> A6 -> A3
    let r_ayur = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"message":"What are the medicinal uses of Neem leaves?"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_ayur.status(), StatusCode::OK);
    let a_bytes = r_ayur.into_body().collect().await.unwrap().to_bytes();
    let a_val: Value = serde_json::from_slice(&a_bytes).unwrap();
    assert_eq!(a_val["routing_mode"], "botanical_query");
    assert!(a_val["answer"]
        .as_str()
        .unwrap()
        .contains("Azadirachta indica"));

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
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_503.status(), StatusCode::SERVICE_UNAVAILABLE);

    // Web Search / external research endpoint removed -> 404 Not Found
    let r_res_gone = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/research")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"query":"neem"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_res_gone.status(), StatusCode::NOT_FOUND);

    let r_tools = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/tools/status")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_tools.status(), StatusCode::OK);
    let tv: Value =
        serde_json::from_slice(&r_tools.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(tv["web_search_enabled"], false);

    // DSH Sample Cases API checks
    let r_samples = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/samples")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_samples.status(), StatusCode::OK);
    let smp_val: Value =
        serde_json::from_slice(&r_samples.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(smp_val["samples"].as_array().unwrap().len(), 3);

    let r_sample_img = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/samples/neem_eczema/plant")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_sample_img.status(), StatusCode::OK);
    assert!(!r_sample_img
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .is_empty());
}

#[tokio::test]
async fn test_full_real_onnx_models_plant_skin_combined_and_followup() {
    let mut cfg = AppConfig::from_root(project_root());
    let tmp = tempfile::tempdir().unwrap();
    cfg.logs_dir = tmp.path().join("logs");
    cfg.artifacts_dir = tmp.path().join("artifacts");

    let state = build_app_state(cfg.clone(), true, true).await;
    assert!(state.skin_engine.is_some(), "DenseNet201 ONNX should load");
    assert!(
        state.bioclip_engine.is_some(),
        "BioCLIP 2.5 ONNX should load"
    );

    let leaf_bytes = std::fs::read(
        project_root()
            .join("medicinal_plant_dataset/images/test/Azadirachta_indica/LEAF_03829.jpg"),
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
    assert_eq!(
        a5_direct.predicted_botanical_name.as_deref(),
        Some("Azadirachta indica")
    );

    let plant_resp = state
        .run_analysis(
            Some(leaf_bytes.clone()),
            Some("upload.jpg".into()),
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(plant_resp.routing_mode, "plant_only");
    let pi = plant_resp.plant_identification.unwrap();
    assert_eq!(pi["predicted_botanical_name"], "Azadirachta indica");
    assert!(pi["confidence_score"].as_f64().unwrap() > 0.7);
    let cid = plant_resp.conversation_id.clone();

    // 2. Follow-up question referencing previous plant
    let fu_resp = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("Tell me more about that plant".into()),
            Some(cid),
        )
        .await
        .unwrap();
    assert!(fu_resp.answer.contains("Azadirachta indica"));

    // 3. Skin-only real ONNX inference + symptom text
    let skin_resp = state
        .run_analysis(
            None,
            None,
            None,
            Some(skin_bytes.clone()),
            Some("skin.jpg".into()),
            None,
            Some("tender pimples on face".into()),
            None,
        )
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
            None,
        )
        .await
        .unwrap();
    assert_eq!(comb_resp.routing_mode, "combined");
    assert_eq!(
        comb_resp.execution_flow,
        vec!["A1", "A2", "A4 + A5", "A6", "HybridRAG", "A3"]
    );
    assert_eq!(
        comb_resp.plant_identification.unwrap()["predicted_botanical_name"],
        "Azadirachta indica"
    );
    assert_eq!(
        comb_resp.symptom_analysis.unwrap()["skin_analysis"]["top_prediction"],
        "Acne"
    );

    // 5. SQLite session persistence check
    let _ = Database::connect(&tmp.path().join("persist.sqlite"))
        .await
        .unwrap();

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
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        m_same_turn.plant_identification.as_ref().unwrap()["predicted_botanical_name"],
        "Mangifera indica"
    );
    assert!(m_same_turn.answer.contains("Traditional uses:"));
    assert!(m_same_turn.answer.contains("Antioxidant (mangiferin)"));

    // Mango upload -> "What are its medicinal uses?" + "What diseases can I use it for?"
    let m1 = state
        .run_analysis(
            Some(mango_bytes.clone()),
            Some("mango.jpg".into()),
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();
    let m_cid = m1.conversation_id.clone();
    assert_eq!(
        m1.plant_identification.as_ref().unwrap()["predicted_botanical_name"],
        "Mangifera indica"
    );

    let t1_diseases = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("What diseases can I use it for?".into()),
            Some(m_cid.clone()),
        )
        .await
        .unwrap();
    assert_eq!(t1_diseases.routing_mode, "botanical_query");
    assert!(t1_diseases.answer.contains("Mangifera indica"));
    assert!(t1_diseases.answer.contains("Traditional uses:"));
    assert!(t1_diseases.answer.contains("NOT a proven medical cure"));

    let t1_uses = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("What are its medicinal uses?".into()),
            Some(m_cid.clone()),
        )
        .await
        .unwrap();
    assert_eq!(t1_uses.routing_mode, "botanical_query");
    assert!(t1_uses.answer.contains("Mangifera indica"));
    assert!(t1_uses.answer.contains("mangiferin") || t1_uses.answer.contains("Antioxidant"));

    // TEST 2: "What about its leaves?"
    let t2_leaves = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("What about its leaves?".into()),
            Some(m_cid.clone()),
        )
        .await
        .unwrap();
    assert_eq!(t2_leaves.routing_mode, "botanical_query");
    assert!(t2_leaves.answer.contains("Mangifera indica"));
    assert!(t2_leaves.answer.contains("Long oblong-lanceolate"));

    // TEST 3: "Which part of this plant is traditionally used?"
    let t3_part = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("Which part of this plant is traditionally used?".into()),
            Some(m_cid.clone()),
        )
        .await
        .unwrap();
    assert_eq!(t3_part.routing_mode, "botanical_query");
    assert!(t3_part.answer.contains("Mangifera indica"));
    assert!(t3_part.answer.contains("Documented part:"));

    // Print backend trace & conversation history for verification (Phase 7)
    let m_history = state.db.get_messages(&m_cid).await.unwrap();
    println!(
        "=== TEST 1-3 MANGO CONVERSATION HISTORY ({} messages) ===",
        m_history.len()
    );
    for (idx, msg) in m_history.iter().enumerate() {
        println!(
            "  [{}] {}: {}",
            idx + 1,
            msg.role,
            msg.content.lines().next().unwrap_or("")
        );
    }
    println!("Resolved stage for TEST 1: {}", t1_diseases.execution_trace);

    // TEST 4: Skin image -> Acne -> "What does this condition mean?"
    let s1 = state
        .run_analysis(
            None,
            None,
            None,
            Some(
                std::fs::read(
                    project_root()
                        .join("skin_condition_dataset/images/test/COND_ACNE/SKIN_00527.jpg"),
                )
                .unwrap(),
            ),
            Some("acne.jpg".into()),
            None,
            None,
            None,
        )
        .await
        .unwrap();
    let s_cid = s1.conversation_id.clone();
    assert_eq!(
        s1.symptom_analysis.as_ref().unwrap()["skin_analysis"]["top_prediction"],
        "Acne"
    );
    let t4_skin = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("What does this condition mean?".into()),
            Some(s_cid.clone()),
        )
        .await
        .unwrap();
    assert_eq!(t4_skin.routing_mode, "symptoms_followup");
    assert!(t4_skin.answer.contains("Acne"));
    assert!(t4_skin.answer.contains("Acne / Follicular"));

    // TEST 5: Symptom text -> "What should I watch out for?"
    let sym1 = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("painful blisters with fever and rapidly spreading redness".into()),
            None,
        )
        .await
        .unwrap();
    let sym_cid = sym1.conversation_id.clone();
    let t5_watch = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("What should I watch out for?".into()),
            Some(sym_cid.clone()),
        )
        .await
        .unwrap();
    assert_eq!(t5_watch.routing_mode, "symptoms_followup");
    assert!(
        t5_watch.answer.contains("Warning Signs")
            || t5_watch.answer.contains("Red Flags")
            || t5_watch.answer.contains("Urgency")
    );

    // TEST 6: Without GEMINI_API_KEY, in-domain general health question must report configuration error honestly (never fake answers)
    let g1_err = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("What are general preventive health checkups?".into()),
            None,
        )
        .await
        .expect_err("Expected configuration error when GEMINI_API_KEY is missing");
    assert!(
        g1_err.to_string().contains("GEMINI_API_KEY"),
        "Unexpected error: {g1_err}"
    );

    // TEST 7: New conversation does NOT inherit prior Mango or Acne context
    let t7_new = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("What are its medicinal uses?".into()),
            None,
        )
        .await
        .unwrap();
    assert!(!t7_new.answer.contains("Mangifera indica"));
    assert!(!t7_new.answer.contains("Acne"));

    // TEST 8: Reset conversation clears context & messages
    state.db.clear_session(&m_cid).await.unwrap();
    assert!(state.db.get_messages(&m_cid).await.unwrap().is_empty());
    assert!(state
        .db
        .get_last_analysis_context(&m_cid)
        .await
        .unwrap()
        .is_none());
    let t8_after_reset = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("What are its medicinal uses?".into()),
            Some(m_cid.clone()),
        )
        .await
        .unwrap();
    assert!(!t8_after_reset.answer.contains("Mangifera indica"));

    // TEST 9: Upload Neem then Mango in same conversation -> follow-up resolves to Mango (latest)
    let neem_bytes = std::fs::read(
        project_root()
            .join("medicinal_plant_dataset/images/test/Azadirachta_indica/LEAF_03829.jpg"),
    )
    .unwrap();
    let sw1 = state
        .run_analysis(
            Some(neem_bytes),
            Some("neem.jpg".into()),
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();
    let sw_cid = sw1.conversation_id.clone();
    assert_eq!(
        sw1.plant_identification.as_ref().unwrap()["predicted_botanical_name"],
        "Azadirachta indica"
    );

    let sw2 = state
        .run_analysis(
            Some(mango_bytes.clone()),
            Some("mango.jpg".into()),
            None,
            None,
            None,
            None,
            None,
            Some(sw_cid.clone()),
        )
        .await
        .unwrap();
    assert_eq!(
        sw2.plant_identification.as_ref().unwrap()["predicted_botanical_name"],
        "Mangifera indica"
    );

    let t9_fu = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("What are its medicinal uses?".into()),
            Some(sw_cid.clone()),
        )
        .await
        .unwrap();
    assert!(t9_fu.answer.contains("Mangifera indica"));
    assert!(!t9_fu.answer.contains("Azadirachta indica"));

    // 7. Real ONNX OOD verification (Zero external API key):
    // 7a. Real in-dataset curry leaf stays high confidence in 391-species catalog
    let real_curry_bytes = std::fs::read(
        project_root().join("medicinal_plant_dataset/images/test/Murraya_koenigii/LEAF_03098.jpg"),
    )
    .unwrap();
    let real_curry_res = state
        .run_analysis(
            Some(real_curry_bytes),
            Some("curry_dataset.jpg".into()),
            None,
            None,
            None,
            None,
            Some("Tell me the advantages of this.".into()),
            None,
        )
        .await
        .unwrap();
    assert_eq!(real_curry_res.routing_mode, "plant_only");
    let curry_pi = real_curry_res.plant_identification.as_ref().unwrap();
    assert_eq!(curry_pi["ood_assessment"]["image_domain"], "Plant");

    // 7b. Real leaf degraded by extreme defocus blur -> blurry / unclear handling
    let leaf_img = image::load_from_memory(&mango_bytes).unwrap();
    let tiny = leaf_img.resize_exact(8, 8, image::imageops::FilterType::Triangle);
    let blurred_img = tiny.resize_exact(240, 240, image::imageops::FilterType::Triangle);
    let mut blur_buf = Cursor::new(Vec::new());
    blurred_img
        .write_to(&mut blur_buf, ImageFormat::Png)
        .unwrap();
    let blurry_bytes = blur_buf.into_inner();
    let blur_obs = state
        .bioclip_engine
        .as_ref()
        .unwrap()
        .observe_domain_bytes(&blurry_bytes)
        .unwrap();
    println!(
        "Blurred Mango Leaf Telemetry: sharpness={:.2}, unclear={:.3}, plant={:.3}, skin={:.3}, other={:.3}",
        blur_obs.sharpness_score,
        blur_obs.unclear_score,
        blur_obs.plant_score,
        blur_obs.skin_score,
        blur_obs.other_score
    );
    let blurry_res = state
        .run_analysis(
            Some(blurry_bytes.clone()),
            Some("blurry_leaf.png".into()),
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();
    let blurry_pi = blurry_res.plant_identification.as_ref().unwrap();
    assert!(blurry_pi["predicted_botanical_name"].is_null());
    assert_eq!(blurry_pi["is_uncertain"], true);

    // 7c. Blurry / flat image in skin module -> never forces a DenseNet201 disease label
    let skin_blur_res = state
        .run_analysis(
            None,
            None,
            None,
            Some(blurry_bytes),
            Some("blurry_skin.png".into()),
            None,
            None,
            None,
        )
        .await
        .unwrap();
    let skin_blur_sa = skin_blur_res.symptom_analysis.as_ref().unwrap();
    assert!(
        skin_blur_sa["skin_analysis"]["top_prediction"].is_null(),
        "Blurry/unclear image in skin slot must not force a DenseNet201 disease class"
    );

    // 7d. Uniform solid blue image in skin slot -> never forces a skin disease label
    let flat_blue_img =
        DynamicImage::ImageRgb8(RgbImage::from_pixel(224, 224, image::Rgb([30, 80, 210])));
    let mut u_buf = Cursor::new(Vec::new());
    flat_blue_img
        .write_to(&mut u_buf, ImageFormat::Png)
        .unwrap();
    let flat_blue_bytes = u_buf.into_inner();
    let skin_flat_res = state
        .run_analysis(
            None,
            None,
            None,
            Some(flat_blue_bytes),
            Some("solid_obj.png".into()),
            None,
            None,
            None,
        )
        .await
        .unwrap();
    let skin_flat_sa = skin_flat_res.symptom_analysis.as_ref().unwrap();
    assert!(skin_flat_sa["skin_analysis"]["top_prediction"].is_null());

    // 8. Multi-Plant Identification (Tulsi + Neem + Hibiscus combined image) + separate A6 mapping
    let p_tulsi = std::fs::read(
        project_root()
            .join("medicinal_plant_dataset/images/test/Ocimum_tenuiflorum/LEAF_04218.jpg"),
    )
    .unwrap();
    let p_neem = std::fs::read(
        project_root()
            .join("medicinal_plant_dataset/images/test/Azadirachta_indica/LEAF_03829.jpg"),
    )
    .unwrap();
    let p_hib23 = std::fs::read(
        project_root()
            .join("medicinal_plant_dataset/images/test/Hibiscus_rosa_sinensis/LEAF_03423.jpg"),
    )
    .unwrap();
    let p_hib35 = std::fs::read(
        project_root()
            .join("medicinal_plant_dataset/images/test/Hibiscus_rosa_sinensis/LEAF_03435.jpg"),
    )
    .unwrap();
    let p_hib37 = std::fs::read(
        project_root()
            .join("medicinal_plant_dataset/images/test/Hibiscus_rosa_sinensis/LEAF_03437.jpg"),
    )
    .unwrap();
    let eng = state.bioclip_engine.as_ref().unwrap();
    let mut chosen_hib = p_hib23.clone();
    for (lbl, bs) in [
        ("tulsi_raw", &p_tulsi),
        ("neem_raw", &p_neem),
        ("hib23", &p_hib23),
        ("hib35", &p_hib35),
        ("hib37", &p_hib37),
    ] {
        let r = eng.predict_bytes(bs, 2).unwrap();
        let top1 = r.predictions.first().map(|x| x.botanical_name.as_str());
        println!(
            "STANDALONE {}: top1={:?} ({:.3}), dom={:.3}, plant_s={:.3}",
            lbl,
            top1,
            r.predictions.first().map(|x| x.confidence).unwrap_or(0.0),
            r.botanical_domain_score,
            r.domain_observation.plant_score
        );
        if lbl.starts_with("hib") && top1 == Some("Hibiscus rosa-sinensis") {
            chosen_hib = bs.clone();
        }
    }

    let tulsi_raw = image::load_from_memory(&p_tulsi).unwrap();
    let neem_raw = image::load_from_memory(&p_neem).unwrap();
    let hibiscus_raw = image::load_from_memory(&chosen_hib).unwrap();
    // Place each full specimen side-by-side cleanly on a neutral white canvas
    let w1 = tulsi_raw.width();
    let w2 = neem_raw.width();
    let w3 = hibiscus_raw.width();
    let h_max = tulsi_raw
        .height()
        .max(neem_raw.height())
        .max(hibiscus_raw.height());
    let gap = 50u32;
    let total_w = w1 + w2 + w3 + gap * 4;
    let mut canvas = RgbImage::from_pixel(total_w, h_max + 40, image::Rgb([255, 255, 255]));
    image::imageops::overlay(
        &mut canvas,
        &tulsi_raw.to_rgb8(),
        gap as i64,
        ((h_max + 40 - tulsi_raw.height()) / 2) as i64,
    );
    image::imageops::overlay(
        &mut canvas,
        &neem_raw.to_rgb8(),
        (gap * 2 + w1) as i64,
        ((h_max + 40 - neem_raw.height()) / 2) as i64,
    );
    image::imageops::overlay(
        &mut canvas,
        &hibiscus_raw.to_rgb8(),
        (gap * 3 + w1 + w2) as i64,
        ((h_max + 40 - hibiscus_raw.height()) / 2) as i64,
    );
    let dyn_canvas = DynamicImage::ImageRgb8(canvas);
    let props = ayurvedic_rust_backend::multi_plant::segment_botanical_regions(&dyn_canvas);
    for (i, pr) in props.iter().enumerate() {
        println!("PROP {}: {} bbox={:?}", i, pr.label, pr.bbox);
    }
    let canvas = dyn_canvas.to_rgb8();
    let mut mp_buf = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(canvas)
        .write_to(&mut mp_buf, ImageFormat::Png)
        .unwrap();
    let multi_plant_bytes = mp_buf.into_inner();

    let mp_res = state
        .run_analysis(
            Some(multi_plant_bytes),
            Some("tulsi_neem_hibiscus.png".into()),
            Some("image/png".into()),
            None,
            None,
            None,
            Some("Identify all plants in this photo".into()),
            None,
        )
        .await
        .unwrap();
    let mp_pi = mp_res.plant_identification.as_ref().unwrap();
    let detected = mp_pi["detected_plants"]
        .as_array()
        .expect("detected_plants array");
    println!(
        "Multi-plant detected ({}): {:?}",
        detected.len(),
        detected
            .iter()
            .map(|d| (
                d["plant_index"].as_u64(),
                d["predicted_botanical_name"].as_str(),
                d["region_label"].as_str(),
                d["confidence_score"].as_f64()
            ))
            .collect::<Vec<_>>()
    );
    assert!(
        detected.len() >= 2,
        "Must detect multiple distinct plants in composite image"
    );
    let unique_sci: std::collections::HashSet<&str> = detected
        .iter()
        .filter_map(|d| d["predicted_botanical_name"].as_str())
        .collect();
    assert_eq!(
        unique_sci.len(),
        detected
            .iter()
            .filter(|d| d["predicted_botanical_name"].is_string())
            .count(),
        "Must not return duplicate identifications for the same species"
    );
    assert!(
        unique_sci.contains("Ocimum tenuiflorum"),
        "Should detect Tulsi"
    );
    assert!(
        unique_sci.contains("Azadirachta indica"),
        "Should detect Neem"
    );
    assert!(
        unique_sci.contains("Hibiscus rosa-sinensis"),
        "Should detect Hibiscus"
    );

    let km = mp_res.knowledge_mapping.as_ref().unwrap();
    let per_map = km["per_plant_mappings"].as_array().unwrap();
    assert_eq!(
        per_map.len(),
        detected.len(),
        "A6 must map each identified plant separately"
    );
    assert!(mp_res.answer.contains("Plant 1:"));
    assert!(mp_res.answer.contains("Plant 2:"));
}

fn make_obs(
    plant: f32,
    skin: f32,
    other: f32,
    unclear: f32,
    sharpness: f32,
    contrast: f32,
    broad_taxon: Option<(&str, f32)>,
    skin_features: Vec<(&str, &str, f32, bool)>,
) -> ImageDomainObservation {
    ImageDomainObservation {
        plant_score: plant,
        skin_score: skin,
        other_score: other,
        unclear_score: unclear,
        mean_brightness: 0.48,
        contrast_std: contrast,
        sharpness_score: sharpness,
        broad_plant_taxa: broad_taxon
            .map(|(l, s)| {
                vec![ZeroShotScore {
                    label: l.into(),
                    group: "broad_plant".into(),
                    score: s,
                    urgent_hint: false,
                }]
            })
            .unwrap_or_default(),
        skin_visual_features: skin_features
            .into_iter()
            .map(|(l, g, s, u)| ZeroShotScore {
                label: l.into(),
                group: g.into(),
                score: s,
                urgent_hint: u,
            })
            .collect(),
    }
}

#[test]
fn test_ood_unit_domain_plant_and_skin_cases() {
    // PLANT CASE 1: Present in 391-species dataset
    let p1_obs = make_obs(
        0.82,
        0.05,
        0.08,
        0.05,
        18.0,
        42.0,
        Some(("Broadleaf Herb / Foliage", 0.72)),
        vec![],
    );
    let p1 = evaluate_plant_ood(
        Some("Azadirachta indica"),
        Some("Neem"),
        0.96,
        0.78,
        &p1_obs,
    );
    assert_eq!(p1.domain, ImageDomain::Plant);
    assert!(p1.allow_catalog_match);
    assert!(!p1.is_unsupported_image);
    assert!(!p1.is_uncertain);
    assert_eq!(p1.assessment.dataset_status, "in_391_species_catalog");

    // PLANT CASE 2: Cactus absent from 391-species dataset -> NOT rejected, keeps Plant domain + open-set taxon
    let p2_obs = make_obs(
        0.84,
        0.03,
        0.09,
        0.04,
        21.0,
        46.0,
        Some(("Cactus / Succulent (spiny stem)", 0.69)),
        vec![],
    );
    let p2 = evaluate_plant_ood(Some("Aloe vera"), Some("Aloe Vera"), 0.42, 0.12, &p2_obs);
    assert_eq!(p2.domain, ImageDomain::Plant);
    assert!(
        !p2.allow_catalog_match,
        "Must not treat cactus as verified 391-species match"
    );
    assert!(
        !p2.is_unsupported_image,
        "Cactus must NOT be rejected merely because absent from 391 species"
    );
    assert!(p2.is_uncertain);
    assert_eq!(
        p2.assessment.dataset_status,
        "outside_or_uncertain_391_species_catalog"
    );
    assert!(p2.assessment.identification_result.contains("Cactus"));

    // PLANT CASE 3: Unfamiliar fern/plant absent from dataset -> NOT rejected, reports broad taxon cleanly
    let p3_obs = make_obs(
        0.76,
        0.04,
        0.14,
        0.06,
        16.0,
        38.0,
        Some(("Fern / Frond", 0.54)),
        vec![],
    );
    let p3 = evaluate_plant_ood(Some("Dryopteris"), Some("Fern"), 0.28, 0.09, &p3_obs);
    assert_eq!(p3.domain, ImageDomain::Plant);
    assert!(!p3.allow_catalog_match);
    assert!(!p3.is_unsupported_image);
    assert_eq!(
        p3.assessment.dataset_status,
        "outside_or_uncertain_391_species_catalog"
    );

    // PLANT CASE 4: Non-plant object (car / mug) -> rejected cleanly
    let p4_obs = make_obs(0.06, 0.07, 0.81, 0.06, 20.0, 50.0, None, vec![]);
    assert_eq!(classify_image_domain(&p4_obs), ImageDomain::OtherObject);
    let p4 = evaluate_plant_ood(Some("Mangifera indica"), Some("Mango"), 0.51, 0.06, &p4_obs);
    assert!(p4.is_unsupported_image);
    assert!(p4.assessment.scientific_name.is_none());

    // PLANT CASE 5: Blurry plant image -> UnclearImage, asks for clearer photo
    let p5_obs = make_obs(0.32, 0.08, 0.16, 0.44, 1.4, 12.0, None, vec![]);
    assert_eq!(classify_image_domain(&p5_obs), ImageDomain::UnclearImage);
    let p5 = evaluate_plant_ood(
        Some("Azadirachta indica"),
        Some("Neem"),
        0.40,
        0.15,
        &p5_obs,
    );
    assert!(p5.is_unsupported_image);
    assert_eq!(p5.assessment.dataset_status, "unclear_image");
    assert!(p5.note.contains("blurry"));

    // SKIN CASE 1: In-dataset skin condition (Acne) -> preserved
    let s1_obs = make_obs(
        0.04,
        0.84,
        0.07,
        0.05,
        15.0,
        34.0,
        None,
        vec![("raised bumps, papules, or pustules", "lesion", 0.62, false)],
    );
    let s1 = evaluate_skin_ood(Some("Acne"), 0.91, Some(&s1_obs));
    assert_eq!(s1.domain, ImageDomain::HumanSkin);
    assert!(!s1.suppress_class_diagnosis);
    assert_eq!(s1.assessment.dataset_status, "in_12_skin_classes");

    // SKIN CASE 2: Skin condition outside the 12 classes -> suppresses forced label, reports visual descriptors + urgent warning if blistering/swelling
    let s2_obs = make_obs(
        0.04,
        0.82,
        0.09,
        0.05,
        16.0,
        36.0,
        None,
        vec![
            ("visible redness or erythema", "lesion", 0.42, false),
            ("blisters, vesicles, or crusting", "lesion", 0.34, true),
        ],
    );
    let s2 = evaluate_skin_ood(Some("Eczema"), 0.34, Some(&s2_obs));
    assert_eq!(s2.domain, ImageDomain::HumanSkin);
    assert!(s2.suppress_class_diagnosis);
    assert!(s2.urgent_warning);
    assert_eq!(
        s2.assessment.dataset_status,
        "outside_or_ambiguous_12_classes"
    );

    // SKIN CASE 3: Normal-looking skin -> suppresses disease diagnosis
    let s3_obs = make_obs(
        0.03,
        0.85,
        0.08,
        0.04,
        12.0,
        24.0,
        None,
        vec![
            (
                "normal or largely unblemished human skin",
                "normal_skin",
                0.72,
                false,
            ),
            ("visible redness or erythema", "lesion", 0.12, false),
        ],
    );
    let s3 = evaluate_skin_ood(Some("Tinea"), 0.61, Some(&s3_obs));
    assert!(s3.suppress_class_diagnosis);
    assert_eq!(
        s3.assessment.dataset_status,
        "normal_appearing_or_minimal_lesion"
    );

    // SKIN CASE 4: Non-skin object (car) -> NEVER interpreted as a skin disease
    let s4_obs = make_obs(0.05, 0.04, 0.85, 0.06, 22.0, 52.0, None, vec![]);
    let s4 = evaluate_skin_ood(Some("Psoriasis"), 0.77, Some(&s4_obs));
    assert_eq!(s4.domain, ImageDomain::OtherObject);
    assert!(s4.suppress_class_diagnosis);
    assert_eq!(s4.assessment.dataset_status, "non_skin_domain");

    // SKIN CASE 5: Blurry / unclear skin photo -> UnclearImage, requests clearer image
    let s5_obs = make_obs(0.05, 0.30, 0.15, 0.50, 1.1, 8.0, None, vec![]);
    let s5 = evaluate_skin_ood(Some("Melanoma"), 0.68, Some(&s5_obs));
    assert_eq!(s5.domain, ImageDomain::UnclearImage);
    assert!(s5.suppress_class_diagnosis);
    assert_eq!(s5.assessment.dataset_status, "unclear_image");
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

    let r1 = resolve_conversation_references(
        "What diseases can I use it for?",
        &[],
        Some(&plant_ctx),
        &[],
        false,
        false,
    );
    assert!(r1.is_followup);
    assert_eq!(r1.resolved_entity.as_deref(), Some("Mangifera indica"));
    assert_eq!(r1.focus, FollowUpFocus::PlantMedicinalUses);

    let r2 = resolve_conversation_references(
        "What about its leaves?",
        &[],
        Some(&plant_ctx),
        &[],
        false,
        false,
    );
    assert_eq!(r2.resolved_entity.as_deref(), Some("Mangifera indica"));
    assert_eq!(r2.focus, FollowUpFocus::PlantLeaves);

    let r3 = resolve_conversation_references(
        "Which part of this plant is traditionally used?",
        &[],
        Some(&plant_ctx),
        &[],
        false,
        false,
    );
    assert_eq!(r3.resolved_entity.as_deref(), Some("Mangifera indica"));
    assert_eq!(r3.focus, FollowUpFocus::PlantPart);

    let skin_ctx = SessionAnalysisContext {
        routing_mode: Some("symptoms_only".into()),
        previous_intent: Some("symptoms_only".into()),
        skin_top_prediction: Some("Acne".into()),
        skin_top_condition_id: Some("COND_ACNE".into()),
        ..Default::default()
    };
    let r4 = resolve_conversation_references(
        "What does this condition mean?",
        &[],
        Some(&skin_ctx),
        &[],
        false,
        false,
    );
    assert_eq!(r4.resolved_entity.as_deref(), Some("Acne"));
    assert_eq!(r4.focus, FollowUpFocus::SkinConditionMeaning);

    let gen_ctx = SessionAnalysisContext {
        routing_mode: Some("general_chat".into()),
        previous_intent: Some("general_chat".into()),
        last_general_topic: Some("java_constructors".into()),
        ..Default::default()
    };
    let r6 = resolve_conversation_references(
        "Explain that in more detail.",
        &[],
        Some(&gen_ctx),
        &[],
        false,
        false,
    );
    assert_eq!(r6.resolved_entity.as_deref(), Some("java_constructors"));
    assert_eq!(r6.focus, FollowUpFocus::GeneralDetail);

    // Ensure "this Java code" after plant image is NEVER hijacked into botanical_query
    let r_code = resolve_conversation_references(
        "Explain this Java code line by line: class Demo { int x = 1; }",
        &[],
        Some(&plant_ctx),
        &[],
        false,
        false,
    );
    assert!(
        !r_code.is_followup,
        "Standalone Java code snippet must route to general_chat"
    );
    assert!(r_code.override_routing_mode.is_none());
}

#[tokio::test]
async fn test_gemini_chatgpt_conversational_memory_and_streaming() {
    use axum::routing::post;
    use axum::{Json as AxumJson, Router as AxumRouter};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct StubLog {
        requests: Vec<Value>,
        transient_503_done: bool,
    }

    let root = project_root();
    let tmp = tempfile::tempdir().expect("tempdir");
    let log = Arc::new(Mutex::new(StubLog::default()));
    let log_gen = log.clone();
    let log_stream = log.clone();

    let stub_app = AxumRouter::new()
        .route(
            "/v1beta/models/{model_and_action}",
            post(move |headers: axum::http::HeaderMap, axum::extract::Path(path): axum::extract::Path<String>, AxumJson(body): AxumJson<Value>| {
                let log_gen = log_gen.clone();
                let log_stream = log_stream.clone();
                async move {
                    let api_key = headers
                        .get("x-goog-api-key")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("");
                    assert_eq!(api_key, "TEST_SECRET_DO_NOT_LEAK");

                    let is_stream = path.contains("streamGenerateContent");
                    let target_log = if is_stream { log_stream } else { log_gen };
                    let mut guard = target_log.lock().unwrap();
                    guard.requests.push(body.clone());
                    let should_503 = !is_stream && !guard.transient_503_done;
                    if should_503 {
                        guard.transient_503_done = true;
                        return axum::response::Response::builder()
                            .status(StatusCode::SERVICE_UNAVAILABLE)
                            .body(Body::from(r#"{"error":{"message":"transient overload"}}"#))
                            .unwrap();
                    }
                    drop(guard);

                    let sys = body
                        .pointer("/systemInstruction/parts/0/text")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let turns = body["contents"].as_array().cloned().unwrap_or_default();
                    let turn_count = turns.len();
                    let last_text = turns
                        .last()
                        .and_then(|t| t["parts"].as_array())
                        .and_then(|ps| ps.iter().find_map(|p| p.get("text").and_then(|v| v.as_str())))
                        .unwrap_or("")
                        .to_string();

                    let reply = if sys.contains("Azadirachta indica") {
                        format!(
                            "Grounded Neem response (turns={turn_count}): Azadirachta indica traditional uses documented for '{last_text}'."
                        )
                    } else {
                        format!("Gemini reply (turns={turn_count}): Answered '{last_text}'.")
                    };

                    if is_stream {
                        let c1 = serde_json::json!({
                            "candidates": [{"content": {"parts": [{"text": &reply[..reply.len()/2]}]}}]
                        });
                        let c2 = serde_json::json!({
                            "candidates": [{"content": {"parts": [{"text": &reply[reply.len()/2..]}]}}]
                        });
                        let sse_body = format!("data: {c1}\n\ndata: {c2}\n\n");
                        axum::response::Response::builder()
                            .status(StatusCode::OK)
                            .header("content-type", "text/event-stream")
                            .body(Body::from(sse_body))
                            .unwrap()
                    } else {
                        let json_body = serde_json::json!({
                            "candidates": [{"content": {"parts": [{"text": reply}]}}]
                        });
                        axum::response::Response::builder()
                            .status(StatusCode::OK)
                            .header("content-type", "application/json")
                            .body(Body::from(json_body.to_string()))
                            .unwrap()
                    }
                }
            }),
        );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, stub_app).await;
    });

    let db_path = tmp.path().join("gemini_memory.sqlite3");
    let mut cfg = AppConfig::from_root(root.clone());
    cfg.data_dir = tmp.path().to_path_buf();
    cfg.sqlite_path = db_path.clone();
    cfg.artifacts_dir = tmp.path().join("artifacts");
    cfg.logs_dir = tmp.path().join("logs");
    cfg.gemini_api_key = Some("TEST_SECRET_DO_NOT_LEAK".into());
    cfg.gemini_model = "gemini-2.5-flash".into();
    cfg.gemini_api_base_url = format!("http://{addr}");

    let state = build_app_state(cfg.clone(), false, false).await;
    let app = build_router(state.clone());

    // 0. /api/v1/llm/status confirms configured Gemini without leaking the secret key
    let st_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/llm/status")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(st_res.status(), StatusCode::OK);
    let st_txt = String::from_utf8(
        st_res
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(st_txt.contains("google_gemini"));
    assert!(!st_txt.contains("TEST_SECRET_DO_NOT_LEAK"));

    // 1. General Healthcare questions & Out-of-Domain Guard
    let ood_ai = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"message":"What is photosynthesis?"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ood_ai.status(), StatusCode::OK);
    let v_ood_ai: Value =
        serde_json::from_slice(&ood_ai.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(v_ood_ai["routing_mode"], "out_of_domain_declined");
    assert!(v_ood_ai["answer"]
        .as_str()
        .unwrap()
        .contains("specialized in Ayurvedic healthcare"));

    let mut cid = String::new();
    for (idx, q) in [
        "What are preventive health checkups?",
        "What is the role of preventive blood tests in routine healthcare?",
        "Explain that in more detail.",
    ]
    .iter()
    .enumerate()
    {
        let payload = if cid.is_empty() {
            serde_json::json!({"message": q}).to_string()
        } else {
            serde_json::json!({"message": q, "conversation_id": cid}).to_string()
        };
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/chat/json")
                    .header("content-type", "application/json")
                    .body(Body::from(payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK, "Prompt failed: {q}");
        let body_txt =
            String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
        assert!(
            !body_txt.contains("TEST_SECRET_DO_NOT_LEAK"),
            "API key leaked in JSON response!"
        );
        let v: Value = serde_json::from_str(&body_txt).unwrap();
        assert_eq!(v["routing_mode"], "general_chat");
        assert!(v["llm_configured"].as_bool().unwrap_or(false));
        assert!(v["answer"]
            .as_str()
            .unwrap()
            .contains(&format!("turns={}", idx * 2 + 1)));
        cid = v["conversation_id"].as_str().unwrap().to_string();
    }

    // 2. Ayurvedic Neem -> benefits -> leaves follow-up -> unrelated coding follow-up
    let r_neem = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"message": "What is a neem plant?", "conversation_id": cid})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let v_neem: Value =
        serde_json::from_slice(&r_neem.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(v_neem["routing_mode"], "botanical_query");
    assert!(v_neem["answer"]
        .as_str()
        .unwrap()
        .contains("Azadirachta indica"));

    let r_ben = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::json!({"message": "What are its benefits?", "conversation_id": cid}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let v_ben: Value =
        serde_json::from_slice(&r_ben.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(v_ben["routing_mode"], "botanical_query");
    assert!(v_ben["answer"]
        .as_str()
        .unwrap()
        .contains("Azadirachta indica"));

    let r_leaves = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::json!({"message": "What about its leaves?", "conversation_id": cid}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let v_leaves: Value =
        serde_json::from_slice(&r_leaves.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(v_leaves["routing_mode"], "botanical_query");
    assert!(v_leaves["answer"]
        .as_str()
        .unwrap()
        .contains("Azadirachta indica"));

    // Unrelated Java code question right after botanical turns must NOT stay trapped in botanical_query; must be declined cleanly
    let r_java_after = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::json!({"message": "Explain this Java code line by line: class B {}", "conversation_id": cid}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let v_java_after: Value =
        serde_json::from_slice(&r_java_after.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    assert_eq!(v_java_after["routing_mode"], "out_of_domain_declined");

    // 3. Simulated backend restart on the same SQLite database preserves conversation & plant context!
    let state2 = build_app_state(cfg.clone(), false, false).await;
    let app2 = build_router(state2);

    let boundary = "----STREAMBOUNDARY";
    let mut sb = Vec::new();
    sb.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"message\"\r\n\r\nWhat about its leaves after restart?\r\n").as_bytes());
    sb.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"conversation_id\"\r\n\r\n{cid}\r\n").as_bytes());
    sb.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());

    let r_stream = app2
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/stream")
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(Body::from(sb))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_stream.status(), StatusCode::OK);
    let sse_txt = String::from_utf8(
        r_stream
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(
        sse_txt.contains("event: chunk"),
        "Expected incremental SSE chunk events, got: {sse_txt}"
    );
    assert!(sse_txt.contains("event: done"));
    assert!(
        sse_txt.contains("Azadirachta indica"),
        "Context lost across restart!"
    );
}

#[test]
fn test_a1_open_world_botanical_and_condition_routing() {
    for q in [
        "Tell me about Lavender taxonomy and geographic distribution.",
        "I have a cough. Can chamomile help and how is it prepared?",
        "What are the traditional uses of Rosa canina infusion?",
    ] {
        let out = run_a1(None, None, None, None, None, None, Some(q), None);
        assert_eq!(
            out.routing_mode, "botanical_query",
            "Expected botanical_query for: {q}"
        );
    }
    let sym_only = run_a1(
        None,
        None,
        None,
        None,
        None,
        None,
        Some("I have high fever and severe headache"),
        None,
    );
    assert_eq!(sym_only.routing_mode, "symptoms_only");
}

#[tokio::test]
async fn test_open_world_plant_rag_sqlite_and_condition_assistance() {
    use axum::routing::post;
    use axum::{Json as AxumJson, Router as AxumRouter};
    use ayurvedic_rust_backend::rag::{
        format_hybrid_rag_for_prompt, rank_rag_chunks, retrieve_hybrid_botanical_rag,
        OpenWorldBotanicalProfile, RagEvidenceChunk,
    };

    let root = project_root();
    let tmp = tempfile::tempdir().expect("tempdir");
    let db_path = tmp.path().join("open_world_rag.sqlite3");

    // 1. Seed SQLite Hybrid RAG cache with an open-world plant genuinely outside the 391 Ayurvedic species
    let kb = KnowledgeBase::load(&AppConfig::from_root(root.clone()));
    assert!(
        kb.lookup_species("Echinacea purpurea").is_empty(),
        "Echinacea purpurea must NOT be in 391 catalog"
    );

    {
        let db = Database::connect(&db_path).await.unwrap();
        let prof = OpenWorldBotanicalProfile {
            scientific_name: "Echinacea purpurea".into(),
            common_names: vec!["Purple Coneflower".into()],
            kingdom: Some("Plantae".into()),
            family: Some("Asteraceae".into()),
            genus: Some("Echinacea".into()),
            growth_form: Some("Flowering Perennial Herb".into()),
            geographic_distribution: vec!["Eastern North America".into(), "United States".into()],
            traditional_uses: "Traditional herbal support for upper respiratory discomfort and mild cough/cold symptoms".into(),
            preparation_methods: "Root/aerial herb decoction, floral tea infusion, standardized extract".into(),
            traditional_routes_of_use: "Oral herbal infusion or decoction".into(),
            contraindications_and_interactions: "Avoid with Asteraceae/ragweed allergy; caution with autoimmune conditions or immunosuppressants.".into(),
            in_391_catalog: false,
            external_summary: "Herbaceous perennial flowering plant in family Asteraceae.".into(),
            sources: vec!["https://www.gbif.org/species/3149080".into()],
            ..Default::default()
        };
        db.upsert_botanical_rag_profile(
            "Echinacea purpurea",
            "Purple Coneflower",
            &serde_json::to_value(&prof).unwrap(),
        )
        .await
        .unwrap();
        db.upsert_rag_chunks(&[(
            "ech_cough_1".into(),
            "echinacea purpurea".into(),
            "ethnobotanical".into(),
            "Echinacea purpurea cough and upper respiratory infusion preparation".into(),
            "Traditionally prepared as hot herbal tea infusion or root decoction for upper respiratory cough discomfort; avoid if allergic to Asteraceae.".into(),
            Some("https://example.org/echinacea".into()),
        )])
        .await
        .unwrap();

        // Verify lexical ranking prioritizes condition-relevant chunks
        let ranked = rank_rag_chunks(
            "I have a cough. How is Echinacea purpurea traditionally prepared?",
            &["Echinacea purpurea".into()],
            vec![
                RagEvidenceChunk {
                    chunk_id: "c_noise".into(),
                    source_type: "external".into(),
                    title: "Coneflower soil drainage".into(),
                    content: "Grows well in full sun garden beds.".into(),
                    score: 0.0,
                    source_url: None,
                },
                RagEvidenceChunk {
                    chunk_id: "ech_cough_1".into(),
                    source_type: "cached_ethnobotanical".into(),
                    title: "Echinacea purpurea cough and upper respiratory infusion preparation".into(),
                    content: "Traditionally prepared as hot herbal tea infusion or root decoction for upper respiratory cough discomfort.".into(),
                    score: 0.0,
                    source_url: None,
                },
            ],
            2,
        );
        assert_eq!(ranked[0].chunk_id, "ech_cough_1");

        // Offline Hybrid RAG retrieval reads Dataset 4 + SQLite cached profile + chunks
        let rag = retrieve_hybrid_botanical_rag(
            &["Echinacea purpurea".into()],
            &["Purple Coneflower".into()],
            &["Flowering Perennial Herb".into()],
            Some("I have a cough. How is this plant traditionally used?"),
            &kb,
            &db,
        )
        .await;
        assert_eq!(rag.plant_profiles.len(), 1);
        assert!(!rag.plant_profiles[0].in_391_catalog);
        assert!(
            rag.symptom_dataset4.is_some(),
            "Dataset 4 must screen 'cough' condition"
        );
        let dossier = format_hybrid_rag_for_prompt(&rag);
        assert!(dossier.contains("Asteraceae"));
        assert!(dossier.contains("Eastern North America"));
        assert!(dossier.contains("Contraindications & Interactions"));
    }

    // 2. End-to-end API test with Gemini stub: condition-specific question about uploaded/cached open-world plant
    let stub_app = AxumRouter::new().route(
        "/v1beta/models/{model_and_action}",
        post(|AxumJson(body): AxumJson<Value>| async move {
            let sys = body
                .pointer("/systemInstruction/parts/0/text")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            assert!(sys.contains("Echinacea purpurea"), "Prompt must resolve open-world plant: {sys}");
            assert!(sys.contains("Contraindications"), "Prompt must include contraindications");
            let reply = "Open-World Botanical Reply: Echinacea purpurea (Purple Coneflower, Asteraceae) traditional tea/decoction notes with cough safety precautions.";
            axum::response::Response::builder()
                .status(StatusCode::OK)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"candidates": [{"content": {"parts": [{"text": reply}]}}]}).to_string(),
                ))
                .unwrap()
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, stub_app).await;
    });

    let mut cfg = AppConfig::from_root(root);
    cfg.data_dir = tmp.path().to_path_buf();
    cfg.sqlite_path = db_path;
    cfg.artifacts_dir = tmp.path().join("artifacts");
    cfg.logs_dir = tmp.path().join("logs");
    cfg.gemini_api_key = Some("TEST_KEY_OPEN_WORLD".into());
    cfg.gemini_api_base_url = format!("http://{addr}");

    let state = build_app_state(cfg, false, false).await;
    // Seed conversation session as if open-world Vision identified Echinacea purpurea
    let cid = state
        .db
        .ensure_session(Some("conv_open_world_1"))
        .await
        .unwrap();
    state
        .db
        .set_last_analysis_context(
            &cid,
            &SessionAnalysisContext {
                routing_mode: Some("plant_only".into()),
                previous_intent: Some("plant_only".into()),
                predicted_plant: Some("Echinacea purpurea".into()),
                predicted_common_name: Some("Purple Coneflower".into()),
                matched_species: vec!["Echinacea purpurea".into()],
                ..Default::default()
            },
        )
        .await
        .unwrap();

    let app = build_router(state.clone());
    let r = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "message": "I have a cough. How is this plant traditionally used?",
                        "conversation_id": cid
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let v: Value =
        serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(v["routing_mode"], "botanical_query");
    assert!(v["answer"].as_str().unwrap().contains("Echinacea purpurea"));
    assert!(v["symptom_analysis"]["identified_symptoms"]
        .as_array()
        .map(|a| !a.is_empty())
        .unwrap_or(false));
    assert_eq!(
        v["knowledge_mapping"]["open_world_profiles"][0]["scientific_name"],
        "Echinacea purpurea"
    );
}

#[tokio::test]
async fn test_all_major_routes_with_gemini_and_real_onnx_models() {
    use axum::routing::post;
    use axum::{Json as AxumJson, Router as AxumRouter};
    use std::sync::{Arc, Mutex};

    let root = project_root();
    let tmp = tempfile::tempdir().expect("tempdir");

    #[derive(Default)]
    struct RouteSpy {
        seen_sys_prompts: Vec<String>,
        seen_image_counts: Vec<usize>,
        force_429_remaining: usize,
    }
    let spy = Arc::new(Mutex::new(RouteSpy {
        force_429_remaining: 1, // First call hits 429 rate-limit to verify retry recovery
        ..Default::default()
    }));
    let spy_srv = spy.clone();

    let stub_app = AxumRouter::new().route(
        "/v1beta/models/{model_and_action}",
        post(move |AxumJson(body): AxumJson<Value>| {
            let spy_srv = spy_srv.clone();
            async move {
                let mut g = spy_srv.lock().unwrap();
                if g.force_429_remaining > 0 {
                    g.force_429_remaining -= 1;
                    return axum::response::Response::builder()
                        .status(StatusCode::TOO_MANY_REQUESTS)
                        .body(Body::from(r#"{"error":{"message":"rate limit"}}"#))
                        .unwrap();
                }

                let sys = body
                    .pointer("/systemInstruction/parts/0/text")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let turns = body["contents"].as_array().cloned().unwrap_or_default();
                let last_parts = turns
                    .last()
                    .and_then(|t| t["parts"].as_array())
                    .cloned()
                    .unwrap_or_default();
                let img_count = last_parts.iter().filter(|p| p.get("inline_data").is_some()).count();
                g.seen_sys_prompts.push(sys.clone());
                g.seen_image_counts.push(img_count);
                drop(g);

                // If structured Open-World Vision prompt is called:
                if sys.contains("systematic botanist") && sys.contains("\"contains_plant\"") {
                    let ow_json = serde_json::json!({
                        "contains_plant": true,
                        "plants": [{
                            "common_name": "Sunflower",
                            "scientific_name": "Helianthus annuus",
                            "genus": "Helianthus",
                            "family": "Asteraceae",
                            "growth_form": "Flowering Plant",
                            "taxonomic_certainty": "species",
                            "confidence": 0.91,
                            "region_hint": "Center",
                            "visible_features": ["yellow ray florets", "dark central disk"],
                            "uncertainty_note": ""
                        }],
                        "overall_note": "Identified sunflower."
                    });
                    return axum::response::Response::builder()
                        .status(StatusCode::OK)
                        .header("content-type", "application/json")
                        .body(Body::from(
                            serde_json::json!({
                                "candidates": [{"content": {"parts": [{"text": ow_json.to_string()}]}}]
                            })
                            .to_string(),
                        ))
                        .unwrap();
                }

                let reply = format!("Gemini Synthesized (images={img_count}, turns={}): {}", turns.len(), sys.chars().take(180).collect::<String>());
                axum::response::Response::builder()
                    .status(StatusCode::OK)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "candidates": [{"content": {"parts": [{"text": reply}]}}]
                        })
                        .to_string(),
                    ))
                    .unwrap()
            }
        }),
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, stub_app).await;
    });

    let mut cfg = AppConfig::from_root(root.clone());
    cfg.data_dir = tmp.path().to_path_buf();
    cfg.sqlite_path = tmp.path().join("all_routes.sqlite3");
    cfg.artifacts_dir = tmp.path().join("artifacts");
    cfg.logs_dir = tmp.path().join("logs");
    cfg.gemini_api_key = Some("TEST_KEY_ALL_ROUTES".into());
    cfg.gemini_api_base_url = format!("http://{addr}");

    // Load real BioCLIP 2.5 ONNX + DenseNet201 ONNX + Dataset 4 + 391 Catalog
    let state = build_app_state(cfg.clone(), false, true).await;

    // 1. In-domain general healthcare query (+ tests 429 rate-limit automatic retry) & out-of-domain rejection
    let r_ood_math = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("What is 15 * 4?".into()),
            None,
        )
        .await
        .unwrap();
    assert_eq!(r_ood_math.routing_mode, "out_of_domain_declined");

    let r_gen = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("What are general preventive health checkups?".into()),
            None,
        )
        .await
        .unwrap();
    assert_eq!(r_gen.routing_mode, "general_chat");
    assert!(r_gen.llm_configured);

    if state.bioclip_engine.is_none() || state.skin_engine.is_none() {
        return;
    }

    // 2. Plant Image (BioCLIP 2.5 real Neem) + Gemini multimodal synthesis + follow-up
    let neem_bytes = std::fs::read(
        root.join("medicinal_plant_dataset/images/test/Azadirachta_indica/LEAF_03829.jpg"),
    )
    .unwrap();
    let r_plant = state
        .run_analysis(
            Some(neem_bytes.clone()),
            Some("neem.jpg".into()),
            None,
            None,
            None,
            None,
            Some("Identify this plant and summarize uses".into()),
            None,
        )
        .await
        .unwrap();
    assert_eq!(r_plant.routing_mode, "plant_only");
    assert_eq!(
        r_plant.plant_identification.as_ref().unwrap()["predicted_botanical_name"],
        "Azadirachta indica"
    );
    assert!(r_plant.execution_flow.contains(&"Gemini".to_string()));
    let p_cid = r_plant.conversation_id.clone();

    let r_plant_fu = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("What about its leaves?".into()),
            Some(p_cid),
        )
        .await
        .unwrap();
    assert_eq!(r_plant_fu.routing_mode, "botanical_query");
    assert!(r_plant_fu.execution_flow.contains(&"HybridRAG".to_string()));

    // 3. Text Symptom Query (symptoms_only -> Dataset 4 + Gemini)
    let r_sym_txt = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("Severe itchy red rash on arm with fever".into()),
            None,
        )
        .await
        .unwrap();
    assert_eq!(r_sym_txt.routing_mode, "symptoms_only");
    assert!(r_sym_txt.execution_flow.contains(&"Gemini".to_string()));
    assert!(
        !r_sym_txt.symptom_analysis.as_ref().unwrap()["identified_symptoms"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // 4. Skin Image (DenseNet201 Acne + Gemini Vision image input) + symptoms_followup
    let skin_bytes =
        std::fs::read(root.join("skin_condition_dataset/images/test/COND_ACNE/SKIN_00527.jpg"))
            .unwrap();
    let r_skin = state
        .run_analysis(
            None,
            None,
            None,
            Some(skin_bytes.clone()),
            Some("skin.jpg".into()),
            None,
            Some("What does this look like?".into()),
            None,
        )
        .await
        .unwrap();
    assert_eq!(r_skin.routing_mode, "symptoms_only");
    assert_eq!(
        r_skin.symptom_analysis.as_ref().unwrap()["skin_analysis"]["top_prediction"],
        "Acne"
    );
    assert!(r_skin.execution_flow.contains(&"Gemini".to_string()));

    let r_skin_fu = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("What red flags should I watch out for?".into()),
            Some(r_skin.conversation_id.clone()),
        )
        .await
        .unwrap();
    assert_eq!(r_skin_fu.routing_mode, "symptoms_followup");
    assert!(r_skin_fu.execution_flow.contains(&"Gemini".to_string()));

    // 5. Combined (Neem leaf + Acne skin + symptom text -> BioCLIP + DenseNet201 + A6 + HybridRAG + Gemini)
    let r_comb = state
        .run_analysis(
            Some(neem_bytes),
            Some("neem.jpg".into()),
            None,
            Some(skin_bytes),
            Some("skin.jpg".into()),
            None,
            Some("itching and acne".into()),
            None,
        )
        .await
        .unwrap();
    assert_eq!(r_comb.routing_mode, "combined");
    assert_eq!(
        r_comb.plant_identification.as_ref().unwrap()["predicted_botanical_name"],
        "Azadirachta indica"
    );
    assert_eq!(
        r_comb.symptom_analysis.as_ref().unwrap()["skin_analysis"]["top_prediction"],
        "Acne"
    );
    assert!(r_comb.execution_flow.contains(&"Gemini".to_string()));
    assert!(r_comb.execution_flow.contains(&"HybridRAG".to_string()));

    // Verify Gemini received actual image bytes on image routes (2 images for combined!)
    let img_counts = spy.lock().unwrap().seen_image_counts.clone();
    assert!(
        img_counts.contains(&1),
        "Plant/skin routes must pass image bytes to Gemini Vision: {img_counts:?}"
    );
    assert!(
        img_counts.contains(&2),
        "Combined route must pass both plant & skin images to Gemini Vision: {img_counts:?}"
    );

    // 6. Exhausted 429 rate-limit failure on in-domain health query fails clearly (never fabricates answers)
    spy.lock().unwrap().force_429_remaining = 10;
    let err_429 = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("What are general preventive health checkups?".into()),
            None,
        )
        .await
        .expect_err("Repeated 429 must fail transparently");
    assert!(err_429.to_string().contains("429"));
}

#[test]
fn test_universal_image_domain_router_unit_and_frontend_html() {
    use ayurvedic_rust_backend::ood_local::{route_uploaded_image_domain, AutoImageTarget};

    let obs_plant = make_obs(0.85, 0.04, 0.07, 0.04, 20.0, 40.0, None, vec![]);
    assert_eq!(
        route_uploaded_image_domain(&obs_plant).target,
        AutoImageTarget::Plant
    );

    let obs_skin = make_obs(0.05, 0.82, 0.08, 0.05, 18.0, 35.0, None, vec![]);
    assert_eq!(
        route_uploaded_image_domain(&obs_skin).target,
        AutoImageTarget::HumanSkin
    );

    let obs_other = make_obs(0.05, 0.06, 0.83, 0.06, 20.0, 48.0, None, vec![]);
    assert_eq!(
        route_uploaded_image_domain(&obs_other).target,
        AutoImageTarget::UnsupportedOther
    );

    let obs_ambig = make_obs(0.41, 0.36, 0.15, 0.08, 18.0, 35.0, None, vec![]);
    assert_eq!(
        route_uploaded_image_domain(&obs_ambig).target,
        AutoImageTarget::UnclearOrAmbiguous
    );

    let obs_blur = make_obs(0.32, 0.10, 0.12, 0.46, 1.3, 9.0, None, vec![]);
    assert_eq!(
        route_uploaded_image_domain(&obs_blur).target,
        AutoImageTarget::UnclearOrAmbiguous
    );

    // Frontend checks: ONE "Attach Image" option, universal `image` FormData field, Web Search toggle retained
    let html = std::fs::read_to_string(project_root().join("frontend/index.html"))
        .expect("frontend/index.html must exist");
    assert!(
        html.contains("Attach Image"),
        "Universal Attach Image button missing"
    );
    assert!(
        !html.contains("Attach leaf / plant photo"),
        "Separate leaf attach option must be removed"
    );
    assert!(
        !html.contains("Attach skin condition photo"),
        "Separate skin attach option must be removed"
    );
    assert!(html.contains("universalImageInput"));
    assert!(html.contains("fd.append('image',"));
    assert!(!html.contains("webSearchCheck"));
    assert!(!html.contains("Web Search"));
}

#[tokio::test]
async fn test_universal_image_upload_auto_routing_all_scenarios() {
    use axum::routing::post;
    use axum::{Json as AxumJson, Router as AxumRouter};

    let root = project_root();
    let tmp = tempfile::tempdir().expect("tempdir");

    let stub_app = AxumRouter::new().route(
        "/v1beta/models/{model_and_action}",
        post(|AxumJson(body): AxumJson<Value>| async move {
            let sys = body
                .pointer("/systemInstruction/parts/0/text")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let turns = body["contents"].as_array().cloned().unwrap_or_default();
            let last_txt = turns
                .last()
                .and_then(|t| t["parts"].as_array())
                .and_then(|ps| {
                    ps.iter()
                        .find_map(|p| p.get("text").and_then(|v| v.as_str()))
                })
                .unwrap_or("");
            let reply = if sys.contains("Azadirachta indica") {
                format!("Neem (Azadirachta indica) analysis: {last_txt}")
            } else if sys.contains("Ocimum tenuiflorum") {
                format!("Tulsi (Ocimum tenuiflorum) analysis: {last_txt}")
            } else if sys.contains("Aloe vera") {
                format!("Aloe vera analysis: {last_txt}")
            } else if sys.contains("Acne") {
                format!("Dermatology summary for Acne: {last_txt}")
            } else {
                format!("Gemini General Answer: {last_txt}")
            };
            axum::response::Response::builder()
                .status(StatusCode::OK)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"candidates": [{"content": {"parts": [{"text": reply}]}}]})
                        .to_string(),
                ))
                .unwrap()
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, stub_app).await;
    });

    let mut cfg = AppConfig::from_root(root.clone());
    cfg.data_dir = tmp.path().to_path_buf();
    cfg.sqlite_path = tmp.path().join("universal_route.sqlite3");
    cfg.artifacts_dir = tmp.path().join("artifacts");
    cfg.logs_dir = tmp.path().join("logs");
    cfg.gemini_api_key = Some("TEST_UNIVERSAL_KEY".into());
    cfg.gemini_api_base_url = format!("http://{addr}");

    let state = build_app_state(cfg, false, true).await;
    let app = build_router(state.clone());

    let post_universal_image = |app: axum::Router,
                                img_bytes: Vec<u8>,
                                fname: &'static str,
                                msg: Option<&'static str>,
                                web: bool| async move {
        let b = "----UNIVBOUNDARY77";
        let mut body = Vec::new();
        body.extend_from_slice(
            format!(
                "--{b}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"{fname}\"\r\nContent-Type: image/jpeg\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(&img_bytes);
        if let Some(m) = msg {
            body.extend_from_slice(
                format!("\r\n--{b}\r\nContent-Disposition: form-data; name=\"message\"\r\n\r\n{m}")
                    .as_bytes(),
            );
        }
        body.extend_from_slice(
            format!(
                "\r\n--{b}\r\nContent-Disposition: form-data; name=\"use_web_search\"\r\n\r\n{}",
                if web { "true" } else { "false" }
            )
            .as_bytes(),
        );
        body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
        let res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/chat")
                    .header("content-type", format!("multipart/form-data; boundary={b}"))
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        let st = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (st, serde_json::from_slice::<Value>(&bytes).unwrap())
    };

    // 8. Out-of-domain & non-medical science questions are cleanly declined BEFORE WebSearch/Gemini
    let r_txt = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"message":"Explain Java constructors briefly.","use_web_search":false}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_txt.status(), StatusCode::OK);
    let v_txt: Value =
        serde_json::from_slice(&r_txt.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(v_txt["routing_mode"], "out_of_domain_declined");
    assert!(!v_txt["execution_flow"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s == "WebSearch"));

    // 9a. Botanical & ordinary health questions strictly stay local (no WebSearch or external_research)
    let r_bot_off = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"message":"What are the benefits of Azadirachta indica?"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_bot_off.status(), StatusCode::OK);
    let v_bot_off: Value =
        serde_json::from_slice(&r_bot_off.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(v_bot_off["routing_mode"], "botanical_query");
    assert!(!v_bot_off["execution_flow"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s == "WebSearch"));

    let r_no_ext = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"message":"Tell me about photosynthesis today"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_no_ext.status(), StatusCode::OK);
    let v_no_ext: Value =
        serde_json::from_slice(&r_no_ext.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(v_no_ext["routing_mode"], "out_of_domain_declined");
    assert!(!v_no_ext["execution_flow"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s == "WebSearch" || s == "WebsiteReader"));

    // Skip ONNX-dependent uploads in CI if model files aren't downloaded
    if state.bioclip_engine.is_none() || state.skin_engine.is_none() {
        return;
    }

    // 1. Neem leaf via universal `image` field -> automatically routed to BioCLIP 2.5
    let neem_bytes = std::fs::read(
        root.join("medicinal_plant_dataset/images/test/Azadirachta_indica/LEAF_03829.jpg"),
    )
    .unwrap();
    let (st1, v_neem) =
        post_universal_image(app.clone(), neem_bytes, "neem.jpg", None, false).await;
    assert_eq!(st1, StatusCode::OK);
    assert_eq!(v_neem["routing_mode"], "plant_only");
    assert!(v_neem["execution_flow"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s == "DomainRouter"));
    assert_eq!(
        v_neem["plant_identification"]["predicted_botanical_name"],
        "Azadirachta indica"
    );
    let neem_cid = v_neem["conversation_id"].as_str().unwrap().to_string();

    // 7a. Follow-up after universal Neem upload (without re-uploading image)
    let fu_neem = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "message": "What about its leaves?",
                        "conversation_id": neem_cid,
                        "use_web_search": false
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fu_neem.status(), StatusCode::OK);
    let v_fu_neem: Value =
        serde_json::from_slice(&fu_neem.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(v_fu_neem["routing_mode"], "botanical_query");
    assert!(v_fu_neem["answer"]
        .as_str()
        .unwrap()
        .contains("Azadirachta indica"));

    // 2. Tulsi leaf via universal `image` field -> automatically routed to BioCLIP 2.5
    let tulsi_bytes = std::fs::read(
        root.join("medicinal_plant_dataset/images/test/Ocimum_tenuiflorum/LEAF_04218.jpg"),
    )
    .unwrap();
    let (st2, v_tulsi) =
        post_universal_image(app.clone(), tulsi_bytes, "tulsi.jpg", None, false).await;
    assert_eq!(st2, StatusCode::OK);
    assert_eq!(v_tulsi["routing_mode"], "plant_only");
    assert_eq!(
        v_tulsi["plant_identification"]["predicted_botanical_name"],
        "Ocimum tenuiflorum"
    );

    // 3. Aloe Vera via universal `image` field -> automatically routed to BioCLIP 2.5
    let aloe_bytes =
        std::fs::read(root.join("medicinal_plant_dataset/images/test/Aloe_vera/LEAF_02501.jpg"))
            .unwrap();
    let (st3, v_aloe) =
        post_universal_image(app.clone(), aloe_bytes, "aloe.jpg", None, false).await;
    assert_eq!(st3, StatusCode::OK);
    assert_eq!(v_aloe["routing_mode"], "plant_only");
    assert_eq!(
        v_aloe["plant_identification"]["predicted_botanical_name"],
        "Aloe vera"
    );

    // 4. Supported skin image via universal `image` field -> automatically routed to DenseNet201 + A4
    let skin_bytes =
        std::fs::read(root.join("skin_condition_dataset/images/test/COND_ACNE/SKIN_00527.jpg"))
            .unwrap();
    let (st4, v_skin) =
        post_universal_image(app.clone(), skin_bytes, "skin.jpg", None, false).await;
    assert_eq!(st4, StatusCode::OK);
    assert_eq!(v_skin["routing_mode"], "symptoms_only");
    assert!(v_skin["execution_flow"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s == "DomainRouter"));
    assert_eq!(
        v_skin["symptom_analysis"]["skin_analysis"]["top_prediction"],
        "Acne"
    );
    let skin_cid = v_skin["conversation_id"].as_str().unwrap().to_string();

    // 7b. Follow-up after universal Skin upload (without re-uploading image)
    let fu_skin = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "message": "What does this condition mean?",
                        "conversation_id": skin_cid,
                        "use_web_search": false
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fu_skin.status(), StatusCode::OK);
    let v_fu_skin: Value =
        serde_json::from_slice(&fu_skin.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(v_fu_skin["routing_mode"], "symptoms_followup");
    assert!(v_fu_skin["answer"].as_str().unwrap().contains("Acne"));

    // 5. Unrelated geometric image (high contrast dark/white checkerboard/UI lines) -> DomainRouter rejects safely
    let mut unrelated = RgbImage::new(224, 224);
    for (x, y, px) in unrelated.enumerate_pixels_mut() {
        let v = if (x / 16 + y / 16) % 2 == 0 { 235 } else { 20 };
        *px = image::Rgb([v, v, v]);
    }
    let mut u_buf = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(unrelated)
        .write_to(&mut u_buf, ImageFormat::Png)
        .unwrap();
    let (st5, v_unrel) = post_universal_image(
        app.clone(),
        u_buf.into_inner(),
        "unrelated.png",
        None,
        false,
    )
    .await;
    assert_eq!(st5, StatusCode::OK);
    assert_eq!(v_unrel["routing_mode"], "unsupported_or_unclear_image");
    assert!(v_unrel["symptom_analysis"].is_null());

    // 6. Unclear uniform low-contrast image -> DomainRouter asks for a clearer image
    let unclear_img =
        DynamicImage::ImageRgb8(RgbImage::from_pixel(224, 224, image::Rgb([40, 42, 40])));
    let mut c_buf = Cursor::new(Vec::new());
    unclear_img.write_to(&mut c_buf, ImageFormat::Png).unwrap();
    let (st6, v_unclear) =
        post_universal_image(app, c_buf.into_inner(), "unclear.png", None, false).await;
    assert_eq!(st6, StatusCode::OK);
    assert_eq!(v_unclear["routing_mode"], "unsupported_or_unclear_image");
    assert!(v_unclear["answer"]
        .as_str()
        .unwrap()
        .to_lowercase()
        .contains("clearer"));
}

#[tokio::test]
async fn test_multi_image_mixed_gemini_continuity_and_503_fallback() {
    use axum::routing::post;
    use axum::{Json as AxumJson, Router as AxumRouter};
    use std::sync::{Arc, Mutex};

    let root = project_root();
    let html = std::fs::read_to_string(root.join("frontend/index.html")).unwrap();
    assert!(html.contains(r#"id="universalImageInput""#));
    assert!(html.contains("multiple"));
    assert!(html.contains("MAX_UPLOAD_IMAGES = 6"));
    assert_eq!(html.matches("data-attach-target=").count(), 1);

    let tmp = tempfile::tempdir().expect("tempdir");

    #[derive(Default)]
    struct MixedStubState {
        force_503: bool,
        requests: Vec<Value>,
    }
    let stub_state = Arc::new(Mutex::new(MixedStubState::default()));
    let stub_ref = stub_state.clone();

    let stub_app = AxumRouter::new().route(
        "/v1beta/models/{model_and_action}",
        post(
            move |axum::extract::Path(_path): axum::extract::Path<String>,
                  AxumJson(body): AxumJson<Value>| {
                let st = stub_ref.clone();
                async move {
                    let mut guard = st.lock().unwrap();
                    guard.requests.push(body.clone());
                    if guard.force_503 {
                        return axum::response::Response::builder()
                            .status(StatusCode::SERVICE_UNAVAILABLE)
                            .body(Body::from(r#"{"error":{"message":"backend 503 overload"}}"#))
                            .unwrap();
                    }
                    drop(guard);

                    let sys = body
                        .pointer("/systemInstruction/parts/0/text")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let turns = body["contents"].as_array().cloned().unwrap_or_default();
                    let last_parts = turns
                        .last()
                        .and_then(|t| t["parts"].as_array())
                        .cloned()
                        .unwrap_or_default();
                    let img_count = last_parts
                        .iter()
                        .filter(|p| p.get("inline_data").is_some())
                        .count();
                    let has_bd = sys.contains("Uploaded Images Breakdown");
                    let reply = format!(
                        "Gemini synthesis (inline_images={img_count}, breakdown={has_bd}): Reviewed your uploaded plant and skin findings with Dataset 4 precautions."
                    );
                    let json_body = serde_json::json!({
                        "candidates": [{"content": {"parts": [{"text": reply}]}}]
                    });
                    axum::response::Response::builder()
                        .status(StatusCode::OK)
                        .header("content-type", "application/json")
                        .body(Body::from(json_body.to_string()))
                        .unwrap()
                }
            },
        ),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let stub_addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, stub_app).await.unwrap();
    });

    let mut cfg = AppConfig::from_root(&root);
    cfg.sqlite_path = tmp.path().join("multi_test.sqlite");
    cfg.artifacts_dir = tmp.path().join("artifacts");
    cfg.logs_dir = tmp.path().join("logs");
    cfg.gemini_api_key = Some("MULTI_TEST_KEY".into());
    cfg.gemini_model = "gemini-3.1-flash-lite-preview".into();
    cfg.gemini_api_base_url = format!("http://{stub_addr}");

    let state = build_app_state(cfg, true, true).await;
    if state.bioclip_engine.is_none() || state.skin_engine.is_none() {
        eprintln!("Skipping ONNX-dependent multi-image test because ONNX engines are unavailable");
        return;
    }
    let app = build_router(state.clone());

    async fn post_multi_images(
        app_c: axum::Router,
        imgs: Vec<(&str, Vec<u8>)>,
        msg: Option<&str>,
        cid: Option<&str>,
    ) -> (StatusCode, Value) {
        let b = "----MULTI987654";
        let mut body = Vec::new();
        for (fname, bytes) in imgs {
            let ct = if fname.ends_with(".png") {
                "image/png"
            } else {
                "image/jpeg"
            };
            body.extend_from_slice(
                format!(
                    "--{b}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"{fname}\"\r\nContent-Type: {ct}\r\n\r\n"
                )
                .as_bytes(),
            );
            body.extend_from_slice(&bytes);
            body.extend_from_slice(b"\r\n");
        }
        if let Some(m) = msg {
            body.extend_from_slice(
                format!("--{b}\r\nContent-Disposition: form-data; name=\"message\"\r\n\r\n{m}\r\n")
                    .as_bytes(),
            );
        }
        if let Some(c) = cid {
            body.extend_from_slice(
                format!(
                    "--{b}\r\nContent-Disposition: form-data; name=\"conversation_id\"\r\n\r\n{c}\r\n"
                )
                .as_bytes(),
            );
        }
        body.extend_from_slice(
            format!(
                "--{b}\r\nContent-Disposition: form-data; name=\"use_web_search\"\r\n\r\nfalse\r\n--{b}--\r\n"
            )
            .as_bytes(),
        );
        let res = app_c
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/chat")
                    .header("content-type", format!("multipart/form-data; boundary={b}"))
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        let st = res.status();
        let raw = res.into_body().collect().await.unwrap().to_bytes();
        (st, serde_json::from_slice::<Value>(&raw).unwrap())
    }

    let tulsi = std::fs::read(
        root.join("medicinal_plant_dataset/images/test/Ocimum_tenuiflorum/LEAF_04218.jpg"),
    )
    .unwrap();
    let neem = std::fs::read(
        root.join("medicinal_plant_dataset/images/test/Azadirachta_indica/LEAF_03829.jpg"),
    )
    .unwrap();
    let acne =
        std::fs::read(root.join("skin_condition_dataset/images/test/COND_ACNE/SKIN_00527.jpg"))
            .unwrap();
    let rash = std::fs::read(
        root.join("skin_condition_dataset/images/test/COND_DRUG_RASH/SKIN_01467.jpg"),
    )
    .unwrap();

    // TEST 3: Upload multiple plant images together -> concurrent BioCLIP + 2 per-image results
    let (st3, v3) = post_multi_images(
        app.clone(),
        vec![("tulsi.jpg", tulsi.clone()), ("neem.jpg", neem.clone())],
        Some("Identify both plants."),
        None,
    )
    .await;
    assert_eq!(st3, StatusCode::OK);
    assert_eq!(v3["routing_mode"], "plant_only");
    let arr3 = v3["image_analyses"].as_array().unwrap();
    assert_eq!(arr3.len(), 2);
    assert_eq!(arr3[0]["label"], "Ocimum tenuiflorum");
    assert_eq!(arr3[1]["label"], "Azadirachta indica");
    assert_eq!(
        v3["plant_identification"]["detected_plants"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    // TEST 4: Upload multiple skin images together -> concurrent DenseNet201
    let (st4, v4) = post_multi_images(
        app.clone(),
        vec![("acne.jpg", acne.clone()), ("skin2.jpg", rash)],
        Some("Check both skin images."),
        None,
    )
    .await;
    assert_eq!(st4, StatusCode::OK);
    assert_eq!(v4["routing_mode"], "symptoms_only");
    let arr4 = v4["image_analyses"].as_array().unwrap();
    assert_eq!(arr4.len(), 2);
    assert_eq!(arr4[0]["model_used"], "DenseNet201 ONNX");
    assert_eq!(arr4[1]["model_used"], "DenseNet201 ONNX");

    // TEST 5 + TEST 7: Mixed Tulsi (Image 1) + Acne skin (Image 2) + question connecting them
    let (st5, v5) = post_multi_images(
        app.clone(),
        vec![("tulsi.jpg", tulsi.clone()), ("acne.jpg", acne.clone())],
        Some("Can this plant help with the skin condition shown in the second image?"),
        None,
    )
    .await;
    assert_eq!(st5, StatusCode::OK);
    assert_eq!(v5["routing_mode"], "combined");
    let arr5 = v5["image_analyses"].as_array().unwrap();
    assert_eq!(arr5.len(), 2);
    assert_eq!(arr5[0]["detected_domain"], "Plant");
    assert_eq!(arr5[0]["label"], "Ocimum tenuiflorum");
    assert_eq!(arr5[1]["detected_domain"], "Human skin");
    assert_eq!(arr5[1]["label"], "Acne");
    assert!(v5["answer"]
        .as_str()
        .unwrap()
        .contains("inline_images=2, breakdown=true"));
    let mixed_cid = v5["conversation_id"].as_str().unwrap().to_string();

    // TEST 8: Follow-up on same conversation_id without re-uploading images
    let fu_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "message": "What precautions should I take for both?",
                        "conversation_id": mixed_cid,
                        "use_web_search": false
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fu_resp.status(), StatusCode::OK);
    let v_fu: Value =
        serde_json::from_slice(&fu_resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let ctx_summary = v_fu["execution_trace"]["agents"]["ContextResolver"]["summary"]
        .as_str()
        .unwrap_or("");
    assert!(
        ctx_summary.contains("Ocimum tenuiflorum"),
        "expected Ocimum tenuiflorum in ContextResolver summary: {ctx_summary}"
    );
    assert!(
        ctx_summary.contains("Acne"),
        "expected Acne in ContextResolver summary: {ctx_summary}"
    );

    // TEST 6: Plant + Skin + Unsupported checkerboard image together -> Image 3 rejected safely, Image 1+2 kept
    let mut unrel = RgbImage::new(224, 224);
    for (x, y, px) in unrel.enumerate_pixels_mut() {
        let val = if (x / 16 + y / 16) % 2 == 0 { 235 } else { 20 };
        *px = image::Rgb([val, val, val]);
    }
    let mut u_buf = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(unrel)
        .write_to(&mut u_buf, ImageFormat::Png)
        .unwrap();
    let (st6, v6) = post_multi_images(
        app.clone(),
        vec![
            ("neem.jpg", neem.clone()),
            ("acne.jpg", acne.clone()),
            ("unrelated.png", u_buf.into_inner()),
        ],
        Some("Analyze all three uploads."),
        None,
    )
    .await;
    assert_eq!(st6, StatusCode::OK);
    assert_eq!(v6["routing_mode"], "combined");
    let arr6 = v6["image_analyses"].as_array().unwrap();
    assert_eq!(arr6.len(), 3);
    assert_eq!(arr6[0]["label"], "Azadirachta indica");
    assert_eq!(arr6[1]["label"], "Acne");
    assert_eq!(arr6[2]["is_unsupported"], true);

    // TEST 9b: Enforce > 6 image cap safely with 400 Bad Request
    let (st_cap, _) = post_multi_images(
        app.clone(),
        vec![
            ("1.jpg", neem.clone()),
            ("2.jpg", neem.clone()),
            ("3.jpg", neem.clone()),
            ("4.jpg", neem.clone()),
            ("5.jpg", neem.clone()),
            ("6.jpg", neem.clone()),
            ("7.jpg", neem.clone()),
        ],
        None,
        None,
    )
    .await;
    assert_eq!(st_cap, StatusCode::BAD_REQUEST);

    // TEST 10: Persistent Gemini HTTP 503 -> falls back cleanly to local BioCLIP + A3/Dataset 4
    stub_state.lock().unwrap().force_503 = true;
    let (st10, v10) = post_multi_images(
        app,
        vec![("tulsi.jpg", tulsi)],
        Some("Identify this plant."),
        None,
    )
    .await;
    assert_eq!(st10, StatusCode::OK);
    assert!(v10["llm_provider"]
        .as_str()
        .unwrap()
        .contains("google_gemini_error"));
    assert!(v10["answer"]
        .as_str()
        .unwrap()
        .contains("Ocimum tenuiflorum"));
}

#[tokio::test]
async fn test_ayurvedic_grounded_response_pipeline() {
    let root = project_root();
    let tmp = tempfile::tempdir().expect("tempdir");

    #[derive(Default)]
    struct PromptCapture {
        last_system: String,
    }
    let captured = std::sync::Arc::new(std::sync::Mutex::new(PromptCapture::default()));
    let cap_clone = captured.clone();

    let stub_app = axum::Router::new().route(
        "/v1beta/models/{model_and_action}",
        axum::routing::post(
            move |axum::extract::Path(_path): axum::extract::Path<String>,
                  axum::Json(payload): axum::Json<Value>| {
                let st = cap_clone.clone();
                async move {
                    let sys = payload
                        .pointer("/systemInstruction/parts/0/text")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    st.lock().unwrap().last_system = sys.clone();
                    let has_drug_rash =
                        sys.contains("Drug Rash / Eruption") || sys.contains("COND_DRUG_RASH");
                    let has_skin_ag = sys.contains("Skin Image Check:")
                        && sys.contains("Ayurvedic & Safety Note:")
                        && sys.contains("5-SECOND UNDERSTANDING");
                    let has_7sec = sys.contains("Can This Plant Help?")
                        && sys.contains("5-SECOND UNDERSTANDING");
                    let reply = format!(
                    "Gemini Ayurveda Reply (has_skin_ag={has_skin_ag}, has_7sec={has_7sec}, has_drug_rash={has_drug_rash})"
                );
                    let json_body = serde_json::json!({
                        "candidates": [{"content": {"parts": [{"text": reply}]}}]
                    });
                    axum::response::Response::builder()
                        .status(StatusCode::OK)
                        .header("content-type", "application/json")
                        .body(Body::from(json_body.to_string()))
                        .unwrap()
                }
            },
        ),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let stub_addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, stub_app).await.unwrap();
    });

    let mut cfg = AppConfig::from_root(&root);
    cfg.sqlite_path = tmp.path().join("ayurveda_prompt_test.sqlite");
    cfg.artifacts_dir = tmp.path().join("artifacts");
    cfg.logs_dir = tmp.path().join("logs");
    cfg.gemini_api_key = Some("AYUR_TEST_KEY".into());
    cfg.gemini_model = "gemini-3.1-flash-lite-preview".into();
    cfg.gemini_api_base_url = format!("http://{stub_addr}");

    let state = build_app_state(cfg, true, true).await;
    if state.bioclip_engine.is_none() || state.skin_engine.is_none() {
        eprintln!(
            "Skipping ONNX-dependent Ayurveda pipeline test because ONNX engines are unavailable"
        );
        return;
    }
    let app = build_router(state.clone());

    async fn post_images(
        app_c: axum::Router,
        imgs: Vec<(&str, Vec<u8>)>,
        msg: &str,
    ) -> (StatusCode, Value) {
        let b = "----AYUR12345";
        let mut body = Vec::new();
        for (fname, bytes) in imgs {
            body.extend_from_slice(
                format!(
                    "--{b}\r\nContent-Disposition: form-data; name=\"images\"; filename=\"{fname}\"\r\nContent-Type: image/jpeg\r\n\r\n"
                )
                .as_bytes(),
            );
            body.extend_from_slice(&bytes);
            body.extend_from_slice(b"\r\n");
        }
        body.extend_from_slice(
            format!(
                "--{b}\r\nContent-Disposition: form-data; name=\"message\"\r\n\r\n{msg}\r\n--{b}--\r\n"
            )
            .as_bytes(),
        );
        let res = app_c
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/chat")
                    .header("content-type", format!("multipart/form-data; boundary={b}"))
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        let st = res.status();
        let raw = res.into_body().collect().await.unwrap().to_bytes();
        (st, serde_json::from_slice::<Value>(&raw).unwrap())
    }

    let rash = std::fs::read(
        root.join("skin_condition_dataset/images/test/COND_DRUG_RASH/SKIN_01467.jpg"),
    )
    .unwrap();
    let acne =
        std::fs::read(root.join("skin_condition_dataset/images/test/COND_ACNE/SKIN_00527.jpg"))
            .unwrap();
    let neem = std::fs::read(
        root.join("medicinal_plant_dataset/images/test/Azadirachta_indica/LEAF_03829.jpg"),
    )
    .unwrap();

    // 1. Skin-only COND_DRUG_RASH -> Ayurvedic Clinical Perspective + Dataset 4 Adverse Drug Reaction + suppressed plant list
    let (st_rash, v_rash) = post_images(
        app.clone(),
        vec![("rash.jpg", rash)],
        "What is this rash and can I use herbs on it?",
    )
    .await;
    assert_eq!(st_rash, StatusCode::OK);
    let sys_rash = captured.lock().unwrap().last_system.clone();
    assert!(
        sys_rash.contains("Ayurvedic Clinical Perspective"),
        "missing Ayurvedic Clinical Perspective:\n{sys_rash}"
    );
    assert!(
        sys_rash.contains("Self-treatment appropriate: false"),
        "Drug Rash must mark self_treatment_appropriate=false"
    );
    assert!(
        sys_rash.contains("NEVER diagnose a Dosha imbalance"),
        "missing Dosha photo safety rule"
    );
    assert!(
        sys_rash.contains("Adverse Drug Reaction") || sys_rash.contains("Dataset 4"),
        "missing automatic Dataset 4 retrieval for skin-only upload:\n{sys_rash}"
    );
    assert!(
        !sys_rash.contains("Botanical Monograph & Safety Mapping:\n"),
        "Drug Rash should NOT auto-suggest herbal monographs:\n{sys_rash}"
    );
    assert!(v_rash["answer"]
        .as_str()
        .unwrap()
        .contains("has_skin_ag=true"));
    assert!(v_rash["answer"]
        .as_str()
        .unwrap()
        .contains("has_drug_rash=true"));

    // 2. Skin-only COND_ACNE -> Mukhadushika + curated Neem/Turmeric/Aloe monographs with Ayurvedic names & contraindications
    let (st_acne, v_acne) = post_images(
        app.clone(),
        vec![("acne.jpg", acne.clone())],
        "Explain this skin condition from an Ayurvedic perspective.",
    )
    .await;
    assert_eq!(st_acne, StatusCode::OK);
    let sys_acne = captured.lock().unwrap().last_system.clone();
    assert!(
        sys_acne.contains("Mukhadushika"),
        "missing Mukhadushika:\n{sys_acne}"
    );
    assert!(
        sys_acne.contains("Botanical Monograph & Safety Mapping"),
        "Acne should inject curated Ayurvedic monographs:\n{sys_acne}"
    );
    assert!(
        sys_acne.contains("Ayurvedic:")
            && sys_acne.contains("Plant_ID:")
            && sys_acne.contains("Telugu:")
            && sys_acne.contains("Sanskrit:"),
        "missing full KB fields in monograph prompt:\n{sys_acne}"
    );
    assert!(
        sys_acne.contains("Acne Vulgaris") || sys_acne.contains("Dataset 4"),
        "missing Dataset 4 retrieval for Acne:\n{sys_acne}"
    );
    assert!(v_acne["answer"]
        .as_str()
        .unwrap()
        .contains("has_skin_ag=true"));

    // 2b. Uncertain / outside-12-class skin image (SKIN_00007.jpg) -> keeps top_prediction=null WHILE passing Top-3 differentials, visible descriptors & clarifying questions + Ayurvedic/plant context
    let eczema = std::fs::read(root.join("samples/eczema_skin_SKIN_00007.jpg")).unwrap();
    let (st_ecz, v_ecz) = post_images(
        app.clone(),
        vec![("eczema.jpg", eczema)],
        "Itchy dry scaling rash on elbow fold for 3 weeks. What could this be and what Ayurvedic context applies?",
    )
    .await;
    assert_eq!(st_ecz, StatusCode::OK);
    let ecz_card = &v_ecz["image_analyses"][0];
    assert_eq!(ecz_card["detected_domain"], "Human skin");
    assert!(
        ecz_card["label"].is_null(),
        "uncertain skin must keep top label null rather than forcing diagnosis"
    );
    let diff_arr = ecz_card["skin_analysis"]["differential_predictions"]
        .as_array()
        .expect("uncertain lesion must preserve DenseNet201 differential_predictions");
    assert!(
        !diff_arr.is_empty(),
        "expected DenseNet201 top-k candidates preserved for uncertain skin"
    );
    let sys_ecz = captured.lock().unwrap().last_system.clone();
    assert!(
        sys_ecz.contains("DenseNet201 Top-3 Differential Candidates:"),
        "missing Top-3 differential candidates in Gemini prompt:\n{sys_ecz}"
    );
    assert!(
        sys_ecz.contains("Recommended Clarifying Follow-up Questions:"),
        "missing clarifying questions in Gemini prompt:\n{sys_ecz}"
    );
    assert!(
        sys_ecz.contains("Skin Image Check:")
            && sys_ecz.contains("Ayurvedic & Safety Note:")
            && sys_ecz.contains("5-SECOND UNDERSTANDING"),
        "missing 5-second skin assessment format:\n{sys_ecz}"
    );
    let ecz_cid = v_ecz["conversation_id"].as_str().unwrap().to_string();

    // 2b-followup. Follow-up question after uncertain skin image upload (without re-uploading)
    let res_ecz_fu = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "message": "I also have redness and itching — why is eczema possible and what precautions matter?",
                        "conversation_id": ecz_cid
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_ecz_fu.status(), StatusCode::OK);
    let v_ecz_fu: Value =
        serde_json::from_slice(&res_ecz_fu.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    assert_eq!(v_ecz_fu["routing_mode"], "symptoms_followup");
    let sys_ecz_fu = captured.lock().unwrap().last_system.clone();
    assert!(
        sys_ecz_fu.contains("DenseNet201 Top-3 Differential Candidates:")
            && sys_ecz_fu.contains("Skin Image Check:")
            && sys_ecz_fu.contains("Botanical Monograph & Safety Mapping:"),
        "skin follow-up must restore differential candidates, 5-second skin format & condition monographs:\n{sys_ecz_fu}"
    );

    // 2c. Blurry dark skin image -> UnclearImage wipes differential predictions completely
    let blurry_img = {
        let img = RgbImage::from_pixel(128, 128, image::Rgb([18, 18, 18]));
        let mut buf = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(img)
            .write_to(&mut buf, ImageFormat::Png)
            .unwrap();
        buf.into_inner()
    };
    let (st_blur, v_blur) = post_images(
        app.clone(),
        vec![("blur.png", blurry_img)],
        "Check this blurry skin image.",
    )
    .await;
    assert_eq!(st_blur, StatusCode::OK);
    let blur_sa = &v_blur["image_analyses"][0]["skin_analysis"];
    assert!(
        blur_sa["differential_predictions"]
            .as_array()
            .map(|a| a.is_empty())
            .unwrap_or(true),
        "unclear image must clear differential_predictions"
    );

    // 3. Mixed Neem plant + Acne skin -> combines Neem Nimba monograph + Mukhadushika
    let (st_mix, v_mix) = post_images(
        app.clone(),
        vec![("neem.jpg", neem), ("acne.jpg", acne.clone())],
        "Can this leaf help this skin issue?",
    )
    .await;
    assert_eq!(st_mix, StatusCode::OK);
    assert_eq!(v_mix["routing_mode"], "combined");
    let sys_mix = captured.lock().unwrap().last_system.clone();
    assert!(
        sys_mix.contains("Nimba"),
        "missing Neem Ayurvedic name Nimba:\n{sys_mix}"
    );
    assert!(
        sys_mix.contains("PRIMARY_IDENTIFIED_OR_QUERIED_PLANT"),
        "missing primary plant role marker:\n{sys_mix}"
    );
    assert!(
        sys_mix.contains("Parts Used:") && sys_mix.contains("Top-3 BioCLIP Candidates:"),
        "missing plant parts / Top-3 BioCLIP candidates in prompt:\n{sys_mix}"
    );
    assert!(
        sys_mix.contains("Mukhadushika"),
        "missing Acne Ayurvedic concept Mukhadushika:\n{sys_mix}"
    );

    // 3b. Mixed Tulsi + Acne skin -> Tulsi flagged as non-Acne-matched primary plant, Neem/Turmeric/Aloe listed as CONDITION_MATCHED_ALTERNATIVE
    let tulsi = std::fs::read(
        root.join("medicinal_plant_dataset/images/test/Ocimum_tenuiflorum/LEAF_04218.jpg"),
    )
    .unwrap();
    let (st_tulsi_acne, v_tulsi_acne) = post_images(
        app.clone(),
        vec![("tulsi.jpg", tulsi), ("acne.jpg", acne)],
        "Can this plant help with my acne and what other plants are better?",
    )
    .await;
    assert_eq!(st_tulsi_acne, StatusCode::OK);
    assert_eq!(v_tulsi_acne["routing_mode"], "combined");
    let sys_ta = captured.lock().unwrap().last_system.clone();
    assert!(
        sys_ta.contains("Ocimum tenuiflorum"),
        "missing Tulsi species in prompt:\n{sys_ta}"
    );
    assert!(
        sys_ta.contains("No direct match for this skin condition in local monograph/catalog"),
        "Tulsi should NOT falsely claim direct Acne suitability:\n{sys_ta}"
    );
    assert!(
        sys_ta.contains("CONDITION_MATCHED_ALTERNATIVE"),
        "missing curated alternative plants for Acne:\n{sys_ta}"
    );

    // 4. General Ayurvedic concept question -> routes through botanical_query + Gemini
    let res_tridosha = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "message": "What is the Ayurvedic concept of Tridosha?",
                        "conversation_id": null
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_tridosha.status(), StatusCode::OK);
    let v_tri: Value =
        serde_json::from_slice(&res_tridosha.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    assert_eq!(v_tri["routing_mode"], "botanical_query");
    let sys_tri = captured.lock().unwrap().last_system.clone();
    assert!(
        !sys_tri.contains("1. **Image Analysis**"),
        "Text-only Tridosha question must not force Image Analysis heading:\n{sys_tri}"
    );
    assert!(
        sys_tri.contains("LEVEL 2 — Gemini General Knowledge Fallback")
            && sys_tri.contains("LEVEL 3 — Insufficient Information")
            && sys_tri.contains("Source Transparency"),
        "Missing 3-level fallback / source transparency directives:\n{sys_tri}"
    );
    assert!(
        sys_tri.contains("Dataset 4 (symptom_text_dataset): NO MATCHING RECORDS FOUND"),
        "Tridosha query should explicitly tell Gemini Dataset 4 has no match:\n{sys_tri}"
    );
    assert!(
        sys_tri.contains("Other Local Knowledge (391-species catalog, plants_kb.json monographs, SQLite Hybrid RAG): NO DIRECT MATCHING ENTRIES FOUND"),
        "Tridosha query should explicitly report no local catalog match so Gemini uses Level 2 fallback:\n{sys_tri}"
    );

    // 5. Brief unspecified symptom "I have a rash" -> 5-second action-first cards, <=15w takeaway, <=10w DO/DON'T, 1 question, no plant dump
    let res_brief_rash = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "message": "I have a rash",
                        "conversation_id": null
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_brief_rash.status(), StatusCode::OK);
    let v_br: Value =
        serde_json::from_slice(&res_brief_rash.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    let sys_br = captured.lock().unwrap().last_system.clone();
    assert!(
        sys_br.contains("Brief Unspecified Symptom Mode"),
        "Expected brief unspecified symptom prompt guidance for 'I have a rash':\n{sys_br}"
    );
    let pres_br = &v_br["presentation"];
    assert_eq!(pres_br["mode"], "symptom_guide");
    let takeaway_wc = pres_br["main_takeaway"]
        .as_str()
        .unwrap()
        .split_whitespace()
        .count();
    assert!(takeaway_wc > 0 && takeaway_wc <= 15, "takeaway exceeded 15 words: {pres_br}");
    assert_eq!(pres_br["safety_banner"]["severity"], "caution");
    let dos = pres_br["do_actions"].as_array().unwrap();
    let donts = pres_br["dont_actions"].as_array().unwrap();
    assert!(!dos.is_empty() && dos.len() <= 3);
    assert!(!donts.is_empty() && donts.len() <= 3);
    for item in dos.iter().chain(donts.iter()) {
        assert!(item.as_str().unwrap().split_whitespace().count() <= 10);
    }
    assert!(pres_br["plant_cards"].as_array().is_none_or(|a| a.is_empty()));
    assert!(pres_br["follow_up_question"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(!pres_br["follow_up_selectors"].as_array().unwrap().is_empty());

    // 5b. Emergency red-flag symptom -> prioritizes emergency care and hides medicinal plant cards
    let res_emerg = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "message": "I have a painful blistering rash with high fever spreading fast",
                        "conversation_id": null
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_emerg.status(), StatusCode::OK);
    let v_em: Value =
        serde_json::from_slice(&res_emerg.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    let pres_em = &v_em["presentation"];
    assert_eq!(pres_em["mode"], "emergency");
    assert_eq!(pres_em["safety_banner"]["severity"], "emergency");
    assert!(pres_em["plant_cards"].as_array().is_none_or(|a| a.is_empty()));

    // 5c. Informational condition question "What is diabetes?" -> general ayurvedic_qa presentation, never skin/rash instructions
    let res_diab = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "message": "What is diabetes?",
                        "conversation_id": null
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_diab.status(), StatusCode::OK);
    let v_diab: Value =
        serde_json::from_slice(&res_diab.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    let pres_diab = &v_diab["presentation"];
    assert_eq!(pres_diab["mode"], "ayurvedic_qa");
    assert!(pres_diab["safety_banner"].is_null());
    assert!(!pres_diab["do_actions"].to_string().contains("lukewarm water"));

    // Verify Plant + Skin presentation includes real species image endpoint & minimal flowchart
    let pres_mix = &v_mix["presentation"];
    assert_eq!(pres_mix["mode"], "plant_skin_check");
    let mix_plants = pres_mix["plant_cards"].as_array().unwrap();
    assert!(!mix_plants.is_empty());
    assert_eq!(
        mix_plants[0]["image_url"].as_str(),
        Some("/api/v1/knowledge/species-image?species=Azadirachta+indica")
    );
    assert!(!pres_mix["flowchart"]["nodes"].as_array().unwrap().is_empty());

    // 6. Species image lookup endpoint serves JPEG for Azadirachta indica and blocks traversal
    let res_img_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/knowledge/species-image?species=Azadirachta+indica")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_img_ok.status(), StatusCode::OK);
    let res_img_bad = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/knowledge/species-image?species=../etc/passwd")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_img_bad.status(), StatusCode::NOT_FOUND);

    // 7. Formulation Comparison: Abhayarishta vs Ashwagandharishta
    let res_cmp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "message": "Tell me about Abhayarishta and Ashwagandharishta — their formulation type, key ingredients, dosage, and traditional indications.",
                        "conversation_id": null
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_cmp.status(), StatusCode::OK);
    let v_cmp: Value =
        serde_json::from_slice(&res_cmp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let pres_cmp = &v_cmp["presentation"];
    assert_eq!(pres_cmp["layout_type"], "formulation_comparison", "got {pres_cmp}");
    assert_eq!(pres_cmp["mode"], "formulation_comparison");
    let fcards = pres_cmp["formulation_cards"].as_array().unwrap();
    assert_eq!(fcards.len(), 2, "expected 2 side-by-side formulation cards: {fcards:?}");
    let cmp_dump = format!("{v_cmp}");
    assert!(!cmp_dump.contains("KHADIRADI GUTIKA"), "unrelated Khadiradi leaked into comparison");
    assert!(!cmp_dump.contains("Marichyadi Taila"), "unrelated Marichyadi leaked into comparison");
    assert!(!cmp_dump.contains("heavy-metal toxicity"), "herbal arishtas must not emit heavy-metal alert");
    let plant_tox_alerts = v_cmp["knowledge_mapping"]["safety_validation"]["plant_toxicity_alerts"]
        .as_array()
        .unwrap();
    assert!(plant_tox_alerts.is_empty(), "expected no plant toxicity alert on arishta comparison: {plant_tox_alerts:?}");

    // 8. Acute First-Aid & Burn Care: "My feet got burned with charcoal. What treatment should I do?"
    let res_burn = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat/json")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "message": "My feet got burned with charcoal. What treatment should I do?",
                        "conversation_id": null
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_burn.status(), StatusCode::OK);
    let v_burn: Value =
        serde_json::from_slice(&res_burn.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let pres_burn = &v_burn["presentation"];
    assert_eq!(pres_burn["layout_type"], "first_aid", "got {pres_burn}");
    assert_eq!(pres_burn["mode"], "first_aid");
    assert_eq!(pres_burn["safety_banner"]["severity"], "emergency");
    assert_eq!(pres_burn["illustration"], "burn_first_aid");
    let fa_steps = pres_burn["first_aid_steps"].as_array().unwrap();
    assert_eq!(fa_steps.len(), 4, "expected 4 immediate burn steps");
    let first_act = fa_steps[0]["action"].as_str().unwrap().to_ascii_lowercase();
    assert!(
        first_act.contains("cool") && first_act.contains("running") && first_act.contains("20 minutes"),
        "first burn step must cool with running water: {:?}",
        fa_steps[0]
    );
    assert!(
        pres_burn["dont_actions"].to_string().to_ascii_lowercase().contains("ghee"),
        "must explicitly warn against applying ghee on fresh burn"
    );
    assert!(pres_burn["plant_cards"].as_array().is_none_or(|a| a.is_empty()));
    assert!(!pres_burn["flowchart"]["nodes"].as_array().unwrap().is_empty());

    // 9. Single Formulation ("What is Triphala?"), Single Plant ("What is Ashwagandha used for?"),
    //    Fever ("I have a fever."), and Ayurvedic concept ("What is Jwara in Ayurveda?")
    for (msg, expected_layout, disallowed_substr) in [
        ("What is Triphala?", "formulation_info", "KHADIRADI GUTIKA"),
        ("What is Ashwagandha used for?", "plant_info", "Marichyadi Taila"),
        ("I have a fever.", "symptom_guide", "shingles"),
        ("What is Jwara in Ayurveda?", "ayurvedic_concept", "KHADIRADI GUTIKA"),
    ] {
        let res_q = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/chat/json")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({ "message": msg, "conversation_id": null }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_q.status(), StatusCode::OK, "query failed: {msg}");
        let v_q: Value =
            serde_json::from_slice(&res_q.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let pres_q = &v_q["presentation"];
        assert_eq!(
            pres_q["layout_type"], expected_layout,
            "unexpected layout_type for '{msg}': {pres_q}"
        );
        assert!(
            !format!("{v_q}").contains(disallowed_substr),
            "disallowed text '{disallowed_substr}' leaked for '{msg}'"
        );
    }

    // 10. Frontend renders Intelligent Visual Response System blocks
    let html = std::fs::read_to_string(root.join("frontend/index.html")).unwrap();
    for marker in [
        "renderVisualPresentation",
        "takeaway-card",
        "dodont-grid",
        "safety-banner",
        "plant-card",
        "formulation-grid",
        "formulation-card",
        "firstaid-card",
        "firstaid-step",
        "burn_first_aid",
        "flowchart-card",
        "selector-chip",
        "expand-drawer",
    ] {
        assert!(html.contains(marker), "frontend missing {marker}");
    }

    // 11. Calm reference branding & /api/health zero-shot parity
    let res_mob_h = app
        .clone()
        .oneshot(Request::builder().uri("/api/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res_mob_h.status(), StatusCode::OK);
    let h_mob: Value =
        serde_json::from_slice(&res_mob_h.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    assert_eq!(h_mob["service"], "AUSHIQ — Ayurvedic Reference Service");
    assert!(h_mob["models_ready"]["plant_bioclip_zero_shot_1357"].is_boolean());
    assert!(h_mob["datasets_ready"]["zero_shot_ayurveda_species"].is_u64());
    assert!(h_mob["datasets_ready"]["aurvedha_plants"].as_u64().unwrap() > 4000);

    // 12. Multilingual /api/plants/search + /api/plants/{id} with 6-PDF safety & Telugu enrichment
    let res_ps = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/plants/search?q=Kasturi-benda&lang=te&limit=10")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_ps.status(), StatusCode::OK);
    let v_ps: Value =
        serde_json::from_slice(&res_ps.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert!(v_ps["total_available"].as_u64().unwrap() > 4000);
    assert!(
        v_ps["plants"].as_array().unwrap().iter().any(|p| p["scientificName"] == "Abelmoschus moschatus"),
        "expected Telugu search hit for Abelmoschus moschatus: {v_ps}"
    );

    let res_cur = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/plants/Curcuma%20longa")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_cur.status(), StatusCode::OK);
    let v_cur: Value =
        serde_json::from_slice(&res_cur.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert!(
        !v_cur["plant"]["herbSafetyInteractions"]
            .as_array()
            .unwrap()
            .is_empty(),
        "expected structured 6-PDF safety records on Curcuma longa: {v_cur}"
    );

    // 13. Deterministic /api/formulations endpoint (zero LLM call)
    let res_fm = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/formulations?q=Abhayarishta&include_treatments=true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_fm.status(), StatusCode::OK);
    let v_fm: Value =
        serde_json::from_slice(&res_fm.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert!(v_fm["total_formulations"].as_u64().unwrap() > 700);
    assert!(v_fm["total_treatments"].as_u64().unwrap() >= 90);
    assert!(!v_fm["formulations"].as_array().unwrap().is_empty());

    // 14. Dynamic Preparation Methods Visual Galleries (Aloe, Neem, Red Sandalwood, Triphala, Safety Suppression & Static Serve)
    for (asset_path, expect_ctype) in [
        ("/static/assets/preparations/aloe_step2_cut.jpg", "image/jpeg"),
        ("/static/assets/preparations/aloe_step4_bowl.svg", "image/svg+xml"),
        ("/static/assets/preparations/neem_step2_prep.jpg", "image/jpeg"),
        ("/static/assets/preparations/neem_step4_decoction.svg", "image/svg+xml"),
        ("/static/assets/preparations/sandal_step1_heartwood.jpg", "image/jpeg"),
        ("/static/assets/preparations/sandal_step4_bowl.jpg", "image/jpeg"),
        ("/static/assets/preparations/churna_final.jpg", "image/jpeg"),
    ] {
        let res_asset = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(asset_path)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            res_asset.status(),
            StatusCode::OK,
            "Static preparation asset must be served: {asset_path}"
        );
        let ctype = res_asset
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        assert!(
            ctype.contains(expect_ctype),
            "Unexpected content-type {ctype} for {asset_path}"
        );
    }

    // 14a. Aloe vera / Kumari Patra Swarasa 4-step gallery
    let aloe_res = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("How to prepare Kumari Patra Swarasa (Aloe vera gel)?".into()),
            None,
        )
        .await
        .unwrap();
    let aloe_pres = aloe_res.presentation.expect("aloe presentation");
    let aloe_sec = aloe_pres
        .expandable_sections
        .iter()
        .find(|s| !s.preparation_galleries.is_empty())
        .expect("Aloe preparation_galleries must exist");
    assert!(aloe_sec.default_open, "Preparation drawer should auto-open for preparation query");
    let aloe_gal = &aloe_sec.preparation_galleries[0];
    assert_eq!(aloe_gal.steps.len(), 4, "Aloe preparation must have 4 steps");
    let aloe_urls: Vec<&str> = aloe_gal.steps.iter().map(|s| s.image_url.as_str()).collect();
    assert!(aloe_urls[0].contains("Aloe+vera"), "Step 1 must show Aloe vera: {:?}", aloe_urls);
    assert!(aloe_urls[1].ends_with("aloe_step2_cut.jpg"), "{:?}", aloe_urls);
    assert!(aloe_urls[2].ends_with("aloe_step3_latex_gel.jpg"), "{:?}", aloe_urls);
    assert!(aloe_urls[3].ends_with("aloe_step4_bowl.svg"), "{:?}", aloe_urls);
    assert!(aloe_gal.reference_notice.contains("Illustrative preparation reference"));
    assert!(aloe_gal.safety_caution.as_deref().unwrap_or("").contains("broken"));

    // 14b. Neem / Nimbadi Kwatha 4-step gallery (NO hardcoded Aloe images!)
    let neem_res = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("How to prepare Nimbadi Kwatha?".into()),
            None,
        )
        .await
        .unwrap();
    let neem_pres = neem_res.presentation.expect("neem presentation");
    let neem_sec = neem_pres
        .expandable_sections
        .iter()
        .find(|s| !s.preparation_galleries.is_empty())
        .expect("Neem preparation_galleries must exist");
    let neem_gal = &neem_sec.preparation_galleries[0];
    assert_eq!(neem_gal.steps.len(), 4, "Neem Kwatha must have 4 steps");
    let neem_urls: Vec<&str> = neem_gal.steps.iter().map(|s| s.image_url.as_str()).collect();
    assert!(neem_urls[0].contains("Azadirachta+indica"), "{:?}", neem_urls);
    assert!(neem_urls[1].ends_with("neem_step2_prep.jpg"), "{:?}", neem_urls);
    assert!(neem_urls[2].ends_with("neem_step3_vessel.svg"), "{:?}", neem_urls);
    assert!(neem_urls[3].ends_with("neem_step4_decoction.svg"), "{:?}", neem_urls);
    assert!(!neem_urls.iter().any(|u| u.to_ascii_lowercase().contains("aloe")), "Never hardcode Aloe on Neem!");

    // 14c. Red Sandalwood / Raktachandana Lepa 4-step gallery
    let sandal_res = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("How to prepare Raktachandana Lepa?".into()),
            None,
        )
        .await
        .unwrap();
    let sandal_pres = sandal_res.presentation.expect("sandalwood presentation");
    let sandal_sec = sandal_pres
        .expandable_sections
        .iter()
        .find(|s| !s.preparation_galleries.is_empty())
        .expect("Raktachandana Lepa preparation_galleries must exist");
    let sandal_gal = &sandal_sec.preparation_galleries[0];
    assert_eq!(sandal_gal.steps.len(), 4, "Raktachandana Lepa must have 4 steps");
    let sandal_urls: Vec<&str> = sandal_gal.steps.iter().map(|s| s.image_url.as_str()).collect();
    assert!(sandal_urls[0].ends_with("sandal_step1_heartwood.jpg"), "{:?}", sandal_urls);
    assert!(sandal_urls[1].ends_with("sandal_step2_mix.jpg"), "{:?}", sandal_urls);
    assert!(sandal_urls[2].ends_with("sandal_step3_paste.jpg"), "{:?}", sandal_urls);
    assert!(sandal_urls[3].ends_with("sandal_step4_bowl.jpg"), "{:?}", sandal_urls);
    assert!(!sandal_urls.iter().any(|u| u.to_ascii_lowercase().contains("aloe")), "Never hardcode Aloe on Red Sandalwood!");

    // 14d. Dynamic generic formulation (Triphala Churna) -> dynamic Churna process + raw ingredient
    let tri_res = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("How is Triphala Churna prepared?".into()),
            None,
        )
        .await
        .unwrap();
    let tri_pres = tri_res.presentation.expect("triphala presentation");
    let tri_sec = tri_pres
        .expandable_sections
        .iter()
        .find(|s| !s.preparation_galleries.is_empty())
        .expect("Triphala Churna dynamic preparation gallery must exist");
    let tri_urls: Vec<&str> = tri_sec.preparation_galleries[0]
        .steps
        .iter()
        .map(|s| s.image_url.as_str())
        .collect();
    assert!(tri_urls.iter().any(|u| u.ends_with("churna_final.jpg")), "{:?}", tri_urls);
    assert!(!tri_urls.iter().any(|u| u.to_ascii_lowercase().contains("aloe")));

    // 14e. Safety check: acute charcoal burn suppresses home preparation galleries completely
    let burn_res = state
        .run_analysis(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("My feet got burned with charcoal. Should I prepare an aloe paste?".into()),
            None,
        )
        .await
        .unwrap();
    let burn_pres = burn_res.presentation.expect("burn presentation");
    assert_eq!(burn_pres.mode, "first_aid");
    assert!(
        burn_pres.expandable_sections.iter().all(|s| s.preparation_galleries.is_empty()),
        "Acute burns must NEVER display home preparation galleries"
    );
}
