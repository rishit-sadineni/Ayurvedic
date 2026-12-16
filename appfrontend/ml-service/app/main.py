import io
import os
from pathlib import Path
from fastapi import FastAPI, File, Form, HTTPException, UploadFile
from fastapi.middleware.cors import CORSMiddleware
from PIL import Image, UnidentifiedImageError

try:
    import pillow_heif

    pillow_heif.register_heif_opener()
except ImportError:
    pass

from app.schemas import SymptomAnalyzeRequest, UnifiedPredictResponse
from models.plant_classification import PlantLeafClassifier
from models.skin_condition_classification import SkinConditionClassifier
from models.symptom_text_classification import SymptomTextClassifier

app = FastAPI(
    title="AURVEDHA ML Inference Service",
    description=(
        "FastAPI microservice for medicinal leaf classification (40 species), bilingual EN/TE symptom "
        "classification (74 conditions), skin-condition screening (6 classes), and PyTorch/OpenCV Grad-CAM."
    ),
    version="0.2.0-phase2",
)

allowed_origins = os.getenv("ALLOWED_ORIGINS", "http://localhost:5000,http://localhost:5173").split(",")
app.add_middleware(
    CORSMiddleware,
    allow_origins=[origin.strip() for origin in allowed_origins if origin.strip()],
    allow_credentials=True,
    allow_methods=["*"],
    allow_headers=["*"],
)

plant_classifier = PlantLeafClassifier()
skin_classifier = SkinConditionClassifier()
symptom_classifier = SymptomTextClassifier()

ALLOWED_IMAGE_TYPES = {
    "image/jpeg",
    "image/jpg",
    "image/pjpeg",
    "image/png",
    "image/webp",
    "image/heic",
    "image/heif",
    "image/heic-sequence",
    "image/heif-sequence",
    "image/avif",
    "image/bmp",
    "image/x-ms-bmp",
    "image/gif",
    "image/tiff",
}

ALLOWED_IMAGE_EXTS = {
    ".jpg",
    ".jpeg",
    ".png",
    ".webp",
    ".heic",
    ".heif",
    ".avif",
    ".bmp",
    ".gif",
    ".tif",
    ".tiff",
}


def _validate_upload(file: UploadFile, raw_bytes: bytes) -> None:
    if not raw_bytes:
        raise HTTPException(status_code=400, detail="Uploaded image file is empty.")
    ctype = (file.content_type or "").lower().split(";")[0].strip()
    ext = Path(file.filename or "").suffix.lower()
    if ctype and ctype not in ALLOWED_IMAGE_TYPES and not ctype.startswith("image/"):
        if not (ctype == "application/octet-stream" and ext in ALLOWED_IMAGE_EXTS):
            raise HTTPException(status_code=400, detail=f"Unsupported image content-type: {file.content_type}")
    try:
        with Image.open(io.BytesIO(raw_bytes)) as img:
            img.verify()
    except (UnidentifiedImageError, OSError, ValueError) as err:
        raise HTTPException(status_code=400, detail=f"Uploaded file could not be decoded as a valid image: {err}") from err


@app.get("/health")
def health_check():
    return {
        "status": "ok",
        "service": "aurvedha-ml-service",
        "phase": "phase-2",
        "models": {
            "plant_classification": {
                "model_name": plant_classifier.model_name,
                "status": plant_classifier.model_status,
                "is_mock": plant_classifier.is_mock,
                "classes": 40,
            },
            "skin_condition_classification": {
                "model_name": skin_classifier.model_name,
                "status": skin_classifier.model_status,
                "is_mock": skin_classifier.is_mock,
                "classes": 6,
            },
            "symptom_text_classification": {
                "model_name": symptom_classifier.model_name,
                "status": symptom_classifier.model_status,
                "is_mock": symptom_classifier.is_mock,
                "classes": 74,
            },
        },
    }


@app.post("/predict/plant", response_model=UnifiedPredictResponse)
async def predict_plant(file: UploadFile = File(...)):
    raw_bytes = await file.read()
    _validate_upload(file, raw_bytes)
    try:
        return plant_classifier.predict(raw_bytes, file.filename or "leaf.jpg", file.content_type)
    except ValueError as err:
        raise HTTPException(status_code=400, detail=str(err)) from err


@app.post("/predict/symptoms", response_model=UnifiedPredictResponse)
async def predict_symptoms(payload: SymptomAnalyzeRequest):
    return symptom_classifier.predict(payload.text, payload.language or "auto")


@app.post("/predict/skin", response_model=UnifiedPredictResponse)
async def predict_skin(file: UploadFile = File(...)):
    raw_bytes = await file.read()
    _validate_upload(file, raw_bytes)
    try:
        return skin_classifier.predict(raw_bytes, file.filename or "skin.jpg", file.content_type)
    except ValueError as err:
        raise HTTPException(status_code=400, detail=str(err)) from err


@app.post("/explain/gradcam")
async def explain_gradcam(
    modality: str = Form("plant"),
    file: UploadFile = File(...),
):
    raw_bytes = await file.read()
    _validate_upload(file, raw_bytes)
    try:
        if modality == "skin":
            result = skin_classifier.predict(raw_bytes, file.filename or "skin.jpg", file.content_type)
        else:
            result = plant_classifier.predict(raw_bytes, file.filename or "leaf.jpg", file.content_type)
    except ValueError as err:
        raise HTTPException(status_code=400, detail=str(err)) from err

    return {
        "modality": modality,
        "is_mock": result["is_mock"],
        "gradcam": result["explanation"]["gradcam"],
        "input_metadata": result["input_metadata"],
    }
