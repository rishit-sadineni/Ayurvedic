"""Curated biological, botanical, and Ayurvedic classification presets for BioCLIP 2.5 Huge."""

from download_plant100 import SPECIES_METADATA

PLANT100_LABELS = [
    f"{sci} ({common})" for _, (sci, common) in sorted(SPECIES_METADATA.items(), key=lambda x: x[0])
]

PRESETS = {
    "ayurvedic_plants": {
        "name": "Ayurvedic & Medicinal Plants",
        "description": "Key medicinal plants and herbs commonly used in Ayurveda.",
        "template": "a botanical photo of {label}",
        "labels": [
            "Azadirachta indica (Neem)",
            "Ocimum tenuiflorum (Tulsi / Holy Basil)",
            "Withania somnifera (Ashwagandha)",
            "Curcuma longa (Turmeric / Haldi)",
            "Bacopa monnieri (Brahmi)",
            "Centella asiatica (Gotu Kola / Mandukaparni)",
            "Tinospora cordifolia (Giloy / Guduchi)",
            "Aloe vera (Ghritkumari)",
            "Phyllanthus emblica (Amla / Indian Gooseberry)",
            "Terminalia arjuna (Arjuna)",
            "Asparagus racemosus (Shatavari)",
            "Moringa oleifera (Drumstick / Shigru)",
            "Zingiber officinale (Ginger / Adrak)",
            "Piper nigrum (Black Pepper / Maricha)",
            "Glycyrrhiza glabra (Licorice / Yashtimadhu)",
            "Hibiscus rosa-sinensis (Japa / Shoe Flower)",
            "Catharanthus roseus (Sadabahar / Periwinkle)",
            "Aegle marmelos (Bael / Bilva)",
        ],
    },
    "plant_organs": {
        "name": "Plant Organs & Morphology",
        "description": "Identify the visible plant structure or botanical specimen part.",
        "template": "a photo of a plant {label}",
        "labels": [
            "leaf",
            "flower",
            "fruit",
            "seed or pod",
            "bark or trunk",
            "root or rhizome",
            "stem or branch",
            "whole plant",
        ],
    },
    "plant_health": {
        "name": "Plant Health & Leaf Pathology",
        "description": "Assess general visual leaf condition and common plant diseases.",
        "template": "a photo of a {label}",
        "labels": [
            "healthy green plant leaf",
            "leaf with powdery mildew fungal infection",
            "leaf with brown leaf spot disease",
            "leaf with rust fungal pustules",
            "yellowing chlorotic leaf from nutrient deficiency",
            "leaf with insect or pest chewing damage",
            "dried or wilted plant leaf",
        ],
    },
    "broad_taxa": {
        "name": "Tree of Life — Broad Taxa",
        "description": "High-level biological kingdoms and major organism classes.",
        "template": "{label}",
        "labels": [
            "Plantae (flowering plant or fern)",
            "Fungi (mushroom or lichen)",
            "Insecta (insect)",
            "Arachnida (spider or scorpion)",
            "Aves (bird)",
            "Mammalia (mammal)",
            "Reptilia (reptile)",
            "Amphibia (amphibian)",
            "Actinopterygii (fish)",
            "Mollusca (snail or mollusk)",
        ],
    },
    "habitats": {
        "name": "Ecological Habitats",
        "description": "Classify ecosystem and habitat context (a BioCLIP 2.5 Huge strength).",
        "template": "an organism in a {label}",
        "labels": [
            "tropical rainforest",
            "arid desert",
            "freshwater river or pond",
            "coral reef marine habitat",
            "temperate forest",
            "grassland or savanna",
            "mangrove wetland",
            "alpine mountain meadow",
        ],
    },
    "medicinal_fungi": {
        "name": "Medicinal & Wild Fungi",
        "description": "Common medicinal and wild mushroom species.",
        "template": "{label}",
        "labels": [
            "Ganoderma lucidum (Reishi)",
            "Hericium erinaceus (Lion's Mane)",
            "Trametes versicolor (Turkey Tail)",
            "Cordyceps militaris",
            "Inonotus obliquus (Chaga)",
            "Lentinula edodes (Shiitake)",
            "Pleurotus ostreatus (Oyster mushroom)",
            "Amanita muscaria (Fly agaric)",
        ],
    },
    "plant100_species": {
        "name": "100 Tropical & Medicinal Plants (Plant100-CLS)",
        "description": "All 100 plant species from the Plant100-CLS benchmark.",
        "template": "a botanical photo of {label}",
        "labels": PLANT100_LABELS,
    },
}

PROMPT_TEMPLATES = [
    {"id": "raw", "name": "Raw label (BioCLIP default)", "template": "{label}"},
    {"id": "photo", "name": "Photo of {label}", "template": "a photo of {label}"},
    {"id": "botanical", "name": "Botanical photo of {label}", "template": "a botanical photo of {label}"},
    {"id": "specimen", "name": "Biological specimen of {label}", "template": "a biological specimen of {label}"},
]
