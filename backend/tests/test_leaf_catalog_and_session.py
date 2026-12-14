"""Tests for pulled leaf dataset details (medicinal_plant_dataset) and single-session AGY continuity."""

from __future__ import annotations

import json
import subprocess
from pathlib import Path

from fastapi.testclient import TestClient

from backend.agents.a4_a5_adapters import run_a5_adapter
from backend.knowledge.leaf_catalog import (
    get_bioclip_and_dataset_status,
    lookup_leaf_image_details,
    lookup_species_details,
)
from backend.llm.agy_service import AgyLLMService
from backend.main import app
from backend.orchestrator import AyurvedicOrchestrator


def test_pulled_leaf_catalog_and_a5_enrichment():
    st = get_bioclip_and_dataset_status()
    assert st["dataset_pulled"] is True
    assert st["species_count"] == 391
    assert st["leaf_image_metadata_count"] >= 4900
    assert st["bioclip_source_pulled"] is True

    leaf = lookup_leaf_image_details("LEAF_03829.jpg")
    assert leaf is not None
    assert leaf["scientific_name"] == "Azadirachta indica"
    assert leaf["leaf_shape"]
    assert leaf["leaf_margin"]
    assert leaf["leaf_texture"]

    species = lookup_species_details("Aloe vera")
    assert len(species) >= 1
    assert species[0]["scientific_name"] == "Aloe vera"

    a5 = run_a5_adapter(
        {"plant_image_meta": {"filename": "LEAF_03829.jpg", "width": 600, "height": 600}}
    )
    assert a5.is_mock is True
    assert a5.predicted_botanical_name == "Azadirachta indica"
    assert a5.leaf_details is not None
    assert a5.leaf_details["image_id"] == "LEAF_03829"
    assert a5.leaf_details["leaf_shape"] == leaf["leaf_shape"]


def test_leaf_catalog_endpoints():
    client = TestClient(app)
    r = client.get("/api/v1/knowledge/leaf-catalog?image_id=LEAF_03829.jpg&q=Azadirachta")
    assert r.status_code == 200
    body = r.json()
    assert body["status"]["species_count"] == 391
    assert body["image_match"]["image_id"] == "LEAF_03829"
    assert len(body["species_matches"]) >= 1

    r_img = client.get("/api/v1/knowledge/sample-leaf/LEAF_03829.jpg")
    assert r_img.status_code == 200
    assert len(r_img.content) > 1000


def test_single_session_conversation_id_forwarding(tmp_path: Path):
    seen_cmds: list[list[str]] = []

    def runner(cmd: list[str], cwd: Path, timeout: int) -> subprocess.CompletedProcess[str]:
        seen_cmds.append(cmd)
        cid = cmd[cmd.index("--conversation") + 1] if "--conversation" in cmd else "conv-session-1"
        envelope = {
            "conversation_id": cid,
            "status": "SUCCESS",
            "response": json.dumps({"explanation_summary": "Session reply", "additional_missing_information": []}),
            "structured_output": {"explanation_summary": "Session reply", "additional_missing_information": []},
            "duration_seconds": 0.2,
            "num_turns": 1,
            "usage": {"total_tokens": 20},
        }
        return subprocess.CompletedProcess(cmd, 0, stdout=json.dumps(envelope), stderr="")

    svc = AgyLLMService(workspace_root=tmp_path, runner=runner)
    orch = AyurvedicOrchestrator(
        db_path=tmp_path / "db.sqlite",
        artifacts_dir=tmp_path / "artifacts",
        llm_service=svc,
        logs_dir=tmp_path / "logs",
    )

    turn1 = orch.run_analysis(symptoms_text="itching", use_real_llm=True)
    assert turn1["agy_conversation_id"] == "conv-session-1"
    assert "--conversation" not in seen_cmds[0]

    turn2 = orch.run_analysis(
        symptoms_text="redness",
        use_real_llm=True,
        conversation_id=turn1["agy_conversation_id"],
    )
    assert turn2["agy_conversation_id"] == "conv-session-1"
    assert "--conversation" in seen_cmds[1]
    assert seen_cmds[1][seen_cmds[1].index("--conversation") + 1] == "conv-session-1"
