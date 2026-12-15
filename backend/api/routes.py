"""FastAPI v1 routes for analysis, health, DSH/agy status, logs, execution traces, and research."""

from __future__ import annotations

from pathlib import Path

from fastapi import APIRouter, File, Form, HTTPException, Query, UploadFile
from fastapi.responses import FileResponse

from ..chat_service import UnifiedChatService
from ..knowledge.leaf_catalog import (
    EXTERNAL_AYURVEDIC_DIR,
    get_bioclip_and_dataset_status,
    lookup_leaf_image_details,
    lookup_species_details,
)
from ..knowledge.retrieval import list_demo_plants
from ..knowledge.sample_data import ensure_demo_data_seeded
from ..llm.agy_service import (
    AgyAuthRequiredError,
    AgyExecutionError,
    get_agy_status,
    reset_stream_session,
)
from ..logging_system.log_reader import (
    get_error_logs,
    get_execution_trace,
    get_logs_for_request,
    get_recent_logs,
)
from ..orchestrator import AyurvedicOrchestrator, PipelineValidationError
from ..tools.tool_registry import get_tool_registry
from ..tools.tool_status import inspect_dsh_environment
from .schemas import (
    AgyOrchestrationRequest,
    AgyOrchestrationResponse,
    AnalyzeResponse,
    ChatResponse,
    HealthResponse,
    ResearchRequest,
    ResearchResponse,
    ToolsStatusResponse,
)

router = APIRouter(prefix="/api/v1", tags=["ayurvedic-test-env"])


def get_orchestrator() -> AyurvedicOrchestrator:
    return AyurvedicOrchestrator()


def get_chat_service() -> UnifiedChatService:
    return UnifiedChatService()


@router.get("/health", response_model=HealthResponse, summary="Health and Dataset 4 status")
def health_check() -> HealthResponse:
    counts = ensure_demo_data_seeded()
    return HealthResponse(
        status="ok",
        demo_mode=True,
        service="Ayurvedic Medicinal Plant Identification Test Environment (DEMO MODE)",
        dataset4_seeded=counts,
        dsh_environment=inspect_dsh_environment(),
    )


@router.get("/tools/status", response_model=ToolsStatusResponse, summary="DSH and Python tool availability")
def tools_status(run_checks: bool = False) -> ToolsStatusResponse:
    registry = get_tool_registry()
    if run_checks:
        registry.run_all_self_tests()
    statuses = [s.model_dump() for s in registry.get_all_statuses()]
    real_count = sum(1 for s in statuses if not s["is_mock"])
    mock_count = sum(1 for s in statuses if s["is_mock"])
    dsh_only_count = sum(1 for s in statuses if s["available_in_dsh_only"])
    return ToolsStatusResponse(
        demo_mode=True,
        dsh_environment=inspect_dsh_environment(),
        tools=statuses,
        summary={
            "total": len(statuses),
            "python_real_local": real_count,
            "mock_fallback_active": mock_count,
            "dsh_only_or_requires_dsh_setup": dsh_only_count,
        },
    )


@router.get("/llm/agy/status", summary="Inspect Antigravity CLI (agy) real LLM readiness")
def agy_status() -> dict:
    return get_agy_status().model_dump()


@router.post("/orchestrate/agy", response_model=AgyOrchestrationResponse, summary="Run real agy subagent orchestration")
def orchestrate_agy(payload: AgyOrchestrationRequest) -> AgyOrchestrationResponse:
    orchestrator = get_orchestrator()
    try:
        res = orchestrator.run_agy_orchestration(
            prompt=payload.prompt,
            subagent_roles=payload.subagent_roles,
            model=payload.model,
            effort=payload.effort,
            mode=payload.mode,
            conversation_id=payload.conversation_id,
        )
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    except AgyAuthRequiredError as exc:
        raise HTTPException(
            status_code=503,
            detail={
                "error": "agy_authentication_required",
                "message": str(exc),
                "how_to_fix": "Open a terminal and run 'agy' to sign in via Google OAuth, or set GEMINI_API_KEY.",
            },
        ) from exc
    except AgyExecutionError as exc:
        raise HTTPException(
            status_code=502,
            detail={"error": "agy_execution_failed", "message": str(exc)},
        ) from exc
    return AgyOrchestrationResponse(**res)


