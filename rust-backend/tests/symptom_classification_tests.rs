//! Comprehensive tests for Rishita's Symptom Classification & Symptom Knowledge Mapping workstream:
//! - Multilingual symptom catalog (EN / TE / HI) & dataset coverage
//! - Single & multiple symptom extraction, synonyms, transliterations, spelling variants, negation
//! - Ambiguous, unknown, empty & invalid input handling
//! - Original text preservation & explicit vs inferred separation
//! - Standardized ID lookup, condition mapping, Ayurvedic indication handoff mapping
//! - All 7 HTTP retrieval & classification endpoints + validation + provenance metadata
//! - SQLite schema creation, idempotent re-import (no duplicates), existing session preservation
//! - A1 / A2 / A4 multilingual pipeline integration & regression safety

use std::path::PathBuf;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use ayurvedic_rust_backend::agents::a1::run_a1;
use ayurvedic_rust_backend::agents::a2::run_a2;
use ayurvedic_rust_backend::agents::a4::run_a4;
use ayurvedic_rust_backend::config::AppConfig;
use ayurvedic_rust_backend::db::Database;
use ayurvedic_rust_backend::knowledge::KnowledgeBase;
use ayurvedic_rust_backend::symptoms::{classify_symptoms, SymptomCatalog};
use ayurvedic_rust_backend::{build_app_state, build_router};

fn project_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.parent().expect("parent").to_path_buf()
}

fn load_catalog() -> SymptomCatalog {
    SymptomCatalog::load_from_file(
        &project_root()
            .join("symptom_text_dataset")
            .join("multilingual_symptoms.json"),
    )
    .expect("load multilingual_symptoms.json")
}

#[test]
fn test_catalog_loaded_with_provenance_and_no_formulation_leak() {
    let cat = load_catalog();
    assert_eq!(cat.len(), 60);
    assert!(cat.total_term_count() > 500);
    assert!(cat.total_condition_mapping_count() > 100);
    assert!(cat.total_ayurvedic_indication_count() >= 55);

    for sym in &cat.symptoms {
        assert!(sym.symptom_id.starts_with("SYM_STD_"));
        assert!(!sym.canonical_name.is_empty());
        assert!(!sym.category.is_empty());
        assert!(!sym.description.is_empty());
        assert!(!sym.source.is_empty());
        assert!(!sym.verification_status.is_empty());
        // No unverified entry may falsely claim clinical verification.
        assert_ne!(sym.verification_status, "clinically_verified");
        assert!(!sym.languages.en.term.is_empty());
        assert!(!sym.languages.te.term.is_empty());
        assert!(!sym.languages.hi.term.is_empty());
        for ind in &sym.ayurvedic_indications {
            assert!(!ind.source.is_empty());
            assert_eq!(
                ind.verification_status,
                "traditional_reference_pending_bams_review"
            );
            assert_eq!(ind.association_type, "traditional_symptom_concept");
        }
    }
}

#[test]
fn test_single_and_multiple_english_symptoms_preserve_original() {
    let cat = load_catalog();

    let single_raw = "  I have   itching  on my forearm  ";
    let single = classify_symptoms(&cat, single_raw, None);
    assert_eq!(single.original_text, single_raw);
    assert_eq!(single.detected_language, "en");
    assert_eq!(single.explicit_symptoms.len(), 1);
    assert_eq!(single.explicit_symptoms[0].symptom_id, "SYM_STD_ITCHING");
    assert_eq!(
        single.explicit_symptoms[0].assertion_status,
        "explicitly_reported"
    );
    assert_eq!(
        single.explicit_symptoms[0].evidence_origin,
        "patient_reported_explicit"
    );
    assert!(single.overall_confidence >= 0.90);

    let multi = classify_symptoms(
        &cat,
        "I have fever, dry cough, headache, and itchy red skin rash for 3 days.",
        None,
    );
    let ids: Vec<&str> = multi
        .explicit_symptoms
        .iter()
        .map(|s| s.symptom_id.as_str())
        .collect();
    assert!(ids.contains(&"SYM_STD_FEVER"));
    assert!(ids.contains(&"SYM_STD_COUGH"));
    assert!(ids.contains(&"SYM_STD_HEADACHE"));
    assert!(ids.contains(&"SYM_STD_ITCHING"));
    assert!(ids.contains(&"SYM_STD_SKIN_RASH"));
    assert!(!multi.inferred_associations.is_empty());
    assert!(multi
        .inferred_associations
        .iter()
        .any(|a| a.association_type == "traditional_ayurvedic_concept"));
    assert!(multi
        .inferred_associations
        .iter()
        .any(|a| a.association_type == "related_condition"));
}

