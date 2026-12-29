# Real Ayurvedic Datasets — AURVEDHA Knowledge Database

Standardized, deduplicated, provenance-tracked Ayurvedic medicinal plant knowledge database built for the **AURVEDHA** project.

> **Important Scientific & Clinical Notice:** Traditional uses, classical formulations, and Ayurvedic treatment procedures documented here represent historical/pharmacopoeial literature and CCRAS research summaries. They are **NOT** presented as scientifically proven cures. Invasive/Panchakarma procedures (e.g., *Ksharasutra*, *Vamana*, *Virechana*, *Basti*, *Siravedha*, *Agnikarma*) must be supervised by a qualified registered practitioner.

## Folder Contents

- `processed_database/` — Final standardized outputs ready for backend integration:
  - `medicinal_plant_master.csv` (**4,163** unique `Plant_ID` species; **1,357** Ayurveda-listed; **124** with transliterated Telugu names; **491** with Sanskrit names; GBIF/Wikidata/NCBI IDs)
  - `ayurvedic_properties.csv` (**702** profiles: Rasa, Guna, Virya, Vipaka, Prabhava/`amidha_prabhav_raw`, Dosha effects, Karma, conflict flags)
  - `plant_parts.csv` (**12,508** deduplicated `(plant_id, plant_part_standardized)` records)
  - `traditional_uses.csv` (**7,066** traditional/documented uses across API, CCRAS, Amidha, and Nighantu)
  - `classical_formulations.csv` (**721** total: **180** polyherbal/compound + **541** single-herb API monographs; official AFI doses, preparation/storage notes, indications)
  - `formulation_ingredients.csv` (**2,841** ingredient rows linked to `formulation_id` and `plant_id`)
  - `treatment_methods.csv` (**91** records: CCRAS prep rules, disease protocols, doctrine summaries, WHO ISTA 2022 terms, and 43 classical practice pages)
  - `plant_source_references.csv` (**11,106** provenance rows incl. 3,590 PubMed PMIDs — 3,201 linked to `Plant_ID`)
  - `dataset_validation_report.xlsx` (8-sheet QA workbook: dashboard, inventory, completeness, duplicates, conflicts, manual-review queue, missing values, schema/FK checks)
  - `medicinal_plant_database.sqlite` (16 tables + 2 views, `PRAGMA integrity_check = ok`, **0 foreign-key violations**)
  - `aurvedha_queries.py` — 5 stdlib Python backend query helpers
  - `integrate_into_aushiq.py` — idempotent, non-destructive integrator (`--rollback` supported) that populates `Ayurvedic-unified/data/rust_backend.sqlite` RAG tables (`botanical_rag_profiles` = 4,163; `rag_knowledge_chunks` = +2,169 `aurvedha_db_*` rows with slug & ASCII transliteration aliases) without touching `species_catalog.csv` or existing chats
  - `build_aurvedha_db.py`, `ccras_extracted_data.py`, `supplements_loader.py` — reproducible ETL pipeline
- `original_datasets/` — Copy of the 20 original source files (unmodified, SHA-256 audited)
- `dataset_supplements/` — 8 verified **CC BY 4.0** open supplementary datasets + `SOURCES_MANIFEST.json`

## Key Supplementary Open Sources (CC BY 4.0)

- **Amidha Ayurveda Herb Database** — Varshney, S. (2025), DOI [`10.5281/zenodo.17475352`](https://doi.org/10.5281/zenodo.17475352) (`amidha_herb.json`, `amidha_zenodo_v1.0.0.zip`)
- **Age Ayurveda Nighantu Corpus** — Hugging Face [`AgeAyurveda/nighantu`](https://huggingface.co/datasets/AgeAyurveda/nighantu) (`nighantu_pages.parquet`, `nighantu_qa.parquet`, `hf_nighantu_composition.parquet`, `nighantu_kg.jsonld`)

## Quick Start — Integrate Into AUSHIQ Backend (1 Command)

Because `data/rust_backend.sqlite` is git-ignored, run this once after cloning branch `real-ayurvedic-datasets` (works on Windows/Mac/Linux, creates RAG tables if missing, zero edits to `species_catalog.csv`):

```bash
python real_ayurvedic_datasets/processed_database/integrate_into_aushiq.py
```

To undo only the imported rows later:

```bash
python real_ayurvedic_datasets/processed_database/integrate_into_aushiq.py --rollback
```

## Quick Start (Python Backend Helpers)

```python
from processed_database.aurvedha_queries import (
    search_plants_by_name,
    get_ayurvedic_properties,
    get_traditional_uses,
    find_formulations_containing_plant,
    get_source_references,
)

hits = search_plants_by_name("Pennerugadda")  # Telugu name -> Withania somnifera
pid = hits[0]["plant_id"]
props = get_ayurvedic_properties(pid)
uses = get_traditional_uses(pid)
formulations = find_formulations_containing_plant(pid)
refs = get_source_references(pid)
```

## Known Limitations (Never Fabricated)

- `prabhava` is kept `NULL` until distinct Prabhava (beyond Rasa-Guna-Virya-Vipaka) is verified; Amidha DB's `'prabhav'` array is preserved verbatim in `amidha_prabhav_raw` and mapped to `karma`.
- Telugu names are transliterated (124 species from `AgeAyurveda/nighantu`); native Telugu script (`తెలుగు`) labels via Wikidata were skipped due to HTTP 403 requiring a contact email in `User-Agent`.
- `Ayurvedic-Management-of-Common-Disease-Conditions–-Treatment-Protocols-Costing-Guidelines-Vol.-1.pdf` in `original_datasets/` is only a 4-page scanned cover/TOC excerpt (full 155-page PDF not openly available directly from `ccras.nic.in`).
- See `processed_database/dataset_validation_report.xlsx` (`Manual_Verification_Queue` & `Conflicts_Detected`) for records requiring domain-expert review.
