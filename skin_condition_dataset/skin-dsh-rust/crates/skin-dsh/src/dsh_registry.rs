//! DSH Harness (`dsh_rs`) ToolRegistry & Cordis Plugin integration for DenseNet201 Skin Classifier.

use std::path::PathBuf;
use std::sync::Arc;

use cordis::{plugin, Plugin};
use dsh_rs::api::services::{DynamicToolSpec, ToolsService, TOOLS_SERVICE};
use dsh_rs::tools::{ToolCallArgs, ToolDefinition, ToolExecutionResult, ToolRegistry, ToolRunContext};
use serde_json::{json, Value};

use crate::engine::SkinEngine;

pub const TOOL_SKIN_ANALYZE: &str = "skin_analyze_condition";
pub const TOOL_SKIN_CONDITIONS: &str = "skin_list_conditions";

fn schema_skin_analyze() -> Value {
    json!({
        "type": "object",
        "properties": {
            "image_path": {
                "type": "string",
                "description": "Local file path to the skin condition photograph (JPG, PNG, WebP, BMP)."
            },
            "top_k": {
                "type": "integer",
                "minimum": 1,
                "maximum": 12,
                "default": 3,
                "description": "Number of top differential skin conditions to return (default: 3)."
            }
        },
        "required": ["image_path"]
    })
}

fn schema_skin_conditions() -> Value {
    json!({
        "type": "object",
        "properties": {},
        "additionalProperties": false
    })
}

async fn exec_skin_analyze(engine: Arc<SkinEngine>, args: Value) -> ToolExecutionResult {
    let Some(image_path) = args.get("image_path").and_then(|v| v.as_str()) else {
        return ToolExecutionResult::error("INVALID_ARGS", "missing required string 'image_path'");
    };
    let top_k = args
        .get("top_k")
        .and_then(|v| v.as_u64())
        .unwrap_or(3)
        .clamp(1, 12) as usize;
    let path = PathBuf::from(image_path);

    let res = tokio::task::spawn_blocking(move || engine.analyze_skin_condition(path, top_k)).await;
    match res {
        Ok(Ok(out)) => {
            let val = serde_json::to_value(&out).unwrap_or(Value::Null);
            ToolExecutionResult::success_value(val)
        }
        Ok(Err(err)) => ToolExecutionResult::error("INFERENCE_ERROR", err.to_string()),
        Err(err) => ToolExecutionResult::error("JOIN_ERROR", err.to_string()),
    }
}

async fn exec_skin_conditions(engine: Arc<SkinEngine>) -> ToolExecutionResult {
    let out = engine.list_supported_conditions();
    let val = serde_json::to_value(&out).unwrap_or(Value::Null);
    ToolExecutionResult::success_value(val)
}

/// Register skin condition tools directly onto a `dsh_rs::tools::ToolRegistry`.
pub fn register_skin_tools(registry: &ToolRegistry, engine: Arc<SkinEngine>) {
    let e1 = Arc::clone(&engine);
    let mut def1 = ToolDefinition::new(
        TOOL_SKIN_ANALYZE,
        "Analyze a user-uploaded skin condition photograph across 12 dermatology categories using fine-tuned DenseNet201 (ONNX + 2-view TTA), returning top-k differential diagnoses, confidence scores, clinical group, and symptom follow-up questions when uncertain.",
        schema_skin_analyze(),
        move |args: ToolCallArgs, _ctx: ToolRunContext| {
            let eng = Arc::clone(&e1);
            Box::pin(async move { exec_skin_analyze(eng, args.arguments).await })
        },
    );
    def1.is_concurrency_safe = true;
    registry.register(Arc::new(def1));

    let e2 = engine;
    let mut def2 = ToolDefinition::new(
        TOOL_SKIN_CONDITIONS,
        "List the 12 supported skin condition categories, clinical groups, typical visible features, and benchmark metrics for the DenseNet201 classifier.",
        schema_skin_conditions(),
        move |_args: ToolCallArgs, _ctx: ToolRunContext| {
            let eng = Arc::clone(&e2);
            Box::pin(async move { exec_skin_conditions(eng).await })
        },
    );
    def2.is_concurrency_safe = true;
    registry.register(Arc::new(def2));
}

/// Build `DynamicToolSpec` entries for registering via `dsh_rs::api::services::ToolsService`.
pub fn skin_dynamic_tool_specs(engine: Arc<SkinEngine>) -> Vec<DynamicToolSpec> {
    let e1 = Arc::clone(&engine);
    let e2 = engine;
    vec![
        DynamicToolSpec {
            name: TOOL_SKIN_ANALYZE.into(),
            description: "Analyze a skin condition photograph across 12 categories using DenseNet201 ONNX inference, returning top-k differentials, confidence, clinical group, and follow-up symptom questions.".into(),
            parameters: schema_skin_analyze(),
            exec: Arc::new(move |args| {
                let eng = Arc::clone(&e1);
                Box::pin(async move { exec_skin_analyze(eng, args).await })
            }),
        },
        DynamicToolSpec {
            name: TOOL_SKIN_CONDITIONS.into(),
            description: "List supported skin condition categories, visual features, and model accuracy metrics.".into(),
            parameters: schema_skin_conditions(),
            exec: Arc::new(move |_args| {
                let eng = Arc::clone(&e2);
                Box::pin(async move { exec_skin_conditions(eng).await })
            }),
        },
    ]
}

/// Cordis plugin for `dsh-rs`: registers skin condition analysis tools onto `ctx.tools` (`TOOLS_SERVICE`).
pub fn skin_tools_plugin(model_dir: PathBuf) -> Arc<dyn Plugin> {
    plugin("skin-tools", move |ctx, _cfg: Value| {
        let model_dir = model_dir.clone();
        async move {
            let tools = ctx.require::<ToolsService>(TOOLS_SERVICE)?;
            let engine = tokio::task::spawn_blocking(move || SkinEngine::load(&model_dir))
                .await
                .map_err(|e| cordis::Error::msg(format!("skin load join: {e}")))?
                .map_err(|e| cordis::Error::msg(format!("skin load: {e}")))?;
            let engine = Arc::new(engine);
            for spec in skin_dynamic_tool_specs(engine) {
                tools.register_dynamic_tool(spec);
            }
            Ok(())
        }
    })
}
