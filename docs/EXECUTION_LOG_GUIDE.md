# Execution Log & Debugging Guide

This guide documents the central structured logging system (`backend/logging_system/`) for the **Ayurvedic Medicinal Plant Identification System (DEMO MODE)**.

---

## 1. Architecture & Components

| File | Purpose |
|---|---|
| `backend/logging_system/logger.py` | Thread-safe JSONL writer and secret/PII sanitizer (`sanitize_log_data`) writing to `data/logs/` |
| `backend/logging_system/execution_tracker.py` | Per-request & per-agent state machine tracking `STARTED`, `INPUT_RECEIVED`, `PROCESSING`, `COMPLETED`/`FAILED`, `OUTPUT_RETURNED`, timings, retries, and saving `data/logs/executions/<request_id>.json` |
| `backend/logging_system/log_reader.py` | Safe read/filter helpers for recent logs, per-request traces, and error logs |

---

## 2. Log Channels (`data/logs/`)

| Log File | Contents |
|---|---|
| `application.log` | Request start/completion lifecycle, workflow routing, overall `execution_mode`, total `duration_ms` |
| `agent_execution.log` | Per-agent stage transitions (`A1`, `A2`, `A4`, `A5`, `A6`, `A3`, `Subagent:*`, `Coordinator`) with timestamps and durations |
| `agy_execution.log` | Every real `agy -p` invocation: executable path, `selected_model`, `exit_code`, `retry_count`, `conversation_id`, token usage, duration |
| `errors.log` | Failed stages, validation errors, AGY timeouts/errors, and external research failures |
| `integration_tests.log` | Automated end-to-end integration test records |

---

## 3. Explicit Execution Modes

Every agent and request explicitly declares its execution mode so mock outputs are never disguised as real models:

- `REAL_MODEL`: Actual `agy` CLI headless LLM invocation (e.g., `A3` explanation synthesis, multi-subagent orchestration) or connected external ML module (`external_a4.py` / `external_a5.py`).
- `REAL_AGENT`: Real deterministic Python validation/preparation logic (`A1`, `A2`, `WebsiteReader`).
- `MOCK_AGENT`: Clearly labelled mock adapter when external A4/A5 ML models or DSH-only tools are unavailable in this environment.
- `DEMO_DATABASE`: Dataset 4 SQLite demo records (`A6`).
- `FALLBACK_RESPONSE`: Explicit fallback when `strict_real_llm=false` after an AGY failure (never labelled `REAL AGY ACTIVE`).
- `SKIPPED`: Agent intentionally bypassed by routing (e.g., `A5` skipped for `symptoms_only`; `A4` skipped for `plant_only`).

---

## 4. Security & Privacy Rules

- `sanitize_log_data()` automatically replaces values for keys matching `token`, `secret`, `password`, `api_key`, `authorization`, `oauth`, `credential`, `cookie`, `image_bytes`, `raw_bytes`, and `base64` with `[REDACTED]`.
- `Bearer ...` strings are redacted.
- Raw image bytes and unnecessary private symptom details are never written to logs; only safe counts/summaries (e.g., `symptoms_chars`, `token_count`) are logged.

---

## 5. Log Viewer HTTP Endpoints

| Endpoint | Description |
|---|---|
| `GET /api/v1/logs/recent?limit=50&channel=...` | Latest structured JSONL entries across all channels or one specific channel (`application`, `agent_execution`, `agy_execution`, `errors`, `integration_tests`) |
| `GET /api/v1/logs/{request_id}` | Chronological timeline of every log event correlated to `request_id` |
| `GET /api/v1/logs/errors?limit=50` | Most recent errors from `errors.log` |
| `GET /api/v1/execution/{request_id}` | Complete per-request & per-agent execution snapshot (`Waiting` / `Running` / `Completed` / `Failed` / `Mock` / `Skipped`) |

In the Chatbox UI (`frontend/index.html`), the **Live Execution Status** and **LIVE EXECUTION LOGS** sidebar sections automatically update after each request.
