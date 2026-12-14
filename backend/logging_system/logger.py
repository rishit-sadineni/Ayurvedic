"""Thread-safe structured JSONL logger with secret/PII redaction for data/logs/."""

from __future__ import annotations

import json
import os
import re
import threading
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

PROJECT_ROOT = Path(__file__).resolve().parents[2]
_WRITE_LOCK = threading.Lock()

LOG_FILES = {
    "application": "application.log",
    "agent_execution": "agent_execution.log",
    "agy_execution": "agy_execution.log",
    "errors": "errors.log",
    "integration_tests": "integration_tests.log",
}

_SENSITIVE_KEY_RE = re.compile(
    r"(token|secret|password|passwd|api_key|apikey|authorization|oauth|credential|cookie|image_bytes|raw_bytes|base64)",
    re.IGNORECASE,
)
_BEARER_RE = re.compile(r"Bearer\s+[A-Za-z0-9._\-]+", re.IGNORECASE)


def get_logs_dir(logs_dir: Path | str | None = None) -> Path:
    """Resolve the active logs directory (respects LOGS_DIR env var)."""
    if logs_dir is not None:
        target = Path(logs_dir)
    else:
        target = Path(os.environ.get("LOGS_DIR", str(PROJECT_ROOT / "data" / "logs")))
    target.mkdir(parents=True, exist_ok=True)
    return target


def sanitize_log_data(value: Any, *, key_name: str = "", max_str_len: int = 500) -> Any:
    """Recursively strip credentials, OAuth tokens, raw binary/image data, and oversize text."""
    if key_name and _SENSITIVE_KEY_RE.search(key_name):
        return "[REDACTED]"

    if isinstance(value, (bytes, bytearray)):
        return f"<bytes:{len(value)}>"

    if isinstance(value, dict):
        return {
            str(k): sanitize_log_data(v, key_name=str(k), max_str_len=max_str_len)
            for k, v in value.items()
        }

    if isinstance(value, (list, tuple)):
        return [sanitize_log_data(item, max_str_len=max_str_len) for item in value[:50]]

    if isinstance(value, str):
        cleaned = _BEARER_RE.sub("Bearer [REDACTED]", value)
        if len(cleaned) > max_str_len:
            return cleaned[:max_str_len] + "...[truncated]"
        return cleaned

    return value


def write_log_record(
    log_channel: str,
    record: dict[str, Any],
    *,
    logs_dir: Path | str | None = None,
) -> dict[str, Any]:
    """Write a single sanitized JSONL log entry to data/logs/<channel>.log."""
    filename = LOG_FILES.get(log_channel)
    if filename is None:
        raise ValueError(f"Unknown log channel '{log_channel}'. Valid: {sorted(LOG_FILES)}")

    entry: dict[str, Any] = {
        "timestamp": record.get("timestamp") or datetime.now(timezone.utc).isoformat(),
        "log_channel": log_channel,
        **sanitize_log_data(record),
    }

    target_dir = get_logs_dir(logs_dir)
    target_file = target_dir / filename
    line = json.dumps(entry, ensure_ascii=False, default=str) + "\n"

    with _WRITE_LOCK:
        with target_file.open("a", encoding="utf-8") as fh:
            fh.write(line)
    return entry


def log_application_event(record: dict[str, Any], *, logs_dir: Path | str | None = None) -> dict[str, Any]:
    return write_log_record("application", record, logs_dir=logs_dir)


def log_agent_event(record: dict[str, Any], *, logs_dir: Path | str | None = None) -> dict[str, Any]:
    return write_log_record("agent_execution", record, logs_dir=logs_dir)


def log_agy_event(record: dict[str, Any], *, logs_dir: Path | str | None = None) -> dict[str, Any]:
    return write_log_record("agy_execution", record, logs_dir=logs_dir)


def log_error_event(record: dict[str, Any], *, logs_dir: Path | str | None = None) -> dict[str, Any]:
    return write_log_record("errors", record, logs_dir=logs_dir)


def log_integration_test_event(record: dict[str, Any], *, logs_dir: Path | str | None = None) -> dict[str, Any]:
    return write_log_record("integration_tests", record, logs_dir=logs_dir)
