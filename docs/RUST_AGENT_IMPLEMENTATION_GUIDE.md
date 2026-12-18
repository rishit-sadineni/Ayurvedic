# Rust Agent Pipeline Implementation Guide (`A1`, `A2`, `A4`, `M2 Option A`, & Input API)

This guide documents the Rust agent pipeline modules (`A1`, `A2`, `A4`, `M2 Option A`), tests, API integrations, and PowerShell commands on branch `feature/rust-agent-pipeline`.

> **Educational & Safety Notice:** This prototype provides botanical and educational decision-support only. It does **not** perform confirmed medical diagnoses, generate personalized medication dosages, or recommend ingestion treatments.

---

## 1. Summary of Completed Modules

| Module | File(s) | Purpose |
|---|---|---|
| **A1 — Input Processing** | `rust-backend/src/agents/a1.rs`, `rust-backend/src/bin/test_a1_cli.rs` | Validates images (size `<= 10 MB`, MIME type, magic bytes, minimum `16x16` dimensions), checks basic image quality (resolution, brightness, contrast, sharpness), normalizes text whitespace while preserving `original_text`, generates unique `req_...` IDs, and routes modalities (`plant_only`, `symptoms_only`, `combined`, `botanical_query`, `general_chat`, `external_research`, `invalid`). |
| **A2 — Context & Preprocessing** | `rust-backend/src/agents/a2.rs` | Produces separate preprocessed PNG copies (`224x224` for BioCLIP 2.5, `288x288` from `322` short edge for DenseNet201) without mutating originals, prepares lowercase alphanumeric text, extracts strictly non-inventive context (`body_locations`, `reported_duration`, `reported_severity`, `associated_cues`, optional `context_json`), and separates `raw_evidence`, `derived_information`, and `inferred_information`. |
| **A4 — Evidence Fusion (+ M2 Option A)** | `rust-backend/src/agents/a4_fusion.rs`, `rust-backend/src/agents/a4.rs` | Implements `SymptomEvidenceProvider` (`DatasetSymptomFallbackProvider` over `symptom_text_dataset/metadata.csv` + future `PreExtractedLlmSymptomProvider`) and `SkinClassifierProvider` (wrapping M3 `SkinEngine`), fuses available modalities with thresholds & conflict detection, surfaces uncertainty/missing-modality flags, and enforces medical disclaimers. |
| **API & Orchestration** | `rust-backend/src/api/routes.rs`, `rust-backend/src/orchestrator.rs` | Supports `context_json` on `POST /api/v1/analyze` and `POST /api/v1/chat`, configures a `25 MB` multipart body limit, returns HTTP `400` (invalid input), `413` (`Payload Too Large`), and `503` (unavailable ONNX engine) cleanly, and preserves all `frontend/index.html` contracts. |
| **Integration Tests** | `rust-backend/tests/agent_pipeline_tests.rs` | End-to-end tests for `/api/v1/analyze`, `context_json`, `/api/v1/artifacts/{id}`, `/api/v1/chat`, `frontend/index.html` serving, and `400`/`413`/`503` status codes. |

---

## 2. Dependencies & Windows Setup

Required tools (installed on this machine):
- **Rust GNU Toolchain:** `Rustlang.Rust.GNU` (`rustc 1.100.1`, `cargo 1.100.1`)
- **MinGW-w64 C Toolchain:** `BrechtSanders.WinLibs.POSIX.MSVCRT` (`gcc 16.2.0`, required by `libsqlite3-sys` and `ring`)
- **Rust Crates (`rust-backend/Cargo.toml`):** `axum`, `tokio`, `tower-http`, `serde`, `serde_json`, `image`, `ndarray`, `ort`, `sqlx`, `csv`, `regex`, `sha2`, `uuid`, `chrono`, `thiserror`, `tempfile` (cached offline via `cargo fetch --locked`).

If you open a **new PowerShell window**, add Rust & MinGW-w64 to `PATH` for that session first:

```powershell
$winlibs = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\BrechtSanders.WinLibs*" -Directory | Select-Object -First 1 -ExpandProperty FullName
$env:PATH = "C:\Program Files\Rust stable GNU 1.100\bin;$winlibs\mingw64\bin;$env:PATH"
rustc --version
cargo --version
```

