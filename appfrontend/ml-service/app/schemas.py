from typing import Any, Dict, List, Optional
from pydantic import BaseModel, Field


class UnifiedPredictionItem(BaseModel):
    rank: int
    id: str
    label: str
    display_name: str
    confidence: float = Field(..., ge=0.0, le=1.0)
    is_mock: bool = False
    metadata: Dict[str, Any] = Field(default_factory=dict)


class GradCamExplanation(BaseModel):
    available: bool
    is_mock: bool = False
    method: str
    target_layer: str
    summary: str
    attention_regions: List[Dict[str, Any]]
    heatmap_preview_data_url: Optional[str] = None


class UnifiedExplanation(BaseModel):
    method: str
    summary: str
    gradcam: Optional[GradCamExplanation] = None
    tokens: Optional[List[str]] = None
    detected_language: Optional[str] = None
    red_flag_warning: Optional[bool] = None


class UnifiedPredictResponse(BaseModel):
    modality: str
    model_name: str
    model_status: str
    is_mock: bool
    evaluation_summary: Optional[Dict[str, Any]] = None
    predictions: List[UnifiedPredictionItem]
    explanation: UnifiedExplanation
    input_metadata: Dict[str, Any] = Field(default_factory=dict)
    safety_notice: str
    limitations: List[str]


class SymptomAnalyzeRequest(BaseModel):
    text: str = Field(..., min_length=2, max_length=3000)
    language: Optional[str] = Field(default="auto", description="en, te, or auto")
