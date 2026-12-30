"""Complete desktop API adapter connecting every remaining `java-frontend` route to
AGY CLI vision/reasoning, the 391-species `ayurvedic_kb/plants_kb.json` (origin/main),
real SQLite persistence, and Wikipedia/OSM enrichment. Zero 404s."""

from __future__ import annotations

import json
import sqlite3
import tempfile
import threading
import uuid
from datetime import datetime
from pathlib import Path
from typing import Any

from fastapi import APIRouter, File, Form, HTTPException, Query, UploadFile
from pydantic import BaseModel

from ..llm.agy_service import (
    DEFAULT_AGY_EFFORT,
    AgyAuthRequiredError,
    AgyExecutionError,
    AgyLLMService,
)
from .desktop_agy import _extract_json_object, _fetch_plant_images_batch

PROJECT_ROOT = Path(__file__).resolve().parents[2]
DATA_DIR = PROJECT_ROOT / "data"
UPLOADS_DIR = DATA_DIR / "uploads"
DB_PATH = DATA_DIR / "desktop_backend.sqlite"
PLANTS_KB_PATH = PROJECT_ROOT / "ayurvedic_kb" / "plants_kb.json"

full_router = APIRouter(prefix="/api", tags=["desktop-full"])

_DB_LOCK = threading.Lock()
_PLANTS_KB_CACHE: list[dict[str, Any]] | None = None
_VISION_MODEL = "gemini-helium-low"


def _init_db() -> None:
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    UPLOADS_DIR.mkdir(parents=True, exist_ok=True)
    with _DB_LOCK:
        conn = sqlite3.connect(str(DB_PATH))
        try:
            conn.execute(
                """
                CREATE TABLE IF NOT EXISTS reports (
                    id TEXT PRIMARY KEY,
                    payload TEXT NOT NULL,
                    created_at TEXT NOT NULL
                )
                """
            )
            conn.execute(
                """
                CREATE TABLE IF NOT EXISTS profile (
                    id INTEGER PRIMARY KEY CHECK (id = 1),
                    payload TEXT NOT NULL
                )
                """
            )
            conn.commit()
        finally:
            conn.close()


_init_db()


def _load_plants_kb() -> list[dict[str, Any]]:
    global _PLANTS_KB_CACHE
    if _PLANTS_KB_CACHE is not None:
        return _PLANTS_KB_CACHE
    if PLANTS_KB_PATH.is_file():
        data = json.loads(PLANTS_KB_PATH.read_text(encoding="utf-8"))
        if isinstance(data, list):
            _PLANTS_KB_CACHE = data
            return data
    _PLANTS_KB_CACHE = []
    return []


def _split_list(raw: Any, max_items: int = 5) -> list[str]:
    if isinstance(raw, list):
        return [str(x).strip() for x in raw if str(x).strip()][:max_items]
    text = str(raw or "").strip()
    if not text:
        return []
    parts = [p.strip() for p in text.replace("|", ";").split(";") if p.strip()]
    return (parts if parts else [text])[:max_items]


