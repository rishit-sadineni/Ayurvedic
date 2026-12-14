//! CLI & DSH ToolRegistry test runner for BioCLIP 2.5 Huge.

use std::path::PathBuf;
use std::sync::Arc;

use bioclip_dsh::{
    register_bioclip_tools, BioClipEngine, TOOL_CLASSIFY_AYURVEDIC, TOOL_CLASSIFY_ZEROSHOT,
};
use dsh_rs::llm::CancelToken;
use dsh_rs::tools::{ToolExecutionResult, ToolRegistry, ToolRunContext};
use serde_json::{json, Value};

fn default_model_dir() -> PathBuf {
    if let Ok(p) = std::env::var("BIOCLIP_ONNX_DIR") {
        return PathBuf::from(p);
    }
    PathBuf::from("models/onnx")
}

fn build_run_ctx(ctx: cordis::Context) -> ToolRunContext {
    ToolRunContext {
        ctx,
        signal: CancelToken::new(),
        agent_id: Some("bioclip-cli".into()),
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
            "Usage:\n  bioclip-dsh list-tools [--model-dir <dir>]\n  bioclip-dsh call <tool_name> <json_args> [--model-dir <dir>]\n  bioclip-dsh classify <image_path> [--top-k 5] [--model-dir <dir>]\n  bioclip-dsh zeroshot <image_path> <comma_labels> [--model-dir <dir>]"
        );
        std::process::exit(1);
    }

    let mut model_dir = default_model_dir();
    if let Some(pos) = args.iter().position(|a| a == "--model-dir") {
        if let Some(val) = args.get(pos + 1) {
            model_dir = PathBuf::from(val);
        }
    }

    let engine = Arc::new(BioClipEngine::load(&model_dir)?);
    let cordis_ctx = cordis::Context::new();
    let registry = ToolRegistry::new(cordis_ctx.clone());
    register_bioclip_tools(&registry, Arc::clone(&engine));

    match args[1].as_str() {
        "list-tools" => {
            let schemas = registry.schemas();
            println!("{}", serde_json::to_string_pretty(&schemas)?);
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
        "classify" => {
            let image_path = args.get(2).ok_or("missing <image_path>")?;
            let top_k: u64 = args
                .iter()
                .position(|a| a == "--top-k")
                .and_then(|i| args.get(i + 1))
                .and_then(|s| s.parse().ok())
                .unwrap_or(5);
            let res = registry
                .execute(
                    "call-classify".into(),
                    TOOL_CLASSIFY_AYURVEDIC.into(),
                    json!({ "image_path": image_path, "top_k": top_k }),
                    build_run_ctx(cordis_ctx),
                )
                .await;
            print_tool_result(res)?;
        }
        "zeroshot" => {
            let image_path = args.get(2).ok_or("missing <image_path>")?;
            let labels_csv = args.get(3).ok_or("missing <comma_labels>")?;
            let labels: Vec<String> = labels_csv
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let res = registry
                .execute(
                    "call-zeroshot".into(),
                    TOOL_CLASSIFY_ZEROSHOT.into(),
                    json!({
                        "image_path": image_path,
                        "labels": labels,
                        "template": "a botanical photo of {label}",
                        "top_k": 5
                    }),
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
