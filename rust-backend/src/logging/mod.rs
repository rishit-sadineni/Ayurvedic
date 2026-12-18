//! Structured JSONL execution logging, secret sanitization, and log query helpers.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

static LOG_WRITE_LOCK: Mutex<()> = Mutex::new(());

pub fn sanitize_json_value(val: &Value) -> Value {
    match val {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                let kl = k.to_lowercase();
                if kl.contains("token")
                    || kl.contains("secret")
                    || kl.contains("password")
                    || kl.contains("api_key")
                    || kl == "authorization"
                    || kl.ends_with("_bytes")
                {
                    out.insert(k.clone(), Value::String("[REDACTED]".to_string()));
                } else {
                    out.insert(k.clone(), sanitize_json_value(v));
                }
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(sanitize_json_value).collect()),
        other => other.clone(),
    }
}

fn append_jsonl(logs_dir: &Path, filename: &str, event: &Value) {
    let _guard = LOG_WRITE_LOCK.lock();
    if fs::create_dir_all(logs_dir).is_err() {
        return;
    }
    let path = logs_dir.join(filename);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let sanitized = sanitize_json_value(event);
        if let Ok(line) = serde_json::to_string(&sanitized) {
            let _ = writeln!(f, "{line}");
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentTraceState {
    pub agent: String,
    pub status: String,
    pub execution_mode: String,
    pub duration_ms: Option<f64>,
    pub summary: String,
    pub error_message: Option<String>,
}

pub struct ExecutionTracker {
    pub request_id: String,
    pub workflow: String,
    logs_dir: PathBuf,
    started_at: String,
    start_instant: Instant,
    agents: HashMap<String, AgentTraceState>,
    agent_starts: HashMap<String, Instant>,
    status: String,
    error_message: Option<String>,
    duration_ms: Option<f64>,
}

impl ExecutionTracker {
    pub fn new(workflow: &str, logs_dir: &Path) -> Self {
        let request_id = format!("req_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let started_at = Utc::now().to_rfc3339();
        let tracker = Self {
            request_id: request_id.clone(),
            workflow: workflow.to_string(),
            logs_dir: logs_dir.to_path_buf(),
            started_at: started_at.clone(),
            start_instant: Instant::now(),
            agents: HashMap::new(),
            agent_starts: HashMap::new(),
            status: "RUNNING".to_string(),
            error_message: None,
            duration_ms: None,
        };
        append_jsonl(
            &tracker.logs_dir,
            "application.log",
            &json!({
                "timestamp": started_at,
                "log_channel": "application",
                "request_id": request_id,
                "workflow": workflow,
                "stage": "STARTED",
                "status": "RUNNING",
                "summary": "Request started",
            }),
        );
        tracker
    }

    pub fn set_workflow(&mut self, workflow: &str) {
        self.workflow = workflow.to_string();
    }

    pub fn record_agent_stage(
        &mut self,
        agent: &str,
        stage: &str,
        execution_mode: &str,
        summary: &str,
        error_message: Option<&str>,
    ) {
        let now = Utc::now().to_rfc3339();
        if stage == "STARTED" {
            self.agent_starts.insert(agent.to_string(), Instant::now());
        }
        let dur_ms = self
            .agent_starts
            .get(agent)
            .map(|t| (t.elapsed().as_secs_f64() * 10000.0).round() / 10.0);

        let status = match stage {
            "FAILED" => "Failed",
            "COMPLETED" | "OUTPUT_RETURNED" if execution_mode == "SKIPPED" => "Skipped",
            "COMPLETED" | "OUTPUT_RETURNED" => "Completed",
            _ => "Running",
        };

        self.agents.insert(
            agent.to_string(),
            AgentTraceState {
                agent: agent.to_string(),
                status: status.to_string(),
                execution_mode: execution_mode.to_string(),
                duration_ms: dur_ms,
                summary: summary.to_string(),
                error_message: error_message.map(|s| s.to_string()),
            },
        );

        let event = json!({
            "timestamp": now,
            "log_channel": "agent_execution",
            "request_id": self.request_id,
            "workflow": self.workflow,
            "agent_name": agent,
            "stage": stage,
            "status": status,
            "execution_mode": execution_mode,
            "duration_ms": dur_ms,
            "summary": summary,
            "error_message": error_message,
        });
        append_jsonl(&self.logs_dir, "agent_execution.log", &event);
        if stage == "FAILED" {
            append_jsonl(&self.logs_dir, "errors.log", &event);
        }
    }

    pub fn finish(
        &mut self,
        status: &str,
        execution_mode: &str,
        summary: &str,
        error_message: Option<&str>,
    ) {
        self.status = status.to_string();
        self.error_message = error_message.map(|s| s.to_string());
        let dur = (self.start_instant.elapsed().as_secs_f64() * 10000.0).round() / 10.0;
        self.duration_ms = Some(dur);
        let event = json!({
            "timestamp": Utc::now().to_rfc3339(),
            "log_channel": "application",
            "request_id": self.request_id,
            "workflow": self.workflow,
            "stage": if status == "FAILED" { "FAILED" } else { "COMPLETED" },
            "status": status,
            "execution_mode": execution_mode,
            "duration_ms": dur,
            "summary": summary,
            "error_message": error_message,
        });
        append_jsonl(&self.logs_dir, "application.log", &event);
        if status == "FAILED" {
            append_jsonl(&self.logs_dir, "errors.log", &event);
        }
    }

    pub fn to_value(&self) -> Value {
        json!({
            "request_id": self.request_id,
            "workflow": self.workflow,
            "started_at": self.started_at,
            "status": self.status,
            "duration_ms": self.duration_ms,
            "error_message": self.error_message,
            "agents": self.agents,
        })
    }
}

pub fn read_recent_logs(logs_dir: &Path, limit: usize, filename: Option<&str>) -> Vec<Value> {
    let files: Vec<&str> = match filename {
        Some(f) => vec![f],
        None => vec!["application.log", "agent_execution.log", "errors.log"],
    };
    let mut entries = Vec::new();
    for f in files {
        let p = logs_dir.join(f);
        if let Ok(content) = fs::read_to_string(p) {
            for line in content.lines() {
                if let Ok(v) = serde_json::from_str::<Value>(line) {
                    entries.push(v);
                }
            }
        }
    }
    entries.sort_by(|a, b| {
        let ta = a.get("timestamp").and_then(|v| v.as_str()).unwrap_or("");
        let tb = b.get("timestamp").and_then(|v| v.as_str()).unwrap_or("");
        tb.cmp(ta)
    });
    entries.truncate(limit);
    entries
}

pub fn read_logs_for_request(logs_dir: &Path, request_id: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for f in ["application.log", "agent_execution.log", "errors.log"] {
        let p = logs_dir.join(f);
        if let Ok(content) = fs::read_to_string(p) {
            for line in content.lines() {
                if let Ok(v) = serde_json::from_str::<Value>(line) {
                    if v.get("request_id").and_then(|x| x.as_str()) == Some(request_id) {
                        out.push(v);
                    }
                }
            }
        }
    }
    out
}