def _kb_row_to_frontend_plant(row: dict[str, Any]) -> dict[str, Any]:
    props = row.get("ayurvedic_properties") or {}
    if not isinstance(props, dict):
        props = {}
    morph = row.get("leaf_morphology") or {}
    if not isinstance(morph, dict):
        morph = {}
    sci = str(row.get("scientific_name") or "").strip()
    common = str(row.get("common_name") or sci).strip()
    slug = sci.lower().replace(" ", "-") if sci else str(row.get("plant_id") or "").lower()

    # Match curated local image slug for top-10 showcase plants
    local_image_map = {
        "ocimum tenuiflorum": "/images/tulsi-hero.jpg",
        "ocimum sanctum": "/images/tulsi-hero.jpg",
        "azadirachta indica": "/images/neem.jpg",
        "withania somnifera": "/images/ashwagandha.jpg",
        "curcuma longa": "/images/turmeric.jpg",
        "aloe vera": "/images/aloe-vera.jpg",
        "phyllanthus emblica": "/images/amla.jpg",
        "bacopa monnieri": "/images/brahmi.jpg",
        "zingiber officinale": "/images/ginger.jpg",
        "tinospora cordifolia": "/images/giloy.jpg",
        "asparagus racemosus": "/images/shatavari.jpg",
    }

    rasa = str(props.get("rasa") or props.get("Rasa") or "Referenced in classical texts")
    virya = str(props.get("virya") or props.get("Virya") or "Variable")
    vipaka = str(props.get("vipaka") or props.get("Vipaka") or "Variable")
    dosha = str(props.get("dosha_action") or props.get("dosha_effect") or "See monograph details")

    precautions = _split_list(row.get("safety_warnings") or row.get("contraindications"), 4)
    if not precautions:
        precautions = ["Consult a qualified Ayurvedic physician before therapeutic use."]

    traditional_uses = _split_list(row.get("traditional_uses"), 5)
    prep_methods = _split_list(row.get("preparation_methods"), 4)
    references = _split_list(row.get("source_details"), 4) or ["Ayurvedic Pharmacopoeia / KB"]

    return {
        "id": slug,
        "plantId": str(row.get("plant_id") or slug),
        "commonName": common,
        "sanskritName": str(row.get("sanskrit_name") or row.get("ayurvedic_name") or common),
        "teluguName": str(row.get("telugu_name") or ""),
        "scientificName": sci,
        "family": str(row.get("botanical_family") or "Botanical Species"),
        "category": str(row.get("verification_status") or "Medicinal Plant").replace("_", " ").title(),
        "nativeRegion": "Indian Subcontinent & Traditional Habitat",
        "imageUrl": local_image_map.get(sci.lower(), "/images/tulsi-hero.jpg"),
        "doshaEffect": dosha,
        "rasa": rasa,
        "virya": virya,
        "vipaka": vipaka,
        "medicinalProperties": _split_list(row.get("associated_symptoms"), 5) or ["Traditional Botanical"],
        "traditionalUses": traditional_uses,
        "partsUsed": _split_list(row.get("plant_parts_used"), 6) or ["Leaf / Whole Plant"],
        "preparationMethods": prep_methods or ["Consult classical monograph for preparation."],
        "associatedSymptoms": _split_list(row.get("associated_symptoms"), 6),
        "precautions": precautions,
        "references": references,
        "summary": str(row.get("traditional_uses") or f"{common} ({sci}) in the AUSHIQ Ayurvedic knowledge base."),
        "morphology": {
            "shape": str(morph.get("leaf_shape") or ""),
            "margin": str(morph.get("leaf_margin") or ""),
            "texture": str(morph.get("leaf_texture") or ""),
        },
    }


def _save_upload_temp(data: bytes, filename: str | None) -> Path:
    UPLOADS_DIR.mkdir(parents=True, exist_ok=True)
    suffix = Path(filename or "upload.jpg").suffix.lower()
    if suffix not in {".jpg", ".jpeg", ".png", ".webp", ".bmp"}:
        suffix = ".jpg"
    tmp_path = UPLOADS_DIR / f"upload_{uuid.uuid4().hex[:12]}{suffix}"
    tmp_path.write_bytes(data)
    return tmp_path


def _lookup_kb_match(scientific_name: str, common_name: str) -> dict[str, Any] | None:
    sci_low = scientific_name.strip().lower()
    com_low = common_name.strip().lower()
    for row in _load_plants_kb():
        if sci_low and str(row.get("scientific_name") or "").strip().lower() == sci_low:
            return row
    for row in _load_plants_kb():
        if com_low and com_low in str(row.get("common_name") or "").strip().lower():
            return row
    return None


