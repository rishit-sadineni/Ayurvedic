//! Antigravity CLI (`agy`) host integration for Rust backend.
//! Escalates unknown queries, uncertain/out-of-domain plant or skin images, and unmapped questions
//! directly to the local authenticated Antigravity host (`agy.exe`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tempfile::TempDir;
use tokio::process::Command;

pub const DEFAULT_AGY_MODEL: &str = "gemini-4-hydrogen-low";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgyHostResponse {
    pub response: String,
    pub model: String,
    pub conversation_id: Option<String>,
    pub duration_seconds: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct RawAgyCliJson {
    #[serde(default)]
    conversation_id: Option<String>,
    #[serde(default)]
    response: String,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    duration_seconds: Option<f64>,
}

pub fn resolve_agy_executable() -> Option<PathBuf> {
    if let Ok(override_path) = std::env::var("AGY_CLI_PATH") {
        let p = PathBuf::from(override_path.trim());
        if p.is_file() {
            return Some(p);
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in ["agy.exe", "agy.cmd", "agy"] {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let local = PathBuf::from(local_app);
        let direct_candidates = [
            local.join("agy").join("bin").join("agy.exe"),
            local.join("Microsoft").join("WinGet").join("Links").join("agy.exe"),
        ];
        for cand in direct_candidates {
            if cand.is_file() {
                return Some(cand);
            }
        }
        let pkgs_dir = local.join("Microsoft").join("WinGet").join("Packages");
        if let Ok(entries) = std::fs::read_dir(pkgs_dir) {
            for entry in entries.flatten() {
                let fname = entry.file_name().to_string_lossy().to_string();
                if fname.starts_with("Google.AntigravityCLI_") {
                    let cand = entry.path().join("agy.exe");
                    if cand.is_file() {
                        return Some(cand);
                    }
                }
            }
        }
    }

    None
}

pub fn is_agy_available() -> bool {
    resolve_agy_executable().is_some()
}

/// Detect user's language (`telugu`, `hindi`, or `english`) from Unicode script or explicit hints.
pub fn detect_user_language(text: &str) -> &'static str {
    let mut has_telugu = false;
    let mut has_hindi = false;
    for ch in text.chars() {
        if ('\u{0C00}'..='\u{0C7F}').contains(&ch) {
            has_telugu = true;
            break;
        }
        if ('\u{0900}'..='\u{097F}').contains(&ch) {
            has_hindi = true;
            break;
        }
    }
    if has_telugu {
        return "Telugu";
    }
    if has_hindi {
        return "Hindi";
    }
    let low = text.to_ascii_lowercase();
    if low.contains("in telugu")
        || low.contains("telugu lo")
        || low.contains("telugulo")
        || low.contains("reply in telugu")
    {
        return "Telugu";
    }
    if low.contains("in hindi")
        || low.contains("hindi me")
        || low.contains("hindi mein")
        || low.contains("reply in hindi")
    {
        return "Hindi";
    }
    "English"
}

/// Detect whether the user is asking how to prepare or apply a plant/herb for a condition
/// (e.g. grinding into paste, making juice/drink, decoction/kashayam, external application).
pub fn is_preparation_or_treatment_query(text: &str) -> bool {
    let low = text.to_ascii_lowercase();
    let en_terms = [
        "paste",
        "grind",
        "grinding",
        "crush",
        "juice",
        "drink",
        "decoction",
        "kashayam",
        "kadha",
        "lepa",
        "poultice",
        "apply",
        "application",
        "prepare",
        "preparation",
        "how to use",
        "how do i use",
        "how can i use",
        "how to treat",
        "how do i treat",
        "how to make",
        "remedy",
        "home remedy",
        "boil",
        "oil",
        "powder",
        "churna",
        "eat",
        "chew",
        "wash",
    ];
    if en_terms.iter().any(|t| low.contains(t)) {
        return true;
    }
    let multi_terms = [
        "పేస్ట్",
        "రసం",
        "కషాయం",
        "లేపనం",
        "రాయాలా",
        "తాగాలా",
        "వాడాలి",
        "ఎలా వాడాలి",
        "మందు",
        "చికిత్స",
        "నయం",
        "लेप",
        "रस",
        "काढ़ा",
        "पीसकर",
        "पीना",
        "लगाना",
        "इलाज",
        "कैसे इस्तेमाल",
        "कैसे उपयोग",
        "उपचार",
    ];
    multi_terms.iter().any(|t| text.contains(t))
}

/// Return local LAN IPv4 addresses for connecting a phone on the same Wi-Fi network.
pub fn local_lan_ipv4_addrs() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if socket.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = socket.local_addr() {
                let ip = addr.ip().to_string();
                if !ip.starts_with("127.") && !ip.contains(':') {
                    out.push(ip);
                }
            }
        }
    }
    out
}

