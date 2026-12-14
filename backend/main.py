"""FastAPI application entrypoint with Swagger docs, CORS, and test UI serving."""

from __future__ import annotations

from contextlib import asynccontextmanager
from pathlib import Path

from fastapi import FastAPI
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import FileResponse
from fastapi.staticfiles import StaticFiles

from .api.routes import router as v1_router
from .knowledge.sample_data import ensure_demo_data_seeded

PROJECT_ROOT = Path(__file__).resolve().parents[1]
FRONTEND_DIR = PROJECT_ROOT / "frontend"


@asynccontextmanager
async def lifespan(_: FastAPI):
    ensure_demo_data_seeded()
    yield


app = FastAPI(
    title="Ayurvedic Medicinal Plant Identification System (DEMO MODE)",
    description=(
        "Functional test environment with placeholder agents (A1, A2, A3, A6), "
        "mock A4/A5 adapters, Dataset 4 SQLite demo records, and DSH tool status reporting. "
        "DEMO MODE ONLY — not a production AI or medical system."
    ),
    version="0.1.0-demo",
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

if FRONTEND_DIR.is_dir():
    app.mount("/static", StaticFiles(directory=str(FRONTEND_DIR)), name="static")


@app.get("/", include_in_schema=False)
def serve_test_ui():
    index_file = FRONTEND_DIR / "index.html"
    if index_file.is_file():
        return FileResponse(index_file)
    return {
        "demo_mode": True,
        "message": "Frontend not found. Visit /docs for Swagger UI.",
    }