@full_router.post("/plants/identify", summary="Identify any plant image via AGY vision + 391-species KB")
async def desktop_identify_plant(
    image: UploadFile = File(...),
    language: str | None = Form(default="en"),
) -> dict[str, Any]:
    raw = await image.read()
    if not raw:
        raise HTTPException(status_code=400, detail="Uploaded image file is empty.")

    tmp_path = _save_upload_temp(raw, image.filename)
    service = AgyLLMService()
    try:
        rel_path = tmp_path.relative_to(PROJECT_ROOT)
        prompt = (
            f"Read and visually inspect the image file at `{rel_path}` using your file-reading tool. "
            f"Language code: {language or 'en'}.\n"
            "Identify the plant shown (even if it is ornamental, desert/cactus, or outside Ayurveda — do NOT falsely force an Ayurvedic herb!). "
            "If it is NOT a plant/leaf/flower at all, set `isUnsupportedImage` to true.\n"
            "Return ONLY raw valid JSON (no markdown fences, no commentary) matching:\n"
            "{\n"
            '  "isUnsupportedImage": false,\n'
            '  "isUncertain": false,\n'
            '  "commonName": "string",\n'
            '  "scientificName": "string",\n'
            '  "family": "string",\n'
            '  "category": "string (e.g. Desert Succulent / Medicinal Herb / Ornamental)",\n'
            '  "confidence": 88,\n'
            '  "nativeRegion": "string",\n'
            '  "ayurvedicClassification": "string (state clearly if non-Ayurvedic/not in classical texts)",\n'
            '  "regionalNames": {"ayurvedic": "", "sanskrit": "", "telugu": ""},\n'
            '  "morphology": {"shape": "string", "margin": "string", "texture": "string"},\n'
            '  "topCandidates": [{"commonName": "string", "scientificName": "string", "family": "string", "confidence": 88}],\n'
            '  "medicinalProperties": ["string"],\n'
            '  "traditionalUses": ["string"],\n'
            '  "partsUsed": ["string"],\n'
            '  "preparationMethods": ["string"],\n'
            '  "precautions": ["string"],\n'
            '  "oodWarning": null,\n'
            '  "answer": "Concise 2-3 sentence summary of what is visible and its classification."\n'
            "}"
        )
        res = service.invoke_persistent(
            prompt,
            session_key="plant_id_vision_default",
            model=_VISION_MODEL,
            effort=DEFAULT_AGY_EFFORT,
            timeout_seconds=120,
            agent_name="DesktopPlantIdentify",
        )
    except AgyAuthRequiredError as exc:
        raise HTTPException(status_code=401, detail=str(exc)) from exc
    except AgyExecutionError as exc:
        raise HTTPException(status_code=503, detail=str(exc)) from exc
    finally:
        tmp_path.unlink(missing_ok=True)

    parsed = _extract_json_object(res.response) or {
        "commonName": "Unparsed Specimen",
        "scientificName": "",
        "family": "Unknown",
        "category": "Botanical Observation",
        "confidence": 50,
        "nativeRegion": "Unknown",
        "ayurvedicClassification": "Could not parse structured output.",
        "medicinalProperties": [],
        "traditionalUses": [],
        "partsUsed": [],
        "preparationMethods": [],
        "precautions": ["Verify identification with a qualified botanist before any use."],
        "answer": res.response,
    }

    sci = str(parsed.get("scientificName") or "")
    com = str(parsed.get("commonName") or "")
    kb_hit = _lookup_kb_match(sci, com)
    if kb_hit:
        parsed["plantId"] = str(kb_hit.get("plant_id") or "")
        if not (parsed.get("regionalNames") or {}).get("telugu") and kb_hit.get("telugu_name"):
            rn = dict(parsed.get("regionalNames") or {})
            rn["telugu"] = kb_hit.get("telugu_name")
            rn["sanskrit"] = kb_hit.get("sanskrit_name") or rn.get("sanskrit", "")
            rn["ayurvedic"] = kb_hit.get("ayurvedic_name") or rn.get("ayurvedic", "")
            parsed["regionalNames"] = rn

    if sci or com:
        img_map, _ = _fetch_plant_images_batch([sci or com])
        hit = img_map.get((sci or com).lower())
        if hit and hit.get("page_url"):
            parsed.setdefault("sources", [])
            parsed["sources"].append(
                {"title": f"Wikipedia: {hit['title']}", "url": hit["page_url"], "source": "wikipedia"}
            )

    parsed.setdefault("medicinalProperties", [])
    parsed.setdefault("traditionalUses", [])
    parsed.setdefault("partsUsed", [])
    parsed.setdefault("preparationMethods", [])
    parsed.setdefault("precautions", ["Educational identification only — consult a botanist before ingestion."])
    return parsed


