//! DSH Harness (`dsh_rs`) ToolRegistry & Cordis Plugin integration for BioCLIP 2.5 Huge.

use std::path::PathBuf;
use std::sync::Arc;

use cordis::{plugin, Plugin};
use dsh_rs::api::services::{DynamicToolSpec, ToolsService, TOOLS_SERVICE};
use dsh_rs::tools::{ToolCallArgs, ToolDefinition, ToolExecutionResult, ToolRegistry, ToolRunContext};
use serde_json::{json, Value};

use crate::engine::BioClipEngine;

pub const TOOL_CLASSIFY_AYURVEDIC: &str = "bioclip_classify_ayurvedic";
pub const TOOL_CLASSIFY_ZEROSHOT: &str = "bioclip_classify_zeroshot";
pub const TOOL_COMPARE_IMAGES: &str = "bioclip_compare_images";

fn schema_classify_ayurvedic() -> Value {
    json!({
        "type": "object",
        "properties": {
            "image_path": {
                "type": "string",
                "description": "Local file path to the leaf or plant image (JPG, PNG, WebP, BMP)."
            },
            "top_k": {
                "type": "integer",
                "minimum": 1,
                "maximum": 20,
                "default": 5,
                "description": "Number of top species predictions to return (default: 5)."
            }
        },
        "required": ["image_path"]
    })
}

fn schema_classify_zeroshot() -> Value {
    json!({
        "type": "object",
        "properties": {
            "image_path": {
                "type": "string",
                "description": "Local file path to the plant or biological specimen image."
            },
            "labels": {
                "type": "array",
                "items": { "type": "string" },
                "minItems": 1,
                "description": "Candidate class labels (recommended format: 'Scientific name (Common name)')."
            },
            "template": {
                "type": "string",
                "default": "a botanical photo of {label}",
                "description": "Prompt template containing '{label}'."
            },
            "top_k": {
                "type": "integer",
                "minimum": 1,
                "maximum": 50,
                "default": 5
            }
        },
        "required": ["image_path", "labels"]
    })
}

fn schema_compare_images() -> Value {
    json!({
        "type": "object",
        "properties": {
            "image_a_path": {
                "type": "string",
                "description": "Path to the first specimen image."
            },
            "image_b_path": {
                "type": "string",
                "description": "Path to the second specimen image."
            }
        },
        "required": ["image_a_path", "image_b_path"]
    })
}

async fn exec_classify_ayurvedic(engine: Arc<BioClipEngine>, args: Value) -> ToolExecutionResult {
    let Some(image_path) = args.get("image_path").and_then(|v| v.as_str()) else {
        return ToolExecutionResult::error("INVALID_ARGS", "missing required string 'image_path'");
    };
    let top_k = args
        .get("top_k")
        .and_then(|v| v.as_u64())
        .unwrap_or(5)
        .clamp(1, 20) as usize;
    let path = PathBuf::from(image_path);

    let res = tokio::task::spawn_blocking(move || engine.classify_ayurvedic(path, top_k)).await;
    match res {
        Ok(Ok(out)) => {
            let val = serde_json::to_value(&out).unwrap_or(Value::Null);
            ToolExecutionResult::success_value(val)
        }
        Ok(Err(err)) => ToolExecutionResult::error("INFERENCE_ERROR", err.to_string()),
        Err(err) => ToolExecutionResult::error("JOIN_ERROR", err.to_string()),
    }
}

async fn exec_classify_zeroshot(engine: Arc<BioClipEngine>, args: Value) -> ToolExecutionResult {
    let Some(image_path) = args.get("image_path").and_then(|v| v.as_str()) else {
        return ToolExecutionResult::error("INVALID_ARGS", "missing required string 'image_path'");
    };
    let Some(labels_val) = args.get("labels").and_then(|v| v.as_array()) else {
        return ToolExecutionResult::error("INVALID_ARGS", "missing required array 'labels'");
    };
    let labels: Vec<String> = labels_val
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    let template = args
        .get("template")
        .and_then(|v| v.as_str())
        .unwrap_or("a botanical photo of {label}")
        .to_string();
    let top_k = args
        .get("top_k")
        .and_then(|v| v.as_u64())
        .unwrap_or(5)
        .clamp(1, 50) as usize;
    let path = PathBuf::from(image_path);

    let res = tokio::task::spawn_blocking(move || {
        engine.classify_zero_shot(path, &labels, &template, top_k)
    })
    .await;
    match res {
        Ok(Ok(out)) => {
            let val = serde_json::to_value(&out).unwrap_or(Value::Null);
            ToolExecutionResult::success_value(val)
        }
        Ok(Err(err)) => ToolExecutionResult::error("INFERENCE_ERROR", err.to_string()),
        Err(err) => ToolExecutionResult::error("JOIN_ERROR", err.to_string()),
    }
}