---

## 3. How to Run Tests (PowerShell)

Open PowerShell in `<repo-root>\rust-backend` (after setting `PATH` above):

```powershell
# 1. Run all unit tests for A1 (11 tests), A2 (4 tests), and A4 (6 tests)
cargo test --offline --lib -- --nocapture

# 2. Run the agent pipeline API integration tests (3 tests)
cargo test --offline --test agent_pipeline_tests -- --nocapture

# 3. Run existing backend tests (skipping the live ONNX test if onnxruntime.dll is absent)
cargo test --offline --test integration_tests -- --skip test_full_real_onnx_models_plant_skin_combined_and_followup --nocapture
```

### Test A1 Independently with Dummy or Sample Inputs

```powershell
# Symptom text only
cargo run --offline --bin test_a1_cli -- --text "  itching   and redness on my forearm  "

# Plant + Skin sample images + text
cargo run --offline --bin test_a1_cli -- --plant ..\samples\neem_leaf_LEAF_03829.jpg --skin ..\samples\eczema_skin_SKIN_00007.jpg --text "itchy scaly rash for 5 days"
```

---

## 4. How to Run the Backend Server Locally

From `<repo-root>\rust-backend`:

```powershell
$env:AYURVEDIC_PROJECT_ROOT = (Resolve-Path "..").Path
cargo run --offline --bin ayurvedic-rust-backend
```

Then open in your browser:
- **Chat UI:** `http://127.0.0.1:8000/`
- **Health Check:** `http://127.0.0.1:8000/api/v1/health`
- **API Endpoint List:** `http://127.0.0.1:8000/docs`

### Example `POST /api/v1/analyze` Request (PowerShell)

```powershell
Invoke-RestMethod -Uri "http://127.0.0.1:8000/api/v1/analyze" -Method Post -Form @{
    symptom_text = "Severe itchy red rash on my forearm for 5 days"
    context_json = '{"age_group":"adult"}'
} | ConvertTo-Json -Depth 6
```

Expected fields in the JSON response:
- `request_id` (`"req_..."`), `artifact_id` (`"run_..."`), `routing_mode` (`"symptoms_only"`), `execution_flow` (`["A1", "A2", "A4", "A6", "A3"]`)
- `agents.a1_input_processing` (`valid: true`, `available_modalities`, `original_text`, `normalized_text`)
- `agents.a2_detail_analysis.evidence_layers` (`raw_evidence`, `derived_information`, `inferred_information`)
- `symptom_analysis.fusion_report` (`status`, `possible_conditions`, `uncertainty_flags`, `conflicting_evidence_warnings`, `missing_modalities`, `disclaimer`)

---

## 5. Streaming, Cancellation, Rich History & Notes

1. **Real-Time SSE Streaming & Cancellation:**
   - `POST /api/v1/chat/stream` streams real-time Server-Sent Events (`started`, `stage`, `done`, `cancelled`, `error`) to `frontend/index.html` while `POST /api/v1/chat/cancel/{request_id}` cancels active runs cleanly before persisting incomplete history.
   - The composer button switches to a Stop button while an analysis is in progress.
2. **Rich Card Session Persistence:**
   - `conversation_messages.metadata_json` in SQLite persists attachment summaries and structured cards (`plant_identification`, `symptom_analysis`, `knowledge_mapping`, `sources`, `safety_notices`) without storing raw image bytes permanently, and `GET /api/v1/chat/history` restores them on reload.
3. **Local ONNX Runtime & Zero External API Mode:**
   - `bioclip_2_5_ayurvedic/models/onnx/` (`bioclip25_visual.onnx`, `bioclip25_text.onnx`) and `skin_condition_dataset/models/onnx/skin_densenet201.onnx` load directly in Rust (`ort`), alongside `DatasetSymptomFallbackProvider` (1,700-record `symptom_text_dataset`), shared `ood_local`, deterministic QA, and public web search without any external LLM API keys.
4. **Frontend Integration:**
   - The single-page web UI lives at `frontend/index.html` (vanilla HTML/CSS/JS) with zero login/registration routes.