@full_router.post("/analyze/skin", summary="Analyze skin image via AGY vision")
@full_router.post("/analyze/multimodal", summary="Analyze multimodal skin/leaf + text via AGY vision")
async def desktop_analyze_skin(
    skinImage: UploadFile | None = File(default=None),
    leafImage: UploadFile | None = File(default=None),
    symptomText: str | None = Form(default=None),
    language: str | None = Form(default="en"),
) -> dict[str, Any]:
    upload = skinImage or leafImage
    tmp_path: Path | None = None
    service = AgyLLMService()
    try:
        file_note = ""
        if upload is not None:
            raw = await upload.read()
            if raw:
                tmp_path = _save_upload_temp(raw, upload.filename)
                file_note = f"Read and visually inspect the image file at `{tmp_path.relative_to(PROJECT_ROOT)}` using your file-reading tool.\n"

        mode_hint = "skin condition" if skinImage is not None else "medicinal plant / general"
        prompt = (
            f"{file_note}"
            f"Context: {mode_hint}. Language: {language or 'en'}. User notes: {symptomText or 'none'}.\n"
            "Do NOT diagnose definitively — provide calm educational visual observations, differential patterns, "
            "and classically referenced Ayurvedic herbs with safety warnings.\n"
            "Return ONLY raw valid JSON (no markdown fences) matching:\n"
            "{\n"
            '  "isUnsupportedImage": false,\n'
            '  "isUncertain": false,\n'
            '  "oodWarning": null,\n'
            '  "answer": "Clear educational summary",\n'
            '  "disclaimer": "Educational screening support only — not a medical diagnosis. Consult a qualified dermatologist.",\n'
            '  "predictions": [{"condition_label": "string", "condition_name": "string", "confidence": 0.65, "clinical_group": "string", "typical_visible_features": "string"}],\n'
            '  "follow_up_questions": ["string"],\n'
            '  "safety_notices": ["string"],\n'
            '  "related_plants": [{"common_name": "string", "scientific_name": "string", "rationale": "string"}]\n'
            "}"
        )
        res = service.invoke_persistent(
            prompt,
            session_key="skin_vision_default",
            model=_VISION_MODEL,
            effort=DEFAULT_AGY_EFFORT,
            timeout_seconds=120,
            agent_name="DesktopSkinAnalysis",
        )
    except AgyAuthRequiredError as exc:
        raise HTTPException(status_code=401, detail=str(exc)) from exc
    except AgyExecutionError as exc:
        raise HTTPException(status_code=503, detail=str(exc)) from exc
    finally:
        if tmp_path is not None:
            tmp_path.unlink(missing_ok=True)

    parsed = _extract_json_object(res.response) or {
        "answer": res.response,
        "predictions": [],
        "follow_up_questions": [],
        "safety_notices": ["Consult a qualified dermatologist for an accurate diagnosis."],
        "related_plants": [],
    }
    return {
        "isMock": False,
        "isUnsupportedImage": bool(parsed.get("isUnsupportedImage", False)),
        "isUncertain": bool(parsed.get("isUncertain", False)),
        "oodWarning": parsed.get("oodWarning"),
        "answer": str(parsed.get("answer") or ""),
        "disclaimer": str(
            parsed.get("disclaimer")
            or "Educational screening support only — not a medical diagnosis. Consult a qualified dermatologist."
        ),
        "agentTrace": ["AGY Vision", "Ayurvedic KB Mapping"],
        "sources": [],
        "symptomIdentification": {
            "skinAnalysis": {
                "isMock": False,
                "predictions": parsed.get("predictions") or [],
                "raw": {
                    "follow_up_questions": parsed.get("follow_up_questions") or [],
                    "safety_notices": parsed.get("safety_notices") or [],
                },
            }
        },
        "symptomPlantMapping": {
            "supportedMappings": parsed.get("related_plants") or [],
        },
        "explainableAi": {
            "limitations": parsed.get("safety_notices") or [
                "Educational screening support only — not a medical diagnosis."
            ]
        },
    }


