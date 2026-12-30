"""FastAPI application entrypoint with Swagger docs, CORS, and frontend serving."""

from __future__ import annotations

from contextlib import asynccontextmanager
from pathlib import Path

from fastapi import FastAPI
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import FileResponse
from fastapi.staticfiles import StaticFiles

from .api.desktop_agy import desktop_router
from .api.desktop_full import full_router
from .api.routes import router as v1_router
from .knowledge.ayurvedic_knowledge import load_skin_condition_catalog, load_symptom_records
from .knowledge.leaf_catalog import load_species_catalog

PROJECT_ROOT = Path(__file__).resolve().parents[1]
FRONTEND_DIR = PROJECT_ROOT / "frontend"


@asynccontextmanager
async def lifespan(_: FastAPI):
    load_species_catalog()
    load_skin_condition_catalog()
    load_symptom_records()
    yield


app = FastAPI(
    title="AUSHIQ — Nature Meets Intelligence",
    description=(
        "Multimodal Ayurvedic plant identification (BioCLIP 2.5 Huge), dermatology skin analysis "
        "(DenseNet201), symptom triage retrieval, sourced botanical mapping, web research, and general AI chat."
    ),
    version="1.0.0",
    lifespan=lifespan,
)

app.add_middleware(
    CORSMiddleware,
    allow_origins=["*"],
    allow_credentials=False,
    allow_methods=["*"],
    allow_headers=["*"],
)

app.include_router(v1_router)
app.include_router(desktop_router)
app.include_router(full_router)

if FRONTEND_DIR.is_dir():
    app.mount("/static", StaticFiles(directory=str(FRONTEND_DIR)), name="static")


@app.get("/", include_in_schema=False)
def serve_ui():
    index_file = FRONTEND_DIR / "index.html"
    if index_file.is_file():
        return FileResponse(index_file)
    return {
        "status": "ok",
        "message": "Frontend not found. Visit /docs for Swagger UI.",
    }
