"""FastAPI v1 routes for chat, multimodal analysis, research, health, and backend logs."""

from __future__ import annotations

from pathlib import Path

from fastapi import APIRouter, File, Form, HTTPException, Query, UploadFile
from fastapi.responses import FileResponse

from ..agents.external_a4 import ONNX_PATH as SKIN_ONNX_PATH, A4ConfigurationError
from ..agents.external_a5 import A5ConfigurationError
from ..knowledge.ayurvedic_knowledge import load_skin_condition_catalog, load_symptom_records
from ..knowledge.leaf_catalog import (
    EXTERNAL_AYURVEDIC_DIR,
    get_bioclip_and_dataset_status,
    load_species_catalog,
    lookup_leaf_image_details,
    lookup_species_details,
)
from ..llm.llm_service import LLMExecutionError, LLMUnavailableError, LocalLLMService
from ..logging_system.log_reader import (
    get_error_logs,
    get_execution_trace,
    get_logs_for_request,
    get_recent_logs,
)
from ..orchestrator import AyurvedicOrchestrator, PipelineValidationError
from ..tools.tool_registry import get_tool_registry
from .schemas import (
    ChatAnalysisResponse,
    ChatJsonRequest,
    HealthResponse,
    ResearchRequest,
    ResearchResponse,
    ToolsStatusResponse,
)

router = APIRouter(prefix="/api/v1", tags=["ayurvedic-ai"])


def get_orchestrator() -> AyurvedicOrchestrator:
    return AyurvedicOrchestrator()


@router.get("/health", response_model=HealthResponse, summary="System, model, dataset, and LLM readiness")
def health_check() -> HealthResponse:
    bioclip = get_bioclip_and_dataset_status()
    skin_cat = load_skin_condition_catalog()
    sym_records = load_symptom_records()
    llm_st = LocalLLMService().get_status()
    return HealthResponse(
        status="ok",
        service="AUSHIQ — AI-Powered Ayurvedic Intelligence",
        models_ready={
            "plant_bioclip_2_5": bool(bioclip.get("bioclip_live_inference_ready")),
            "skin_densenet201_onnx": SKIN_ONNX_PATH.is_file(),
        },
        datasets_ready={
            "plant_species": len(load_species_catalog()),
            "skin_conditions": len(skin_cat),
            "symptom_records": len(sym_records),
        },
        llm_status=llm_st.model_dump(),
    )


@router.get("/tools/status", response_model=ToolsStatusResponse, summary="Tool capability statuses")
def tools_status(run_checks: bool = False) -> ToolsStatusResponse:
    registry = get_tool_registry()
    if run_checks:
        registry.run_all_self_tests()
    statuses = [s.model_dump() for s in registry.get_all_statuses()]
    real_count = sum(1 for s in statuses if not s["is_mock"])
    mock_count = sum(1 for s in statuses if s["is_mock"])
    return ToolsStatusResponse(
        tools=statuses,
        summary={
            "total": len(statuses),
            "real_local": real_count,
            "unavailable_or_mock": mock_count,
        },
    )


@router.get("/llm/status", summary="Inspect general-purpose LLM backend status")
def llm_status() -> dict:
    return LocalLLMService().get_status().model_dump()


def _handle_orchestrator_call(
    *,
    orchestrator: AyurvedicOrchestrator,
    plant_bytes: bytes | None,
    plant_filename: str | None,
    plant_content_type: str | None,
    skin_bytes: bytes | None,
    skin_filename: str | None,
    skin_content_type: str | None,
    text: str | None,
    use_web_search: bool,
    model: str | None,
    conversation_id: str | None,
    force_ayurvedic: bool = False,
) -> ChatAnalysisResponse:
    try:
        result = orchestrator.run_analysis(
            plant_image_bytes=plant_bytes,
            plant_filename=plant_filename,
            plant_content_type=plant_content_type,
            skin_image_bytes=skin_bytes,
            skin_filename=skin_filename,
            skin_content_type=skin_content_type,
            symptoms_text=text,
            use_web_search=use_web_search,
            model=model,
            conversation_id=conversation_id,
            force_ayurvedic=force_ayurvedic,
        )
    except PipelineValidationError as exc:
        raise HTTPException(
            status_code=400,
            detail={
                "error": "validation_error",
                "request_id": exc.request_id,
                "message": "; ".join(exc.errors),
                "errors": exc.errors,
            },
        ) from exc
    except (LLMUnavailableError, A4ConfigurationError, A5ConfigurationError) as exc:
        raise HTTPException(
            status_code=503,
            detail={
                "error": "service_unavailable",
                "message": str(exc),
            },
        ) from exc
    except LLMExecutionError as exc:
        raise HTTPException(
            status_code=502,
            detail={
                "error": "llm_error",
                "message": str(exc),
            },
        ) from exc
    return ChatAnalysisResponse(**result)