class SymptomsPayload(BaseModel):
    symptoms: list[str]
    duration: str = ""
    severity: str = ""
    observations: str = ""
    language: str = "en"


@full_router.post("/symptoms/analyze", summary="Analyze symptom list via AGY CLI")
def desktop_symptoms_analyze(payload: SymptomsPayload) -> dict[str, Any]:
    service = AgyLLMService()
    prompt = (
        f"Language: {payload.language}. Symptoms: {', '.join(payload.symptoms)}. "
        f"Duration: {payload.duration}. Severity: {payload.severity}. Notes: {payload.observations}.\n"
        "Return ONLY raw valid JSON matching:\n"
        '{"summary":"string","ayurvedicConcepts":["string"],"doshaInformation":"string",'
        '"relatedPlants":[{"name":"string","scientificName":"string","rationale":"string"}],'
        '"traditionalApplications":["string"],"supportingReferences":["string"],"precautions":["string"]}'
    )
    try:
        res = service.invoke_persistent(
            prompt,
            session_key="symptoms_default",
            model=_VISION_MODEL,
            effort=DEFAULT_AGY_EFFORT,
            timeout_seconds=90,
            agent_name="DesktopSymptomsAnalyze",
        )
    except AgyAuthRequiredError as exc:
        raise HTTPException(status_code=401, detail=str(exc)) from exc
    except AgyExecutionError as exc:
        raise HTTPException(status_code=503, detail=str(exc)) from exc
    return _extract_json_object(res.response) or {
        "summary": res.response,
        "ayurvedicConcepts": [],
        "doshaInformation": "",
        "relatedPlants": [],
        "traditionalApplications": [],
        "supportingReferences": [],
        "precautions": ["Educational overview only — consult a qualified physician."],
    }


class AiAnalyzePayload(BaseModel):
    query: str
    context: str | None = None
    language: str = "en"


@full_router.post("/ai/analyze", summary="Deep Study AI Analysis via AGY CLI")
def desktop_ai_analyze(payload: AiAnalyzePayload) -> dict[str, Any]:
    service = AgyLLMService()
    prompt = (
        f"Language: {payload.language}. Query: {payload.query}. Context: {payload.context or 'none'}.\n"
        "Return ONLY raw valid JSON matching:\n"
        '{"query":"string","plantIntelligence":"string","medicinalProperties":["string"],'
        '"ayurvedicClassification":"string","traditionalApplications":["string"],'
        '"plantToSymptomRelationships":["string"],"knowledgeReferences":["string"],"precautions":["string"]}'
    )
    try:
        res = service.invoke_persistent(
            prompt,
            session_key="deep_study_default",
            model=_VISION_MODEL,
            effort=DEFAULT_AGY_EFFORT,
            timeout_seconds=120,
            agent_name="DesktopAiAnalyze",
        )
    except AgyAuthRequiredError as exc:
        raise HTTPException(status_code=401, detail=str(exc)) from exc
    except AgyExecutionError as exc:
        raise HTTPException(status_code=503, detail=str(exc)) from exc
    parsed = _extract_json_object(res.response) or {
        "query": payload.query,
        "plantIntelligence": res.response,
        "medicinalProperties": [],
        "ayurvedicClassification": "",
        "traditionalApplications": [],
        "plantToSymptomRelationships": [],
        "knowledgeReferences": [],
        "precautions": ["Educational research summary only."],
    }
    parsed["query"] = parsed.get("query") or payload.query
    return parsed


@full_router.get("/knowledge-base", summary="Serve full 391-species plants_kb.json from origin/main")
def desktop_knowledge_base() -> list[dict[str, Any]]:
    rows = _load_plants_kb()
    return [_kb_row_to_frontend_plant(row) for row in rows]


