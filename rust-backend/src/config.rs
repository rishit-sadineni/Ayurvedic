//! Runtime configuration and project root path resolution.

use std::fmt;
use std::path::{Path, PathBuf};

pub const DEFAULT_GEMINI_MODEL: &str = "gemini-3.1-flash-lite-preview";
pub const DEFAULT_GEMINI_BASE_URL: &str = "https://generativelanguage.googleapis.com";

#[derive(Clone)]
pub struct AppConfig {
    pub project_root: PathBuf,
    pub frontend_dir: PathBuf,
    pub plant_dataset_dir: PathBuf,
    pub skin_dataset_dir: PathBuf,
    pub symptom_dataset_dir: PathBuf,
    pub bioclip_onnx_dir: PathBuf,
    pub skin_onnx_dir: PathBuf,
    pub samples_dir: PathBuf,
    pub real_ayurvedic_datasets_dir: PathBuf,
    pub data_dir: PathBuf,
    pub sqlite_path: PathBuf,
    pub artifacts_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub host: String,
    pub port: u16,
    pub gemini_api_key: Option<String>,
    pub gemini_model: String,
    pub gemini_api_base_url: String,
    pub gemini_timeout_secs: u64,
}

impl fmt::Debug for AppConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppConfig")
            .field("project_root", &self.project_root)
            .field("host", &self.host)
            .field("port", &self.port)
            .field(
                "gemini_api_key",
                &self.gemini_api_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("gemini_model", &self.gemini_model)
            .field("gemini_api_base_url", &self.gemini_api_base_url)
            .field("gemini_timeout_secs", &self.gemini_timeout_secs)
            .finish()
    }
}

impl AppConfig {
    pub fn from_env() -> Self {
        let root = std::env::var("AYURVEDIC_PROJECT_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|_| detect_project_root());
        // Load `.env` from project root (or current directory) without failing if absent.
        let root_env = root.join(".env");
        if root_env.is_file() {
            let _ = dotenvy::from_path(&root_env);
        } else {
            let _ = dotenvy::dotenv();
        }
        Self::from_root(root)
    }

    pub fn from_root(project_root: impl AsRef<Path>) -> Self {
        let root = project_root.as_ref().to_path_buf();
        let data_dir = root.join("data");
        let artifacts_dir = std::env::var("ARTIFACTS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| data_dir.join("artifacts"));
        let logs_dir = std::env::var("LOGS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| data_dir.join("logs"));
        let sqlite_path = std::env::var("RUST_SQLITE_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| data_dir.join("rust_backend.sqlite"));
        let host = std::env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let port = std::env::var("PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(8000);
        let gemini_api_key = std::env::var("GEMINI_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let gemini_model = std::env::var("GEMINI_MODEL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_GEMINI_MODEL.to_string());
        let gemini_api_base_url = std::env::var("GEMINI_API_BASE_URL")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_GEMINI_BASE_URL.to_string());
        let gemini_timeout_secs = std::env::var("GEMINI_TIMEOUT_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|&v| v >= 5 && v <= 300)
            .unwrap_or(45);

        Self {
            frontend_dir: root.join("frontend"),
            plant_dataset_dir: root.join("medicinal_plant_dataset"),
            skin_dataset_dir: root.join("skin_condition_dataset"),
            symptom_dataset_dir: root.join("symptom_text_dataset"),
            bioclip_onnx_dir: root
                .join("bioclip_2_5_ayurvedic")
                .join("models")
                .join("onnx"),
            skin_onnx_dir: std::env::var("SKIN_ONNX_DIR")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    root.join("skin_condition_dataset")
                        .join("models")
                        .join("onnx")
                }),
            samples_dir: root.join("samples"),
            real_ayurvedic_datasets_dir: root.join("real_ayurvedic_datasets"),
            data_dir,
            sqlite_path,
            artifacts_dir,
            logs_dir,
            project_root: root,
            host,
            port,
            gemini_api_key,
            gemini_model,
            gemini_api_base_url,
            gemini_timeout_secs,
        }
    }
}

fn detect_project_root() -> PathBuf {
    if let Ok(cwd) = std::env::current_dir() {
        if cwd.join("medicinal_plant_dataset").is_dir() {
            return cwd;
        }
        if let Some(parent) = cwd.parent() {
            if parent.join("medicinal_plant_dataset").is_dir() {
                return parent.to_path_buf();
            }
        }
    }
    PathBuf::from(".")
}
