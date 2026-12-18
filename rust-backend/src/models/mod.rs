//! Shared ONNX Runtime environment and ML inference engines (DenseNet201 + BioCLIP 2.5).

pub mod bioclip;
pub mod skin;

use std::path::Path;
use std::sync::OnceLock;

use ort::environment::Environment;
use ort::ep;

static GLOBAL_ORT_ENV: OnceLock<Environment> = OnceLock::new();

pub fn get_or_init_ort_env(preferred_model_dir: &Path) -> Result<Environment, String> {
    if let Some(env) = GLOBAL_ORT_ENV.get() {
        return Ok(env.clone());
    }

    let dll_name = if cfg!(target_os = "windows") {
        "onnxruntime.dll"
    } else if cfg!(target_os = "macos") {
        "libonnxruntime.dylib"
    } else {
        "libonnxruntime.so"
    };

    let candidate_dll = preferred_model_dir.join(dll_name);
    let sibling_bioclip_dll = preferred_model_dir
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .map(|root| {
            root.join("bioclip_2_5_ayurvedic")
                .join("models")
                .join("onnx")
                .join(dll_name)
        });
    let repo_bioclip_dll = std::path::PathBuf::from("bioclip_2_5_ayurvedic")
        .join("models")
        .join("onnx")
        .join(dll_name);
    let parent_repo_bioclip_dll = std::path::PathBuf::from("..")
        .join("bioclip_2_5_ayurvedic")
        .join("models")
        .join("onnx")
        .join(dll_name);

    if let Ok(env_path) = std::env::var("ORT_DYLIB_PATH") {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            let p = std::path::PathBuf::from(trimmed);
            if !p.exists() {
                return Err(format!(
                    "ORT_DYLIB_PATH '{}' does not exist; ONNX Runtime is unavailable.",
                    p.display()
                ));
            }
            let builder = ort::init_from(&p).map_err(|e| e.to_string())?;
            let env = builder
                .with_name("ayurvedic-rust-backend")
                .with_execution_providers([ep::CPU::default().build()])
                .build()
                .map_err(|e| e.to_string())?;
            let _ = GLOBAL_ORT_ENV.set(env.clone());
            return Ok(GLOBAL_ORT_ENV.get().cloned().unwrap_or(env));
        }
    }

    let resolved_dll = [
        Some(candidate_dll),
        sibling_bioclip_dll,
        Some(repo_bioclip_dll),
        Some(parent_repo_bioclip_dll),
    ]
    .into_iter()
    .flatten()
    .find(|p| p.exists());

    // Always use `ort::init_from` rather than `ort::init()` because `ort`'s deferred
    // `setup_api()` panics if the dynamic library is missing from the system.
    let dylib_target = resolved_dll.unwrap_or_else(|| std::path::PathBuf::from(dll_name));
    let builder = ort::init_from(&dylib_target)
        .map_err(|e| format!("ONNX Runtime shared library unavailable: {e}"))?;

    let env = builder
        .with_name("ayurvedic-rust-backend")
        .with_execution_providers([ep::CPU::default().build()])
        .build()
        .map_err(|e| e.to_string())?;

    let _ = GLOBAL_ORT_ENV.set(env.clone());
    Ok(GLOBAL_ORT_ENV.get().cloned().unwrap_or(env))
}

pub fn softmax(logits: &[f32]) -> Vec<f32> {
    if logits.is_empty() {
        return Vec::new();
    }
    let max_v = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exps: Vec<f32> = logits.iter().map(|&v| (v - max_v).exp()).collect();
    let sum: f32 = exps.iter().sum();
    if sum <= 0.0 {
        return vec![0.0; logits.len()];
    }
    exps.into_iter().map(|e| e / sum).collect()
}

pub fn round4(val: f32) -> f32 {
    (val * 10000.0).round() / 10000.0
}
