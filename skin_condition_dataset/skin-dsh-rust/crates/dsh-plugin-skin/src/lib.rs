//! Dynamically loaded `dsh-rs` plugin (`cdylib`) exposing DenseNet201 Skin Condition tools.
//!
//! Load directly into `dsh` via `dsh plugin load <path/to/dsh_plugin_skin.dll>`.
//! Set `SKIN_ONNX_DIR` to the directory containing `skin_densenet201.onnx`,
//! `skin_metadata.json`, and `onnxruntime.dll`.

use std::path::PathBuf;

use dsh_plugin_contract::{read_in, write_out, DshPluginExports, ABI_VERSION};
use serde_json::{json, Value};
use skin_dsh::SkinEngine;

struct PluginState {
    engine: Result<SkinEngine, String>,
}

fn declaration() -> String {
    json!({
        "inject": ["tools"],
        "tools": [
            {
                "name": "skin_analyze_condition",
                "description": "Analyze a skin condition photo across 12 clinical categories using fine-tuned DenseNet201, returning top-k differentials, confidence, clinical group, and clarifying symptom questions.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "image_path": { "type": "string", "description": "Path to the skin condition photo." },
                        "top_k": { "type": "integer", "minimum": 1, "maximum": 12, "default": 3 }
                    },
                    "required": ["image_path"]
                },
                "exec_id": "analyze_skin_condition"
            },
            {
                "name": "skin_list_conditions",
                "description": "List the 12 supported skin condition categories, clinical groups, visual features, and model accuracies.",
                "parameters": {
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                },
                "exec_id": "list_conditions"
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

    let args: Value = if args_bytes.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(args_bytes) {
            Ok(v) => v,
            Err(e) => return err_json("INVALID_JSON", format!("invalid JSON args: {e}")),
        }
    };

    match op {
        b"analyze_skin_condition" => {
            let Some(img_path) = args.get("image_path").and_then(|v| v.as_str()) else {
                return err_json("INVALID_ARGS", "missing 'image_path'");
            };
            let top_k = args.get("top_k").and_then(|v| v.as_u64()).unwrap_or(3) as usize;
            match engine.analyze_skin_condition(img_path, top_k) {
                Ok(out) => ok_json(serde_json::to_value(&out).unwrap_or(Value::Null)),
                Err(e) => err_json("INFERENCE_ERROR", e.to_string()),
            }
        }
        b"list_conditions" => {
            let out = engine.list_supported_conditions();
            ok_json(serde_json::to_value(&out).unwrap_or(Value::Null))
        }
        other => err_json(
            "UNKNOWN_OP",
            format!("unknown op: {}", String::from_utf8_lossy(other)),
        ),
    }
}

unsafe extern "C" fn name(out_buf: *mut u8, cap: usize, out_len: *mut usize) {
    let _ = unsafe { write_out(b"dsh-plugin-skin", out_buf, cap, out_len) };
}

unsafe extern "C" fn setup() -> *mut usize {
    let model_dir = std::env::var("SKIN_ONNX_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("models/onnx"));
    let engine = SkinEngine::load(&model_dir).map_err(|e| e.to_string());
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
