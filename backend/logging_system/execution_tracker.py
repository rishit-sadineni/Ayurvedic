"""Per-request and per-agent execution state tracker writing structured JSONL logs."""

from __future__ import annotations

import json
import threading
import time
import uuid
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

from .logger import (
    get_logs_dir,
    log_agent_event,
    log_agy_event,
    log_application_event,
    log_error_event,
    sanitize_log_data,
)

VALID_STAGES = frozenset({
    "STARTED",
    "INPUT_RECEIVED",
    "PROCESSING",
    "COMPLETED",
    "FAILED",
    "OUTPUT_RETURNED",
})

VALID_EXECUTION_MODES = frozenset({
    "REAL_MODEL",
    "REAL_AGENT",
    "MOCK_AGENT",
    "DEMO_DATABASE",
    "FALLBACK_RESPONSE",
    "SKIPPED",
})

_SNAPSHOT_LOCK = threading.Lock()


class ExecutionTracker:
    """Tracks request-level metadata and stage transitions across A1..A6."""

    def __init__(
        self,
        *,
        workflow: str,
        real_agy_enabled: bool,
        agy_auth_status: str = "unknown",
        agy_executable_path: str | None = None,
        agy_version: str | None = None,
        selected_model: str | None = None,
        request_id: str | None = None,
        logs_dir: Path | str | None = None,
    ) -> None:
        self.request_id = request_id or f"req_{uuid.uuid4().hex[:12]}"
        self.workflow = workflow
        self.real_agy_enabled = real_agy_enabled
        self.agy_auth_status = agy_auth_status
        self.agy_executable_path = agy_executable_path
        self.agy_version = agy_version
        self.selected_model = selected_model
        self.logs_dir = Path(logs_dir) if logs_dir is not None else None

        self.started_at = datetime.now(timezone.utc).isoformat()
        self._start_mono = time.perf_counter()
        self.ended_at: str | None = None
        self.duration_ms: float | None = None
        self.status: str = "RUNNING"
        self.input_validation_status: str = "PENDING"
        self.output_status: str = "PENDING"
        self.fallback_used: bool = False
        self.error_message: str | None = None
        self.retry_count: int = 0

        self._agents: dict[str, dict[str, Any]] = {}
        self._agent_timers: dict[str, float] = {}
        self._timeline: list[dict[str, Any]] = []
        self._lock = threading.Lock()

        self._record_application(stage="STARTED", status="RUNNING", summary="Request started")
        self._save_snapshot()

    def _base_fields(self) -> dict[str, Any]:
        return {
            "request_id": self.request_id,
            "workflow": self.workflow,
            "real_agy_enabled": self.real_agy_enabled,
            "agy_auth_status": self.agy_auth_status,
            "agy_executable_path": self.agy_executable_path,
            "agy_version": self.agy_version,
            "selected_model": self.selected_model,
        }

    def _record_application(
        self,
        *,
        stage: str,
        status: str,
        summary: str,
        execution_mode: str | None = None,
        error_message: str | None = None,
    ) -> None:
        log_application_event(
            {
                **self._base_fields(),
                "stage": stage,
                "status": status,
                "input_validation_status": self.input_validation_status,
                "output_status": self.output_status,
                "execution_mode": execution_mode,
                "fallback_used": self.fallback_used,
                "error_message": error_message,
                "retry_count": self.retry_count,
                "duration_ms": self.duration_ms,
                "summary": summary,
            },
            logs_dir=self.logs_dir,
        )

    def set_workflow(self, workflow: str) -> None:
        with self._lock:
            self.workflow = workflow
        self._save_snapshot()

    def set_validation_status(self, status: str) -> None:
        with self._lock:
            self.input_validation_status = status
        self._save_snapshot()

    def record_agent_stage(
        self,
        agent_name: str,
        stage: str,
        *,
        execution_mode: str = "REAL_AGENT",
        input_validation_status: str | None = None,
        output_status: str | None = None,
        fallback_used: bool = False,
        error_message: str | None = None,
        retry_count: int = 0,
        summary: str = "",
        extra: dict[str, Any] | None = None,
    ) -> None:
        """Record an agent stage transition and persist to agent_execution.log (+ errors.log if failed)."""
        if stage not in VALID_STAGES:
            raise ValueError(f"Invalid agent stage '{stage}'.")
        if execution_mode not in VALID_EXECUTION_MODES:
            raise ValueError(f"Invalid execution_mode '{execution_mode}'.")

        now_iso = datetime.now(timezone.utc).isoformat()
        now_mono = time.perf_counter()

        with self._lock:
            entry = self._agents.setdefault(
                agent_name,
                {
                    "agent_name": agent_name,
                    "status": "Waiting",
                    "stages": [],
                    "start_time": None,
                    "end_time": None,
                    "duration_ms": None,
                    "execution_mode": execution_mode,
                    "fallback_used": False,
                    "error_message": None,
                    "retry_count": 0,
                    "summary": "",
                },
            )
            if stage == "STARTED":
                entry["start_time"] = now_iso
                entry["status"] = "Running"
                self._agent_timers[agent_name] = now_mono
            elif stage in {"INPUT_RECEIVED", "PROCESSING"}:
                if entry["start_time"] is None:
                    entry["start_time"] = now_iso
                    self._agent_timers[agent_name] = now_mono
                entry["status"] = "Running"
            elif stage == "COMPLETED":
                entry["end_time"] = now_iso
                start_m = self._agent_timers.get(agent_name)
                entry["duration_ms"] = round((now_mono - start_m) * 1000.0, 2) if start_m is not None else 0.0
                entry["status"] = "Mock" if execution_mode in {"MOCK_AGENT", "FALLBACK_RESPONSE"} else "Completed"
            elif stage == "FAILED":
                entry["end_time"] = now_iso
                start_m = self._agent_timers.get(agent_name)
                entry["duration_ms"] = round((now_mono - start_m) * 1000.0, 2) if start_m is not None else 0.0
                entry["status"] = "Failed"
                self.error_message = error_message or self.error_message
            elif stage == "OUTPUT_RETURNED":
                if entry["end_time"] is None:
                    entry["end_time"] = now_iso
                    start_m = self._agent_timers.get(agent_name)
                    entry["duration_ms"] = round((now_mono - start_m) * 1000.0, 2) if start_m is not None else 0.0
                if execution_mode == "SKIPPED":
                    entry["status"] = "Skipped"
                elif entry["status"] == "Running":
                    entry["status"] = "Mock" if execution_mode in {"MOCK_AGENT", "FALLBACK_RESPONSE"} else "Completed"

            entry["execution_mode"] = execution_mode
            entry["fallback_used"] = fallback_used
            if fallback_used:
                self.fallback_used = True
            if error_message:
                entry["error_message"] = error_message
            entry["retry_count"] = max(int(entry["retry_count"]), retry_count)
            self.retry_count = max(self.retry_count, retry_count)
            if summary:
                entry["summary"] = summary
            entry["stages"].append({"stage": stage, "timestamp": now_iso, "summary": summary})

            log_record = {
                **self._base_fields(),
                "timestamp": now_iso,
                "agent_name": agent_name,
                "stage": stage,
                "agent_start_time": entry["start_time"],
                "agent_end_time": entry["end_time"],
                "duration_ms": entry["duration_ms"],
                "execution_status": entry["status"],
                "input_validation_status": input_validation_status or self.input_validation_status,
                "output_status": output_status or ("FAILED" if stage == "FAILED" else "OK"),
                "execution_mode": execution_mode,
                "fallback_used": fallback_used,
                "error_message": error_message,
                "retry_count": entry["retry_count"],
                "summary": summary,
                "extra": sanitize_log_data(extra or {}),
            }
            self._timeline.append(log_record)

        log_agent_event(log_record, logs_dir=self.logs_dir)
        if stage == "FAILED" or error_message:
            log_error_event(log_record, logs_dir=self.logs_dir)
        self._save_snapshot()

    def record_agy_call(
        self,
        *,
        agent_name: str,
        model: str | None,
        status: str,
        duration_ms: float | None,
        exit_code: int | None,
        retry_count: int = 0,
        conversation_id: str | None = None,
        usage: dict[str, Any] | None = None,
        error_message: str | None = None,
        response_chars: int = 0,
    ) -> None:
        """Record an AGY CLI invocation to agy_execution.log (and errors.log on failure)."""
        record = {
            **self._base_fields(),
            "agent_name": agent_name,
            "selected_model": model or self.selected_model,
            "status": status,
            "execution_mode": "REAL_MODEL" if status == "SUCCESS" else "FAILED",
            "duration_ms": duration_ms,
            "exit_code": exit_code,
            "retry_count": retry_count,
            "conversation_id": conversation_id,
            "usage": usage or {},
            "response_chars": response_chars,
            "fallback_used": False,
            "error_message": error_message,
        }
        log_agy_event(record, logs_dir=self.logs_dir)
        if error_message or status != "SUCCESS":
            log_error_event(record, logs_dir=self.logs_dir)

    def finish(
        self,
        *,
        status: str,
        output_status: str,
        execution_mode: str,
        error_message: str | None = None,
        summary: str = "",
    ) -> None:
        """Finalize request timing and write completion record to application.log."""
        with self._lock:
            self.ended_at = datetime.now(timezone.utc).isoformat()
            self.duration_ms = round((time.perf_counter() - self._start_mono) * 1000.0, 2)
            self.status = status
            self.output_status = output_status
            if error_message:
                self.error_message = error_message

        self._record_application(
            stage="COMPLETED" if status == "COMPLETED" else "FAILED",
            status=status,
            execution_mode=execution_mode,
            error_message=error_message,
            summary=summary,
        )
        if error_message:
            log_error_event(
                {
                    **self._base_fields(),
                    "agent_name": "Orchestrator",
                    "status": status,
                    "duration_ms": self.duration_ms,
                    "error_message": error_message,
                    "summary": summary,
                },
                logs_dir=self.logs_dir,
            )
        self._save_snapshot()

    def to_dict(self) -> dict[str, Any]:
        with self._lock:
            return {
                "request_id": self.request_id,
                "workflow": self.workflow,
                "real_agy_enabled": self.real_agy_enabled,
                "agy_auth_status": self.agy_auth_status,
                "agy_executable_path": self.agy_executable_path,
                "agy_version": self.agy_version,
                "selected_model": self.selected_model,
                "started_at": self.started_at,
                "ended_at": self.ended_at,
                "duration_ms": self.duration_ms,
                "status": self.status,
                "input_validation_status": self.input_validation_status,
                "output_status": self.output_status,
                "fallback_used": self.fallback_used,
                "error_message": self.error_message,
                "retry_count": self.retry_count,
                "agents": dict(self._agents),
                "timeline": list(self._timeline),
            }

    def _save_snapshot(self) -> None:
        exec_dir = get_logs_dir(self.logs_dir) / "executions"
        exec_dir.mkdir(parents=True, exist_ok=True)
        path = exec_dir / f"{self.request_id}.json"
        payload = json.dumps(self.to_dict(), indent=2, ensure_ascii=False, default=str)
        with _SNAPSHOT_LOCK:
            path.write_text(payload, encoding="utf-8")
