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
        if "Agent A4" in prompt_text:
            is_telugu = "జ్వరం" in prompt_text or "తలనొప్పి" in prompt_text
            payload = {
                "language": "te" if is_telugu else "en",
                "normalized_text": "headache and fever for two days" if is_telugu else "itching and redness on forearm",
                "identified_symptoms": ["headache", "fever"] if is_telugu else ["itching", "redness"],
                "symptom_assessments": (
                    [{"symptom": "headache", "confidence": 0.91}, {"symptom": "fever", "confidence": 0.89}]
                    if is_telugu
                    else [{"symptom": "itching", "confidence": 0.88}, {"symptom": "redness", "confidence": 0.85}]
                ),
                "body_location": ["head", "systemic"] if is_telugu else ["forearm"],
                "duration": "2 days" if is_telugu else "unspecified",
                "onset": "gradual",
                "severity": "moderate",
                "frequency": "constant",
                "associated_symptoms": [],
                "condition_category": "Infectious Disease / General Medicine" if is_telugu else "Dermatology",
                "possible_conditions": ["Viral Fever", "Migraine"] if is_telugu else ["Contact Dermatitis", "Eczema"],
                "urgency_level": "Routine",
                "warning_signs": ["Seek urgent care if stiff neck, high persistent fever, or breathing trouble occurs."],
                "uncertainty_notes": ["Verify duration and temperature clinically."],
                "notes": "Topic 2 AGY CLI symptom analysis; unverified triage output.",
            }
        elif "Agent A3" in prompt_text:
            payload = {
                "explanation_summary": "Synthesized via real AGY A3 using Topic 2 REAL_MODEL A4 and DEMO_DATABASE A6.",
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

    # Symptoms-only with Real AGY enabled: A5 is skipped, A4 runs Topic 2 REAL_MODEL via AGY CLI, A3 is REAL_MODEL
    analysis = orch.run_analysis(
        symptoms_text="itching and redness on forearm",
        use_real_llm=True,
        model="gemini-4-hydrogen-medium",
    )
    assert analysis["execution_mode"] == "REAL_MODEL"
    assert analysis["real_agy_succeeded"] is True
    assert analysis["agents"]["a5_plant_identification"] is None
    a4_res = analysis["agents"]["a4_symptom_identification"]
    assert a4_res["execution_mode"] == "REAL_MODEL"
    assert a4_res["is_mock"] is False
    assert a4_res["adapter_source"] == "external_a4_agy_topic2"
    assert a4_res["condition_category"] == "Dermatology"
    assert a4_res["urgency_level"] == "Routine"
    assert a4_res["confidence_scores"]["itching"] == 0.88
    assert analysis["agents"]["a6_symptom_plant_mapping"]["execution_mode"] == "DEMO_DATABASE"
    assert analysis["agents"]["a3_explainable_ai"]["execution_mode"] == "REAL_MODEL"
    assert analysis["agents"]["a3_explainable_ai"]["selected_model"] == "gemini-4-hydrogen-medium"

    # Telugu multilingual Topic 2 check
    telugu_analysis = orch.run_analysis(
        symptoms_text="తలనొప్పి మరియు జ్వరం రెండు రోజులుగా ఉంది",
        use_real_llm=True,
        model="gemini-4-hydrogen-medium",
    )
    a4_te = telugu_analysis["agents"]["a4_symptom_identification"]
    assert a4_te["execution_mode"] == "REAL_MODEL"
    assert a4_te["language"] == "te"
    assert "headache" in a4_te["identified_symptoms"]
    assert a4_te["condition_category"] == "Infectious Disease / General Medicine"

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


def test_chat_endpoint_normal_and_symptom_tool_calls(tmp_path: Path, monkeypatch):
    from backend.chat_service import UnifiedChatService

    monkeypatch.setenv("LOGS_DIR", str(tmp_path / "logs"))

    def chat_runner(cmd: list[str], cwd: Path, timeout: int) -> subprocess.CompletedProcess[str]:
        prompt_text = cmd[cmd.index("-p") + 1]
        if "Topic2_SymptomLLM" in prompt_text:
            body = {
                "language": "en",
                "normalized_text": "pimples on cheek and skin irritation",
                "identified_symptoms": ["acne", "skin irritation"],
                "confidence_scores": {"acne": 0.94, "skin irritation": 0.88},
                "body_location": ["cheek"],
                "duration": "unspecified",
                "onset": "unspecified",
                "severity": "mild",
                "frequency": "unspecified",
                "associated_symptoms": [],
                "condition_category": "Dermatology",
                "possible_conditions": ["Acne"],
                "urgency_level": "Routine",
                "warning_signs": [],
                "uncertainty_notes": ["Verify duration clinically."],
                "mentioned_plants": [],
                "message_to_topic4": "Check Topic 4 KB for acne / skin irritation matches.",
            }
            resp_str = json.dumps(body)
        elif "Coordinator_4ModelConsensus" in prompt_text:
            resp_str = (
                "Topic 3 skin model detected Acne cleanly, while Topic 1 could not visually verify the unknown leaf photo. "
                "Topic 4 matched Azadirachta indica (Neem / Vepa) for skin care (demo/reference only, not medical advice)."
            )
        else:
            resp_str = "1 + 1 is 2."
        envelope = {
            "conversation_id": "conv-sticky-1",
            "status": "SUCCESS",
            "response": resp_str,
            "duration_seconds": 0.3,
            "num_turns": 1,
            "usage": {"total_tokens": 50},
        }
        return subprocess.CompletedProcess(cmd, 0, stdout=json.dumps(envelope), stderr="")

    chat_svc = UnifiedChatService(
        llm_service=AgyLLMService(workspace_root=tmp_path, runner=chat_runner),
        db_path=str(tmp_path / "chat_db.sqlite"),
    )
    monkeypatch.setattr(routes, "get_chat_service", lambda: chat_svc)
    client = TestClient(app)

    r1 = client.post("/api/v1/chat", data={"message": "1+1", "session_id": "s1", "use_real_llm": "true"})
    assert r1.status_code == 200
    d1 = r1.json()
    assert d1["intent"] == "general_chat"
    assert d1["reply"] == "1 + 1 is 2."
    assert d1["tool_calls"] == []
    assert d1["conversation_id"] == "conv-sticky-1"

    # Real Topic 3 DenseNet201 acne image + unknown leaf image + symptoms -> 4-model cooperation!
    acne_img = (
        Path(__file__).resolve().parents[2]
        / "skin_condition_dataset"
        / "images"
        / "test"
        / "COND_ACNE"
        / "SKIN_00527.jpg"
    ).read_bytes()
    r2 = client.post(
        "/api/v1/chat",
        data={"message": "pimples on cheek", "session_id": "s1", "use_real_llm": "true"},
        files={
            "skin_image": ("SKIN_00527.jpg", acne_img, "image/jpeg"),
            "plant_image": ("mystery_leaf.jpg", acne_img, "image/jpeg"),
        },
    )
    assert r2.status_code == 200
    d2 = r2.json()
    assert d2["intent"] == "coordinated_4model_triage"
    assert d2["conversation_id"] == "conv-sticky-1"
    names = [tc["name"] for tc in d2["tool_calls"]]
    assert names == [
        "topic1_plant_identifier",
        "topic3_skin_vision",
        "topic2_symptom_analyzer",
        "topic4_ayurvedic_kb",
    ]
    assert d2["tool_calls"][0]["result"]["predicted_botanical_name"] is None
    assert d2["tool_calls"][1]["result"]["top_prediction"] == "Acne"
    assert d2["tool_calls"][1]["result"]["top_confidence"] > 0.90
    assert d2["tool_calls"][2]["result"]["condition_category"] == "Dermatology"
    assert len(d2["tool_calls"][3]["result"]["topic4_records"]) >= 1
    assert len(d2["agent_messages"]) >= 4

    reset = client.post("/api/v1/chat/reset?session_id=s1")
    assert reset.status_code == 200
    assert reset.json()["status"] == "ok"


def test_whatsapp_screenshot_rejected_as_not_leaf_or_skin(tmp_path: Path, monkeypatch):
    from io import BytesIO
    from PIL import Image, ImageDraw
    from backend.chat_service import UnifiedChatService

    monkeypatch.setenv("LOGS_DIR", str(tmp_path / "logs"))
    wa = Image.new("RGB", (540, 1080), (11, 20, 26))
    d = ImageDraw.Draw(wa)
    d.rectangle([0, 0, 540, 88], fill=(32, 44, 51))
    d.rounded_rectangle([24, 140, 390, 220], radius=14, fill=(32, 44, 51))
    d.text((40, 165), "Hi check this chat message", fill=(233, 237, 239))
    d.rounded_rectangle([140, 260, 516, 340], radius=14, fill=(0, 92, 75))
    d.text((160, 285), "Sending screenshot 11:20 AM", fill=(233, 237, 239))
    buf = BytesIO()
    wa.save(buf, format="JPEG", quality=82)
    wa_bytes = buf.getvalue()

    chat_svc = UnifiedChatService(
        llm_service=AgyLLMService(workspace_root=tmp_path),
        db_path=str(tmp_path / "chat_ss.sqlite"),
    )
    monkeypatch.setattr(routes, "get_chat_service", lambda: chat_svc)
    client = TestClient(app)

    r_plant = client.post(
        "/api/v1/chat",
        data={"message": "what is this disease", "session_id": "ss1", "use_real_llm": "true"},
        files={"plant_image": ("Screenshot_WhatsApp.jpg", wa_bytes, "image/jpeg")},
    )
    assert r_plant.status_code == 200
    dp = r_plant.json()
    assert "Not a Leaf or Skin Disease Image" in dp["reply"]
    assert "open_clip_torch" not in dp["reply"]
    assert dp["tool_calls"][0]["result"]["domain_valid"] is False
    assert dp["tool_calls"][0]["result"]["execution_mode"] == "OUT_OF_DOMAIN_REJECTED"
    senders = {m["from"] for m in dp["agent_messages"]}
    assert {"Topic1_PlantVision", "Topic3_SkinVision", "Topic2_SymptomLLM", "Topic4_AyurvedicKB", "Coordinator"} <= senders

    r_skin = client.post(
        "/api/v1/chat",
        data={"message": "check this photo", "session_id": "ss2", "use_real_llm": "false"},
        files={"skin_image": ("WhatsApp_Image.jpg", wa_bytes, "image/jpeg")},
    )
    assert r_skin.status_code == 200
    ds = r_skin.json()
    assert "Not a Leaf or Skin Disease Image" in ds["reply"]
    assert ds["tool_calls"][0]["result"]["domain_valid"] is False
    assert ds["tool_calls"][0]["result"]["available"] is False


def test_samples_endpoints_and_4agent_coordination(tmp_path: Path, monkeypatch):
    from backend.agents.image_domain_guard import inspect_image_domain
    from backend.chat_service import UnifiedChatService

    monkeypatch.setenv("LOGS_DIR", str(tmp_path / "logs"))
    chat_svc = UnifiedChatService(
        llm_service=AgyLLMService(workspace_root=tmp_path),
        db_path=str(tmp_path / "chat_samples.sqlite"),
    )
    monkeypatch.setattr(routes, "get_chat_service", lambda: chat_svc)
    client = TestClient(app)

    s_list = client.get("/api/v1/samples")
    assert s_list.status_code == 200
    samples = s_list.json()["samples"]
    assert len(samples) >= 3
    first = samples[0]

    plant_resp = client.get(f"/api/v1/samples/{first['id']}/plant")
    skin_resp = client.get(f"/api/v1/samples/{first['id']}/skin")
    assert plant_resp.status_code == 200
    assert skin_resp.status_code == 200
    assert inspect_image_domain(plant_resp.content, expected_role="plant")["is_valid_biological"] is True
    assert inspect_image_domain(skin_resp.content, expected_role="skin")["is_valid_biological"] is True

    res = client.post(
        "/api/v1/chat",
        data={"message": first["description"], "session_id": "samp1", "use_real_llm": "false"},
        files={
            "plant_image": (first["plant_filename"], plant_resp.content, "image/jpeg"),
            "skin_image": (first["skin_filename"], skin_resp.content, "image/jpeg"),
        },
    )
    assert res.status_code == 200
    payload = res.json()
    assert [tc["name"] for tc in payload["tool_calls"]] == [
        "topic1_plant_identifier",
        "topic3_skin_vision",
        "topic2_symptom_analyzer",
        "topic4_ayurvedic_kb",
    ]
    assert payload["tool_calls"][0]["result"]["predicted_botanical_name"] == "Azadirachta indica"
    assert payload["tool_calls"][1]["result"]["available"] is True
    senders = {m["from"] for m in payload["agent_messages"]}
    assert {"Topic1_PlantVision", "Topic3_SkinVision", "Topic2_SymptomLLM", "Topic4_AyurvedicKB", "Coordinator"} <= senders


def test_unseen_ashoka_photo_live_visual_generalization(tmp_path: Path, monkeypatch):
    """Ensure Topic 1 visually classifies an unseen plant photo regardless of filename."""
    from backend.agents.external_a5 import BIOCLIP_CKPT, _get_live_bioclip_engine
    from backend.chat_service import UnifiedChatService

    ashoka_path = Path(
        r"C:\Users\Home\.gemini\antigravity\brain\a0208c82-1bf8-4fec-9eb1-cf8bc4ab6708\.user_uploaded\media_1797318175684_f54cdf4a.webp"
    )
    if not (ashoka_path.is_file() and BIOCLIP_CKPT.is_file() and _get_live_bioclip_engine() is not None):
        pytest.skip("BioCLIP 2.5 weights or Ashoka test photo unavailable locally")

    monkeypatch.setenv("LOGS_DIR", str(tmp_path / "logs"))
    chat_svc = UnifiedChatService(
        llm_service=AgyLLMService(workspace_root=tmp_path),
        db_path=str(tmp_path / "chat_ashoka.sqlite"),
    )
    monkeypatch.setattr(routes, "get_chat_service", lambda: chat_svc)
    client = TestClient(app)

    res = client.post(
        "/api/v1/chat",
        data={"message": "which medicinal plant is this?", "session_id": "ash1", "use_real_llm": "false"},
        files={"plant_image": ("random_unseen_upload.webp", ashoka_path.read_bytes(), "image/webp")},
    )
    assert res.status_code == 200
    payload = res.json()
    p_res = payload["tool_calls"][0]["result"]
    assert p_res["execution_mode"] == "REAL_MODEL"
    assert p_res["predicted_botanical_name"] == "Saraca asoca"
    assert float(p_res["confidence_score"]) >= 0.90
    assert "Saraca asoca" in payload["reply"]


def test_external_unclean_skin_photo_live_tta():
    """Verify Topic 3 4-view TTA runs cleanly on unseen external smartphone/DermNet photos."""
    import json
    from backend.agents.skin_vision import SKIN_DS_DIR, run_skin_vision_model

    manifest_path = SKIN_DS_DIR / "_external_unclean_eval" / "manifest.json"
    if not (manifest_path.is_file() and (SKIN_DS_DIR / "checkpoints" / "best_densenet201.pt").is_file()):
        pytest.skip("External unclean skin set or DenseNet201 checkpoint unavailable")

    items = json.loads(manifest_path.read_text(encoding="utf-8"))
    sample_path = Path(items[0]["local_path"])
    if not sample_path.exists():
        sample_path = SKIN_DS_DIR / items[0]["local_path"]

    out = run_skin_vision_model(sample_path.read_bytes(), filename="random_skin_upload.jpg", top_k=3)
    assert out["available"] is True
    assert out["domain_valid"] is True
    assert out["execution_mode"] == "REAL_MODEL"
    assert len(out["differential_predictions"]) == 3


def test_non_biological_object_rejected_cleanly(monkeypatch):
    """Ensure non-biological ImageNet hits are rejected cleanly instead of misclassified."""
    from io import BytesIO
    import torch
    from PIL import Image
    import backend.agents.image_domain_guard as guard

    class _FakeModel:
        def __call__(self, tensor):
            logits = torch.full((1, len(guard._UI_IMAGENET_CLASSES) + 2), -10.0)
            logits[0, 1] = 10.0  # 'sports car'
            return logits

    fake_cats = ["tench", "sports car"] + sorted(guard._UI_IMAGENET_CLASSES)
    monkeypatch.setattr(guard, "_load_local_resnet50", lambda: (_FakeModel(), lambda im: torch.zeros(3, 224, 224), fake_cats))

    img = Image.new("RGB", (256, 256))
    pix = img.load()
    for y in range(256):
        for x in range(256):
            pix[x, y] = ((x * 5 + y * 3) % 255, (x * 7 + y * 11) % 255, (x * 13 + y * 2) % 255)
    buf = BytesIO()
    img.save(buf, format="JPEG", quality=90)

    out = guard.inspect_image_domain(buf.getvalue(), expected_role="plant")
    assert out["is_valid_biological"] is False
    assert out["detected_kind"] == "non_biological_object"
    assert "not look like a plant leaf or a visible skin condition" in out["reason"]

