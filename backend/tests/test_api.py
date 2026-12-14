"""FastAPI endpoint integration tests."""

from __future__ import annotations

import io
from pathlib import Path

from fastapi.testclient import TestClient
from PIL import Image

from backend.api import routes
from backend.main import app
from backend.orchestrator import AyurvedicOrchestrator


def _png_bytes() -> bytes:
    buf = io.BytesIO()
    Image.new("RGB", (40, 40), color=(20, 140, 20)).save(buf, format="PNG")
    return buf.getvalue()


def test_health_tools_docs_and_ui():
    client = TestClient(app)

    health = client.get("/api/v1/health")
    assert health.status_code == 200
    assert health.json()["demo_mode"] is True

    tools = client.get("/api/v1/tools/status")
    assert tools.status_code == 200
    tool_names = {t["name"] for t in tools.json()["tools"]}
    assert {"filesystem", "terminal", "browser", "web_search", "website_reader", "mcp"} <= tool_names

    docs = client.get("/docs")
    assert docs.status_code == 200

    ui = client.get("/")
    assert ui.status_code == 200
    assert "DEMO MODE" in ui.text


def test_analyze_artifacts_and_research_endpoints(tmp_path: Path, monkeypatch):
    orch = AyurvedicOrchestrator(
        db_path=tmp_path / "db.sqlite",
        artifacts_dir=tmp_path / "artifacts",
        logs_dir=tmp_path / "logs",
    )
    monkeypatch.setattr(routes, "get_orchestrator", lambda: orch)

    client = TestClient(app)

    # Empty input -> 400 validation error
    bad = client.post("/api/v1/analyze")
    assert bad.status_code == 400

    # Combined multimodal upload -> 200
    res = client.post(
        "/api/v1/analyze",
        data={"symptoms_text": "redness and itching"},
        files={
            "plant_image": ("turmeric_sample.png", _png_bytes(), "image/png"),
            "skin_image": ("skin_sample.png", _png_bytes(), "image/png"),
        },
    )
    assert res.status_code == 200
    body = res.json()
    assert body["demo_mode"] is True
    assert body["routing_mode"] == "combined"
    assert body["execution_flow"] == ["A1", "A2", "A4 + A5", "A6", "A3"]

    artifact = client.get(f"/api/v1/artifacts/{body['artifact_id']}")
    assert artifact.status_code == 200
    assert artifact.json()["artifact_id"] == body["artifact_id"]

    missing = client.get("/api/v1/artifacts/run_doesnotexist")
    assert missing.status_code == 404

    research = client.post(
        "/api/v1/research",
        json={"url": "http://127.0.0.1:8000/api/v1/health", "query": "neem"},
    )
    assert research.status_code == 200
    r_body = research.json()
    assert r_body["verified"] is False
    assert r_body["kept_separate_from_dataset4"] is True
    assert len(r_body["errors"]) == 1