#[test]
fn test_telugu_hindi_and_english_map_to_same_symptom_ids() {
    let cat = load_catalog();

    // Itching across EN / TE / HI / transliterations
    let itching_inputs = [
        ("itching on arm", "en"),
        ("నాకు చర్మంపై దురద ఉంది", "te"),
        ("मुझे शरीर में खुजली हो रही है", "hi"),
        ("naaku durada undi", "en"),
        ("mujhe khujli aur kharish hai", "en"),
    ];
    for (text, expected_lang) in itching_inputs {
        let res = classify_symptoms(&cat, text, None);
        assert_eq!(
            res.detected_language, expected_lang,
            "unexpected lang for '{text}'"
        );
        assert!(
            res.explicit_symptoms
                .iter()
                .any(|s| s.symptom_id == "SYM_STD_ITCHING"),
            "failed to match SYM_STD_ITCHING for '{text}'"
        );
    }

    // Multi-symptom Telugu
    let te_multi = classify_symptoms(&cat, "నాకు జ్వరం, దగ్గు మరియు తలనొప్పి ఉంది", None);
    let te_ids: Vec<&str> = te_multi
        .explicit_symptoms
        .iter()
        .map(|s| s.symptom_id.as_str())
        .collect();
    assert!(te_ids.contains(&"SYM_STD_FEVER"));
    assert!(te_ids.contains(&"SYM_STD_COUGH"));
    assert!(te_ids.contains(&"SYM_STD_HEADACHE"));

    // Multi-symptom Hindi
    let hi_multi = classify_symptoms(&cat, "मुझे बुखार, खांसी और सिरदर्द है", None);
    let hi_ids: Vec<&str> = hi_multi
        .explicit_symptoms
        .iter()
        .map(|s| s.symptom_id.as_str())
        .collect();
    assert!(hi_ids.contains(&"SYM_STD_FEVER"));
    assert!(hi_ids.contains(&"SYM_STD_COUGH"));
    assert!(hi_ids.contains(&"SYM_STD_HEADACHE"));

    // Transliterations (Tenglish / Hinglish)
    let tenglish = classify_symptoms(&cat, "jwaram, daggu, talanoppi undi", None);
    let t_ids: Vec<&str> = tenglish
        .explicit_symptoms
        .iter()
        .map(|s| s.symptom_id.as_str())
        .collect();
    assert!(t_ids.contains(&"SYM_STD_FEVER"));
    assert!(t_ids.contains(&"SYM_STD_COUGH"));
    assert!(t_ids.contains(&"SYM_STD_HEADACHE"));

    let hinglish = classify_symptoms(&cat, "mujhe bukhar, khansi aur sirdard hai", None);
    let h_ids: Vec<&str> = hinglish
        .explicit_symptoms
        .iter()
        .map(|s| s.symptom_id.as_str())
        .collect();
    assert!(h_ids.contains(&"SYM_STD_FEVER"));
    assert!(h_ids.contains(&"SYM_STD_COUGH"));
    assert!(h_ids.contains(&"SYM_STD_HEADACHE"));
}

#[test]
fn test_synonyms_spelling_variants_and_fuzzy_matching() {
    let cat = load_catalog();

    // Synonyms
    let syn_res = classify_symptoms(&cat, "I have pruritus, pyrexia, emesis, and dyspnoea", None);
    let syn_ids: Vec<&str> = syn_res
        .explicit_symptoms
        .iter()
        .map(|s| s.symptom_id.as_str())
        .collect();
    assert!(syn_ids.contains(&"SYM_STD_ITCHING"));
    assert!(syn_ids.contains(&"SYM_STD_FEVER"));
    assert!(syn_ids.contains(&"SYM_STD_VOMITING"));
    assert!(syn_ids.contains(&"SYM_STD_SHORTNESS_OF_BREATH"));

    // Misspelled variants
    let typo_res = classify_symptoms(&cat, "feaver, itiching, headach, nausia, diarhea", None);
    let typo_ids: Vec<&str> = typo_res
        .explicit_symptoms
        .iter()
        .map(|s| s.symptom_id.as_str())
        .collect();
    assert!(typo_ids.contains(&"SYM_STD_FEVER"));
    assert!(typo_ids.contains(&"SYM_STD_ITCHING"));
    assert!(typo_ids.contains(&"SYM_STD_HEADACHE"));
    assert!(typo_ids.contains(&"SYM_STD_NAUSEA"));
    assert!(typo_ids.contains(&"SYM_STD_DIARRHEA"));

    // Fuzzy typo recovery (not in explicit spelling_variants list)
    let fuzzy = classify_symptoms(&cat, "I have a bad coughh and dizines", None);
    let f_ids: Vec<&str> = fuzzy
        .explicit_symptoms
        .iter()
        .map(|s| s.symptom_id.as_str())
        .collect();
    assert!(f_ids.contains(&"SYM_STD_COUGH"));
    assert!(f_ids.contains(&"SYM_STD_DIZZINESS"));
}

