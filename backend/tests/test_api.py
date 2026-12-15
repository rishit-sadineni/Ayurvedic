"""FastAPI endpoint integration tests for multimodal Ayurvedic models, web research, and UI."""

from __future__ import annotations

from pathlib import Path

from fastapi.testclient import TestClient

from backend.api import routes
from backend.llm.llm_service import ConversationStore
from backend.main import app
from backend.orchestrator import AyurvedicOrchestrator

PROJECT_ROOT = Path(__file__).resolve().parents[2]
NEEM_SAMPLE = PROJECT_ROOT / "medicinal_plant_dataset" / "images" / "test" / "Azadirachta_indica" / "LEAF_03829.jpg"
ACNE_SAMPLE = PROJECT_ROOT / "skin_condition_dataset" / "images" / "test" / "COND_ACNE" / "SKIN_00527.jpg"


def test_health_tools_docs_and_clean_ui():
    client = TestClient(app)

    health = client.get("/api/v1/health")
    assert health.status_code == 200
    h_json = health.json()
    assert h_json["status"] == "ok"
    assert h_json["models_ready"]["skin_densenet201_onnx"] is True
    assert h_json["datasets_ready"]["plant_species"] == 391
    assert h_json["datasets_ready"]["symptom_records"] == 1700
    assert h_json["llm_status"]["provider"] == "none"

    ui = client.get("/")
    assert ui.status_code == 200
    assert "DEMO MODE" not in ui.text
    assert "MOCK_AGENT" not in ui.text
    assert "Ollama" not in ui.text
    assert "API Key" not in ui.text
    assert "/api/v1/chat" in ui.text


def test_general_chat_returns_honest_503_without_mocking(tmp_path: Path, monkeypatch):
    orch = AyurvedicOrchestrator(
        artifacts_dir=tmp_path / "artifacts",
        conversation_store=ConversationStore(),
        logs_dir=tmp_path / "logs",
    )
    monkeypatch.setattr(routes, "get_orchestrator", lambda: orch)
    client = TestClient(app)

    resp = client.post("/api/v1/chat/json", json={"message": "What is 1+1?"})
    assert resp.status_code == 503
    assert resp.json()["detail"]["error"] == "service_unavailable"


def test_real_skin_plant_and_botanical_endpoints(tmp_path: Path, monkeypatch):
    orch = AyurvedicOrchestrator(
        artifacts_dir=tmp_path / "artifacts",
        conversation_store=ConversationStore(),
        logs_dir=tmp_path / "logs",
    )
    monkeypatch.setattr(routes, "get_orchestrator", lambda: orch)
    client = TestClient(app)

    bad = client.post("/api/v1/chat")
    assert bad.status_code == 400

    res_skin = client.post(
        "/api/v1/chat",
        data={"message": "tender pimples and blackheads on face"},
        files={"skin_image": ("SKIN_00527.jpg", ACNE_SAMPLE.read_bytes(), "image/jpeg")},
    )
    assert res_skin.status_code == 200
    body_skin = res_skin.json()
    assert body_skin["routing_mode"] == "symptoms_only"
    assert body_skin["symptom_analysis"]["skin_analysis"]["top_prediction"] == "Acne"
    assert body_skin["symptom_analysis"]["skin_analysis"]["top_confidence"] > 0.7

    res_plant = client.post(
        "/api/v1/analyze",
        files={"plant_image": ("LEAF_03829.jpg", NEEM_SAMPLE.read_bytes(), "image/jpeg")},
    )
    assert res_plant.status_code == 200
    body_plant = res_plant.json()
    assert body_plant["routing_mode"] == "plant_only"
    assert body_plant["plant_identification"]["predicted_botanical_name"] == "Azadirachta indica"
    assert body_plant["plant_identification"]["confidence_score"] > 0.7

    res_botanical = client.post(
        "/api/v1/chat/json",
        json={"message": "What are the Ayurvedic uses of Neem leaves?", "conversation_id": body_plant["conversation_id"]},
    )
    assert res_botanical.status_code == 200
    assert res_botanical.json()["routing_mode"] == "botanical_query"
    assert any(r["scientific_name"] == "Azadirachta indica" for r in res_botanical.json()["knowledge_mapping"]["matched_records"])