async fn exec_compare_images(engine: Arc<BioClipEngine>, args: Value) -> ToolExecutionResult {
    let Some(image_a) = args.get("image_a_path").and_then(|v| v.as_str()) else {
        return ToolExecutionResult::error("INVALID_ARGS", "missing required string 'image_a_path'");
    };
    let Some(image_b) = args.get("image_b_path").and_then(|v| v.as_str()) else {
        return ToolExecutionResult::error("INVALID_ARGS", "missing required string 'image_b_path'");
    };
    let path_a = PathBuf::from(image_a);
    let path_b = PathBuf::from(image_b);

    let res = tokio::task::spawn_blocking(move || engine.compare_images(path_a, path_b)).await;
    match res {
        Ok(Ok(out)) => {
            let val = serde_json::to_value(&out).unwrap_or(Value::Null);
            ToolExecutionResult::success_value(val)
        }
        Ok(Err(err)) => ToolExecutionResult::error("INFERENCE_ERROR", err.to_string()),
        Err(err) => ToolExecutionResult::error("JOIN_ERROR", err.to_string()),
    }
}

/// Register all BioCLIP 2.5 Huge tools directly onto a `dsh_rs::tools::ToolRegistry`.
pub fn register_bioclip_tools(registry: &ToolRegistry, engine: Arc<BioClipEngine>) {
    let e1 = Arc::clone(&engine);
    let mut def1 = ToolDefinition::new(
        TOOL_CLASSIFY_AYURVEDIC,
        "Identify an Ayurvedic or medicinal plant leaf image across 391 botanical species using BioCLIP 2.5 Huge (fine-tuned), returning top-k species, probabilities, leaf morphology, and botanical notes.",
        schema_classify_ayurvedic(),
        move |args: ToolCallArgs, _ctx: ToolRunContext| {
            let eng = Arc::clone(&e1);
            Box::pin(async move { exec_classify_ayurvedic(eng, args.arguments).await })
        },
    );
    def1.is_concurrency_safe = true;
    registry.register(Arc::new(def1));

    let e2 = Arc::clone(&engine);
    let mut def2 = ToolDefinition::new(
        TOOL_CLASSIFY_ZEROSHOT,
        "Zero-shot classify a plant, fungus, or organism image against a custom list of candidate species/labels using BioCLIP 2.5 Huge.",
        schema_classify_zeroshot(),
        move |args: ToolCallArgs, _ctx: ToolRunContext| {
            let eng = Arc::clone(&e2);
            Box::pin(async move { exec_classify_zeroshot(eng, args.arguments).await })
        },
    );
    def2.is_concurrency_safe = true;
    registry.register(Arc::new(def2));

    let e3 = engine;
    let mut def3 = ToolDefinition::new(
        TOOL_COMPARE_IMAGES,
        "Compare visual similarity between two botanical/biological specimen images using BioCLIP 2.5 Huge embeddings.",
        schema_compare_images(),
        move |args: ToolCallArgs, _ctx: ToolRunContext| {
            let eng = Arc::clone(&e3);
            Box::pin(async move { exec_compare_images(eng, args.arguments).await })
        },
    );
    def3.is_concurrency_safe = true;
    registry.register(Arc::new(def3));
}

/// Build `DynamicToolSpec` entries for registering via `dsh_rs::api::services::ToolsService`.
pub fn bioclip_dynamic_tool_specs(engine: Arc<BioClipEngine>) -> Vec<DynamicToolSpec> {
    let e1 = Arc::clone(&engine);
    let e2 = Arc::clone(&engine);
    let e3 = engine;
    vec![
        DynamicToolSpec {
            name: TOOL_CLASSIFY_AYURVEDIC.into(),
            description: "Identify an Ayurvedic or medicinal plant leaf image across 391 botanical species using fine-tuned BioCLIP 2.5 Huge.".into(),
            parameters: schema_classify_ayurvedic(),
            exec: Arc::new(move |args| {
                let eng = Arc::clone(&e1);
                Box::pin(async move { exec_classify_ayurvedic(eng, args).await })
            }),
        },
        DynamicToolSpec {
            name: TOOL_CLASSIFY_ZEROSHOT.into(),
            description: "Zero-shot classify an organism or plant image against custom candidate labels using BioCLIP 2.5 Huge.".into(),
            parameters: schema_classify_zeroshot(),
            exec: Arc::new(move |args| {
                let eng = Arc::clone(&e2);
                Box::pin(async move { exec_classify_zeroshot(eng, args).await })
            }),
        },
        DynamicToolSpec {
            name: TOOL_COMPARE_IMAGES.into(),
            description: "Compute visual cosine similarity between two specimen images using BioCLIP 2.5 Huge.".into(),
            parameters: schema_compare_images(),
            exec: Arc::new(move |args| {
                let eng = Arc::clone(&e3);
                Box::pin(async move { exec_compare_images(eng, args).await })
            }),
        },
    ]
}

/// Cordis plugin for `dsh-rs`: automatically registers BioCLIP 2.5 Huge tools onto `ctx.tools` (`TOOLS_SERVICE`).
pub fn bioclip_tools_plugin(model_dir: PathBuf) -> Arc<dyn Plugin> {
    plugin("bioclip-tools", move |ctx, _cfg: Value| {
        let model_dir = model_dir.clone();
        async move {
            let tools = ctx.require::<ToolsService>(TOOLS_SERVICE)?;
            let engine = tokio::task::spawn_blocking(move || BioClipEngine::load(&model_dir))
                .await
                .map_err(|e| cordis::Error::msg(format!("bioclip load join: {e}")))?
                .map_err(|e| cordis::Error::msg(format!("bioclip load: {e}")))?;
            let engine = Arc::new(engine);
            for spec in bioclip_dynamic_tool_specs(engine) {
                tools.register_dynamic_tool(spec);
            }
            Ok(())
        }
    })
}