#[test]
fn test_negation_unknown_ambiguous_and_empty_inputs() {
    let cat = load_catalog();

    // Negation handling EN / TE / HI
    let neg_en = classify_symptoms(&cat, "I have itching but no fever and without cough", None);
    assert!(neg_en
        .explicit_symptoms
        .iter()
        .any(|s| s.symptom_id == "SYM_STD_ITCHING"));
    assert!(neg_en
        .negated_symptoms
        .iter()
        .any(|s| s.symptom_id == "SYM_STD_FEVER"));
    assert!(neg_en
        .negated_symptoms
        .iter()
        .any(|s| s.symptom_id == "SYM_STD_COUGH"));

    let neg_te = classify_symptoms(&cat, "జ్వరం లేదు కానీ దురద ఉంది", None);
    assert!(neg_te
        .negated_symptoms
        .iter()
        .any(|s| s.symptom_id == "SYM_STD_FEVER"));
    assert!(neg_te
        .explicit_symptoms
        .iter()
        .any(|s| s.symptom_id == "SYM_STD_ITCHING"));

    let neg_hi = classify_symptoms(&cat, "बुखार नहीं है लेकिन खांसी है", None);
    assert!(neg_hi
        .negated_symptoms
        .iter()
        .any(|s| s.symptom_id == "SYM_STD_FEVER"));
    assert!(neg_hi
        .explicit_symptoms
        .iter()
        .any(|s| s.symptom_id == "SYM_STD_COUGH"));

    // Unknown / unsupported symptoms
    let unknown = classify_symptoms(&cat, "xyzzyplugh flooblesnarf feeling strange", None);
    assert!(unknown.explicit_symptoms.is_empty());
    assert!(unknown
        .uncertainty_flags
        .contains(&"NO_STANDARDIZED_SYMPTOM_MATCH".to_string()));
    assert!(unknown.needs_clarification);
    assert!(!unknown.unrecognized_terms.is_empty());

    // Ambiguous generic term
    let ambig = classify_symptoms(&cat, "pain and allergy problem", None);
    assert!(!ambig.ambiguous_symptoms.is_empty());
    assert!(ambig
        .uncertainty_flags
        .contains(&"AMBIGUOUS_SYMPTOM_TERM".to_string()));
    assert!(ambig.needs_clarification);
    assert!(!ambig.clarification_prompts.is_empty());

    // Empty / whitespace / punctuation-only
    for empty in ["", "   \t\n  ", "!!! ???"] {
        let res = classify_symptoms(&cat, empty, None);
        assert_eq!(res.original_text, empty);
        assert!(res.explicit_symptoms.is_empty());
        assert_eq!(res.overall_confidence, 0.0);
        assert!(res
            .uncertainty_flags
            .contains(&"EMPTY_OR_INVALID_INPUT".to_string()));
        assert!(res.needs_clarification);
    }
}

#[tokio::test]
async fn test_sqlite_symptom_schema_idempotent_sync_and_session_preservation() {
    let db = Database::connect_in_memory().await.unwrap();
    let cat = load_catalog();

    // Create existing conversation data first and verify it stays intact across syncs.
    let cid = db.ensure_session(Some("conv_existing")).await.unwrap();
    db.append_turn(&cid, "user", "hello").await.unwrap();

    // First sync
    let n1 = db.sync_symptom_catalog(&cat).await.unwrap();
    assert_eq!(n1, 60);
    let stats1 = db.db_symptom_stats().await.unwrap();

    // Second sync must be idempotent (zero duplicate rows).
    let n2 = db.sync_symptom_catalog(&cat).await.unwrap();
    assert_eq!(n2, 60);
    let stats2 = db.db_symptom_stats().await.unwrap();
    assert_eq!(stats1, stats2);
    assert_eq!(stats2["symptoms"], 60);
    assert!(stats2["symptom_terms"].as_i64().unwrap() > 500);
    assert!(stats2["condition_mappings"].as_i64().unwrap() > 100);
    assert!(stats2["ayurvedic_indications"].as_i64().unwrap() >= 55);

    // Verify lookup by ID from SQLite
    let fetched = db
        .db_get_symptom_by_id("SYM_STD_ITCHING")
        .await
        .unwrap()
        .expect("SYM_STD_ITCHING in sqlite");
    assert_eq!(fetched.languages.en.term, "itching");
    assert_eq!(fetched.languages.te.term, "దురద");
    assert_eq!(fetched.languages.hi.term, "खुजली");
    assert!(!fetched.related_conditions.is_empty());
    assert!(!fetched.ayurvedic_indications.is_empty());

    // Existing conversation preserved
    let msgs = db.get_messages(&cid).await.unwrap();
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0].content, "hello");
}

