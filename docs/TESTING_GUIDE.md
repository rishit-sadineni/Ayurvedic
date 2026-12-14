# Testing Guide — Ayurvedic Medicinal Plant Identification (DEMO MODE)

> **DEMO MODE NOTICE:** This project is a functional test environment using placeholder agents (`A1`, `A2`, `A3`, `A6`), clearly labelled mock adapters (`A4`, `A5`, `browser`, `web_search`, `mcp`), and demo SQLite records (`Dataset 4`). It does **not** perform real clinical diagnosis or botanical ML inference.

---

## 1. Prerequisites

- Python `3.12+` with packages in `requirements.txt` (`fastapi`, `uvicorn`, `httpx`, `beautifulsoup4`, `pillow`, `python-multipart`, `pytest`).
- Working directory: `C:\Users\Home\.gemini\antigravity\scratch\ayurvedic-plant-id`

---

## 2. Run Automated Tests

```powershell
cd C:\Users\Home\.gemini\antigravity\scratch\ayurvedic-plant-id
python -m pytest backend/tests -v
```

Expected: All tests pass across `test_a1.py`, `test_a2.py`, `test_a3.py`, `test_a6.py`, `test_tools.py`, `test_orchestrator.py`, and `test_api.py`.

---

## 3. Start the FastAPI Test Server & UI

```powershell
cd C:\Users\Home\.gemini\antigravity\scratch\ayurvedic-plant-id
python -m uvicorn backend.main:app --host 127.0.0.1 --port 8000 --reload
```

Open in your browser:
- **Test Console UI:** `http://127.0.0.1:8000/`
- **Swagger / OpenAPI Docs:** `http://127.0.0.1:8000/docs`
- **Health Endpoint:** `http://127.0.0.1:8000/api/v1/health`
- **Tools Status Endpoint:** `http://127.0.0.1:8000/api/v1/tools/status?run_checks=true`

---

## 4. Test Scenarios in the UI / API

1. **Plant-Only Flow (`A1 -> A2 -> A5 -> A6 -> A3`):** Upload a sample PNG/JPEG plant image (e.g., named `turmeric.png`) with no symptoms.
2. **Symptoms-Only Flow (`A1 -> A2 -> A4 -> A6 -> A3`):** Enter symptom text like `"mild itching and redness"` with no images.
3. **Combined Flow (`A1 -> A2 -> A4 + A5 -> A6 -> A3`):** Upload both plant and skin images plus symptom text.
4. **Validation Error Flow:** Submit with no inputs or a non-image file to verify HTTP `400` error reporting.
5. **Artifact Retrieval:** Copy `artifact_id` from `/api/v1/analyze` and query `GET /api/v1/artifacts/{id}`.
6. **External Website Research (Unverified):** Submit `https://example.com` or a query on `/api/v1/research` and verify results are labelled `UNVERIFIED_EXTERNAL_RESEARCH` and private/loopback URLs (e.g., `http://127.0.0.1:8000`) are blocked.

---

## 5. Integrating Real A4 / A5 Implementations Later

If you later merge your existing A4 and A5 implementations:
- Place `identify_symptoms(payload: dict) -> dict` in `backend/agents/external_a4.py`
- Place `identify_plant(payload: dict) -> dict` in `backend/agents/external_a5.py`

`backend/agents/a4_a5_adapters.py` automatically detects those modules without modifying your original agent code.
