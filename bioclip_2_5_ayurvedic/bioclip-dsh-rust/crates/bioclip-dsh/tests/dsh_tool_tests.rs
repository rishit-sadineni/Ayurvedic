use std::path::PathBuf;
use std::sync::Arc;

use bioclip_dsh::tokenizer::ClipTokenizer;
use bioclip_dsh::{
    register_bioclip_tools, BioClipEngine, TOOL_CLASSIFY_AYURVEDIC, TOOL_CLASSIFY_ZEROSHOT,
    TOOL_COMPARE_IMAGES,
};
use dsh_rs::llm::CancelToken;
use dsh_rs::tools::{ToolExecutionResult, ToolRegistry, ToolRunContext};
use serde_json::json;

fn repo_root() -> PathBuf {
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
    repo_root().join("models").join("onnx")
}

fn sample_neem_image() -> PathBuf {
    let dir = repo_root()
        .join("ayurvedic_repo")
        .join("images")
        .join("test")
        .join("Azadirachta_indica");
    std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|x| x.path()))
        .find(|p| p.extension().and_then(|s| s.to_str()) == Some("jpg"))
        .expect("sample neem jpg in ayurvedic_repo/images/test/Azadirachta_indica")
}

fn run_ctx() -> ToolRunContext {
    ToolRunContext {
        ctx: cordis::Context::new(),
        signal: CancelToken::new(),
        agent_id: Some("test-agent".into()),
        cwd: None,
    }
}

#[test]
fn tokenizer_matches_openclip_ids() {
    let dir = onnx_dir();
    let tok = ClipTokenizer::from_files(&dir.join("vocab.json"), &dir.join("merges.txt")).unwrap();
    let ids = tok.encode("a botanical photo of Azadirachta indica");
    assert_eq!(ids[0], 49406);
    assert_eq!(ids[1], 320); // "a"
    assert_eq!(ids[2], 21026); // "botanical"
    assert_eq!(ids[3], 1125); // "photo"
    assert_eq!(ids[4], 539); // "of"
    assert_eq!(ids[5], 854);
    assert_eq!(ids[6], 2486);
    assert_eq!(ids[7], 6876);
    assert_eq!(ids[8], 1397);
    assert_eq!(ids[9], 7136);
    assert_eq!(ids[10], 320);
    assert_eq!(ids[11], 49407);
    assert_eq!(ids[12], 0);
}

#[tokio::test]
async fn dsh_tool_registry_executes_ayurvedic_zeroshot_and_compare() {
    let engine = Arc::new(BioClipEngine::load(onnx_dir()).expect("load BioCLIP ONNX"));
    let ctx = cordis::Context::new();
    let registry = ToolRegistry::new(ctx);
    register_bioclip_tools(&registry, engine);

    let names = registry.list();
    assert!(names.contains(&TOOL_CLASSIFY_AYURVEDIC.to_string()));
    assert!(names.contains(&TOOL_CLASSIFY_ZEROSHOT.to_string()));
    assert!(names.contains(&TOOL_COMPARE_IMAGES.to_string()));
    assert_eq!(registry.schemas().len(), 3);

    let neem = sample_neem_image();
    let neem_str = neem.to_string_lossy().into_owned();

    // 1. Fine-tuned 391-species Ayurvedic classification via DSH ToolRegistry
    let res_ayur = registry
        .execute(
            "call-1".into(),
            TOOL_CLASSIFY_AYURVEDIC.into(),
            json!({ "image_path": neem_str, "top_k": 5 }),
            run_ctx(),
        )
        .await;
    match res_ayur {
        ToolExecutionResult::Success { value, .. } => {
            assert_eq!(value["num_species"], 391);
            assert_eq!(value["predictions"][0]["class_label"], "Azadirachta_indica");
        }
        other => panic!("expected success, got {other:?}"),
    }

    // 2. Zero-shot classification via DSH ToolRegistry
    let res_zs = registry
        .execute(
            "call-2".into(),
            TOOL_CLASSIFY_ZEROSHOT.into(),
            json!({
                "image_path": neem_str,
                "labels": [
                    "Azadirachta indica (Neem)",
                    "Aloe vera",
                    "Curcuma longa (Turmeric)"
                ],
                "template": "a botanical photo of {label}",
                "top_k": 3
            }),
            run_ctx(),
        )
        .await;
    match res_zs {
        ToolExecutionResult::Success { value, .. } => {
            assert_eq!(value["predictions"][0]["label"], "Azadirachta indica (Neem)");
        }
        other => panic!("expected success, got {other:?}"),
    }

    // 3. Compare identical image via DSH ToolRegistry
    let res_cmp = registry
        .execute(
            "call-3".into(),
            TOOL_COMPARE_IMAGES.into(),
            json!({
                "image_a_path": neem_str,
                "image_b_path": neem_str
            }),
            run_ctx(),
        )
        .await;
    match res_cmp {
        ToolExecutionResult::Success { value, .. } => {
            let sim = value["cosine_similarity"].as_f64().unwrap();
            assert!(sim > 0.999, "expected >0.999, got {sim}");
        }
        other => panic!("expected success, got {other:?}"),
    }
}

#[tokio::test]
async fn dsh_dynamic_cdylib_plugin_loads_and_executes() {
    let dll_name = if cfg!(target_os = "windows") {
        "dsh_plugin_bioclip.dll"
    } else if cfg!(target_os = "macos") {
        "libdsh_plugin_bioclip.dylib"
    } else {
        "libdsh_plugin_bioclip.so"
    };
    let dll_path = repo_root()
        .join("bioclip-dsh-rust")
        .join("target")
        .join("release")
        .join(dll_name);
    assert!(dll_path.exists(), "missing built cdylib at {}", dll_path.display());

    std::env::set_var("BIOCLIP_ONNX_DIR", onnx_dir());
    let plugin = dsh_rs::bundle::dynamic::load_dynamic_plugin(&dll_path)
        .expect("load dsh_plugin_bioclip dynamic plugin");

    let ctx = cordis::Context::new();
    dsh_rs::bundle::install_base_default(&ctx).await.unwrap();
    ctx.plugin(plugin, None).join().await.unwrap();

    let tools = ctx
        .require::<dsh_rs::api::services::ToolsService>(dsh_rs::tools::TOOLS_SERVICE)
        .unwrap();
    let names = tools.list();
    assert!(names.contains(&TOOL_CLASSIFY_AYURVEDIC.to_string()));
    assert!(names.contains(&TOOL_CLASSIFY_ZEROSHOT.to_string()));
    assert!(names.contains(&TOOL_COMPARE_IMAGES.to_string()));

    let neem_str = sample_neem_image().to_string_lossy().into_owned();
    let res = tools
        .execute(
            "dyn-call-1".into(),
            TOOL_CLASSIFY_AYURVEDIC.into(),
            json!({ "image_path": neem_str, "top_k": 3 }),
            ToolRunContext {
                ctx: ctx.clone(),
                signal: CancelToken::new(),
                agent_id: Some("dyn-agent".into()),
                cwd: None,
            },
        )
        .await;
    match res {
        ToolExecutionResult::Success { value, .. } => {
            assert_eq!(value["predictions"][0]["class_label"], "Azadirachta_indica");
        }
        other => panic!("expected success from dynamic plugin, got {other:?}"),
    }
}