@router.post("/chat", response_model=ChatAnalysisResponse, summary="Unified chat and multimodal Ayurvedic analysis")
async def chat_multipart(
    message: str | None = Form(default=None),
    plant_image: UploadFile | None = File(default=None),
    skin_image: UploadFile | None = File(default=None),
    conversation_id: str | None = Form(default=None),
    use_web_search: bool = Form(default=False),
    model: str | None = Form(default=None),
) -> ChatAnalysisResponse:
    plant_bytes = await plant_image.read() if plant_image is not None else None
    skin_bytes = await skin_image.read() if skin_image is not None else None
    return _handle_orchestrator_call(
        orchestrator=get_orchestrator(),
        plant_bytes=plant_bytes,
        plant_filename=plant_image.filename if plant_image else None,
        plant_content_type=plant_image.content_type if plant_image else None,
        skin_bytes=skin_bytes,
        skin_filename=skin_image.filename if skin_image else None,
        skin_content_type=skin_image.content_type if skin_image else None,
        text=message,
        use_web_search=use_web_search,
        model=model,
        conversation_id=conversation_id,
    )


@router.post("/chat/json", response_model=ChatAnalysisResponse, summary="JSON chat endpoint for text & follow-ups")
def chat_json(payload: ChatJsonRequest) -> ChatAnalysisResponse:
    return _handle_orchestrator_call(
        orchestrator=get_orchestrator(),
        plant_bytes=None,
        plant_filename=None,
        plant_content_type=None,
        skin_bytes=None,
        skin_filename=None,
        skin_content_type=None,
        text=payload.message,
        use_web_search=payload.use_web_search,
        model=payload.model,
        conversation_id=payload.conversation_id,
    )


@router.post("/chat/reset", summary="Clear stored conversation history for a session")
def reset_chat_session(conversation_id: str = Query(..., min_length=1)) -> dict:
    orch = get_orchestrator()
    orch.conversations.clear_session(conversation_id)
    return {"cleared": True, "conversation_id": conversation_id}


@router.post("/analyze", response_model=ChatAnalysisResponse, summary="Multimodal Ayurvedic analysis endpoint")
async def analyze(
    plant_image: UploadFile | None = File(default=None),
    skin_image: UploadFile | None = File(default=None),
    symptoms_text: str | None = Form(default=None),
    message: str | None = Form(default=None),
    conversation_id: str | None = Form(default=None),
    use_web_search: bool = Form(default=False),
    model: str | None = Form(default=None),
) -> ChatAnalysisResponse:
    plant_bytes = await plant_image.read() if plant_image is not None else None
    skin_bytes = await skin_image.read() if skin_image is not None else None
    combined_text = symptoms_text if symptoms_text is not None else message
    return _handle_orchestrator_call(
        orchestrator=get_orchestrator(),
        plant_bytes=plant_bytes,
        plant_filename=plant_image.filename if plant_image else None,
        plant_content_type=plant_image.content_type if plant_image else None,
        skin_bytes=skin_bytes,
        skin_filename=skin_image.filename if skin_image else None,
        skin_content_type=skin_image.content_type if skin_image else None,
        text=combined_text,
        use_web_search=use_web_search,
        model=model,
        conversation_id=conversation_id,
    )


@router.get("/artifacts/{artifact_id}", summary="Retrieve saved analysis artifact JSON")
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


@router.post("/research", response_model=ResearchResponse, summary="Public web search and webpage extraction")
def external_research(payload: ResearchRequest) -> ResearchResponse:
    orchestrator = get_orchestrator()
    try:
        res = orchestrator.run_external_research(
            url=payload.url,
            query=payload.query,
            summarize=payload.summarize,
        )
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    return ResearchResponse(**res)


@router.get("/knowledge/leaf-catalog", summary="Inspect medicinal_plant_dataset species and BioCLIP status")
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


@router.get("/knowledge/sample-leaf/{filename}", summary="Fetch a sample leaf test image")
def get_sample_leaf(filename: str):
    safe_name = Path(filename).name
    test_root = (EXTERNAL_AYURVEDIC_DIR / "medicinal_plant_dataset" / "images" / "test").resolve()
    if not test_root.is_dir():
        raise HTTPException(status_code=404, detail="Sample leaf dataset directory not found.")
    matches = list(test_root.rglob(safe_name))
    if not matches:
        raise HTTPException(status_code=404, detail=f"Sample leaf '{safe_name}' not found.")
    return FileResponse(matches[0])
