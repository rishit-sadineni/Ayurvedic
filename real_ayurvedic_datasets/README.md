# Real Ayurvedic Datasets — AURVEDHA Knowledge Database

Standardized, deduplicated, provenance-tracked Ayurvedic medicinal plant knowledge database built for the **AURVEDHA** project, now enriched with 6 peer-reviewed/academic literature PDFs (safety & herb–drug interactions, 11-language vernacular names including **355 Telugu species**, chemical standardization markers, conservation/trade status, India bio-geographical zones, extraction/QC/GAP protocols, 426 glossary terms, and 900 historical references).

> **Important Scientific & Clinical Notice:** Traditional uses, classical formulations, and Ayurvedic treatment procedures documented here represent historical/pharmacopoeial literature and review summaries. They are **NOT** presented as scientifically proven cures. Invasive/Panchakarma procedures and toxic botanicals (e.g., *Aconitum ferox*, *Abrus precatorius*, *Strychnos nux-vomica*, *Croton tiglium*, *Gloriosa superba*, *Aristolochia bracteolata*, *Plumbago zeylanica*) must never be self-medicated and require qualified medical/practitioner supervision.

## Folder Contents

- `processed_database/` — Final standardized outputs ready for backend integration (**23 tables + 2 views** in SQLite, `PRAGMA integrity_check = ok`, **0 foreign-key violations**, `56.05 MB`):
  - **Core tables (all original `Plant_ID`s preserved):**
    - `medicinal_plant_master.csv` (**4,163** unique `Plant_ID` species; **1,357** Ayurveda-listed; **355** with transliterated Telugu names — up from 124!; **491+** with Sanskrit names; GBIF/Wikidata/NCBI IDs)
    - `ayurvedic_properties.csv` (**710** profiles: Rasa, Guna, Virya, Vipaka, Prabhava/`amidha_prabhav_raw`, Dosha effects, Karma, conflict flags)
    - `plant_parts.csv` (**12,894** deduplicated `(plant_id, plant_part_standardized)` records)
    - `traditional_uses.csv` (**7,515** traditional/documented uses across API, CCRAS, Amidha, Nighantu, and literature PDFs)
    - `classical_formulations.csv` (**759** total: **218** polyherbal/literature compound + **541** single-herb API monographs; official AFI doses, preparation/storage notes, Pandey 2013 Table 3 ratios)
    - `formulation_ingredients.csv` (**3,067** ingredient rows linked to `formulation_id` and `plant_id`)
    - `treatment_methods.csv` (**104** records: CCRAS prep rules, disease protocols, WHO ISTA 2022 terms, 43 classical practice pages, pharmacology/shodhana/anupana/extraction/QC)
    - `plant_source_references.csv` (**11,988** provenance rows incl. 3,590 PubMed PMIDs + 882 literature PDF references)
  - **New literature-derived tables (from 6 unique PDFs via `pdf_literature_loader.py`):**
    - `vernacular_names_multilingual.csv` (**393** species across 12 columns incl. English, Sanskrit, Hindi, Bengali, Malayalam, Tamil, Kannada, **Telugu**, Gujarati, Assamese, Punjabi — Joy et al., 1998 Sec IX; **91.9%** linked to `plant_id`)
    - `herb_safety_interactions.csv` (**18** critical/high/moderate safety, contraindication, herb–drug interaction, and toxin-override entries — Kumar et al., 2017 Table 1 + Joy et al., 1998 Sec VII verified toxic monographs + Kareem 2022 safety overrides; **94.4%** linked to `plant_id`, remaining row is polyherbal *Triphala*)
    - `chemical_standardization_markers.csv` (**288** marker compounds, non-synthetic plant drugs, and active principles — Meena et al., 2009 Table 2 + Joy et al., 1998 Table 1 & Sec VIII)
    - `conservation_and_trade_status.csv` (**70** records: 8 imported, 32 exported, 30 threatened/endangered medicinal plants in India — Meena et al., 2009 Tables 3–5)
    - `biogeographical_zones.csv` (**10** Indian bio-geographical zones with species counts & representative plants — Meena et al., 2009 Table 6)
    - `extraction_processing_and_qc.csv` (**54** records: extraction/storage/GMP/GAP/HPTLC standards, *Dasamoola*/*Dasapushpa*/*Nalpamara*/*Triphala* groups, pharmacology concepts, traditional nutrition table, 26 Indian crop varieties, 8 Asian genebanks)
    - `literature_bibliography.csv` (**900** historical phytochemical/pharmacological citations — Kapoor, 1990 CRC preview pp. 14–33; **44.2%** matched to `plant_id`)
  - `dataset_validation_report.xlsx` — Styled QA workbook (Executive Summary, Conflicts & QA, Safety & Interactions, Vernacular Telugu+10, Chemical Markers, Conservation & Trade, Source Inventory, Biogeographical Zones)
  - `medicinal_plant_database.sqlite` — Integrated SQLite database (`56.05 MB`)
  - `aurvedha_queries.py` — 5 stdlib Python backend query helpers
  - `integrate_into_aushiq.py` — idempotent, non-destructive integrator (`--rollback` supported) that populates `Ayurvedic-unified/data/rust_backend.sqlite` RAG tables (`botanical_rag_profiles` = **4,163**; `rag_knowledge_chunks` = **+2,296 `aurvedha_db_*` rows** incl. safety/interactions, processing/QC, and biogeographical zones) without touching `species_catalog.csv` or existing chats
  - `build_aurvedha_db.py`, `ccras_extracted_data.py`, `supplements_loader.py`, **`pdf_literature_loader.py`** — reproducible ETL pipeline
- `zero_shot_index/` — BioCLIP 2.5 open-world zero-shot index over **1,357 Ayurveda-listed species** (metadata refreshed to **343 Telugu-named species**)
- `original_datasets/` — Copy of the 20 original source files (unmodified, SHA-256 audited)
- `dataset_supplements/` — 8 verified **CC BY 4.0** open supplementary datasets + `SOURCES_MANIFEST.json` + **`LITERATURE_PDFS_MANIFEST.json`** (metadata/hashes/licenses for the 6 literature PDFs)

## Literature PDFs Processed (Deduplicated from 17 Files; Raw Copyrighted/NC PDFs Kept Local Only)

1. **Kumar, Dobos & Rampp (2017)** — *The Significance of Ayurvedic Medicinal Plants*, J Evid Based Complementary Altern Med 22(3):494–501 (`CC BY-NC 3.0`, 8 pp.; Table 1 safety/interactions & Dravyaguna).
2. **Joy, Thomas, Mathew & Skaria (1998)** — *Medicinal Plants*, KAU AMPRS Odakkali (214 pp.; unclipped extraction of Sec VIII 378 species, Sec IX 393 species × 11 languages incl. Telugu, Table 1 non-synthetic drugs, Table 8 crop varieties, Table 9 genebanks, 426 glossary terms, verified Sec VII toxicity alerts).
3. **Kareem & Yoganandham (2022)** — *An Evaluation of Indian Ayurvedic Medicinal Plants*, IJERESM 1(3):14–18 (`CC BY 4.0`, 5 pp.; Table 1 11 plants, normalized typos, `SAFETY_CLAIM_CONFLICT` logged against broad "non-toxic" claims).
4. **Meena, Bansal & Kumar (2009)** — *Plants-herbal wealth as a potential source of ayurvedic drugs*, Asian J Tradit Med 4(4):152–170 (19 pp.; Tables 1–6: 118 plants, 34 marker drugs, 8 imported, 32 exported, 30 threatened, 10 bio-geographical zones).
5. **Pandey, Rastogi & Rawat (2013)** — *Indian Traditional Ayurvedic System of Medicine and Nutritional Supplementation*, Evid Based Complement Alternat Med 2013:376327 (`CC BY 3.0`, 12 pp.; Table 1 nutrition comparison, Table 2 18 nutraceutical plants, Table 3 38 traditional formulations with `%` ratios & doses).
6. **Kapoor (1990; eBook 2017)** — *Handbook of Ayurvedic Medicinal Plants* (CRC Press preview, 33 pp., ISBN `9780203719473`; 900 historical bibliography citations extracted; **raw copyrighted PDF NOT redistributed**).

## Key QA & Safety Issues Caught and Logged (`data_conflicts_and_qa`)

- Fixed `PLT_01622` (*Hordeum vulgare*) bogus upstream Telugu/Punjabi entry `"Gymnema sylvestre R.Br"` from `nighantu_pages.parquet`.
- Flagged **CRITICAL** typo in Pandey et al. (2013) Table 3 (*Chronic constipation*): `"Plumbago ovata (husk) 20%"` → likely meant `Plantago ovata` (Psyllium); caustic *Plumbago* must never be substituted.
- Flagged **HIGH** anomaly in Meena et al. (2009) Table 2: *Boswellia serrata* listed as containing `"20 % Sennosides"`.
- Flagged **HIGH** safety conflict in Kareem & Yoganandham (2022): broad `"completely safe / non-toxic"` claims contradict Kumar et al. (2017), Joy et al. (1998), and the presence of toxic *Aconitum ferox* and *Abrus precatorius* in their own Table 1.
- Flagged **HIGH** evidence overclaim in Pandey et al. (2013) Table 3 phrasing (`"for cancer cure"`).
- Deduplicated internal Joy 1998 monograph repeats (p. 92; pp. 152–164) and 11 exact SHA-256 duplicate PDF attachments.

## Quick Start — Integrate Into AUSHIQ Backend (1 Command)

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

hits = search_plants_by_name("Uttareni")  # Telugu name (Joy 1998) -> Achyranthes aspera
pid = hits[0]["plant_id"]
```

## Redistribution & Licensing Note

Only extracted structured CSV/SQLite/JSON metadata and bibliographic citations (plus `CC BY` supplementary files) are included in the repository. Copyrighted previews (Kapoor 1990 CRC Press), `CC BY-NC` PDFs (Kumar et al. 2017), and PDFs without explicit redistribution permission are kept **local only** and documented by hash/citation in `dataset_supplements/LITERATURE_PDFS_MANIFEST.json`.
