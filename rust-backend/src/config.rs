//! Runtime configuration and project root path resolution.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub project_root: PathBuf,
    pub frontend_dir: PathBuf,
    pub plant_dataset_dir: PathBuf,
    pub skin_dataset_dir: PathBuf,
    pub symptom_dataset_dir: PathBuf,
    pub bioclip_onnx_dir: PathBuf,
    pub skin_onnx_dir: PathBuf,
    pub samples_dir: PathBuf,
    pub data_dir: PathBuf,
    pub sqlite_path: PathBuf,
    pub artifacts_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub host: String,
    pub port: u16,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let root = std::env::var("AYURVEDIC_PROJECT_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|_| detect_project_root());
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
        let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
        let port = std::env::var("PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(8000);

        Self {
            frontend_dir: root.join("frontend"),
            plant_dataset_dir: root.join("medicinal_plant_dataset"),
            skin_dataset_dir: root.join("skin_condition_dataset"),
            symptom_dataset_dir: root.join("symptom_text_dataset"),
            bioclip_onnx_dir: root.join("bioclip_2_5_ayurvedic").join("models").join("onnx"),
            skin_onnx_dir: root.join("skin_condition_dataset").join("models").join("onnx"),
            samples_dir: root.join("samples"),
            data_dir,
            sqlite_path,
            artifacts_dir,
            logs_dir,
            project_root: root,
            host,
            port,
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
