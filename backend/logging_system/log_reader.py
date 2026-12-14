"""Safe structured JSONL log reader for log viewer API endpoints and debug loops."""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

from .logger import LOG_FILES, get_logs_dir

SAFE_REQUEST_ID_RE = re.compile(r"^[A-Za-z0-9_-]{4,64}$")


def _read_jsonl_tail(file_path: Path, limit: int = 100) -> list[dict[str, Any]]:
    if not file_path.is_file():
        return []
    lines = file_path.read_text(encoding="utf-8", errors="replace").splitlines()
    entries: list[dict[str, Any]] = []
    for raw in lines[-limit:]:
        raw = raw.strip()
        if not raw:
            continue
        try:
            entries.append(json.loads(raw))
        except json.JSONDecodeError:
            entries.append({"raw": raw, "parse_error": True})
    return entries


def get_recent_logs(
    limit: int = 50,
    channel: str | None = None,
    logs_dir: Path | str | None = None,
) -> dict[str, Any]:
    """Return recent structured JSONL log entries across channels or for one channel."""
    base = get_logs_dir(logs_dir)
    if channel is not None:
        if channel not in LOG_FILES:
            raise ValueError(f"Unknown log channel '{channel}'.")
        entries = _read_jsonl_tail(base / LOG_FILES[channel], limit=limit)
        return {"channel": channel, "count": len(entries), "entries": entries}

    combined: list[dict[str, Any]] = []
    for ch, fname in LOG_FILES.items():
        combined.extend(_read_jsonl_tail(base / fname, limit=limit))
    combined.sort(key=lambda item: str(item.get("timestamp", "")), reverse=True)
    sliced = combined[:limit]
    return {"channel": "all", "count": len(sliced), "entries": sliced}


def get_logs_for_request(
    request_id: str,
    logs_dir: Path | str | None = None,
) -> dict[str, Any]:
    """Return all chronological log records linked to a given request_id."""
    if not SAFE_REQUEST_ID_RE.match(request_id):
        raise ValueError("Invalid request_id format.")
    base = get_logs_dir(logs_dir)
    matched: list[dict[str, Any]] = []
    for fname in LOG_FILES.values():
        path = base / fname
        if not path.is_file():
            continue
        for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
            if request_id not in line:
                continue
            try:
                obj = json.loads(line)
            except json.JSONDecodeError:
                continue
            if obj.get("request_id") == request_id:
                matched.append(obj)
    matched.sort(key=lambda item: str(item.get("timestamp", "")))
    return {"request_id": request_id, "count": len(matched), "entries": matched}


def get_error_logs(
    limit: int = 50,
    logs_dir: Path | str | None = None,
) -> dict[str, Any]:
    """Return recent entries from errors.log."""
    base = get_logs_dir(logs_dir)
    entries = _read_jsonl_tail(base / LOG_FILES["errors"], limit=limit)
    entries.reverse()
    return {"count": len(entries), "entries": entries}


def get_execution_trace(
    request_id: str,
    logs_dir: Path | str | None = None,
) -> dict[str, Any]:
    """Return the persisted ExecutionTracker snapshot for a request_id."""
    if not SAFE_REQUEST_ID_RE.match(request_id):
        raise ValueError("Invalid request_id format.")
    path = (get_logs_dir(logs_dir) / "executions" / f"{request_id}.json").resolve()
    if not path.is_file():
        raise FileNotFoundError(f"Execution trace for '{request_id}' not found.")
    return json.loads(path.read_text(encoding="utf-8"))
