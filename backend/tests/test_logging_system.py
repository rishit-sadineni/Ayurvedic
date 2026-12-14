"""Tests for central structured JSONL logging, redaction, and log viewer endpoints."""

from __future__ import annotations

from pathlib import Path

from fastapi.testclient import TestClient

from backend.api import routes
from backend.logging_system.execution_tracker import ExecutionTracker
from backend.logging_system.log_reader import (
    get_error_logs,
    get_execution_trace,
    get_logs_for_request,
    get_recent_logs,
)
from backend.logging_system.logger import LOG_FILES, sanitize_log_data
from backend.main import app
from backend.orchestrator import AyurvedicOrchestrator


def test_log_sanitization_strips_secrets_and_bytes():
    dirty = {
        "oauth_token": "ya29.secret-token",
        "api_key": "sk-123456",
        "Authorization": "Bearer abc.def.ghi",
        "image_bytes": b"\x89PNG\r\n\x1a\n",
        "nested": {"password": "hunter2", "safe": "ok"},
    }
    clean = sanitize_log_data(dirty)
    assert clean["oauth_token"] == "[REDACTED]"
    assert clean["api_key"] == "[REDACTED]"
    assert clean["Authorization"] == "[REDACTED]"
    assert clean["image_bytes"] == "[REDACTED]"
    assert clean["nested"]["password"] == "[REDACTED]"
    assert clean["nested"]["safe"] == "ok"


def test_execution_tracker_and_log_readers(tmp_path: Path):
    logs_dir = tmp_path / "logs"
    tracker = ExecutionTracker(
        workflow="symptoms_only",
        real_agy_enabled=True,
        agy_auth_status="google_oauth",
        agy_executable_path="C:\\agy.exe",
        agy_version="1.5.30",
        selected_model="gemini-4-hydrogen-medium",
        logs_dir=logs_dir,
    )
    tracker.record_agent_stage("A1", "STARTED", execution_mode="REAL_AGENT", summary="A1 start")
    tracker.record_agent_stage("A1", "COMPLETED", execution_mode="REAL_AGENT", summary="A1 done")
    tracker.record_agent_stage(
        "A3",
        "FAILED",
        execution_mode="REAL_MODEL",
        error_message="Simulated timeout",
        retry_count=1,
        summary="A3 failed",
    )
    tracker.finish(
        status="FAILED",
        output_status="AGY_ERROR",
        execution_mode="FAILED",
        error_message="Simulated timeout",
        summary="Request failed",
    )

    assert (logs_dir / LOG_FILES["application"]).is_file()
    assert (logs_dir / LOG_FILES["agent_execution"]).is_file()
    assert (logs_dir / LOG_FILES["errors"]).is_file()

    recent = get_recent_logs(limit=20, logs_dir=logs_dir)
    assert recent["count"] >= 4

    req_logs = get_logs_for_request(tracker.request_id, logs_dir=logs_dir)
    assert req_logs["request_id"] == tracker.request_id
    assert req_logs["count"] >= 4

    err_logs = get_error_logs(limit=10, logs_dir=logs_dir)
    assert err_logs["count"] >= 1

    trace = get_execution_trace(tracker.request_id, logs_dir=logs_dir)
    assert trace["status"] == "FAILED"
    assert trace["agents"]["A1"]["status"] == "Completed"
    assert trace["agents"]["A3"]["status"] == "Failed"
    assert trace["retry_count"] == 1


def test_log_viewer_api_endpoints(tmp_path: Path, monkeypatch):
    logs_dir = tmp_path / "logs"
    orch = AyurvedicOrchestrator(
        db_path=tmp_path / "db.sqlite",
        artifacts_dir=tmp_path / "artifacts",
        logs_dir=logs_dir,
    )
    monkeypatch.setattr(routes, "get_orchestrator", lambda: orch)

    client = TestClient(app)
    res = client.post("/api/v1/analyze", data={"symptoms_text": "itching and redness"})
    assert res.status_code == 200
    req_id = res.json()["request_id"]

    r_recent = client.get("/api/v1/logs/recent?limit=20")
    assert r_recent.status_code == 200
    assert r_recent.json()["count"] >= 1

    r_req = client.get(f"/api/v1/logs/{req_id}")
    assert r_req.status_code == 200
    assert r_req.json()["request_id"] == req_id
    assert r_req.json()["count"] >= 5

    r_exec = client.get(f"/api/v1/execution/{req_id}")
    assert r_exec.status_code == 200
    trace = r_exec.json()
    assert trace["agents"]["A5"]["status"] == "Skipped"
    assert trace["agents"]["A4"]["execution_mode"] == "MOCK_AGENT"
    assert trace["agents"]["A6"]["execution_mode"] == "DEMO_DATABASE"

    r_err = client.get("/api/v1/logs/errors")
    assert r_err.status_code == 200
