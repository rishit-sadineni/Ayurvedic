"""Dataset 4 SQLite demo knowledge base package."""

from .database import DEFAULT_DB_PATH, get_connection, init_database
from .leaf_catalog import (
    get_bioclip_and_dataset_status,
    load_leaf_image_metadata_index,
    load_species_catalog,
    lookup_leaf_image_details,
    lookup_species_details,
)
from .retrieval import list_demo_plants, query_symptom_plant_mappings
from .sample_data import ensure_demo_data_seeded
from .schema import DemoPlantRecord, DemoSymptomMappingRecord

__all__ = [
    "DEFAULT_DB_PATH",
    "DemoPlantRecord",
    "DemoSymptomMappingRecord",
    "ensure_demo_data_seeded",
    "get_bioclip_and_dataset_status",
    "get_connection",
    "init_database",
    "list_demo_plants",
    "load_leaf_image_metadata_index",
    "load_species_catalog",
    "lookup_leaf_image_details",
    "lookup_species_details",
    "query_symptom_plant_mappings",
]
