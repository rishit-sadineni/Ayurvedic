use std::path::PathBuf;
use std::sync::Arc;

use dsh_rs::llm::CancelToken;
use dsh_rs::tools::{ToolExecutionResult, ToolRegistry, ToolRunContext};
use serde_json::json;
use skin_dsh::{
    register_skin_tools, skin_dynamic_tool_specs, SkinEngine, TOOL_SKIN_ANALYZE,
    TOOL_SKIN_CONDITIONS,
};

fn dataset_root() -> PathBuf {
    // crates/skin-dsh -> crates -> skin-dsh-rust -> skin_condition_dataset
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn onnx_dir() -> PathBuf {
    dataset_root().join("models").join("onnx")
}

fn run_ctx() -> ToolRunContext {
    ToolRunContext {
        ctx: cordis::Context::new(),
        signal: CancelToken::new(),
        agent_id: Some("test-skin-agent".into()),
        cwd: None,
    }
}

#[tokio::test]
async fn dsh_tool_registry_executes_skin_analyze_and_conditions() {
    let engine = Arc::new(SkinEngine::load(onnx_dir()).expect("load DenseNet201 ONNX"));
    let ctx = cordis::Context::new();
    let registry = ToolRegistry::new(ctx);
    register_skin_tools(&registry, Arc::clone(&engine));

    let names = registry.list();
    assert!(names.contains(&TOOL_SKIN_ANALYZE.to_string()));
    assert!(names.contains(&TOOL_SKIN_CONDITIONS.to_string()));
    assert_eq!(registry.schemas().len(), 2);
    assert_eq!(skin_dynamic_tool_specs(Arc::clone(&engine)).len(), 2);

    // 1. Supported conditions tool
    let res_conds = registry
        .execute(
            "call-conds".into(),
            TOOL_SKIN_CONDITIONS.into(),
            json!({}),
            run_ctx(),
        )
        .await;
    match res_conds {
        ToolExecutionResult::Success { value, .. } => {
            assert_eq!(value["num_classes"], 12);
            assert_eq!(value["model"], "densenet201");
        }
        other => panic!("expected success for conditions tool, got {other:?}"),
    }

    // 2. High-confidence held-out Acne sample (SKIN_00527.jpg)
    let acne_path = dataset_root()
        .join("images")
        .join("test")
        .join("COND_ACNE")
        .join("SKIN_00527.jpg");
    let res_acne = registry
        .execute(
            "call-acne".into(),
            TOOL_SKIN_ANALYZE.into(),
            json!({ "image_path": acne_path.to_string_lossy(), "top_k": 3 }),
            run_ctx(),
        )
        .await;
    match res_acne {
        ToolExecutionResult::Success { value, .. } => {
            assert_eq!(value["model"], "densenet201");
            assert_eq!(value["top_prediction"], "Acne");
            assert_eq!(value["clinical_group"], "Acne / Follicular");
            assert!(
                value["top_confidence"].as_f64().unwrap() > 0.90,
                "expected confidence > 0.90, got {}",
                value["top_confidence"]
            );
            assert_eq!(value["clarifying_symptom_questions"].as_array().unwrap().len(), 0);
        }
        other => panic!("expected success for acne image, got {other:?}"),
    }

    // 3. Low-confidence held-out sample triggers clarifying follow-up questions
    let low_path = dataset_root()
        .join("images")
        .join("test")
        .join("COND_VITILIGO")
        .join("SKIN_00642.jpg");
    let res_low = registry
        .execute(
            "call-low".into(),
            TOOL_SKIN_ANALYZE.into(),
            json!({ "image_path": low_path.to_string_lossy(), "top_k": 3 }),
            run_ctx(),
        )
        .await;
    match res_low {
        ToolExecutionResult::Success { value, .. } => {
            assert!(value["top_confidence"].as_f64().unwrap() < 0.55);
            assert_eq!(value["clarifying_symptom_questions"].as_array().unwrap().len(), 3);
        }
        other => panic!("expected success for low-conf image, got {other:?}"),
    }

    // 4. Error handling on nonexistent path
    let res_err = registry
        .execute(
            "call-err".into(),
            TOOL_SKIN_ANALYZE.into(),
            json!({ "image_path": "nonexistent_skin_photo.jpg" }),
            run_ctx(),
        )
        .await;
    assert!(res_err.is_error());
}
