//! CLI & DSH ToolRegistry test runner for DenseNet201 Skin Condition Classifier.

use std::path::PathBuf;
use std::sync::Arc;

use dsh_rs::llm::CancelToken;
use dsh_rs::tools::{ToolExecutionResult, ToolRegistry, ToolRunContext};
use serde_json::{json, Value};
use skin_dsh::{
    register_skin_tools, SkinEngine, TOOL_SKIN_ANALYZE, TOOL_SKIN_CONDITIONS,
};

fn default_model_dir() -> PathBuf {
    if let Ok(p) = std::env::var("SKIN_ONNX_DIR") {
        return PathBuf::from(p);
    }
    PathBuf::from("models/onnx")
}

fn build_run_ctx(ctx: cordis::Context) -> ToolRunContext {
    ToolRunContext {
        ctx,
        signal: CancelToken::new(),
        agent_id: Some("skin-cli".into()),
        cwd: std::env::current_dir()
            .ok()
            .map(|p| p.to_string_lossy().into_owned()),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "Usage:\n  skin-dsh list-tools [--model-dir <dir>]\n  skin-dsh conditions [--model-dir <dir>]\n  skin-dsh analyze <image_path> [--top-k 3] [--model-dir <dir>]\n  skin-dsh call <tool_name> <json_args> [--model-dir <dir>]"
        );
        std::process::exit(1);
    }

    let mut model_dir = default_model_dir();
    if let Some(pos) = args.iter().position(|a| a == "--model-dir") {
        if let Some(val) = args.get(pos + 1) {
            model_dir = PathBuf::from(val);
        }
    }

    let engine = Arc::new(SkinEngine::load(&model_dir)?);
    let cordis_ctx = cordis::Context::new();
    let registry = ToolRegistry::new(cordis_ctx.clone());
    register_skin_tools(&registry, Arc::clone(&engine));

    match args[1].as_str() {
        "list-tools" => {
            let schemas = registry.schemas();
            println!("{}", serde_json::to_string_pretty(&schemas)?);
        }
        "conditions" => {
            let res = registry
                .execute(
                    "call-conditions".into(),
                    TOOL_SKIN_CONDITIONS.into(),
                    json!({}),
                    build_run_ctx(cordis_ctx),
                )
                .await;
            print_tool_result(res)?;
        }
        "analyze" => {
            let image_path = args.get(2).ok_or("missing <image_path>")?;
            let top_k: u64 = args
                .iter()
                .position(|a| a == "--top-k")
                .and_then(|i| args.get(i + 1))
                .and_then(|s| s.parse().ok())
                .unwrap_or(3);
            let res = registry
                .execute(
                    "call-analyze".into(),
                    TOOL_SKIN_ANALYZE.into(),
                    json!({ "image_path": image_path, "top_k": top_k }),
                    build_run_ctx(cordis_ctx),
                )
                .await;
            print_tool_result(res)?;
        }
        "call" => {
            let tool_name = args.get(2).ok_or("missing <tool_name>")?.clone();
            let raw_json = args.get(3).ok_or("missing <json_args>")?;
            let parsed_args: Value = serde_json::from_str(raw_json)?;
            let res = registry
                .execute(
                    "call-1".into(),
                    tool_name,
                    parsed_args,
                    build_run_ctx(cordis_ctx),
                )
                .await;
            print_tool_result(res)?;
        }
        other => {
            return Err(format!("unknown subcommand: {other}").into());
        }
    }

    Ok(())
}

fn print_tool_result(res: ToolExecutionResult) -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", serde_json::to_string_pretty(&res)?);
    if res.is_error() {
        std::process::exit(2);
    }
    Ok(())
}
