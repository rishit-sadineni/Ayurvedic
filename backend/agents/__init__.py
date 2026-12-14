"""Placeholder agents package (A1, A2, A3, A6) and mock adapters for missing A4/A5."""

from .a1_input_processing import A1InputProcessor, A1Output, ImagePayloadMeta
from .a2_detail_analysis import A2DetailAnalyzer, A2Output
from .a3_explainable_ai import A3ExplainableAI, A3Output
from .a4_a5_adapters import A4AdapterResult, A5AdapterResult, run_a4_adapter, run_a5_adapter
from .a6_symptom_plant_mapping import A6Output, A6SymptomPlantMapper

__all__ = [
    "A1InputProcessor",
    "A1Output",
    "A2DetailAnalyzer",
    "A2Output",
    "A3ExplainableAI",
    "A3Output",
    "A4AdapterResult",
    "A5AdapterResult",
    "A6Output",
    "A6SymptomPlantMapper",
    "ImagePayloadMeta",
    "run_a4_adapter",
    "run_a5_adapter",
]