@router.post("/chat", response_model=ChatResponse, summary="Single-session conversational AGY chatbot + Topic 2 tool calls")
async def chat_turn(
    message: str | None = Form(default=None),
    plant_image: UploadFile | None = File(default=None),
    skin_image: UploadFile | None = File(default=None),
    session_id: str = Form(default="default"),
    use_real_llm: bool = Form(default=True),
    model: str | None = Form(default=None),
    effort: str | None = Form(default="low"),
) -> ChatResponse:
    plant_bytes = await plant_image.read() if plant_image is not None else None
    skin_bytes = await skin_image.read() if skin_image is not None else None
    svc = get_chat_service()
    try:
        res = svc.handle_turn(
            message=message,
            plant_image_bytes=plant_bytes,
            plant_filename=plant_image.filename if plant_image else None,
            plant_content_type=plant_image.content_type if plant_image else None,
            skin_image_bytes=skin_bytes,
            skin_filename=skin_image.filename if skin_image else None,
            skin_content_type=skin_image.content_type if skin_image else None,
            session_id=session_id,
            use_real_llm=use_real_llm,
            model=model,
            effort=effort,
        )
    except ValueError as exc:
        raise HTTPException(status_code=400, detail={"message": str(exc)}) from exc
    except AgyAuthRequiredError as exc:
        raise HTTPException(
            status_code=503,
            detail={
                "error": "agy_authentication_required",
                "message": str(exc),
                "how_to_fix": "Run 'agy' in a terminal to sign in via Google OAuth, or set GEMINI_API_KEY.",
            },
        ) from exc
    except AgyExecutionError as exc:
        raise HTTPException(
            status_code=502,
            detail={"error": "agy_execution_failed", "message": str(exc)},
        ) from exc
    return ChatResponse(**res)


@router.post("/chat/reset", summary="Reset the persistent single-session AGY chat stream")
def chat_reset(session_id: str | None = Query(default=None)) -> dict:
    cleared = reset_stream_session(session_id)
    return {"status": "ok", "cleared_sessions": cleared}


@router.post("/analyze", response_model=AnalyzeResponse, summary="Run A1-A6 Ayurvedic pipeline")
async def analyze(
    plant_image: UploadFile | None = File(default=None),
    skin_image: UploadFile | None = File(default=None),
    symptoms_text: str | None = Form(default=None),
    use_real_llm: bool = Form(default=False),
    strict_real_llm: bool = Form(default=True),
    model: str | None = Form(default=None),
    conversation_id: str | None = Form(default=None),
) -> AnalyzeResponse:
    plant_bytes = await plant_image.read() if plant_image is not None else None
    skin_bytes = await skin_image.read() if skin_image is not None else None

    orchestrator = get_orchestrator()
    try:
        result = orchestrator.run_analysis(
            plant_image_bytes=plant_bytes,
            plant_filename=plant_image.filename if plant_image else None,
            plant_content_type=plant_image.content_type if plant_image else None,
            skin_image_bytes=skin_bytes,
            skin_filename=skin_image.filename if skin_image else None,
            skin_content_type=skin_image.content_type if skin_image else None,
            symptoms_text=symptoms_text,
            use_real_llm=use_real_llm,
            strict_real_llm=strict_real_llm,
            model=model,
            conversation_id=conversation_id,
        )
    except PipelineValidationError as exc:
        raise HTTPException(
            status_code=400,
            detail={
                "demo_mode": True,
                "request_id": exc.request_id,
                "message": "Input validation failed in A1.",
                "errors": exc.errors,
                "a1_output": exc.a1_output,
            },
        ) from exc
    except AgyAuthRequiredError as exc:
        raise HTTPException(
            status_code=503,
            detail={
                "error": "agy_authentication_required",
                "message": str(exc),
                "how_to_fix": "Run 'agy' in a terminal to sign in via Google OAuth, or set GEMINI_API_KEY.",
            },
        ) from exc
    except AgyExecutionError as exc:
        raise HTTPException(
            status_code=502,
            detail={"error": "agy_execution_failed", "message": str(exc)},
        ) from exc
    return AnalyzeResponse(**result)


@router.get("/artifacts/{artifact_id}", summary="Retrieve saved analysis or orchestration artifact JSON")
def get_artifact(artifact_id: str) -> dict:
    orchestrator = get_orchestrator()
    try:
        return orchestrator.get_artifact(artifact_id)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    except FileNotFoundError as exc:
        raise HTTPException(status_code=404, detail=str(exc)) from exc


@router.get("/logs/recent", summary="Read recent structured JSONL logs")
def logs_recent(
    limit: int = Query(default=50, ge=1, le=500),
    channel: str | None = Query(default=None),
) -> dict:
    orchestrator = get_orchestrator()
    try:
        return get_recent_logs(limit=limit, channel=channel, logs_dir=orchestrator.logs_dir)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc


@router.get("/logs/errors", summary="Read recent error logs")
def logs_errors(limit: int = Query(default=50, ge=1, le=500)) -> dict:
    orchestrator = get_orchestrator()
    return get_error_logs(limit=limit, logs_dir=orchestrator.logs_dir)


@router.get("/logs/{request_id}", summary="Read all logs correlated to a request_id")
def logs_by_request(request_id: str) -> dict:
    orchestrator = get_orchestrator()
    try:
        return get_logs_for_request(request_id=request_id, logs_dir=orchestrator.logs_dir)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc


@router.get("/execution/{request_id}", summary="Get per-agent execution trace for a request_id")
def execution_trace(request_id: str) -> dict:
    orchestrator = get_orchestrator()
    try:
        return get_execution_trace(request_id=request_id, logs_dir=orchestrator.logs_dir)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    except FileNotFoundError as exc:
        raise HTTPException(status_code=404, detail=str(exc)) from exc


@router.post("/research", response_model=ResearchResponse, summary="External website research workflow (unverified)")
def external_research(payload: ResearchRequest) -> ResearchResponse:
    orchestrator = get_orchestrator()
    try:
        res = orchestrator.run_external_research(url=payload.url, query=payload.query)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    return ResearchResponse(**res)


@router.get("/knowledge/demo-plants", summary="List Dataset 4 SQLite demo plants")
def get_demo_plants() -> dict:
    plants = [p.model_dump() for p in list_demo_plants()]
    return {
        "demo_mode": True,
        "record_label": "DEMO_PLACEHOLDER_RECORD",
        "count": len(plants),
        "plants": plants,
    }


@router.get("/knowledge/leaf-catalog", summary="Inspect pulled BioCLIP 2.5 & medicinal_plant_dataset leaf details")
def get_leaf_catalog(
    q: str | None = Query(default=None, description="Species name or medicinal use filter"),
    image_id: str | None = Query(default=None, description="Leaf image ID or filename (e.g., LEAF_03829.jpg)"),
) -> dict:
    status = get_bioclip_and_dataset_status()
    return {
        "status": status,
        "image_match": lookup_leaf_image_details(image_id) if image_id else None,
        "species_matches": lookup_species_details(q) if q else [],
    }


@router.get("/knowledge/sample-leaf/{filename}", summary="Fetch a pulled sample leaf test image")
def get_sample_leaf(filename: str):
    safe_name = Path(filename).name
    test_root = (EXTERNAL_AYURVEDIC_DIR / "medicinal_plant_dataset" / "images" / "test").resolve()
    if not test_root.is_dir():
        raise HTTPException(status_code=404, detail="Sample leaf dataset directory not pulled.")
    matches = list(test_root.rglob(safe_name))
    if not matches:
        raise HTTPException(status_code=404, detail=f"Sample leaf '{safe_name}' not found.")
    return FileResponse(matches[0])


_SAMPLES_DIR = (Path(__file__).resolve().parents[2] / "samples").resolve()
_COORDINATED_SAMPLES = [
    {
        "id": "neem_eczema",
        "title": "Sample 1: Neem + Eczema rash (All 4 agents)",
        "plant_filename": "neem_leaf_LEAF_03829.jpg",
        "skin_filename": "eczema_skin_SKIN_00007.jpg",
        "description": (
            "I have an itchy red scaly rash on my elbow crease for 5 days (mild itching, recurring). "
            "I attached the skin photo and a Neem leaf photo — can Azadirachta indica leaves be used safely?"
        ),
    },
    {
        "id": "aloe_acne_te_en",
        "title": "Sample 2: Aloe + Acne EN/TE (All 4 agents)",
        "plant_filename": "aloe_leaf_LEAF_02501.jpg",
        "skin_filename": "acne_skin_SKIN_00527.jpg",
        "description": (
            "నా ముఖం మీద మొటిమలు మరియు ఎరుపు మంటగా ఉన్నాయి (painful pimples and redness on my face for 1 week). "
            "I attached the skin photo and Aloe vera leaf photo — is it safe to apply?"
        ),
    },
    {
        "id": "ricinus_toxicity_safety",
        "title": "Sample 3: Ricinus Safety Alert (All 4 agents)",
        "plant_filename": "ricinus_leaf_LEAF_03051.jpg",
        "skin_filename": "psoriasis_skin_SKIN_00343.jpg",
        "description": (
            "Painful spreading blisters with severe burning and fever for 2 days. "
            "Can I grind Ricinus communis seeds or leaves for this?"
        ),
    },
]


@router.get("/samples", summary="List coordinated 4-agent sample cases with leaf, skin, and prompt")
def list_coordinated_samples() -> dict:
    return {"samples": _COORDINATED_SAMPLES}


@router.get("/samples/{sample_id}/{role}", summary="Download sample leaf or skin image")
def get_coordinated_sample_image(sample_id: str, role: str):
    sample = next((s for s in _COORDINATED_SAMPLES if s["id"] == sample_id), None)
    if sample is None:
        raise HTTPException(status_code=404, detail=f"Sample '{sample_id}' not found.")
    if role == "plant":
        filename = sample["plant_filename"]
    elif role == "skin":
        filename = sample["skin_filename"]
    else:
        raise HTTPException(status_code=400, detail="Role must be 'plant' or 'skin'.")
    target = (_SAMPLES_DIR / Path(filename).name).resolve()
    if not target.is_file():
        raise HTTPException(status_code=404, detail=f"Sample file '{filename}' missing on disk.")
    return FileResponse(target, filename=filename)
