"""Tests for the real Antigravity CLI (`agy`) LLM and subagent orchestration service."""

from __future__ import annotations

import json
import subprocess
from pathlib import Path

import pytest
from fastapi.testclient import TestClient

from backend.api import routes
from backend.llm.agy_service import (
    AgyAuthRequiredError,
    AgyExecutionError,
    AgyLLMService,
    get_agy_status,
)
from backend.main import app
from backend.orchestrator import AyurvedicOrchestrator


def test_real_agy_binary_detected_and_status_honest():
    status = get_agy_status()
    assert status.installed is True
    assert status.executable_path is not None
    assert status.executable_path.lower().endswith("agy.exe")
    assert status.version is not None and "." in status.version


def test_agy_llm_service_parses_json_retries_and_handles_auth_error(tmp_path: Path, monkeypatch):
    monkeypatch.setenv("LOGS_DIR", str(tmp_path / "logs"))
    seen_cmds: list[list[str]] = []
    attempts = 0

    def flaky_then_ok_runner(cmd: list[str], cwd: Path, timeout: int) -> subprocess.CompletedProcess[str]:
        nonlocal attempts
        attempts += 1
        seen_cmds.append(cmd)
        if attempts == 1:
            return subprocess.CompletedProcess(cmd, 1, stdout="", stderr="transient error")
        envelope = {
            "conversation_id": "conv-123",
            "status": "SUCCESS",
            "response": '{"ok": true}',
            "structured_output": {"ok": True},
            "duration_seconds": 1.2,
            "num_turns": 1,
            "usage": {"total_tokens": 42},
        }
        return subprocess.CompletedProcess(cmd, 0, stdout=json.dumps(envelope), stderr="")

    svc = AgyLLMService(workspace_root=tmp_path, runner=flaky_then_ok_runner)
    res = svc.invoke("Hello", json_schema={"type": "object"}, model="gemini-4-hydrogen-medium")
    assert res.conversation_id == "conv-123"
    assert res.structured_output == {"ok": True}
    assert res.retry_count == 1
    assert res.model == "gemini-4-hydrogen-medium"
    assert "--output-format" in seen_cmds[0]
    assert "--json-schema" in seen_cmds[0]

    def auth_fail_runner(cmd: list[str], cwd: Path, timeout: int) -> subprocess.CompletedProcess[str]:
        return subprocess.CompletedProcess(cmd, 1, stdout="", stderr="Error: Please sign in to continue.")

    svc_unauth = AgyLLMService(workspace_root=tmp_path, runner=auth_fail_runner)
    with pytest.raises(AgyAuthRequiredError):
        svc_unauth.invoke("Hello")

    def bad_json_runner(cmd: list[str], cwd: Path, timeout: int) -> subprocess.CompletedProcess[str]:
        return subprocess.CompletedProcess(cmd, 0, stdout="not-json", stderr="")

    svc_bad = AgyLLMService(workspace_root=tmp_path, runner=bad_json_runner)
    with pytest.raises(AgyExecutionError):
        svc_bad.invoke("Hello", max_retries=0)


