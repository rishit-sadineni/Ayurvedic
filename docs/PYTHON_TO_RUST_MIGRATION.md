# Python-to-Rust Backend Migration Mapping

This document maps every existing Python module, agent, dataset loader, ML model pipeline, API route, and tool in `backend/` to its equivalent Rust module in `rust-backend/`.

> **Migration Safety Rule:** The existing Python backend (`backend/`) remains intact and unmodified as a reference baseline until the Rust backend passes all functional, model-parity, and frontend integration tests.

---

## 1. Module-by-Module Mapping

| Python Module | Responsibility | Rust Target (`rust-backend/`) | Key Rust Crates |
|---|---|---|---|
| `backend/main.py` | FastAPI app, CORS, static UI serving, startup warmup | `src/main.rs`, `src/lib.rs` | `axum`, `tokio`, `tower-http`, `tracing` |
| `backend/api/schemas.py` | Pydantic request/response contracts | `src/api/schemas.rs` | `serde`, `serde_json` |
| `backend/api/routes.py` | `/api/v1/*` endpoints (multipart chat, JSON chat, analyze, research, health, logs, artifacts) | `src/api/routes.rs` | `axum` (`Multipart`, `Json`, `Path`, `Query`) |
| `backend/orchestrator.py` | Intelligent routing across General QA, Botanical, Symptoms, Plant, Combined, Research | `src/orchestrator.rs` | `tokio`, `uuid`, `chrono` |
| `backend/agents/a1_input_processing.py` | Image validation, brightness/contrast diagnostics, symptom tokenization, intent routing | `src/agents/a1.rs` | `image`, `regex`, `sha2` |
| `backend/agents/a2_detail_analysis.py` | Model-exact preprocessing (`224×224` BioCLIP, `288×288` DenseNet201) and real byte/temp-path handoff | `src/agents/a2.rs` | `image`, `ndarray`, `tempfile` |
| `backend/agents/a3_explainable_ai.py` | Deterministic explanation assembly, confidence/uncertainty formatting, source attribution | `src/agents/a3.rs` | `serde`, `serde_json` |
| `backend/agents/external_a4.py` & `a4_a5_adapters.py` | DenseNet201 ONNX 2-view TTA skin inference + `symptom_text_dataset` structured retrieval | `src/agents/a4.rs`, `src/models/skin.rs` | `ort`, `ndarray`, `image` |
| `backend/agents/external_a5.py` & `a4_a5_adapters.py` | BioCLIP 2.5 Huge 391-class plant inference + zero-shot non-plant domain check | `src/agents/a5.rs`, `src/models/bioclip.rs` | `ort`, `ndarray`, `image`, `regex` |
| `backend/agents/a6_symptom_plant_mapping.py` | Sourced symptom-to-plant mapping and clinical safety checks | `src/agents/a6.rs` | `csv`, `serde` |
| `backend/knowledge/ayurvedic_knowledge.py`, `leaf_catalog.py`, `database.py`, `retrieval.py`, `schema.py` | Load 391 species, 4,993 leaf rows, 1,700 symptom rows, 12 skin classes; SQLite conversation & artifact persistence | `src/knowledge/mod.rs`, `src/db/mod.rs` | `csv`, `sqlx` (`sqlite`) |
| `backend/llm/llm_service.py` (replaced external LLM with deterministic QA) | Conversation history + deterministic local QA (arithmetic, greetings, identity, programming KB, botanical QA + web fallback) | `src/qa/mod.rs`, `src/db/mod.rs` | `sqlx`, `regex` |
| `backend/tools/web_search_tool.py`, `website_reader_tool.py`, `tool_registry.py`, `tool_status.py` | Public DuckDuckGo/Wikipedia search, HTML extraction, URL/SSRF validation, PII query sanitization | `src/tools/web_search.rs`, `src/tools/website_reader.rs`, `src/tools/mod.rs` | `reqwest`, `scraper`, `url` |
| `backend/logging_system/execution_tracker.py`, `logger.py`, `log_reader.py` | Structured JSONL logs, secret/byte redaction, per-request traces | `src/logging/mod.rs` | `tracing`, `tracing-subscriber`, `serde_json` |

---

## 2. Models & Datasets Mapping

1. **DenseNet201 Skin Classifier (`skin_condition_dataset/`):**
   - ONNX file: `skin_condition_dataset/models/onnx/skin_densenet201.onnx` (`70.12 MB`, opset 17, dynamic batch axis).
   - Metadata: `skin_condition_dataset/models/onnx/skin_metadata.json` (`img_size=288`, `resize_short_edge=322`, `tta=true`, ImageNet `mean`/`std`, `12` classes).
   - Runtime: `ort` crate (`load-dynamic` loading `skin_condition_dataset/models/onnx/onnxruntime.dll`).

2. **BioCLIP 2.5 Huge Plant Classifier (`bioclip_2_5_ayurvedic/`):**
   - Source checkpoint: `bioclip_2_5_ayurvedic/models/bioclip25_ayurvedic_391.pt` (`79.19 MB`) + base `imageomics/bioclip-2.5-vith14` (cached locally in HuggingFace hub).
   - ONNX export script: `bioclip_2_5_ayurvedic/export_onnx.py` -> exports `bioclip_2_5_ayurvedic/models/onnx/bioclip25_visual.onnx` (+ `.onnx.data`), `bioclip25_text.onnx` (+ `.onnx.data`), `vocab.json`, `merges.txt`, `ayurvedic_metadata.json`, and `onnxruntime.dll`.
   - Runtime: `ort` crate (`load-dynamic`) running both visual 391-class logits and OpenCLIP BPE zero-shot domain check.

3. **Datasets Preserved Read-Only in Place:**
   - `medicinal_plant_dataset/` (`4,993` images, `391` species, `species_catalog.csv`, `metadata.csv`).
   - `skin_condition_dataset/` (`7,951` images, `12` classes, `condition_catalog.csv`).
   - `symptom_text_dataset/` (`1,700` records, `309` conditions, `15` categories, `metadata.csv`, `condition_catalog.csv`).

---

## 3. API Routes Preserved for Existing Frontend (`frontend/index.html`)

- `GET /` — Serves `frontend/index.html`
- `GET /api/v1/health` — Model, dataset, and general QA readiness
- `GET /api/v1/llm/status` — General QA / model runtime status
- `GET /api/v1/tools/status` — Web search & webpage reader capability statuses
- `POST /api/v1/chat` — Multipart form (`message`, `plant_image`, `skin_image`, `conversation_id`, `use_web_search`)
- `POST /api/v1/chat/json` — JSON chat body (`message`, `conversation_id`, `use_web_search`)
- `POST /api/v1/chat/reset` — Clear conversation session in SQLite
- `POST /api/v1/analyze` — Multipart multimodal analysis
- `POST /api/v1/research` — Web search & public URL extraction
- `GET /api/v1/knowledge/leaf-catalog` & `GET /api/v1/knowledge/sample-leaf/{filename}`
- `GET /api/v1/artifacts/{artifact_id}`, `GET /api/v1/logs/recent`, `GET /api/v1/logs/errors`, `GET /api/v1/logs/{request_id}`, `GET /api/v1/execution/{request_id}`