@full_router.get("/plants", summary="Search plants in 391-species KB")
def desktop_list_plants(q: str | None = Query(default=None), limit: int = Query(default=100, ge=1, le=500)) -> dict[str, Any]:
    term = (q or "").strip().lower()
    rows = _load_plants_kb()
    matched = [
        _kb_row_to_frontend_plant(r)
        for r in rows
        if not term
        or term in str(r.get("common_name") or "").lower()
        or term in str(r.get("scientific_name") or "").lower()
        or term in str(r.get("traditional_uses") or "").lower()
        or term in str(r.get("associated_symptoms") or "").lower()
    ][:limit]
    return {"count": len(matched), "plants": matched}


@full_router.get("/plants/{plant_id}", summary="Get a single plant from the 391-species KB")
def desktop_get_plant(plant_id: str) -> dict[str, Any]:
    key = plant_id.strip().lower()
    for r in _load_plants_kb():
        fe = _kb_row_to_frontend_plant(r)
        if fe["id"].lower() == key or fe["plantId"].lower() == key or fe["commonName"].lower() == key:
            return {"plant": fe}
    raise HTTPException(status_code=404, detail=f"Plant '{plant_id}' not found.")


@full_router.get("/reports", summary="List saved analysis reports from SQLite")
def desktop_list_reports() -> list[dict[str, Any]]:
    with _DB_LOCK:
        conn = sqlite3.connect(str(DB_PATH))
        try:
            cur = conn.execute("SELECT payload FROM reports ORDER BY created_at DESC")
            return [json.loads(r[0]) for r in cur.fetchall()]
        finally:
            conn.close()


@full_router.post("/reports", summary="Save analysis report into SQLite")
def desktop_save_report(report: dict[str, Any]) -> dict[str, Any]:
    now_str = datetime.now().strftime("%Y-%m-%d %H:%M")
    rep_id = str(report.get("id") or f"RPT-{datetime.now().year}-{uuid.uuid4().hex[:6].upper()}")
    report["id"] = rep_id
    report["createdAt"] = str(report.get("createdAt") or now_str)
    with _DB_LOCK:
        conn = sqlite3.connect(str(DB_PATH))
        try:
            conn.execute(
                "INSERT OR REPLACE INTO reports (id, payload, created_at) VALUES (?, ?, ?)",
                (rep_id, json.dumps(report), report["createdAt"]),
            )
            conn.commit()
        finally:
            conn.close()
    return report


@full_router.delete("/reports/{report_id}", summary="Delete analysis report by ID")
def desktop_delete_report(report_id: str) -> dict[str, Any]:
    with _DB_LOCK:
        conn = sqlite3.connect(str(DB_PATH))
        try:
            conn.execute("DELETE FROM reports WHERE id = ?", (report_id,))
            conn.commit()
        finally:
            conn.close()
    return {"deleted": True}


@full_router.get("/user/profile", summary="Load user profile from SQLite")
def desktop_get_profile() -> dict[str, Any]:
    with _DB_LOCK:
        conn = sqlite3.connect(str(DB_PATH))
        try:
            cur = conn.execute("SELECT payload FROM profile WHERE id = 1")
            row = cur.fetchone()
            if row:
                return json.loads(row[0])
        finally:
            conn.close()
    return {
        "fullName": "Dr. Ananya Sharma",
        "email": "ananya.sharma@ayurveda.local",
        "role": "Ayurvedic Researcher",
        "preferences": {
            "theme": "Soft Mint (Default)",
            "language": "English",
            "notifications": True,
            "compactDashboard": False,
        },
        "aiPreferences": {
            "preferredLanguage": "English",
            "responseDetail": "Balanced",
            "includeReferences": True,
            "educationalDisclaimers": True,
        },
    }


@full_router.put("/user/profile", summary="Save user profile to SQLite")
def desktop_put_profile(profile: dict[str, Any]) -> dict[str, Any]:
    with _DB_LOCK:
        conn = sqlite3.connect(str(DB_PATH))
        try:
            conn.execute(
                "INSERT OR REPLACE INTO profile (id, payload) VALUES (1, ?)",
                (json.dumps(profile),),
            )
            conn.commit()
        finally:
            conn.close()
    return profile


@full_router.post("/auth/logout", summary="Logout session")
def desktop_logout() -> dict[str, Any]:
    return {"success": True}