def test_orchestrator_agy_modes_and_honest_mock_separation(tmp_path: Path, monkeypatch):
    monkeypatch.setenv("LOGS_DIR", str(tmp_path / "logs"))
    call_idx = 0

    def orch_runner(cmd: list[str], cwd: Path, timeout: int) -> subprocess.CompletedProcess[str]:
        nonlocal call_idx
        call_idx += 1
        prompt_text = cmd[cmd.index("-p") + 1]
        if "Agent A3" in prompt_text:
            payload = {
                "explanation_summary": "Synthesized via real AGY A3 using MOCK_AGENT A4 and DEMO_DATABASE A6.",
                "additional_missing_information": [],
            }
        elif "Coordinator Agent" in prompt_text:
            payload = None
        else:
            payload = {
                "role": "worker",
                "findings": "Analyzed demo task via agy subagent.",
                "key_points": ["Demo check"],
                "missing_or_risks": ["No clinical validation"],
            }

        envelope = {
            "conversation_id": f"conv-{call_idx}",
            "status": "SUCCESS",
            "response": "Coordinator synthesis complete." if payload is None else json.dumps(payload),
            "structured_output": payload,
            "duration_seconds": 0.4,
            "num_turns": 1,
            "usage": {"total_tokens": 100},
        }
        return subprocess.CompletedProcess(cmd, 0, stdout=json.dumps(envelope), stderr="")

    svc = AgyLLMService(workspace_root=tmp_path, runner=orch_runner)
    orch = AyurvedicOrchestrator(
        db_path=tmp_path / "db.sqlite",
        artifacts_dir=tmp_path / "artifacts",
        llm_service=svc,
        logs_dir=tmp_path / "logs",
    )

    # Symptoms-only with Real AGY enabled: A5 is skipped, A4 stays honest MOCK_AGENT without fake scores, A3 is REAL_MODEL
    analysis = orch.run_analysis(
        symptoms_text="itching and redness on forearm",
        use_real_llm=True,
        model="gemini-4-hydrogen-medium",
    )
    assert analysis["execution_mode"] == "REAL_MODEL"
    assert analysis["real_agy_succeeded"] is True
    assert analysis["agents"]["a5_plant_identification"] is None
    assert analysis["agents"]["a4_symptom_identification"]["execution_mode"] == "MOCK_AGENT"
    assert analysis["agents"]["a4_symptom_identification"]["confidence_scores"] == {}
    assert analysis["agents"]["a6_symptom_plant_mapping"]["execution_mode"] == "DEMO_DATABASE"
    assert analysis["agents"]["a3_explainable_ai"]["execution_mode"] == "REAL_MODEL"
    assert analysis["agents"]["a3_explainable_ai"]["selected_model"] == "gemini-4-hydrogen-medium"

    multi = orch.run_agy_orchestration(
        prompt="Evaluate Neem vs Turmeric demo safety records",
        subagent_roles=["symptom_analyst", "safety_auditor"],
        model="gemini-4-hydrogen-medium",
    )
    assert multi["execution_flow"] == [
        "Coordinator",
        "Subagent:symptom_analyst",
        "Subagent:safety_auditor",
        "Coordinator:Synthesize",
    ]
    assert len(multi["subagent_results"]) == 2
    assert multi["coordinator_result"]["response"] == "Coordinator synthesis complete."

    # Strict mode raises error instead of silently returning mock as real
    def fail_auth(cmd: list[str], cwd: Path, timeout: int) -> subprocess.CompletedProcess[str]:
        return subprocess.CompletedProcess(cmd, 1, stdout="", stderr="Please sign in")

    orch_unauth = AyurvedicOrchestrator(
        db_path=tmp_path / "db2.sqlite",
        artifacts_dir=tmp_path / "artifacts2",
        llm_service=AgyLLMService(workspace_root=tmp_path, runner=fail_auth),
        logs_dir=tmp_path / "logs2",
    )
    with pytest.raises(AgyAuthRequiredError):
        orch_unauth.run_analysis(symptoms_text="itching", use_real_llm=True, strict_real_llm=True)

    # Explicit non-strict fallback labels execution_mode=FALLBACK_RESPONSE and real_agy_succeeded=False
    fallback_res = orch_unauth.run_analysis(symptoms_text="itching", use_real_llm=True, strict_real_llm=False)
    assert fallback_res["execution_mode"] == "FALLBACK_RESPONSE"
    assert fallback_res["real_agy_succeeded"] is False
    assert fallback_res["llm_error"]


def test_agy_api_endpoints(tmp_path: Path, monkeypatch):
    monkeypatch.setenv("LOGS_DIR", str(tmp_path / "logs"))

    def fail_auth(cmd: list[str], cwd: Path, timeout: int) -> subprocess.CompletedProcess[str]:
        return subprocess.CompletedProcess(cmd, 1, stdout="", stderr="Please sign in")

    orch_unauth = AyurvedicOrchestrator(
        db_path=tmp_path / "db.sqlite",
        artifacts_dir=tmp_path / "artifacts",
        llm_service=AgyLLMService(workspace_root=tmp_path, runner=fail_auth),
        logs_dir=tmp_path / "logs",
    )
    monkeypatch.setattr(routes, "get_orchestrator", lambda: orch_unauth)

    client = TestClient(app)

    st = client.get("/api/v1/llm/agy/status")
    assert st.status_code == 200
    assert st.json()["installed"] is True

    resp_503 = client.post("/api/v1/orchestrate/agy", json={"prompt": "Test subagents"})
    assert resp_503.status_code == 503
    assert resp_503.json()["detail"]["error"] == "agy_authentication_required"

    analyze_503 = client.post(
        "/api/v1/analyze",
        data={"symptoms_text": "itching", "use_real_llm": "true", "strict_real_llm": "true"},
    )
    assert analyze_503.status_code == 503
    assert analyze_503.json()["detail"]["error"] == "agy_authentication_required"
