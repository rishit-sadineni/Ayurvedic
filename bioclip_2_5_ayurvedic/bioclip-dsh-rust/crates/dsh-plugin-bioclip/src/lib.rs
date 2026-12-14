//! Dynamically loaded `dsh-rs` plugin (`cdylib`) exposing BioCLIP 2.5 Huge inference tools.
//!
//! Load directly into `dsh` via `dsh plugin load <path/to/dsh_plugin_bioclip.dll>`.
//! Set `BIOCLIP_ONNX_DIR` to the directory containing `bioclip25_visual.onnx`, `bioclip25_text.onnx`,
//! `ayurvedic_metadata.json`, `vocab.json`, `merges.txt`, and `onnxruntime.dll`.

use std::path::PathBuf;

use bioclip_dsh::BioClipEngine;
use dsh_plugin_contract::{read_in, write_out, DshPluginExports, ABI_VERSION};
use serde_json::{json, Value};

struct PluginState {
    engine: Result<BioClipEngine, String>,
}

fn declaration() -> String {
    json!({
        "inject": ["tools"],
        "tools": [
            {
                "name": "bioclip_classify_ayurvedic",
                "description": "Identify an Ayurvedic or medicinal plant leaf image across 391 botanical species using fine-tuned BioCLIP 2.5 Huge.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "image_path": { "type": "string", "description": "Path to the leaf image." },
                        "top_k": { "type": "integer", "minimum": 1, "maximum": 20, "default": 5 }
                    },
                    "required": ["image_path"]
                },
                "exec_id": "classify_ayurvedic"
            },
            {
                "name": "bioclip_classify_zeroshot",
                "description": "Zero-shot classify a plant, fungus, or organism image against candidate labels using BioCLIP 2.5 Huge.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "image_path": { "type": "string" },
                        "labels": { "type": "array", "items": { "type": "string" } },
                        "template": { "type": "string", "default": "a botanical photo of {label}" },
                        "top_k": { "type": "integer", "default": 5 }
                    },
                    "required": ["image_path", "labels"]
                },
                "exec_id": "classify_zeroshot"
            },
            {
                "name": "bioclip_compare_images",
                "description": "Compare visual similarity between two specimen images using BioCLIP 2.5 Huge.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "image_a_path": { "type": "string" },
                        "image_b_path": { "type": "string" }
                    },
                    "required": ["image_a_path", "image_b_path"]
                },
                "exec_id": "compare_images"
            }
        ]
    })
    .to_string()
}

fn err_json(code: &str, msg: impl Into<String>) -> String {
    json!({
        "kind": "error",
        "code": code,
        "message": msg.into()
    })
    .to_string()
}

fn ok_json(val: Value) -> String {
    let text = serde_json::to_string_pretty(&val).unwrap_or_else(|_| val.to_string());
    json!({
        "kind": "success",
        "content": text,
        "value": val
    })
    .to_string()
}

fn run_op(state: &mut PluginState, op: &[u8], args_bytes: &[u8]) -> String {
    let engine = match &state.engine {
        Ok(e) => e,
        Err(msg) => return err_json("INIT_ERROR", msg.clone()),
    };

    let args: Value = match serde_json::from_slice(args_bytes) {
        Ok(v) => v,
        Err(e) => return err_json("INVALID_JSON", format!("invalid JSON args: {e}")),
    };

    match op {
        b"classify_ayurvedic" => {
            let Some(img_path) = args.get("image_path").and_then(|v| v.as_str()) else {
                return err_json("INVALID_ARGS", "missing 'image_path'");
            };
            let top_k = args.get("top_k").and_then(|v| v.as_u64()).unwrap_or(5) as usize;
            match engine.classify_ayurvedic(img_path, top_k) {
                Ok(out) => ok_json(serde_json::to_value(&out).unwrap_or(Value::Null)),
                Err(e) => err_json("INFERENCE_ERROR", e.to_string()),
            }
        }
        b"classify_zeroshot" => {
            let Some(img_path) = args.get("image_path").and_then(|v| v.as_str()) else {
                return err_json("INVALID_ARGS", "missing 'image_path'");
            };
            let Some(labels_arr) = args.get("labels").and_then(|v| v.as_array()) else {
                return err_json("INVALID_ARGS", "missing 'labels'");
            };
            let labels: Vec<String> = labels_arr
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            let template = args
                .get("template")
                .and_then(|v| v.as_str())
                .unwrap_or("a botanical photo of {label}");
            let top_k = args.get("top_k").and_then(|v| v.as_u64()).unwrap_or(5) as usize;
            match engine.classify_zero_shot(img_path, &labels, template, top_k) {
                Ok(out) => ok_json(serde_json::to_value(&out).unwrap_or(Value::Null)),
                Err(e) => err_json("INFERENCE_ERROR", e.to_string()),
            }
        }
        b"compare_images" => {
            let Some(a) = args.get("image_a_path").and_then(|v| v.as_str()) else {
                return err_json("INVALID_ARGS", "missing 'image_a_path'");
            };
            let Some(b) = args.get("image_b_path").and_then(|v| v.as_str()) else {
                return err_json("INVALID_ARGS", "missing 'image_b_path'");
            };
            match engine.compare_images(a, b) {
                Ok(out) => ok_json(serde_json::to_value(&out).unwrap_or(Value::Null)),
                Err(e) => err_json("INFERENCE_ERROR", e.to_string()),
            }
        }
        other => err_json(
            "UNKNOWN_OP",
            format!("unknown op: {}", String::from_utf8_lossy(other)),
        ),
    }
}

unsafe extern "C" fn name(out_buf: *mut u8, cap: usize, out_len: *mut usize) {
    let _ = unsafe { write_out(b"dsh-plugin-bioclip", out_buf, cap, out_len) };
}

unsafe extern "C" fn setup() -> *mut usize {
    let model_dir = std::env::var("BIOCLIP_ONNX_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("models/onnx"));
    let engine = BioClipEngine::load(&model_dir).map_err(|e| e.to_string());
    let state = Box::new(PluginState { engine });
    Box::into_raw(state) as *mut usize
}

unsafe extern "C" fn describe(
    _handle: *mut usize,
    out_buf: *mut u8,
    cap: usize,
    out_len: *mut usize,
) -> i32 {
    if unsafe { write_out(declaration().as_bytes(), out_buf, cap, out_len) } {
        0
    } else {
        -1
    }
}

unsafe extern "C" fn invoke(
    handle: *mut usize,
    op: *const u8,
    op_len: usize,
    args: *const u8,
    args_len: usize,
    out_buf: *mut u8,
    cap: usize,
    out_len: *mut usize,
) -> i32 {
    let state = unsafe { &mut *(handle as *mut PluginState) };
    let op = unsafe { read_in(op, op_len) };
    let args = unsafe { read_in(args, args_len) };
    let result = run_op(state, op, args);
    if unsafe { write_out(result.as_bytes(), out_buf, cap, out_len) } {
        0
    } else {
        -1
    }
}

unsafe extern "C" fn teardown(handle: *mut usize) {
    if !handle.is_null() {
        let _ = unsafe { Box::from_raw(handle as *mut PluginState) };
    }
}

#[no_mangle]
pub static dsh_plugin_exports: DshPluginExports = DshPluginExports {
    abi_version: ABI_VERSION,
    name,
    setup,
    describe,
    invoke,
    teardown,
};