pub async fn ask_antigravity(
    prompt: &str,
    images: &[(&str, &[u8])],
    workspace_root: &Path,
    model: Option<&str>,
    timeout_secs: u64,
) -> Result<AgyHostResponse, String> {
    let exe = resolve_agy_executable()
        .ok_or_else(|| "Antigravity CLI (agy) executable not found on this machine.".to_string())?;
    let chosen_model = model
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_AGY_MODEL)
        .to_string();

    let mut temp_dir_guard: Option<TempDir> = None;
    let mut staged_paths: Vec<PathBuf> = Vec::new();
    if !images.is_empty() {
        let td = TempDir::new().map_err(|e| format!("Failed to create temp image dir: {e}"))?;
        for (idx, (filename, bytes)) in images.iter().enumerate() {
            if bytes.is_empty() {
                continue;
            }
            let ext = Path::new(filename)
                .extension()
                .and_then(|e| e.to_str())
                .filter(|e| matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png" | "webp" | "bmp"))
                .unwrap_or("jpg");
            let file_path = td.path().join(format!("upload_{idx}.{ext}"));
            std::fs::write(&file_path, bytes)
                .map_err(|e| format!("Failed to write staged image for Antigravity: {e}"))?;
            staged_paths.push(file_path);
        }
        temp_dir_guard = Some(td);
    }

    let full_prompt = if staged_paths.is_empty() {
        prompt.to_string()
    } else {
        let paths_list = staged_paths
            .iter()
            .map(|p| format!("- {}", p.display()))
            .collect::<Vec<_>>()
            .join("\n");
        format!(
            "First use read_file to inspect the uploaded image file(s) below:\n{paths_list}\n\n{prompt}"
        )
    };

    let mut cmd = Command::new(&exe);
    cmd.current_dir(workspace_root);
    cmd.arg("-p").arg(&full_prompt);
    cmd.arg("--output-format").arg("json");
    cmd.arg("--model").arg(&chosen_model);
    cmd.arg("--effort").arg("low");
    cmd.arg("--disable-slash-commands");
    cmd.arg("--sandbox");
    if let Some(ref td) = temp_dir_guard {
        cmd.arg("--add-dir").arg(td.path());
    }
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let fut = cmd.output();
    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), fut)
        .await
        .map_err(|_| format!("Antigravity host (agy) timed out after {timeout_secs}s."))?
        .map_err(|e| format!("Failed to execute agy CLI: {e}"))?;

    drop(temp_dir_guard);

    let stdout_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr_str = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if !output.status.success() && stdout_str.is_empty() {
        return Err(format!(
            "agy exited with status {}: {}",
            output.status,
            if stderr_str.is_empty() { "unknown error" } else { &stderr_str }
        ));
    }

    if let Ok(parsed) = serde_json::from_str::<RawAgyCliJson>(&stdout_str) {
        if let Some(err) = parsed.error {
            return Err(format!("Antigravity host error: {err}"));
        }
        let text = parsed.response.trim().to_string();
        if !text.is_empty() {
            return Ok(AgyHostResponse {
                response: text,
                model: chosen_model,
                conversation_id: parsed.conversation_id,
                duration_seconds: parsed.duration_seconds,
            });
        }
    }

    // Fallback: parse last JSON line if stdout had prefix lines
    for line in stdout_str.lines().rev() {
        let trimmed = line.trim();
        if trimmed.starts_with('{') && trimmed.ends_with('}') {
            if let Ok(parsed) = serde_json::from_str::<RawAgyCliJson>(trimmed) {
                if let Some(err) = parsed.error {
                    return Err(format!("Antigravity host error: {err}"));
                }
                let text = parsed.response.trim().to_string();
                if !text.is_empty() {
                    return Ok(AgyHostResponse {
                        response: text,
                        model: chosen_model,
                        conversation_id: parsed.conversation_id,
                        duration_seconds: parsed.duration_seconds,
                    });
                }
            }
        }
    }

    Err(format!(
        "Unexpected agy response: {}",
        stdout_str.chars().take(240).collect::<String>()
    ))
}