#[tokio::test]
async fn test_symptom_apis_search_lookup_mappings_classification_and_validation() {
    let mut cfg = AppConfig::from_root(project_root());
    let tmp = tempfile::tempdir().unwrap();
    cfg.logs_dir = tmp.path().join("logs");
    cfg.artifacts_dir = tmp.path().join("artifacts");

    let state = build_app_state(cfg, true, false).await;
    let app = build_router(state);

    // 1. Health reports multilingual_symptoms count
    let health = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health.status(), StatusCode::OK);
    let hv: Value =
        serde_json::from_slice(&health.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(hv["datasets_ready"]["multilingual_symptoms"], 60);

    // 2. List symptoms with category filter & sqlite_stats
    let list_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/symptoms?category=Dermatology&limit=20")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_res.status(), StatusCode::OK);
    let lv: Value =
        serde_json::from_slice(&list_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert!(lv["count"].as_u64().unwrap() >= 10);
    assert_eq!(lv["sqlite_stats"]["symptoms"], 60);

    // 3. Search by English, Telugu, and Hindi
    let search_en = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/symptoms/search?q=itching&lang=en")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(search_en.status(), StatusCode::OK);
    let ev: Value =
        serde_json::from_slice(&search_en.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(ev["results"][0]["symptom_id"], "SYM_STD_ITCHING");
    assert!(ev["results"][0]["source"]
        .as_str()
        .unwrap()
        .contains("metadata.csv"));
    assert!(ev["results"][0]["verification_status"]
        .as_str()
        .unwrap()
        .contains("pending"));

    let search_te = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/symptoms/search?q=%E0%B0%A6%E0%B1%81%E0%B0%B0%E0%B0%A6&lang=te")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(search_te.status(), StatusCode::OK);
    let tv: Value =
        serde_json::from_slice(&search_te.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(tv["results"][0]["symptom_id"], "SYM_STD_ITCHING");

    let search_hi = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/symptoms/search?q=%E0%A4%96%E0%A5%81%E0%A4%9C%E0%A4%B2%E0%A5%80&lang=hi")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(search_hi.status(), StatusCode::OK);
    let hiv: Value =
        serde_json::from_slice(&search_hi.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(hiv["results"][0]["symptom_id"], "SYM_STD_ITCHING");

    // 4. Standardized ID lookup
    let get_id = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/symptoms/SYM_STD_FEVER")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(get_id.status(), StatusCode::OK);
    let idv: Value =
        serde_json::from_slice(&get_id.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(idv["symptom"]["symptom_id"], "SYM_STD_FEVER");
    assert_eq!(idv["symptom"]["languages"]["te"]["term"], "జ్వరం");
    assert_eq!(idv["symptom"]["languages"]["hi"]["term"], "बुखार");

    // 5. Translations endpoint
    let tr_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/symptoms/SYM_STD_FEVER/translations")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tr_res.status(), StatusCode::OK);
    let trv: Value =
        serde_json::from_slice(&tr_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(trv["translations"]["en"]["term"], "fever");
    assert!(!trv["translations"]["te"]["transliterations"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(!trv["translations"]["hi"]["transliterations"]
        .as_array()
        .unwrap()
        .is_empty());

    // 6. Conditions endpoint (catalog + 1,700-record dataset triage matches)
    let cond_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/symptoms/SYM_STD_CHEST_PAIN/conditions")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cond_res.status(), StatusCode::OK);
    let cv: Value =
        serde_json::from_slice(&cond_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert!(!cv["related_conditions"].as_array().unwrap().is_empty());
    assert!(!cv["dataset_triage_matches"].as_array().unwrap().is_empty());

    // 7. Ayurvedic indications handoff endpoint (strict scope boundary: NO formulations/dosages)
    let ayur_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/symptoms/SYM_STD_ITCHING/ayurvedic-indications")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ayur_res.status(), StatusCode::OK);
    let av: Value =
        serde_json::from_slice(&ayur_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(av["ayurvedic_indications"][0]["iast_term"], "Kandu");
    assert!(av["handoff_note"].as_str().unwrap().contains("Pranithi"));
    assert!(av.get("dosage").is_none());
    assert!(av.get("formulations").is_none());

    // 8. POST /api/v1/symptoms/classify
    let cls_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/symptoms/classify")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"text":"నాకు జ్వరం మరియు దురద ఉంది","include_conditions":true,"include_ayurvedic_indications":true}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cls_res.status(), StatusCode::OK);
    let clsv: Value =
        serde_json::from_slice(&cls_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(clsv["detected_language"], "te");
    assert_eq!(clsv["explicit_symptoms"].as_array().unwrap().len(), 2);
    assert!(!clsv["ayurvedic_indications"].as_array().unwrap().is_empty());
    assert!(!clsv["dataset_retrieval"]["matched_records"]
        .as_array()
        .unwrap()
        .is_empty());

    // 9. Validation errors: 400 & 404
    let bad_lang = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/symptoms/search?q=fever&lang=fr")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_lang.status(), StatusCode::BAD_REQUEST);

    let empty_q = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/symptoms/search?q=")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(empty_q.status(), StatusCode::BAD_REQUEST);

    let bad_id = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/symptoms/INVALID-ID!!")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_id.status(), StatusCode::BAD_REQUEST);

    let not_found = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/symptoms/SYM_STD_DOES_NOT_EXIST")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(not_found.status(), StatusCode::NOT_FOUND);

    let empty_cls = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/symptoms/classify")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"text":"   "}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(empty_cls.status(), StatusCode::BAD_REQUEST);
}

#[test]
fn test_a1_a2_a4_multilingual_integration_and_regression() {
    let cfg = AppConfig::from_root(project_root());
    let kb = KnowledgeBase::load(&cfg);
    assert_eq!(kb.symptom_catalog.len(), 60);

    // Telugu symptom text routes through A1 -> A2 -> A4 and retrieves English dataset records!
    let te_raw = "నాకు జ్వరం మరియు దద్దుర్లు దురద ఉన్నాయి";
    let a1_te = run_a1(None, None, None, None, None, None, Some(te_raw), None);
    assert!(a1_te.valid);
    assert_eq!(a1_te.routing_mode, "symptoms_only");
    assert_eq!(a1_te.detected_language.as_deref(), Some("te"));

    let b_te = run_a2(&a1_te, None, None, false, None).unwrap();
    let derived_te = &b_te.output.evidence_layers.derived_information;
    assert_eq!(derived_te.detected_language.as_deref(), Some("te"));
    assert!(derived_te
        .prepared_model_text
        .as_deref()
        .unwrap()
        .contains("జ్వరం"));

    let a4_te = run_a4(
        b_te.output.a4_payload.as_ref().unwrap(),
        None,
        None,
        None,
        &kb,
        None,
    )
    .unwrap();
    let cls_te = a4_te
        .structured_symptom_classification
        .as_ref()
        .expect("structured classification populated");
    assert_eq!(cls_te.detected_language, "te");
    assert!(cls_te
        .explicit_symptoms
        .iter()
        .any(|s| s.symptom_id == "SYM_STD_FEVER"));
    assert!(cls_te
        .explicit_symptoms
        .iter()
        .any(|s| s.symptom_id == "SYM_STD_ITCHING"));
    assert!(!a4_te
        .symptom_text_analysis
        .as_ref()
        .unwrap()
        .matched_records
        .is_empty());

    // Hindi symptom text routes cleanly through A1 -> A2 -> A4
    let hi_raw = "मुझे सीने में दर्द और सांस लेने में तकलीफ है";
    let a1_hi = run_a1(None, None, None, None, None, None, Some(hi_raw), None);
    assert!(a1_hi.valid);
    assert_eq!(a1_hi.routing_mode, "symptoms_only");
    assert_eq!(a1_hi.detected_language.as_deref(), Some("hi"));

    let b_hi = run_a2(&a1_hi, None, None, false, None).unwrap();
    let a4_hi = run_a4(
        b_hi.output.a4_payload.as_ref().unwrap(),
        None,
        None,
        None,
        &kb,
        None,
    )
    .unwrap();
    assert!(!a4_hi.red_flags.is_empty());
    assert!(a4_hi
        .urgency_levels
        .iter()
        .any(|u| u.eq_ignore_ascii_case("Urgent") || u.eq_ignore_ascii_case("Emergency")));
}
