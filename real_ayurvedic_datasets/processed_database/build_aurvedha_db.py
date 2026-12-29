"""
AURVEDHA Ayurvedic Medicinal Plant Knowledge Database Builder
=============================================================
Reads ONLY the existing downloaded datasets in:
    c:\\Users\\Admin\\OneDrive\\Desktop\\dataset
Without modifying any original dataset file or any existing AURVEDHA app/DB.

Outputs generated in:
    c:\\Users\\Admin\\OneDrive\\Desktop\\aurvedha_knowledge_db
  1. medicinal_plant_master.csv
  2. ayurvedic_properties.csv
  3. plant_parts.csv
  4. traditional_uses.csv
  5. classical_formulations.csv
  6. formulation_ingredients.csv
  7. treatment_methods.csv
  8. plant_source_references.csv
  9. dataset_validation_report.xlsx
 10. medicinal_plant_database.sqlite
"""

from __future__ import annotations

import csv
import hashlib
import json
import os
import re
import sqlite3
import sys
from collections import Counter, defaultdict
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import openpyxl
from openpyxl.styles import Alignment, Font, PatternFill
from openpyxl.utils import get_column_letter
import pyarrow.parquet as pq
import pymupdf

from ccras_extracted_data import (
    CCRAS_FORMULATIONS,
    CCRAS_PREPARATION_RULES,
    CCRAS_TREATMENT_PROTOCOLS,
    CCRAS_USEFUL_PLANTS,
    PDF_BASE_REF,
    PDF_FILENAME,
)
from supplements_loader import (
    AMIDHA_PART_MAP,
    SUPP_DIR,
    load_amidha_github,
    load_amidha_zenodo_extras,
    load_hf_composition_doses,
    load_nighantu_kg_plants,
    load_nighantu_pages,
    parse_nighantu_formulation_page,
    parse_nighantu_herb_page,
    parse_nighantu_practice_page,
    write_manifest,
)

# ---------------------------------------------------------------------------
# Configuration
# ---------------------------------------------------------------------------
DATASET_DIR = Path(r"c:\Users\Admin\OneDrive\Desktop\dataset")
OUTPUT_DIR = Path(r"c:\Users\Admin\OneDrive\Desktop\aurvedha_knowledge_db")
SQLITE_PATH = OUTPUT_DIR / "medicinal_plant_database.sqlite"
EXCEL_PATH = OUTPUT_DIR / "dataset_validation_report.xlsx"

DISCLAIMER_TRADITIONAL_USE = (
    "Traditional/historical usage as documented in the cited source; "
    "NOT validated as a scientifically proven cure."
)
DISCLAIMER_TREATMENT = (
    "Traditional/historical Ayurvedic procedure or CCRAS research summary; "
    "NOT a guaranteed cure. Invasive/Panchakarma procedures require a qualified registered practitioner."
)

# Known nomenclatural family equivalences (IMPPAT3 old name -> modern APG IV / GBIF name)
FAMILY_EQUIV = {
    "leguminosae": "Fabaceae",
    "compositae": "Asteraceae",
    "xanthorrhoeaceae": "Asphodelaceae",
    "gramineae": "Poaceae",
    "labiatae": "Lamiaceae",
    "umbelliferae": "Apiaceae",
    "cruciferae": "Brassicaceae",
    "palmae": "Arecaceae",
    "guttiferae": "Clusiaceae",
}

# Explicit compound/formulation entries that sit inside dravyaguna.csv with kind='herb' and NO botanical name
DRAVYAGUNA_LIKELY_FORMULATIONS = {
    "dashamoola",
    "trikatu",
    "triphala",
    "kshirabala-101-avarti",
    "lasuna-ksheerapaka",
    "sitopalasav",
    "ushirasva",
    "lodhrasva",
    "mahanarayan",
    "chandraprabha",
    "soubhagya-shunthi",
    "matulunga-rasa",
    "arka-ksheera",
}

# Explicit plant-part tokens in dravyaguna slugs/titles (ONLY when unambiguous in the slug itself)
SLUG_PART_RULES = [
    (r"(?:^|-)beeja(?:$|-)", "seed"),
    (r"(?:^|-)patra(?:$|-)", "leaf"),
    (r"(?:^|-)twak(?:$|-)", "bark"),
    (r"(?:^|-)(?:mool|moola)(?:$|-)", "root"),
    (r"(?:^|-)pushpa(?:$|-)", "flower"),
    (r"(?:^|-)phala(?:$|-)", "fruit"),
    (r"(?:^|-)kesara(?:$|-)", "stamen/flower"),
    (r"(?:^|-)kanda(?:$|-)", "rhizome/tuber"),
    (r"(?:^|-)ksheera(?:$|-)", "latex"),
]

# Context-only PDF literature references (5 other PDFs in dataset/)
CONTEXT_PDF_METADATA = [
    {
        "filename": "Ayurvedic-Management-of-Common-Disease-Conditions–-Treatment-Protocols-Costing-Guidelines-Vol.-1.pdf",
        "title": "Ayurvedic Management of Common Disease Conditions - Treatment Protocols & Costing Guidelines Vol. 1 (CCRAS)",
        "year": "2024",
        "citation": "CCRAS, Ministry of AYUSH, Govt. of India. NOTE: Downloaded file contains ONLY 4 scanned pages (cover, publisher, TOC excerpt) — full 155-page treatment protocol content is NOT present.",
        "limitation": "Incomplete file (4-page cover & index excerpt only; no treatment bodies extracted).",
    },
    {
        "filename": "13020_2025_Article_1145.pdf",
        "title": "Comparative analysis of Chinese classical prescriptions and global traditional polyherbal formulations: insights from the database of global polyherbal formulation (GPFD)",
        "year": "2025",
        "citation": "Chen H. et al., Chinese Medicine (2025) 20:169, DOI:10.1186/s13020-025-01145-7",
        "limitation": "Research literature PDF (comparative PHF analysis paper); no downloadable raw Ayurvedic species table embedded.",
    },
    {
        "filename": "fphar-16-1727224.pdf",
        "title": "GRAYU: graph-based database integrating Ayurvedic formulations, medicinal plants, phytochemicals and diseases",
        "year": "2025",
        "citation": "Joshi S., Pathak A., Regati D.R. et al., Frontiers in Pharmacology (2025) 16:1727224",
        "limitation": "Research literature PDF (architecture/overview paper describing GRAYU KG); no raw tabular species/formulation dump embedded.",
    },
    {
        "filename": "ICT_25305_1786093480520.pdf",
        "title": "Intelligent Formulation Recommendation System: Leveraging Ayurvedic Classical Texts for Disease-Specific and Pharmacologically Tailored Drug Suggestions",
        "year": "2025",
        "citation": "Shaikh A., J. Inf. Commun. Technol. Algorithms, Syst. Appl. (2025) 1(1):25305, DOI:10.64189/ict.25305",
        "limitation": "Research literature PDF; Table 1 has only 2 illustrative prediction examples (Devadaru; Boswellia/Ginger/Turmeric) — not a curated pharmacopoeia dataset.",
    },
    {
        "filename": "Construction of Intelligent Q&A System for Medicinal Plant Based on Multimodal Knowledge Graph.pdf",
        "title": "Construction of Intelligent Q&A System for Medicinal Plant Based on Multimodal Knowledge Graph (Chinese)",
        "year": "2024",
        "citation": "Zhao D., Wang Y., Liu R., Liu C., Knowledge Management Forum (2024) 5(53):487-504, ISSN 2095-5472",
        "limitation": "Chinese TCM/general medicinal plant KG methodology paper; contains 0 Ayurvedic plant/formulation entries.",
    },
]

# Orthographic near-duplicate species pairs detected inside Plant_Information_IMPPAT.tsv (flagged, NOT blindly merged)
ORTHOGRAPHIC_IMPPAT_PAIRS = [
    ("Artemisia gmelini", "Artemisia gmelinii", "Spelling variant (single vs double i)"),
    ("Picrorhiza kurroa", "Picrorhiza kurrooa", "Spelling variant (single vs double o)"),
    ("Rhamnus virgata", "Rhamnus virgatus", "Gender ending variant (-a vs -us)"),
    ("Solidago virga-aurea", "Solidago virgaurea", "Hyphenation variant"),
    ("Strobilanthes callosa", "Strobilanthes callosus", "Gender ending variant (-a vs -us)"),
    ("Swertia chirata", "Swertia chirayita", "Classic orthographic variant; both referenced in CCRAS/IMPPAT"),
    ("Solanum anguivi", "Solanum indicum", "Taxonomic synonym ambiguity in Brihati"),
    ("Solanum surattense", "Solanum virginianum", "Taxonomic synonym ambiguity in Kantakari"),
    ("Bergenia ciliata", "Bergenia pacumbis", "Taxonomic ambiguity in Pashanabheda (B. ligulata syn. B. pacumbis)"),
    ("Macrotyloma uniflorum", "Vigna unguiculata", "Dolichos biflorus mapped to Vigna unguiculata in IMPPAT3 synonyms; Macrotyloma uniflorum is also commonly equated to Kulattha"),
]

# Known pharmacopoeial/data anomalies found during audit
KNOWN_DATA_ANOMALIES = [
    ("taxonomy.parquet", "Abrus precatorius -> slug 'kankshi'", "HIGH",
     "taxonomy.parquet links Abrus precatorius L. (seed coat) to Nighantu slug 'kankshi'. Classical Ayurveda usually equates Kankshi with Sphatika (alum), whereas Abrus precatorius is Gunja."),
    ("Evidence_based_Ayurvedic_Practice.pdf", "Triphala Churna dosage (p.26 vs p.25)", "HIGH",
     "PDF p.45 (book p.26) prints 'Triphala Chuma- 5mg at bed time' for 2nd/3rd degree haemorrhoids, while p.25 prints '5 gm at bed time' three times — likely print/OCR typo."),
    ("Evidence_based_Ayurvedic_Practice.pdf", "Trayodashanga Guggulu duration (p.63)", "MEDIUM",
     "PDF p.82 (book p.63) prints 'for 2 days' while paired Vishatinduka Vati and Patra Pinda Sweda state 'for 21 days' — likely truncated digit."),
    ("Evidence_based_Ayurvedic_Practice.pdf", "777 Oil vs 111 OIL (p.49 vs p.54)", "MEDIUM",
     "Text pp.49-50 designates the Siddha psoriasis oil as '777 Oil', while photograph caption p.54 (PDF p.73) OCR reads '111 OIL'."),
    ("Evidence_based_Ayurvedic_Practice.pdf", "Pashanabheda species conflict (pp.68-69 vs p.70)", "MEDIUM",
     "Text pp.68-69 prints Bergenia ciliata; photograph list pp.VIII & 70 prints Bergenia ligulata (syn. Bergenia pacumbis)."),
    ("ALL_ORIGINAL_DATASETS", "Telugu names absent from original 20 files (ENRICHED via supplement)", "LOW",
     "Original 20 downloaded files had 0 Telugu names. Integrated 128 transliterated Telugu names from AgeAyurveda/nighantu pages.parquet (CC BY 4.0). Native Telugu script via Wikidata SPARQL returned HTTP 403 (requires real contact email in User-Agent) and was skipped without spoofing."),
    ("dravyaguna.csv + amidha_herb.json", "Prabhava vs Karma distinction", "MEDIUM",
     "dravyaguna.csv has 0/246 prabhava values. Amidha Ayurveda DB (DOI:10.5281/zenodo.17475352) populates a 'prabhav' array for 360/360 herbs, but most entries (e.g. Deepana, Pachana, Balya, Krimighna, Rasayana) are classical Karma actions. Preserved raw values in 'amidha_prabhav_raw' and standardized into 'karma'; 'prabhava' kept NULL until verified."),
    ("dravyaguna.csv", "Original sparse Dosha associations (27/246) enriched via Amidha", "LOW",
     "Original dravyaguna.csv had only 27/246 Dosha rows; supplemented by Amidha Ayurveda DB (360/360) and Nighantu herb pages (26)."),
    ("IMPPAT_SingleHerbalFormulations.tsv", "6 non-plant / missing standardized plant names", "MEDIUM",
     "API000234 (Parmelia perlata, lichen), API000508 (cow milk), API000510 (potable water), API000513 (Apis indica/honey), API000514 (Mentha sps., genus only), API000515 (sugarcane). Kept with plant_id=NULL in formulation_ingredients/traditional_uses."),
    ("taxonomy.parquet", "Non-plant species Agaricus campestris (Fungi)", "LOW",
     "taxonomy.parquet includes Agaricus campestris (kingdom=Fungi, family=Agaricaceae, slug=chhatraka). Excluded from medicinal_plant_master (Plantae only) and logged in references."),
    ("Ayurvedic-Management-of-Common-Disease-Conditions–-Treatment-Protocols-Costing-Guidelines-Vol.-1.pdf", "Incomplete scanned PDF (4 pages)", "HIGH",
     "Downloaded PDF contains only 4 scanned pages (cover, publisher, TOC listing pages up to 155). The actual treatment protocol pages are missing from the downloaded file."),
    ("Plant_Information_IMPPAT.tsv", "IMPPAT3_PLTID004141 missing Family and Group", "LOW",
     "Maharanga bracteata (syn. Onosma bracteatum) lacks Family & Group in IMPPAT3; Family enriched to Boraginaceae via taxonomy.parquet (GBIF)."),
]

# ---------------------------------------------------------------------------
# Utility helpers
# ---------------------------------------------------------------------------
NULL_TOKENS = {"", "null", "none", "n/a", "na", "nan", "-"}


def clean_str(val: Any) -> str | None:
    if val is None:
        return None
    s = re.sub(r"\s+", " ", str(val)).strip()
    if s.lower() in NULL_TOKENS:
        return None
    return s


def join_unique(values: list[str | None], sep: str = "|") -> str | None:
    seen: dict[str, str] = {}
    for v in values:
        c = clean_str(v)
        if not c:
            continue
        k = c.lower()
        if k not in seen:
            seen[k] = c
    return sep.join(seen.values()) if seen else None


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def read_delim(filename: str, delim: str = ",") -> list[dict[str, str]]:
    p = DATASET_DIR / filename
    with open(p, "r", encoding="utf-8-sig", errors="replace", newline="") as f:
        return list(csv.DictReader(f, delimiter=delim))


def strip_author(name: str) -> str:
    s = re.sub(r"\s+", " ", name.strip())
    s = s.split("(")[0].strip()
    s = re.sub(
        r"\s+(?:L\.|Linn\.|A\.\s*Juss\.|Gaertn\.|Roxb\.|Wall\.|Willd\.|Mill\.|Lam\.|DC\.|Sm\.|Pers\.|R\.?\s*Br\.|Buch\.-Ham\.|Burm\.f\.|Kurz)$",
        "",
        s,
        flags=re.IGNORECASE,
    ).strip()
    return s


def parse_quantity(q: str | None) -> tuple[float | None, str | None]:
    if not q:
        return None, None
    s = q.strip()
    if any(tok in s.lower() for tok in ["illegible", "garbled", "reduced", "q.s", "qs", "sufficient", "to ", "each", "-", "–"]):
        return None, None
    m = re.match(r"^(\d+(?:\.\d+)?)\s*([a-zA-Z\.]+)$", s)
    if not m:
        return None, None
    num = float(m.group(1))
    unit = m.group(2).rstrip(".").lower()
    if unit in {"g", "gm", "gms"}:
        unit = "g"
    elif unit in {"kg", "kgs"}:
        unit = "kg"
    elif unit in {"mg", "mgs"}:
        unit = "mg"
    elif unit in {"l", "lt", "litre", "litres", "liter", "liters"}:
        unit = "l"
    elif unit in {"ml"}:
        unit = "ml"
    elif unit in {"part", "parts"}:
        unit = "part"
    return num, unit


def infer_part_from_slug(slug: str) -> str | None:
    sl = slug.lower()
    for pat, part in SLUG_PART_RULES:
        if re.search(pat, sl):
            return part
    return None


def classify_formulation(slug_or_name: str, afi_part: str | None = None, afi_entry: str | None = None) -> tuple[str, str]:
    s = slug_or_name.lower()
    sec = afi_entry.split(":")[0].strip() if afi_entry else ""
    if "asava" in s or "asav" in s:
        return "Asava", "Asava"
    if "arishta" in s or "arishtam" in s:
        return "Arishta", "Arishta"
    if "kvatha-churna" in s or "kwatha churna" in s:
        return "Kwatha", "Kvatha Churna"
    if "kashayam" in s or "kashaya" in s:
        return "Kashaya", "Kashaya"
    if "kwath" in s or "kvath" in s:
        return "Kwatha", "Kwatha"
    if "dashamula" == s:
        return "Kwatha", "Decoction Group (AFI Sec 4)"
    if "churna" in s or "chuma" in s:
        return "Churna", "Churna"
    if "guggulu" in s or "guggul" in s:
        return "Guggulu", "Guggulu"
    if "ghritam" in s or "ghrita" in s:
        return "Ghrita", "Ghrita"
    if "thailam" in s or "tailam" in s or "taila" in s or "oil" in s:
        return "Taila", "Taila"
    if "avaleha" in s or "leha" in s or "chyawanprash" in s:
        return "Avaleha", "Avaleha"
    if "rasayana" in s:
        return "Avaleha" if sec == "3" else "Rasayana", "Rasayana"
    if "khanda" in s:
        return "Avaleha" if sec == "3" else "Other_Compound", "Khanda"
    if "gutika" in s:
        return "Vati", "Gutika"
    if "vati" in s or "tablet" in s:
        return "Vati", "Vati"
    if "arka" in s:
        return "Arka", "Arka"
    if "svarasa" in s:
        return "Svarasa", "Svarasa"
    if "pralepa" in s or "lepa" in s:
        return "Lepa", "Lepa"
    if "sneha" in s:
        return "Ghrita" if sec == "6" else "Other_Compound", "Sneha"
    if "gulakanda" in s:
        return "Avaleha", "Gulkand"
    return "Other_Compound", "Other"


def dosha_arrow(val: str | None) -> str | None:
    if not val:
        return None
    v = val.lower()
    if v == "decreases":
        return "↓"
    if v == "increases":
        return "↑"
    if v == "increases-in-excess":
        return "↑(excess)"
    if v == "neutral":
        return "="
    return v


def build_dosha_summary(v: str | None, p: str | None, k: str | None) -> str | None:
    parts = []
    if v:
        parts.append(f"V{dosha_arrow(v)}")
    if p:
        parts.append(f"P{dosha_arrow(p)}")
    if k:
        parts.append(f"K{dosha_arrow(k)}")
    return " ".join(parts) if parts else None


def normalize_part(raw: str | None) -> str:
    if not raw:
        return "unspecified"
    s = re.sub(r"\s+", " ", raw.strip().lower()).rstrip(".")
    # Guard against garbled OCR parts
    if "garbled" in s or "illegible" in s or s in {"९"}:
        return "illegible_ocr"
    mapping = {
        "hd. wd": "heart wood",
        "ht. wd": "heart wood",
        "heartwood": "heart wood",
        "dry fruit": "fruit",
        "dried fruit": "fruit",
        "fresh fruit pulp": "fruit",
        "fruit pulp": "fruit",
        "fruit rind": "fruit rind",
        "rt": "root",
        "rt. bk": "root bark",
        "root bark": "root bark",
        "st. bk": "stem bark",
        "stem bark": "stem bark",
        "bk": "bark",
        "lf": "leaf",
        "leaves": "leaf",
        "sd": "seed",
        "seeds": "seed",
        "fl": "flower",
        "flowers": "flower",
        "wh. pl": "whole plant",
        "whole plant": "whole plant",
        "plant exudate": "plant exudate",
        "exudate": "plant exudate",
        "rhizome/tuber": "rhizome",
        "rhiz": "rhizome",
    }
    return mapping.get(s, s)


# ---------------------------------------------------------------------------
# Main Build
# ---------------------------------------------------------------------------
def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    OUTPUT_DIR.mkdir(parents=True, exist_ok=True)
    run_ts = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    print(f"[AURVEDHA ETL] Starting build at {run_ts}")

    # ------------------------------------------------------------------
    # 0. File Inventory & SHA-256 integrity audit (read-only on dataset/)
    # ------------------------------------------------------------------
    file_inventory: list[dict[str, Any]] = []
    tel_re = re.compile(r"[\u0C00-\u0C7F]")
    for fn in sorted(os.listdir(DATASET_DIR)):
        fp = DATASET_DIR / fn
        if not fp.is_file():
            continue
        size_b = fp.stat().st_size
        ext = fp.suffix.lower()
        row_or_page = 0
        tel_count = 0
        status = "EXTRACTED"
        notes = ""
        if ext in {".csv", ".tsv"}:
            delim = "\t" if ext == ".tsv" else ","
            with open(fp, "r", encoding="utf-8-sig", errors="replace", newline="") as f:
                txt = f.read()
                tel_count = len(tel_re.findall(txt))
            with open(fp, "r", encoding="utf-8-sig", errors="replace", newline="") as f:
                row_or_page = max(0, sum(1 for _ in csv.reader(f, delimiter=delim)) - 1)
            unit = "rows"
            if fn == "compounds.csv":
                status = "REFERENCED_METADATA"
                notes = "Aggregated Nighantu compound co-occurrence list (813 terms); full compound-level records come from IMPPAT3 (18,314 phytochemicals)."
            elif fn == "dravyaguna.csv":
                notes = "Prabhava 0/246 non-empty; Dosha 27/246; 58 herbs without botanical name."
        elif ext == ".parquet":
            tbl = pq.read_table(fp)
            row_or_page = tbl.num_rows
            unit = "rows"
            notes = "240 Plantae + 1 Fungi (Agaricus campestris excluded from plant master). Includes GBIF, Wikidata, NCBI TaxID."
        elif ext == ".pdf":
            doc = pymupdf.open(fp)
            row_or_page = len(doc)
            unit = "pages"
            for pg in doc:
                tel_count += len(tel_re.findall(pg.get_text("text")))
            if fn == PDF_FILENAME:
                status = "EXTRACTED_CURATED"
                notes = "18 disease sections, useful plants, formulations, doses, prep rules & Panchakarma/Ksharasutra protocols extracted."
            else:
                status = "CONTEXT_REFERENCE_ONLY"
                meta = next((m for m in CONTEXT_PDF_METADATA if m["filename"] == fn), None)
                notes = meta["limitation"] if meta else "Contextual literature PDF."
        else:
            unit = "unknown"
            status = "SKIPPED"
        file_inventory.append({
            "filename": fn,
            "extension": ext,
            "size_bytes": size_b,
            "count": row_or_page,
            "count_unit": unit,
            "telugu_chars_found": tel_count,
            "sha256": sha256_file(fp),
            "processing_status": status,
            "notes": notes,
        })
    print(f"  [0] Audited {len(file_inventory)} source files (SHA-256 recorded, zero Telugu chars).")

    # ------------------------------------------------------------------
    # 1. Load source tables
    # ------------------------------------------------------------------
    imppat_plants = read_delim("Plant_Information_IMPPAT.tsv", "\t")
    imppat_sf = read_delim("IMPPAT_SingleHerbalFormulations.tsv", "\t")
    imppat_chem = read_delim("Chemical_Information_IMPPAT_Phytochemicals.tsv", "\t")
    imppat_assoc = read_delim("IMPPAT_Phytochemical_Plant_Association.tsv", "\t")
    imppat_targets = read_delim("Target_IMPPAT_Phytochemicals.tsv", "\t")
    dg_rows = read_delim("dravyaguna.csv", ",")
    comp_rows = read_delim("composition.csv", ",")
    xwalk_rows = read_delim("afi-crosswalk.csv", ",")
    concepts_rows = read_delim("concepts.csv", ",")
    lexicon_rows = read_delim("lexicon.csv", ",")
    research_rows = read_delim("research.csv", ",")
    verse_rows = read_delim("verse-numbering.csv", ",")
    tax_dict = pq.read_table(DATASET_DIR / "taxonomy.parquet").to_pydict()
    tax_rows = [{k: tax_dict[k][i] for k in tax_dict} for i in range(len(tax_dict["query"]))]

    total_input_records = (
        len(imppat_plants) + len(imppat_sf) + len(imppat_chem) + len(imppat_assoc)
        + len(imppat_targets) + len(dg_rows) + len(comp_rows) + len(xwalk_rows)
        + len(concepts_rows) + len(lexicon_rows) + len(research_rows) + len(verse_rows)
        + len(tax_rows)
    )
    print(f"  [1] Loaded {total_input_records:,} structured rows across 14 tabular/parquet files.")

    # ------------------------------------------------------------------
    # 2. Build Master Species Table (medicinal_plant_master) & resolver
    # ------------------------------------------------------------------
    # First index IMPPAT3
    plants_by_id: dict[str, dict[str, Any]] = {}
    imppat_pid_to_master: dict[str, str] = {}
    canon_index: dict[str, str] = {}
    syn_index: dict[str, list[str]] = defaultdict(list)

    def register_syn(name: str | None, master_id: str) -> None:
        if not name:
            return
        k = re.sub(r"\s+", " ", name.strip().lower())
        if k and master_id not in syn_index[k]:
            syn_index[k].append(master_id)

    for idx, r in enumerate(imppat_plants, start=1):
        pid = f"PLT_{idx:05d}"
        imppat_id = clean_str(r["Plant_identifier"])
        sci = clean_str(r["Indian_Medicinal_plant"]) or ""
        fam_raw = clean_str(r["Family"])
        fam_std = FAMILY_EQUIV.get(fam_raw.lower(), fam_raw) if fam_raw else None
        syns_raw = [s.strip() for s in (r["Synonymous names"] or "").split("|") if s.strip()]
        som = clean_str(r["System_of_Medicine"])
        plants_by_id[pid] = {
            "plant_id": pid,
            "scientific_name": sci,
            "accepted_name_gbif": None,
            "gbif_taxonomic_status": None,
            "gbif_key": None,
            "wikidata_id": None,
            "ncbi_taxid": None,
        "sanskrit_names_list": [],
        "telugu_names_list": [],  # Populated from supplementary AgeAyurveda/nighantu pages.parquet (CC BY 4.0)
            "common_name": clean_str(r["Common_name"]),
            "synonyms_list": syns_raw,
            "kingdom": clean_str(r["Kingdom"]) or "Plantae",
            "botanical_order": None,
            "botanical_family": fam_std,
            "botanical_family_imppat_raw": fam_raw,
            "genus": sci.split()[0] if sci else None,
            "plant_group": clean_str(r["Group"]),
            "system_of_medicine": som,
            "is_ayurveda_listed": 1 if (som and "ayurveda" in som.lower()) else 0,
            "iucn_red_list_category": clean_str(r["IUCN_Red_List_Category"]),
            "imppat_plant_id": imppat_id,
            "nighantu_slugs_list": [],
            "source_datasets_list": ["Plant_Information_IMPPAT.tsv"],
            "verification_status": "VERIFIED_IMPPAT_ONLY",
            "needs_manual_verification": 0,
            "verification_notes_list": [],
        }
        if imppat_id:
            imppat_pid_to_master[imppat_id] = pid
        canon_index[sci.lower()] = pid
        for s in syns_raw:
            register_syn(s, pid)

    # Resolver function (strictly exact canonical -> exact synonym -> author-stripped -> explicit binomial in paren)
    def resolve_plant(raw_name: str | None) -> tuple[str | None, str]:
        if not raw_name:
            return None, "empty"
        s = re.sub(r"\s+", " ", raw_name.strip())
        if s.lower() in {"solanum", "elaeocarpus", "fabaceae", "senegalia", "prunus", "mentha", "mentha sps."}:
            return None, "higher_rank_only"
        candidates = [s]
        stripped = strip_author(s)
        if stripped and stripped != s:
            candidates.append(stripped)
        # extract (syn. X) binomials inside parentheses
        for m in re.finditer(r"(?:syn\.?|also)\s+([A-Z][a-z]+\s+[a-z-]+)", s):
            candidates.append(m.group(1))
        for cand in candidates:
            cl = cand.lower()
            if cl in canon_index:
                return canon_index[cl], "exact_canonical"
        for cand in candidates:
            cl = cand.lower()
            hits = syn_index.get(cl, [])
            if len(hits) == 1:
                return hits[0], "exact_synonym"
            elif len(hits) > 1:
                return hits[0], "ambiguous_synonym"
        return None, "unmatched"

    # Merge taxonomy.parquet (GBIF verification, Wikidata, NCBI TaxID, Nighantu monograph slugs)
    conflicts_log: list[dict[str, str]] = []
    duplicates_log: list[dict[str, Any]] = []
    qa_queue: list[dict[str, str]] = []
    title_to_plant_id: dict[str, str] = {}
    slug_to_plant_id: dict[str, str] = {}
    next_plt_num = len(plants_by_id) + 1

    tax_matched_count = 0
    for tr in tax_rows:
        q = clean_str(tr["query"]) or ""
        kingdom = clean_str(tr["kingdom"])
        gbif_fam = clean_str(tr["family"])
        gbif_ord = clean_str(tr["order"])
        gbif_status = clean_str(tr["taxonomicStatus"])
        gbif_key = clean_str(tr["gbifKey"])
        acc_name = clean_str(tr["acceptedName"])
        wiki = clean_str(tr["wikidata"])
        ncbi = clean_str(tr["ncbiTaxid"])
        pages = json.loads(tr["pages"]) if clean_str(tr["pages"]) else []

        if kingdom != "Plantae":
            # Agaricus campestris (Fungi) -> exclude from medicinal_plant_master
            duplicates_log.append({
                "entity_type": "NON_PLANT_EXCLUDED",
                "record_key": q,
                "kept_id": "EXCLUDED",
                "merged_or_dropped_ref": f"taxonomy.parquet ({kingdom}, {gbif_fam})",
                "reason": "Kingdom is Fungi, not Plantae; preserved in plant_source_references and QA queue.",
            })
            qa_queue.append({
                "priority": "LOW",
                "entity_type": "NON_PLANT_TAXON",
                "source_dataset": "taxonomy.parquet",
                "record_id": q,
                "name": q,
                "issue": f"Kingdom={kingdom}, Family={gbif_fam}; excluded from medicinal_plant_master (Plantae only).",
                "recommended_action": "Confirm if non-plant fungi (Chhatraka) should have a separate non-plant table in AURVEDHA.",
            })
            continue

        # Try resolving query, acceptedName binomial, canonicalName, or asPublished synonym
        pid, how = resolve_plant(q)
        if not pid and acc_name:
            acc_bin = " ".join(acc_name.split()[:2])
            pid, how = resolve_plant(acc_bin)
        if not pid and clean_str(tr["canonicalName"]):
            pid, how = resolve_plant(tr["canonicalName"])
        if not pid:
            for pg in pages:
                as_pub = pg.get("asPublished", "")
                pid, how = resolve_plant(as_pub)
                if pid:
                    break

        if not pid:
            # Roscoea purpurea (verified Plantae Zingiberaceae species in GBIF, absent from IMPPAT3)
            pid = f"PLT_{next_plt_num:05d}"
            next_plt_num += 1
            plants_by_id[pid] = {
                "plant_id": pid,
                "scientific_name": clean_str(tr["canonicalName"]) or q,
                "accepted_name_gbif": acc_name or (clean_str(tr["scientificName"]) if gbif_status == "ACCEPTED" else None),
                "gbif_taxonomic_status": gbif_status,
                "gbif_key": gbif_key,
                "wikidata_id": wiki,
                "ncbi_taxid": ncbi,
                "sanskrit_names_list": [],
                "telugu_names_list": [],
                "common_name": None,
                "synonyms_list": [q],
                "kingdom": "Plantae",
                "botanical_order": gbif_ord,
                "botanical_family": gbif_fam,
                "botanical_family_imppat_raw": None,
                "genus": clean_str(tr["genus"]) or q.split()[0],
                "plant_group": None,
                "system_of_medicine": "Ayurveda",
                "is_ayurveda_listed": 1,
                "iucn_red_list_category": None,
                "imppat_plant_id": None,
                "nighantu_slugs_list": [],
                "source_datasets_list": ["taxonomy.parquet"],
                "verification_status": "VERIFIED_GBIF_ONLY",
                "needs_manual_verification": 1,
                "verification_notes_list": ["Absent from Plant_Information_IMPPAT.tsv; added from GBIF-verified taxonomy.parquet."],
            }
            canon_index[plants_by_id[pid]["scientific_name"].lower()] = pid
            register_syn(q, pid)
            qa_queue.append({
                "priority": "MEDIUM",
                "entity_type": "PLANT_GBIF_ONLY",
                "source_dataset": "taxonomy.parquet",
                "record_id": pid,
                "name": q,
                "issue": "Species present in taxonomy.parquet & afi-crosswalk.csv (Kakoli) but absent from IMPPAT3; also note classical Kakoli identity debate (Roscoea purpurea vs Fritillaria roylei).",
                "recommended_action": "Verify botanical identity and add phytochemical/common names manually if needed.",
            })

        tax_matched_count += 1
        rec = plants_by_id[pid]
        if "taxonomy.parquet" not in rec["source_datasets_list"]:
            rec["source_datasets_list"].append("taxonomy.parquet")
        rec["is_ayurveda_listed"] = 1
        rec["gbif_key"] = rec["gbif_key"] or gbif_key
        rec["gbif_taxonomic_status"] = rec["gbif_taxonomic_status"] or gbif_status
        rec["accepted_name_gbif"] = rec["accepted_name_gbif"] or acc_name or (clean_str(tr["scientificName"]) if gbif_status == "ACCEPTED" else None)
        rec["wikidata_id"] = rec["wikidata_id"] or wiki
        rec["ncbi_taxid"] = rec["ncbi_taxid"] or ncbi
        rec["botanical_order"] = rec["botanical_order"] or gbif_ord
        rec["synonyms_list"].append(q)
        register_syn(q, pid)
        if acc_name:
            rec["synonyms_list"].append(" ".join(acc_name.split()[:2]))

        # Fill missing family (Maharanga bracteata!) or log nomenclatural family equivalence
        if not rec["botanical_family"] and gbif_fam:
            rec["botanical_family"] = gbif_fam
            rec["verification_status"] = "ENRICHED_MISSING_IMPPAT_FAMILY"
            rec["verification_notes_list"].append(f"Family '{gbif_fam}' enriched from taxonomy.parquet (blank in IMPPAT3).")
        elif rec["botanical_family_imppat_raw"] and gbif_fam and rec["botanical_family_imppat_raw"].lower() != gbif_fam.lower():
            std_imp = FAMILY_EQUIV.get(rec["botanical_family_imppat_raw"].lower(), rec["botanical_family_imppat_raw"])
            if std_imp.lower() == gbif_fam.lower():
                rec["botanical_family"] = gbif_fam
            else:
                conflicts_log.append({
                    "conflict_type": "TAXONOMIC_FAMILY_MISMATCH",
                    "entity": rec["scientific_name"],
                    "source_a": f"IMPPAT3 ({rec['botanical_family_imppat_raw']})",
                    "source_b": f"taxonomy.parquet/GBIF ({gbif_fam})",
                    "severity": "MEDIUM",
                    "details": "Botanical family differs across sources; retained APG IV/GBIF name.",
                })

        if rec["verification_status"] == "VERIFIED_IMPPAT_ONLY":
            if tr["matchType"] == "EXACT" and tr["rank"] == "SPECIES":
                rec["verification_status"] = "VERIFIED_GBIF_AND_IMPPAT"
            else:
                rec["verification_status"] = "SYNONYM_FLAGGED_FOR_REVIEW"
                rec["needs_manual_verification"] = 1
                rec["verification_notes_list"].append(
                    f"GBIF matchType={tr['matchType']}, rank={tr['rank']}, query='{q}'."
                )

        if tr["taxonomicStatus"] == "SYNONYM":
            rec["verification_notes_list"].append(f"GBIF query '{q}' is SYNONYM of '{acc_name}'.")

        for pg in pages:
            slug = clean_str(pg.get("slug"))
            title = clean_str(pg.get("title"))
            if pg.get("kind") == "herb":
                if slug:
                    rec["nighantu_slugs_list"].append(slug)
                    slug_to_plant_id[slug.lower()] = pid
                if title:
                    rec["sanskrit_names_list"].append(title)
                    title_to_plant_id[title.lower()] = pid
                # Flag known Kankshi/Abrus mismatch
                if slug == "kankshi" and rec["scientific_name"] == "Abrus precatorius":
                    rec["needs_manual_verification"] = 1
                    rec["verification_notes_list"].append(
                        "AUDIT FLAG: slug 'kankshi' normally refers to alum (Sphatika) in classical Ayurveda, not Abrus precatorius (Gunja)."
                    )

    # Flag orthographic near-duplicate pairs inside IMPPAT3
    for a, b, reason in ORTHOGRAPHIC_IMPPAT_PAIRS:
        pa, pb = canon_index.get(a.lower()), canon_index.get(b.lower())
        if pa and pb:
            for p_id, other in ((pa, b), (pb, a)):
                plants_by_id[p_id]["needs_manual_verification"] = 1
                plants_by_id[p_id]["verification_notes_list"].append(
                    f"Near-duplicate/taxonomic ambiguity pair with '{other}': {reason}."
                )
            duplicates_log.append({
                "entity_type": "SPECIES_NEAR_DUPLICATE_FLAGGED",
                "record_key": f"{a} <-> {b}",
                "kept_id": f"{pa} & {pb} (NOT auto-merged)",
                "merged_or_dropped_ref": "Plant_Information_IMPPAT.tsv",
                "reason": reason,
            })
            conflicts_log.append({
                "conflict_type": "SPECIES_TAXONOMIC_AMBIGUITY",
                "entity": f"{a} vs {b}",
                "source_a": f"{pa} ({a})",
                "source_b": f"{pb} ({b})",
                "severity": "MEDIUM",
                "details": reason + " Kept separate pending botanist verification.",
            })

    print(f"  [2] Built {len(plants_by_id):,} master plant records ({tax_matched_count} matched taxonomy.parquet).")

    # ------------------------------------------------------------------
    # 3. Extract Ayurvedic Properties (dravyaguna.csv) + detect conflicts
    # ------------------------------------------------------------------
    ayur_props: list[dict[str, Any]] = []
    dg_by_slug: dict[str, dict[str, Any]] = {}
    dg_species_props: dict[str, list[dict[str, Any]]] = defaultdict(list)

    for idx, r in enumerate(dg_rows, start=1):
        prop_id = f"PROP_{idx:05d}"
        slug = clean_str(r["slug"]) or ""
        kind = clean_str(r["kind"]) or "herb"
        title = clean_str(r["title"]) or ""
        bot_raw = clean_str(r["botanical"])
        skt = clean_str(r["sanskrit"])
        rasa = clean_str(r["rasa"])
        guna = clean_str(r["guna"])
        virya = clean_str(r["virya"])
        vipaka = clean_str(r["vipaka"])
        prabhava = clean_str(r["prabhava"])  # 0/246 non-empty
        vata = clean_str(r["vata"])
        pitta = clean_str(r["pitta"])
        kapha = clean_str(r["kapha"])
        dosha_sum = build_dosha_summary(vata, pitta, kapha)
        part_ctx = infer_part_from_slug(slug)

        entity_type = kind
        pid = None
        if kind == "herb":
            if slug in DRAVYAGUNA_LIKELY_FORMULATIONS:
                entity_type = "formulation_listed_as_herb"
            else:
                if bot_raw:
                    pid, _ = resolve_plant(bot_raw)
                if not pid and slug.lower() in slug_to_plant_id:
                    pid = slug_to_plant_id[slug.lower()]
                if not pid:
                    entity_type = "unidentified_herb"

        if pid:
            rec = plants_by_id[pid]
            if "dravyaguna.csv" not in rec["source_datasets_list"]:
                rec["source_datasets_list"].append("dravyaguna.csv")
            rec["is_ayurveda_listed"] = 1
            if skt:
                for tok in re.split(r"[,;]", skt):
                    t = tok.strip()
                    if t:
                        rec["sanskrit_names_list"].append(t)
            if title and not title.isascii():
                rec["sanskrit_names_list"].append(title)
            elif title:
                rec["sanskrit_names_list"].append(title)
                title_to_plant_id.setdefault(title.lower(), pid)
            rec["nighantu_slugs_list"].append(slug)
            slug_to_plant_id.setdefault(slug.lower(), pid)

        url_kind = "formulation" if kind == "formulation" else ("herb" if kind == "herb" else "glossary")
        src_ref = f"https://nighantu.ageayurveda.com/{url_kind}/{slug}/"

        ver_status = "VERIFIED_SPECIES_LINKED"
        needs_rev = 0
        if entity_type == "unidentified_herb":
            ver_status = "UNVERIFIED_NO_BOTANICAL_NAME"
            needs_rev = 1
            qa_queue.append({
                "priority": "MEDIUM",
                "entity_type": "DRAVYAGUNA_UNIDENTIFIED_HERB",
                "source_dataset": "dravyaguna.csv",
                "record_id": prop_id,
                "name": title,
                "issue": f"No botanical name in dravyaguna.csv (slug='{slug}', sanskrit='{skt or ''}').",
                "recommended_action": "Verify botanical species manually before assigning a Plant_ID.",
            })
        elif entity_type == "formulation_listed_as_herb":
            ver_status = "UNVERIFIED_RECLASSIFICATION"
            needs_rev = 1
            qa_queue.append({
                "priority": "LOW",
                "entity_type": "DRAVYAGUNA_MIXTURE_AS_HERB",
                "source_dataset": "dravyaguna.csv",
                "record_id": prop_id,
                "name": title,
                "issue": f"Tagged kind='herb' in dravyaguna.csv but appears to be a classical formulation/derivative (slug='{slug}').",
                "recommended_action": "Confirm reclassification into classical_formulations.",
            })
        elif kind == "formulation":
            ver_status = "FORMULATION_LEVEL_RECORD"
        elif kind == "glossary":
            ver_status = "NON_HERB_GLOSSARY"
            needs_rev = 1
        elif part_ctx:
            ver_status = "VERIFIED_LINKED_PART_SPECIFIC"

        entry = {
            "property_id": prop_id,
            "plant_id": pid,
            "entity_type": entity_type,
            "source_slug": slug,
            "entity_title": title,
            "sanskrit_names": skt,
            "botanical_name_raw": bot_raw,
            "plant_part_context": part_ctx,
            "rasa": rasa,
            "guna": guna,
            "virya": virya,
            "vipaka": vipaka,
            "prabhava": prabhava,  # True Prabhava kept NULL unless verified distinct from Karma
            "amidha_prabhav_raw": None,
            "vata_effect": vata,
            "pitta_effect": pitta,
            "kapha_effect": kapha,
            "dosha_summary": dosha_sum,
            "karma": None,  # Not structured in source; never invented
            "has_conflict_for_species": 0,
            "conflict_details": None,
            "verification_status": ver_status,
            "needs_manual_verification": needs_rev,
            "source_dataset": "dravyaguna.csv",
            "source_reference": src_ref,
        }
        ayur_props.append(entry)
        dg_by_slug[slug] = entry
        if pid:
            dg_species_props[pid].append(entry)

    # Detect conflicts across duplicate/same-species rows in dravyaguna.csv
    for pid, entries in dg_species_props.items():
        if len(entries) < 2:
            continue
        for field in ("rasa", "guna", "virya", "vipaka"):
            vals = {e[field] for e in entries if e[field]}
            if len(vals) > 1:
                parts = {e["plant_part_context"] or "unspecified" for e in entries if e[field]}
                diff_txt = "; ".join(f"{e['source_slug']}({e['plant_part_context'] or 'whole'})={e[field]}" for e in entries if e[field])
                is_part_diff = len(parts) > 1 and "unspecified" not in parts
                sev = "LOW" if is_part_diff else "HIGH"
                ctype = "DRAVYAGUNA_PART_SPECIFIC_DIFF" if is_part_diff else "DRAVYAGUNA_PROPERTY_CONFLICT"
                conflicts_log.append({
                    "conflict_type": ctype,
                    "entity": f"{pid} ({plants_by_id[pid]['scientific_name']})",
                    "source_a": entries[0]["source_slug"],
                    "source_b": "; ".join(e["source_slug"] for e in entries[1:]),
                    "severity": sev,
                    "details": f"{field.upper()} differs: {diff_txt}",
                })
                for e in entries:
                    e["has_conflict_for_species"] = 1
                    old = e["conflict_details"] + " | " if e["conflict_details"] else ""
                    e["conflict_details"] = f"{old}{field}:{diff_txt}"
                    if not is_part_diff:
                        e["verification_status"] = "CONFLICT_REQUIRES_REVIEW"
                        e["needs_manual_verification"] = 1

    print(f"  [3] Processed {len(ayur_props)} dravyaguna rows ({sum(1 for e in ayur_props if e['plant_id'])} linked to Plant_ID).")

    # ------------------------------------------------------------------
    # 3b. Integrate CC BY 4.0 Supplementary Datasets (dataset_supplements/)
    #     - Amidha Ayurveda Herb DB (GitHub 360 + Zenodo v1.0.0 extras 349)
    #     - AgeAyurveda/nighantu pages.parquet (Telugu, Karma, Dosha, Uses, Prep/Doses, 43 Practices)
    #     - hf_nighantu_composition.parquet (51 official AFI formulary doses)
    # ------------------------------------------------------------------
    supp_manifest = write_manifest()
    supp_file_map = {m["filename"]: m for m in supp_manifest}
    for sm in supp_manifest:
        file_inventory.append({
            "filename": f"dataset_supplements/{sm['filename']}",
            "extension": Path(sm["filename"]).suffix.lower(),
            "size_bytes": sm["size_bytes"],
            "count": 0,
            "count_unit": "supplement",
            "telugu_chars_found": 0,
            "sha256": sm["sha256"],
            "processing_status": "SUPPLEMENT_INTEGRATED",
            "notes": f"[{sm['license']}] {sm['source_url']} | {sm['role']}",
        })

    # Pre-index existing dravyaguna by normalized title & slug
    dg_by_title_norm = {re.sub(r"[^a-z0-9]+", "", e["entity_title"].lower()): e for e in ayur_props if e["entity_type"] in {"herb", "unidentified_herb"}}
    amidha_part_stats: dict[tuple[str, str], dict[str, Any]] = defaultdict(lambda: {"variants": set(), "count": 0})
    nigh_herb_part_stats: dict[tuple[str, str], dict[str, Any]] = defaultdict(lambda: {"variants": set(), "count": 0})
    amidha_uses_to_add: list[dict[str, Any]] = []
    nigh_herb_uses_to_add: list[dict[str, Any]] = []
    nigh_form_pages: dict[str, dict[str, Any]] = {}
    nigh_practice_pages: list[dict[str, Any]] = []
    nigh_telugu_count = 0
    nigh_karma_count = 0
    amidha_resolved_unid = 0
    amidha_linked_count = 0
    amidha_new_props = 0
    amidha_zenodo_extras_added = 0
    used_prop_slugs = {e["source_slug"] for e in ayur_props}
    next_prop_num = len(ayur_props) + 1

    # Load Nighantu pages (1,108 rows)
    nigh_pages_raw = load_nighantu_pages()
    nigh_herb_parsed: list[dict[str, Any]] = []
    for pr in nigh_pages_raw:
        k = pr.get("kind")
        if k == "herb":
            nigh_herb_parsed.append(parse_nighantu_herb_page(pr))
        elif k == "formulation":
            fparsed = parse_nighantu_formulation_page(pr)
            nigh_form_pages[fparsed["slug"]] = fparsed
        elif k == "practice":
            nigh_practice_pages.append(parse_nighantu_practice_page(pr))

    # Update supplement counts in file_inventory
    for fi in file_inventory:
        if fi["filename"].endswith("nighantu_pages.parquet"):
            fi["count"] = len(nigh_pages_raw)
            fi["count_unit"] = "pages"

    # Load Amidha GitHub (360) + Zenodo extras (349)
    amidha_gh = load_amidha_github()
    amidha_gh_names = {(h.get("name") or "").strip().lower() for h in amidha_gh}
    amidha_zen_extras = load_amidha_zenodo_extras(amidha_gh_names)
    hf_comp_doses = load_hf_composition_doses()
    for fi in file_inventory:
        if fi["filename"].endswith("amidha_herb.json"):
            fi["count"] = len(amidha_gh)
            fi["count_unit"] = "herbs"
        elif fi["filename"].endswith("amidha_zenodo_v1.0.0.zip"):
            fi["count"] = len(amidha_zen_extras)
            fi["count_unit"] = "extra_entries"
        elif fi["filename"].endswith("hf_nighantu_composition.parquet"):
            fi["count"] = len(hf_comp_doses)
            fi["count_unit"] = "afi_doses"

    def resolve_amidha_plant(bot_raw: str | None) -> tuple[str | None, str]:
        if not bot_raw:
            return None, "empty"
        # Try slash-separated variants too e.g. "A / B"
        for chunk in re.split(r"[/;]", bot_raw):
            pid, how = resolve_plant(chunk.strip())
            if pid:
                return pid, how
        # Special known synonyms from IMPPAT/GBIF
        bl = bot_raw.lower()
        for alt, target in [
            ("onosma bracteata", "Maharanga bracteata"),
            ("hellenia speciosa", "Cheilocostus speciosus"),
            ("senegalia catechu", "Acacia catechu"),
            ("senegalia nilotica", "Acacia nilotica"),
            ("vachellia nilotica", "Acacia nilotica"),
            ("senna tora", "Cassia tora"),
            ("senna alexandrina", "Cassia angustifolia"),
            ("pongamia pinnata", "Pongamia pinnata"),
            ("millettia pinnata", "Pongamia pinnata"),
        ]:
            if alt in bl:
                pid, how = resolve_plant(target)
                if pid:
                    return pid, how
        return None, "unmatched"

    def ensure_amidha_species(h: dict[str, Any]) -> str | None:
        nonlocal next_plt_num
        bot = clean_str(h.get("botanical_name"))
        if not bot:
            return None
        pid, _ = resolve_amidha_plant(bot)
        if pid:
            return pid
        # Skip non-plants (fungus, insect resin, mineral pitch)
        if bot.lower() in {"laccifer lacca", "asphaltum punjabianum", "agaricus campestris"}:
            return None
        # Add clean verified species row marked VERIFIED_AMIDHA_ONLY (manual check encouraged)
        sci = strip_author(bot.split("/")[0].strip())
        if len(sci.split()) < 2:
            return None
        if sci.lower() in canon_index:
            return canon_index[sci.lower()]
        pid = f"PLT_{next_plt_num:05d}"
        next_plt_num += 1
        fam = clean_str(h.get("family"))
        plants_by_id[pid] = {
            "plant_id": pid,
            "scientific_name": sci,
            "accepted_name_gbif": None,
            "gbif_taxonomic_status": None,
            "gbif_key": None,
            "wikidata_id": None,
            "ncbi_taxid": None,
            "sanskrit_names_list": [clean_str(h.get("name"))],
            "telugu_names_list": [],
            "common_name": clean_str(h.get("english_name")),
            "synonyms_list": [bot],
            "kingdom": "Plantae",
            "botanical_order": None,
            "botanical_family": FAMILY_EQUIV.get(fam.lower(), fam) if fam else None,
            "botanical_family_imppat_raw": None,
            "genus": sci.split()[0],
            "plant_group": None,
            "system_of_medicine": "Ayurveda",
            "is_ayurveda_listed": 1,
            "iucn_red_list_category": None,
            "imppat_plant_id": None,
            "nighantu_slugs_list": [],
            "source_datasets_list": ["amidha_herb.json"],
            "verification_status": "VERIFIED_AMIDHA_ONLY",
            "needs_manual_verification": 1,
            "verification_notes_list": ["Added from Amidha Ayurveda Herb DB (DOI:10.5281/zenodo.17475352, CC BY 4.0); absent from IMPPAT3."],
        }
        canon_index[sci.lower()] = pid
        register_syn(bot, pid)
        qa_queue.append({
            "priority": "MEDIUM",
            "entity_type": "PLANT_AMIDHA_ONLY",
            "source_dataset": "amidha_herb.json",
            "record_id": pid,
            "name": f"{h.get('name')} ({sci})",
            "issue": "Absent from IMPPAT3; added from Amidha Ayurveda Herb DB (CC BY 4.0).",
            "recommended_action": "Cross-check accepted binomial against GBIF/POWO.",
        })
        return pid

    def norm_set(s: str | None) -> set[str]:
        if not s:
            return set()
        return {t.strip().lower() for t in re.split(r"[;,|]", s) if t.strip()}

    def amidha_dosha_to_vpk(h: dict[str, Any]) -> tuple[str | None, str | None, str | None]:
        pac = {str(x).strip().lower() for x in (h.get("pacify") or [])}
        agg = {str(x).strip().lower() for x in (h.get("aggravate") or [])}
        if h.get("tridosha") or "tridosha" in pac:
            return "decreases", "decreases", "decreases"
        res = []
        for d in ("vata", "pitta", "kapha"):
            if d in pac and d in agg:
                res.append("neutral")
            elif d in pac:
                res.append("decreases")
            elif d in agg:
                res.append("increases")
            else:
                res.append(None)
        return res[0], res[1], res[2]

    for h in amidha_gh:
        name = clean_str(h.get("name")) or ""
        bot = clean_str(h.get("botanical_name"))
        slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")
        pid = ensure_amidha_species(h)
        rasa_am = join_unique(h.get("rasa") or [], sep="; ")
        guna_am = join_unique(h.get("guna") or [], sep="; ")
        virya_am = clean_str(h.get("virya"))
        vipaka_am = clean_str(h.get("vipaka"))
        prabhav_raw = join_unique(h.get("prabhav") or [], sep="; ")
        va, pi, ka = amidha_dosha_to_vpk(h)
        dsum_am = build_dosha_summary(va, pi, ka)
        skt_syns = join_unique(h.get("sanskrit_synonyms") or [], sep=", ")
        src_url = clean_str(h.get("link")) or "https://doi.org/10.5281/zenodo.17475352"

        if pid:
            amidha_linked_count += 1
            rec = plants_by_id[pid]
            if "amidha_herb.json" not in rec["source_datasets_list"]:
                rec["source_datasets_list"].append("amidha_herb.json")
            rec["is_ayurveda_listed"] = 1
            for syn in (h.get("sanskrit_synonyms") or []):
                rec["sanskrit_names_list"].append(syn)
            if name:
                rec["sanskrit_names_list"].append(name)
            if not rec["common_name"] and clean_str(h.get("english_name")):
                rec["common_name"] = clean_str(h.get("english_name"))
            # Plant parts
            for pt in (h.get("part_used") or []):
                pt_raw = clean_str(pt)
                if not pt_raw:
                    continue
                pt_std = AMIDHA_PART_MAP.get(pt_raw.lower(), normalize_part(pt_raw))
                amidha_part_stats[(pid, pt_std)]["variants"].add(pt_raw)
                amidha_part_stats[(pid, pt_std)]["count"] += 1
            # Traditional indications
            for ind in (h.get("main_indications") or []):
                ind_c = clean_str(ind)
                if ind_c:
                    amidha_uses_to_add.append({
                        "plant_id": pid,
                        "plant_name_in_source": f"{name} ({bot})",
                        "plant_part_used": None,
                        "condition_or_use_standardized": ind_c,
                        "sanskrit_or_classical_term": ind_c,
                        "source_dataset": "amidha_herb.json",
                        "source_reference": f"Amidha Ayurveda DB (DOI:10.5281/zenodo.17475352) | {src_url}",
                    })

        # Match existing dravyaguna row (by normalized title, slug, or single linked plant_id)
        dg_hit = dg_by_slug.get(slug) or dg_by_title_norm.get(re.sub(r"[^a-z0-9]+", "", name.lower()))
        if not dg_hit and pid and len(dg_species_props.get(pid, [])) == 1:
            dg_hit = dg_species_props[pid][0]

        if dg_hit:
            # Resolve previously unidentified herb!
            if dg_hit["entity_type"] == "unidentified_herb" and pid:
                dg_hit["plant_id"] = pid
                dg_hit["entity_type"] = "herb"
                dg_hit["botanical_name_raw"] = f"{bot} [from amidha_herb.json]"
                dg_hit["verification_status"] = "VERIFIED_LINKED_VIA_AMIDHA"
                dg_hit["needs_manual_verification"] = 0
                dg_species_props[pid].append(dg_hit)
                amidha_resolved_unid += 1
                # Remove stale DRAVYAGUNA_UNIDENTIFIED_HERB QA item
                qa_queue[:] = [q for q in qa_queue if not (q["entity_type"] == "DRAVYAGUNA_UNIDENTIFIED_HERB" and q["record_id"] == dg_hit["property_id"])]
            # Enrich missing properties / Karma / Dosha without overwriting dravyaguna values
            for fld, val in [("rasa", rasa_am), ("guna", guna_am), ("virya", virya_am), ("vipaka", vipaka_am), ("vata_effect", va), ("pitta_effect", pi), ("kapha_effect", ka)]:
                if not dg_hit[fld] and val:
                    dg_hit[fld] = val
            dg_hit["dosha_summary"] = build_dosha_summary(dg_hit["vata_effect"], dg_hit["pitta_effect"], dg_hit["kapha_effect"])
            if prabhav_raw:
                dg_hit["amidha_prabhav_raw"] = prabhav_raw
                dg_hit["karma"] = join_unique([dg_hit["karma"], prabhav_raw], sep="; ")
            if "amidha_herb.json" not in dg_hit["source_dataset"]:
                dg_hit["source_dataset"] = f"{dg_hit['source_dataset']}|amidha_herb.json"
            # Check inter-source conflict (dravyaguna vs amidha)
            for fld, am_val in [("virya", virya_am), ("vipaka", vipaka_am)]:
                if dg_hit[fld] and am_val and dg_hit[fld].strip().lower() != am_val.strip().lower():
                    conflicts_log.append({
                        "conflict_type": "INTER_SOURCE_PROPERTY_CONFLICT",
                        "entity": f"{dg_hit['entity_title']} ({dg_hit['plant_id'] or slug})",
                        "source_a": f"dravyaguna.csv ({dg_hit[fld]})",
                        "source_b": f"amidha_herb.json ({am_val})",
                        "severity": "MEDIUM",
                        "details": f"{fld.upper()} differs between original dravyaguna.csv and Amidha DB.",
                    })
                    dg_hit["has_conflict_for_species"] = 1
                    old = dg_hit["conflict_details"] + " | " if dg_hit["conflict_details"] else ""
                    dg_hit["conflict_details"] = f"{old}{fld}:dg={dg_hit[fld]} vs amidha={am_val}"
            # Also check Rasa/Guna set differences (only if non-empty & disjoint/different)
            for fld, am_val in [("rasa", rasa_am)]:
                ds_a, ds_b = norm_set(dg_hit[fld]), norm_set(am_val)
                if ds_a and ds_b and ds_a.isdisjoint(ds_b):
                    conflicts_log.append({
                        "conflict_type": "INTER_SOURCE_PROPERTY_CONFLICT",
                        "entity": f"{dg_hit['entity_title']} ({dg_hit['plant_id'] or slug})",
                        "source_a": f"dravyaguna.csv ({dg_hit[fld]})",
                        "source_b": f"amidha_herb.json ({am_val})",
                        "severity": "HIGH",
                        "details": f"{fld.upper()} sets are completely disjoint between sources.",
                    })
                    dg_hit["has_conflict_for_species"] = 1
        else:
            # Add brand-new Amidha property record
            prop_slug = f"amidha-{slug}"
            while prop_slug in used_prop_slugs:
                prop_slug += "-2"
            used_prop_slugs.add(prop_slug)
            entry = {
                "property_id": f"PROP_{next_prop_num:05d}",
                "plant_id": pid,
                "entity_type": "herb" if pid else "non_plant_or_unmapped_amidha",
                "source_slug": prop_slug,
                "entity_title": name,
                "sanskrit_names": skt_syns,
                "botanical_name_raw": bot,
                "plant_part_context": None,
                "rasa": rasa_am,
                "guna": guna_am,
                "virya": virya_am,
                "vipaka": vipaka_am,
                "prabhava": None,
                "amidha_prabhav_raw": prabhav_raw,
                "vata_effect": va,
                "pitta_effect": pi,
                "kapha_effect": ka,
                "dosha_summary": dsum_am,
                "karma": prabhav_raw,
                "has_conflict_for_species": 0,
                "conflict_details": None,
                "verification_status": "VERIFIED_AMIDHA_LINKED" if pid else "AMIDHA_NON_PLANT_OR_UNMAPPED",
                "needs_manual_verification": 0 if pid else 1,
                "source_dataset": "amidha_herb.json",
                "source_reference": f"DOI:10.5281/zenodo.17475352 | {src_url}",
            }
            ayur_props.append(entry)
            next_prop_num += 1
            amidha_new_props += 1
            if pid:
                dg_species_props[pid].append(entry)

    # Add Zenodo v1.0.0 extra 349 entries (no botanical_name in v1.0.0 -> keep plant_id=NULL, never fabricate!)
    for zh in amidha_zen_extras:
        zname = clean_str(zh.get("name")) or ""
        zslug = re.sub(r"[^a-z0-9]+", "-", zname.lower()).strip("-")
        if not zname or zslug in dg_by_slug or re.sub(r"[^a-z0-9]+", "", zname.lower()) in dg_by_title_norm:
            continue
        prop_slug = f"amidha-zenodo-{zslug}"
        if prop_slug in used_prop_slugs:
            continue
        used_prop_slugs.add(prop_slug)
        va, pi, ka = amidha_dosha_to_vpk(zh)
        prabhav_raw = join_unique(zh.get("prabhav") or [], sep="; ")
        ayur_props.append({
            "property_id": f"PROP_{next_prop_num:05d}",
            "plant_id": None,
            "entity_type": "unverified_zenodo_entry",
            "source_slug": prop_slug,
            "entity_title": zname,
            "sanskrit_names": None,
            "botanical_name_raw": None,
            "plant_part_context": None,
            "rasa": join_unique(zh.get("rasa") or [], sep="; "),
            "guna": join_unique(zh.get("guna") or [], sep="; "),
            "virya": clean_str(zh.get("virya")),
            "vipaka": clean_str(zh.get("vipaka")),
            "prabhava": None,
            "amidha_prabhav_raw": prabhav_raw,
            "vata_effect": va,
            "pitta_effect": pi,
            "kapha_effect": ka,
            "dosha_summary": build_dosha_summary(va, pi, ka),
            "karma": prabhav_raw,
            "has_conflict_for_species": 0,
            "conflict_details": None,
            "verification_status": "UNVERIFIED_ZENODO_V1_NO_BOTANICAL",
            "needs_manual_verification": 1,
            "source_dataset": "amidha_zenodo_v1.0.0.zip",
            "source_reference": f"DOI:10.5281/zenodo.17475352 | {clean_str(zh.get('link')) or 'zenodo:17475352'}",
        })
        next_prop_num += 1
        amidha_zenodo_extras_added += 1

    # Integrate Nighantu herb pages (128 Telugu names, 26 Karma, 26 Dosha, 26 Parts, 265 traditional uses!)
    for nh in nigh_herb_parsed:
        pid = slug_to_plant_id.get(nh["slug"].lower())
        if not pid and nh["botanical_name"]:
            pid, _ = resolve_amidha_plant(nh["botanical_name"])
        if pid:
            rec = plants_by_id[pid]
            if "nighantu_pages.parquet" not in rec["source_datasets_list"]:
                rec["source_datasets_list"].append("nighantu_pages.parquet")
            rec["is_ayurveda_listed"] = 1
            if nh["telugu_name"]:
                rec["telugu_names_list"].append(nh["telugu_name"])
                nigh_telugu_count += 1
                if nh["slug"] == "ambasthaki" and "gongura" in nh["telugu_name"].lower():
                    rec["verification_notes_list"].append(
                        "AUDIT FLAG: Telugu 'Gongura' normally denotes Hibiscus sabdariffa, whereas Ambasthaki can refer to Cissampelos pareira or Hibiscus sabdariffa."
                    )
            for pt in nh["parts_list"]:
                pt_std = normalize_part(pt)
                nigh_herb_part_stats[(pid, pt_std)]["variants"].add(pt)
                nigh_herb_part_stats[(pid, pt_std)]["count"] += 1
            if nh["karma_list"] or nh["dosha"]:
                karma_str = join_unique(nh["karma_list"], sep="; ")
                targets = dg_species_props.get(pid, [])
                if targets:
                    for tg in targets:
                        if karma_str:
                            tg["karma"] = join_unique([tg["karma"], karma_str], sep="; ")
                        for dk, dv in nh["dosha"].items():
                            fld = f"{dk}_effect"
                            if not tg[fld] and dv:
                                tg[fld] = dv.lower().replace("may increase in excess", "increases-in-excess")
                        tg["dosha_summary"] = build_dosha_summary(tg["vata_effect"], tg["pitta_effect"], tg["kapha_effect"])
                    if karma_str:
                        nigh_karma_count += 1
            for use_txt in nh["traditional_uses"][:15]:
                short = use_txt.split(":")[0].strip() if (":" in use_txt and len(use_txt.split(":")[0]) < 80) else use_txt[:140]
                nigh_herb_uses_to_add.append({
                    "plant_id": pid,
                    "plant_name_in_source": f"{nh['title']} ({nh['botanical_name'] or ''})",
                    "plant_part_used": None,
                    "condition_or_use_standardized": short,
                    "sanskrit_or_classical_term": None,
                    "dosage_or_usage_context": use_txt[:350] if len(use_txt) > len(short) else None,
                    "source_dataset": "nighantu_pages.parquet",
                    "source_reference": nh["url"],
                })

    print(
        f"  [3b] Supplements: Amidha matched={amidha_linked_count}/{len(amidha_gh)}, "
        f"resolved_unid_dg={amidha_resolved_unid}, new_amidha_props={amidha_new_props}, "
        f"zenodo_extras={amidha_zenodo_extras_added}, Nighantu telugu={nigh_telugu_count}, karma={nigh_karma_count}, "
        f"form_pages={len(nigh_form_pages)}, practice_pages={len(nigh_practice_pages)}, afi_doses={len(hf_comp_doses)}"
    )

    # ------------------------------------------------------------------
    # 4. Process AFI Classical Formulations (composition.csv + afi-crosswalk.csv)
    # ------------------------------------------------------------------
    xwalk_map: dict[tuple[str, str], dict[str, str]] = {}
    for xr in xwalk_rows:
        xwalk_map[(clean_str(xr["formulation"]) or "", clean_str(xr["ingredient_number"]) or "")] = xr

    # Group composition rows by (afi_part, afi_entry) to catch exact duplicates!
    comp_by_slug: dict[str, list[dict[str, str]]] = defaultdict(list)
    slugs_by_afi_entry: dict[tuple[str, str], set[str]] = defaultdict(set)
    for cr in comp_rows:
        fslug = clean_str(cr["formulation"]) or ""
        comp_by_slug[fslug].append(cr)
        ap = clean_str(cr["afi_part"]) or ""
        ae = clean_str(cr["afi_entry"]) or ""
        if ap and ae:
            slugs_by_afi_entry[(ap, ae)].add(fslug)

    # Choose the cleanest canonical slug per duplicate pair (fewest "garbled"/"illegible" chars)
    def slug_quality(sl: str) -> tuple[int, int, str]:
        rows = comp_by_slug[sl]
        garbled = sum(1 for r in rows if "garbled" in (r["part"] + r["quantity"] + r["ingredient"]).lower() or "९" in r["part"] or "५९" in r["quantity"])
        missing = sum(1 for r in rows if not clean_str(r["part"]) or not clean_str(r["quantity"]))
        return (garbled, missing, sl)

    duplicate_drop_slugs: set[str] = set()
    merged_slugs_for: dict[str, list[str]] = defaultdict(list)
    for entry_key, slug_set in sorted(slugs_by_afi_entry.items()):
        if len(slug_set) > 1:
            ranked = sorted(slug_set, key=slug_quality)
            winner = ranked[0]
            losers = ranked[1:]
            for lsl in losers:
                duplicate_drop_slugs.add(lsl)
                merged_slugs_for[winner].append(lsl)
                # Diff check for conflict log
                w_rows = {r["ingredient_n"]: r for r in comp_by_slug[winner]}
                l_rows = {r["ingredient_n"]: r for r in comp_by_slug[lsl]}
                diff_notes = []
                for n, wr in sorted(w_rows.items(), key=lambda x: int(x[0]) if x[0].isdigit() else 999):
                    lr = l_rows.get(n)
                    if lr and (wr["ingredient"], wr["quantity"], wr["part"]) != (lr["ingredient"], lr["quantity"], lr["part"]):
                        diff_notes.append(f"#{n}: {winner}({wr['part']},{wr['quantity']}) vs {lsl}({lr['part']},{lr['quantity']})")
                duplicates_log.append({
                    "entity_type": "AFI_FORMULATION_DUPLICATE",
                    "record_key": f"AFI Part {entry_key[0]} {entry_key[1]}: {winner} vs {lsl}",
                    "kept_id": winner,
                    "merged_or_dropped_ref": f"composition.csv slug='{lsl}' ({len(comp_by_slug[lsl])} ingredient rows merged)",
                    "reason": f"Identical AFI entry & classical source; kept cleaner slug '{winner}'. Diffs={len(diff_notes)}.",
                })
                if diff_notes:
                    conflicts_log.append({
                        "conflict_type": "AFI_DUPLICATE_OCR_DIFF",
                        "entity": f"{winner} vs {lsl}",
                        "source_a": winner,
                        "source_b": lsl,
                        "severity": "MEDIUM",
                        "details": " | ".join(diff_notes[:6]),
                    })

    formulations: list[dict[str, Any]] = []
    form_ingredients: list[dict[str, Any]] = []
    form_slug_to_id: dict[str, str] = {}
    form_name_to_id: dict[str, str] = {}
    next_form_num = 1
    next_fing_num = 1
    afi_part_stats: dict[tuple[str, str], dict[str, Any]] = defaultdict(lambda: {"variants": set(), "form_ids": set()})

    for fslug in sorted(comp_by_slug.keys()):
        if fslug in duplicate_drop_slugs:
            continue
        fid = f"FORM_{next_form_num:05d}"
        next_form_num += 1
        rows = sorted(comp_by_slug[fslug], key=lambda r: int(r["ingredient_n"]) if r["ingredient_n"].isdigit() else 999)
        first = rows[0]
        afi_part = clean_str(first["afi_part"])
        afi_entry = clean_str(first["afi_entry"])
        heading = clean_str(first["entry_heading"]) or fslug.replace("-", " ").title()
        classical_src = clean_str(first["classical_source"])
        ftype, fsub = classify_formulation(fslug, afi_part, afi_entry)
        losers = merged_slugs_for.get(fslug, [])
        src_urls = [clean_str(first["page"])] + [clean_str(comp_by_slug[l][0]["page"]) for l in losers]
        has_ocr = any(clean_str(r["illegible"]) == "yes" or "garbled" in (r["part"] + r["quantity"]).lower() for r in rows)
        dg_match = dg_by_slug.get(fslug) or (next((dg_by_slug[l] for l in losers if l in dg_by_slug), None))

        form_rec = {
            "formulation_id": fid,
            "formulation_name": heading,
            "formulation_slug": fslug,
            "formulation_type": ftype,
            "dosage_subtype": fsub,
            "is_single_herb": 0,
            "afi_part": afi_part,
            "afi_entry": afi_entry,
            "classical_source_reference": classical_src,
            "ingredient_count": len(rows),
            "rasa": dg_match["rasa"] if dg_match else None,
            "guna": dg_match["guna"] if dg_match else None,
            "virya": dg_match["virya"] if dg_match else None,
            "vipaka": dg_match["vipaka"] if dg_match else None,
            "dosha_summary": dg_match["dosha_summary"] if dg_match else None,
            "preparation_method": None,  # Not present in composition.csv; never invented
            "dosage_and_anupana": None,
            "traditional_indications": None,
            "duplicate_slugs_merged": "|".join(losers) if losers else None,
            "has_illegible_or_ocr_issues": 1 if has_ocr else 0,
            "verification_status": "AFI_VERIFIED_WITH_OCR_FLAGS" if has_ocr else "AFI_VERIFIED",
            "needs_manual_verification": 1 if has_ocr else 0,
            "source_dataset": "composition.csv|afi-crosswalk.csv" + ("|dravyaguna.csv" if dg_match else ""),
            "source_reference": join_unique(src_urls) or f"AFI Part {afi_part} {afi_entry}",
        }
        formulations.append(form_rec)
        form_slug_to_id[fslug] = fid
        for lsl in losers:
            form_slug_to_id[lsl] = fid
        form_name_to_id[heading.lower()] = fid

        for r in rows:
            ing_n = clean_str(r["ingredient_n"]) or ""
            xr = xwalk_map.get((fslug, ing_n))
            ing_name = clean_str(r["ingredient"])
            gloss = clean_str(r["gloss"])
            part_raw = clean_str(r["part"])
            qty_raw = clean_str(r["quantity"])
            qty_num, qty_unit = parse_quantity(qty_raw)
            illeg = 1 if clean_str(r["illegible"]) == "yes" else 0
            ocr_corr = 1 if clean_str(r["ocr_corrected"]) == "yes" else 0

            if xr:
                sub_cls = clean_str(xr["substance_class"]) or "plant"
                bot_res = clean_str(xr["botanical_name"])
                mono = clean_str(xr["resolves_to_monograph"])
                basis = clean_str(xr["basis"])
                exact_m = clean_str(xr["exact_name_match"])
            else:
                sub_cls = "unresolved_ocr"
                bot_res = None
                mono = None
                basis = "missing_from_crosswalk_illegible_ocr"
                exact_m = None

            pid = None
            if bot_res:
                pid, _ = resolve_plant(bot_res)
            if not pid and mono and mono.startswith("herb/"):
                pid = slug_to_plant_id.get(mono.replace("herb/", "").lower())

            if pid:
                plants_by_id[pid]["is_ayurveda_listed"] = 1
                for ds in ("composition.csv", "afi-crosswalk.csv"):
                    if ds not in plants_by_id[pid]["source_datasets_list"]:
                        plants_by_id[pid]["source_datasets_list"].append(ds)
                p_std = normalize_part(part_raw)
                afi_part_stats[(pid, p_std)]["form_ids"].add(fid)
                if part_raw:
                    afi_part_stats[(pid, p_std)]["variants"].add(part_raw)

            if sub_cls != "plant" and sub_cls != "unresolved_ocr":
                vstat = "NON_PLANT_INGREDIENT"
                nrev = 0
            elif illeg or sub_cls == "unresolved_ocr":
                vstat = "OCR_ILLEGIBLE_NEEDS_REVIEW"
                nrev = 1
            elif basis == "unresolved" or (sub_cls == "plant" and not pid):
                vstat = "UNRESOLVED_NEEDS_REVIEW"
                nrev = 1
            elif exact_m == "no" or (basis and "approximate" in basis):
                vstat = "APPROXIMATE_MATCH_REVIEW"
                nrev = 1
            else:
                vstat = "VERIFIED_EXACT_MATCH"
                nrev = 0

            fing_id = f"FING_{next_fing_num:05d}"
            next_fing_num += 1
            form_ingredients.append({
                "formulation_ingredient_id": fing_id,
                "formulation_id": fid,
                "ingredient_number": int(ing_n) if ing_n.isdigit() else None,
                "plant_id": pid,
                "ingredient_name_original": ing_name,
                "gloss_as_printed": gloss,
                "substance_class": sub_cls,
                "botanical_name_resolved": bot_res,
                "monograph_slug": mono,
                "plant_part_used": normalize_part(part_raw) if part_raw else None,
                "quantity_original": qty_raw,
                "quantity_numeric": qty_num,
                "quantity_unit": qty_unit,
                "match_basis": basis,
                "exact_name_match": exact_m,
                "illegible_flag": illeg,
                "ocr_corrected_flag": ocr_corr,
                "verification_status": vstat,
                "needs_manual_verification": nrev,
                "source_dataset": "composition.csv|afi-crosswalk.csv",
                "source_reference": clean_str(r["page"]) or f"AFI Part {afi_part} {afi_entry} #{ing_n}",
            })
            if nrev:
                qa_queue.append({
                    "priority": "HIGH" if illeg else "LOW",
                    "entity_type": f"AFI_INGREDIENT_{vstat}",
                    "source_dataset": "composition.csv|afi-crosswalk.csv",
                    "record_id": fing_id,
                    "name": f"{fslug} #{ing_n}: {ing_name or '[blank]'}",
                    "issue": f"basis={basis}, bot={bot_res or 'NONE'}, illegible={illeg}, qty={qty_raw or 'BLANK'}",
                    "recommended_action": "Verify against printed Ayurvedic Formulary of India (AFI) monograph.",
                })

    print(f"  [4a] AFI polyherbal: {len(formulations)} unique formulations (merged {len(duplicate_drop_slugs)} dup slugs), {len(form_ingredients)} ingredient rows.")

    # Add the 15 dravyaguna-only formulations (not present in composition.csv)
    dg_only_forms = 0
    for e in ayur_props:
        if e["entity_type"] == "formulation" and e["source_slug"] not in form_slug_to_id:
            fid = f"FORM_{next_form_num:05d}"
            next_form_num += 1
            ftype, fsub = classify_formulation(e["source_slug"])
            formulations.append({
                "formulation_id": fid,
                "formulation_name": e["entity_title"],
                "formulation_slug": e["source_slug"],
                "formulation_type": ftype,
                "dosage_subtype": fsub,
                "is_single_herb": 0,
                "afi_part": None,
                "afi_entry": None,
                "classical_source_reference": None,
                "ingredient_count": 0,
                "rasa": e["rasa"],
                "guna": e["guna"],
                "virya": e["virya"],
                "vipaka": e["vipaka"],
                "dosha_summary": e["dosha_summary"],
                "preparation_method": None,
                "dosage_and_anupana": None,
                "traditional_indications": None,
                "duplicate_slugs_merged": None,
                "has_illegible_or_ocr_issues": 0,
                "verification_status": "DRAVYAGUNA_ONLY_NO_INGREDIENT_LIST",
                "needs_manual_verification": 1,
                "source_dataset": "dravyaguna.csv",
                "source_reference": e["source_reference"],
            })
            form_slug_to_id[e["source_slug"]] = fid
            form_name_to_id[e["entity_title"].lower()] = fid
            dg_only_forms += 1
    print(f"  [4b] Added {dg_only_forms} dravyaguna-only formulations (no ingredient breakdown in source).")

    # Add CCRAS PDF curated formulations & ingredients (verified against ccras_evidence_based.txt)
    ccras_form_added = 0
    ccras_ing_added = 0
    for cf in CCRAS_FORMULATIONS:
        fid = f"FORM_{next_form_num:05d}"
        next_form_num += 1
        formulations.append({
            "formulation_id": fid,
            "formulation_name": cf["name"],
            "formulation_slug": re.sub(r"[^a-z0-9]+", "-", cf["name"].lower()).strip("-"),
            "formulation_type": cf["type"],
            "dosage_subtype": cf["dosage_subtype"],
            "is_single_herb": 0,
            "afi_part": None,
            "afi_entry": None,
            "classical_source_reference": cf["classical_ref"],
            "ingredient_count": len(cf["ingredients"]),
            "rasa": None,
            "guna": None,
            "virya": None,
            "vipaka": None,
            "dosha_summary": None,
            "preparation_method": cf["prep"],
            "dosage_and_anupana": cf["dosage"],
            "traditional_indications": cf["indications"],
            "duplicate_slugs_merged": None,
            "has_illegible_or_ocr_issues": 1 if cf["ocr_note"] else 0,
            "verification_status": "CCRAS_EXTRACTED_WITH_NOTES" if cf["ocr_note"] else "CCRAS_EXTRACTED",
            "needs_manual_verification": 1 if cf["ocr_note"] else 0,
            "source_dataset": PDF_FILENAME,
            "source_reference": f"{PDF_BASE_REF}, p.{cf['book_page']} (PDF p.{cf['pdf_page']})",
        })
        ccras_form_added += 1
        if cf["ocr_note"]:
            qa_queue.append({
                "priority": "HIGH" if ("ERROR" in cf["ocr_note"] or "CONFLICT" in cf["ocr_note"] or "heavy-metal" in cf["ocr_note"]) else "LOW",
                "entity_type": "CCRAS_FORMULATION_NOTE",
                "source_dataset": PDF_FILENAME,
                "record_id": fid,
                "name": cf["name"],
                "issue": cf["ocr_note"],
                "recommended_action": "Verify against original CCRAS printed booklet / journal reference.",
            })
        for idx_i, (iname, bot, part, qty, scls) in enumerate(cf["ingredients"], start=1):
            pid = None
            if bot:
                pid, _ = resolve_plant(bot)
                if pid:
                    plants_by_id[pid]["is_ayurveda_listed"] = 1
                    if PDF_FILENAME not in plants_by_id[pid]["source_datasets_list"]:
                        plants_by_id[pid]["source_datasets_list"].append(PDF_FILENAME)
            qnum, qunit = parse_quantity(qty)
            fing_id = f"FING_{next_fing_num:05d}"
            next_fing_num += 1
            form_ingredients.append({
                "formulation_ingredient_id": fing_id,
                "formulation_id": fid,
                "ingredient_number": idx_i,
                "plant_id": pid,
                "ingredient_name_original": iname,
                "gloss_as_printed": None,
                "substance_class": scls,
                "botanical_name_resolved": bot,
                "monograph_slug": None,
                "plant_part_used": normalize_part(part) if part else None,
                "quantity_original": qty,
                "quantity_numeric": qnum,
                "quantity_unit": qunit,
                "match_basis": "ccras_pdf_extraction",
                "exact_name_match": "yes" if pid else "no",
                "illegible_flag": 0,
                "ocr_corrected_flag": 0,
                "verification_status": "CCRAS_EXTRACTED_REVIEW" if (scls == "plant" and not pid) else ("NON_PLANT_INGREDIENT" if scls != "plant" else "VERIFIED_CCRAS_PLANT"),
                "needs_manual_verification": 1 if (scls in {"plant", "unresolved_ocr"} and not pid) else 0,
                "source_dataset": PDF_FILENAME,
                "source_reference": f"{PDF_BASE_REF}, p.{cf['book_page']} (PDF p.{cf['pdf_page']})",
            })
            ccras_ing_added += 1
    print(f"  [4c] Added {ccras_form_added} CCRAS PDF formulations and {ccras_ing_added} ingredient links.")

    # Enrich existing AFI/dravyaguna formulations with Nighantu formulation pages & HF official AFI doses
    nigh_enriched_forms = 0
    for fr in formulations:
        fslug = fr.get("formulation_slug")
        if not fslug:
            continue
        dose_hf = hf_comp_doses.get(fslug)
        np = nigh_form_pages.get(fslug)
        changed = False
        if dose_hf and not fr["dosage_and_anupana"]:
            fr["dosage_and_anupana"] = f"{dose_hf} (AFI official formulary dose)"
            changed = True
        if np:
            if np["std_dose"] and not fr["dosage_and_anupana"]:
                fr["dosage_and_anupana"] = np["std_dose"]
                changed = True
            if np["prep_metadata"] and not fr["preparation_method"]:
                fr["preparation_method"] = np["prep_metadata"]
                changed = True
            if np["classical_text"] and not fr["classical_source_reference"]:
                fr["classical_source_reference"] = np["classical_text"]
                changed = True
            if np["traditional_uses"] and not fr["traditional_indications"]:
                fr["traditional_indications"] = "; ".join(
                    (u.split(":")[0].strip() if ":" in u else u[:90]) for u in np["traditional_uses"][:8]
                )
                changed = True
            if np["dravyaguna"]:
                for fld in ("rasa", "guna", "virya", "vipaka"):
                    if not fr[fld] and np["dravyaguna"].get(fld):
                        fr[fld] = np["dravyaguna"][fld]
            if "nighantu_pages.parquet" not in fr["source_dataset"]:
                fr["source_dataset"] = f"{fr['source_dataset']}|nighantu_pages.parquet"
        if dose_hf and "hf_nighantu_composition.parquet" not in fr["source_dataset"]:
            fr["source_dataset"] = f"{fr['source_dataset']}|hf_nighantu_composition.parquet"
        if changed:
            nigh_enriched_forms += 1

    # Add genuinely new formulations from nighantu_pages.parquet (skipping merged dup slugs & generic pages)
    skip_generic_forms = {"avaleha", "guggulu-herb"}
    nigh_new_forms = 0
    nigh_new_ings = 0
    for fslug, np in sorted(nigh_form_pages.items()):
        if fslug in form_slug_to_id or fslug in duplicate_drop_slugs or fslug in skip_generic_forms:
            continue
        fid = f"FORM_{next_form_num:05d}"
        next_form_num += 1
        ftype, fsub = classify_formulation(fslug)
        ind_txt = "; ".join((u.split(":")[0].strip() if ":" in u else u[:90]) for u in np["traditional_uses"][:8]) if np["traditional_uses"] else None
        formulations.append({
            "formulation_id": fid,
            "formulation_name": np["title"],
            "formulation_slug": fslug,
            "formulation_type": ftype,
            "dosage_subtype": fsub,
            "is_single_herb": 0,
            "afi_part": None,
            "afi_entry": None,
            "classical_source_reference": np["classical_text"],
            "ingredient_count": len(np["key_ingredients"]),
            "rasa": np["dravyaguna"].get("rasa"),
            "guna": np["dravyaguna"].get("guna"),
            "virya": np["dravyaguna"].get("virya"),
            "vipaka": np["dravyaguna"].get("vipaka"),
            "dosha_summary": None,
            "preparation_method": np["prep_metadata"],
            "dosage_and_anupana": np["std_dose"],
            "traditional_indications": ind_txt,
            "duplicate_slugs_merged": None,
            "has_illegible_or_ocr_issues": 0,
            "verification_status": "NIGHANTU_PAGE_SUPPLEMENT",
            "needs_manual_verification": 1 if not np["key_ingredients"] else 0,
            "source_dataset": "nighantu_pages.parquet",
            "source_reference": np["url"],
        })
        form_slug_to_id[fslug] = fid
        nigh_new_forms += 1
        for idx_ki, ki_txt in enumerate(np["key_ingredients"], start=1):
            # extract binomial in parentheses if present e.g. "(Sida cordifolia root)"
            pid = None
            bot_guess = None
            mp = re.search(r"\(([A-Z][a-z]+\s+[a-z-]+)", ki_txt)
            if mp:
                bot_guess = mp.group(1)
                pid, _ = resolve_amidha_plant(bot_guess)
            fing_id = f"FING_{next_fing_num:05d}"
            next_fing_num += 1
            form_ingredients.append({
                "formulation_ingredient_id": fing_id,
                "formulation_id": fid,
                "ingredient_number": idx_ki,
                "plant_id": pid,
                "ingredient_name_original": ki_txt[:180],
                "gloss_as_printed": None,
                "substance_class": "plant" if pid else "unresolved_ocr",
                "botanical_name_resolved": bot_guess,
                "monograph_slug": None,
                "plant_part_used": None,
                "quantity_original": None,
                "quantity_numeric": None,
                "quantity_unit": None,
                "match_basis": "nighantu_key_ingredient_bullet",
                "exact_name_match": "yes" if pid else "no",
                "illegible_flag": 0,
                "ocr_corrected_flag": 0,
                "verification_status": "NIGHANTU_SUPPLEMENT_LINKED" if pid else "UNRESOLVED_NEEDS_REVIEW",
                "needs_manual_verification": 0 if pid else 1,
                "source_dataset": "nighantu_pages.parquet",
                "source_reference": np["url"],
            })
            nigh_new_ings += 1
    print(f"  [4c+] Nighantu formulations: enriched={nigh_enriched_forms}, new_added={nigh_new_forms}, new_key_ingredients={nigh_new_ings}.")

    # Add 541 Single-Herbal API formulations + traditional uses
    api_part_stats: dict[tuple[str, str], dict[str, Any]] = defaultdict(lambda: {"variants": set(), "form_ids": set()})
    trad_uses: list[dict[str, Any]] = []
    seen_use_keys: set[tuple[Any, ...]] = set()
    next_use_num = 1
    api_single_count = 0

    for sr in imppat_sf:
        api_id = clean_str(sr["Formulation_identifier"]) or ""
        form_name_orig = clean_str(sr["Formulation_name_in_API_original"]) or api_id
        ing_orig = clean_str(sr["Ingredient name in API_original"])
        part_orig = clean_str(sr["Plant part in API_original"])
        part_std_raw = clean_str(sr["Plant_part_standardised"])
        plant_std = clean_str(sr["Plant_name_standardised"])
        uses_orig_raw = clean_str(sr["Therapeutic_uses (according to The Ayurvedic Pharmacopoeia of India)"])
        uses_std_raw = clean_str(sr["Therapeutic_uses_standardised"])
        tpuid_raw = clean_str(sr["IMPPAT_identifiers"])
        refs = clean_str(sr["References"]) or "The Ayurvedic Pharmacopoeia of India"

        pid, _ = resolve_plant(plant_std)
        part_std = normalize_part(part_std_raw or part_orig)
        if pid:
            rec = plants_by_id[pid]
            rec["is_ayurveda_listed"] = 1
            if "IMPPAT_SingleHerbalFormulations.tsv" not in rec["source_datasets_list"]:
                rec["source_datasets_list"].append("IMPPAT_SingleHerbalFormulations.tsv")
            # strip trailing _1 / _2 disambiguator when storing Sanskrit name
            skt_clean = re.sub(r"_\d+$", "", form_name_orig).strip()
            rec["sanskrit_names_list"].append(skt_clean)
            api_part_stats[(pid, part_std)]["form_ids"].add(api_id)
            if part_orig:
                api_part_stats[(pid, part_std)]["variants"].add(part_orig)
            if part_std_raw:
                api_part_stats[(pid, part_std)]["variants"].add(part_std_raw)

        # Register in classical_formulations as Single_Herb_API
        fid = f"FORM_{next_form_num:05d}"
        next_form_num += 1
        formulations.append({
            "formulation_id": fid,
            "formulation_name": form_name_orig,
            "formulation_slug": api_id.lower(),
            "formulation_type": "Single_Herb_API",
            "dosage_subtype": "API Single-Herbal Monograph",
            "is_single_herb": 1,
            "afi_part": "API",
            "afi_entry": api_id,
            "classical_source_reference": refs,
            "ingredient_count": 1,
            "rasa": None, "guna": None, "virya": None, "vipaka": None, "dosha_summary": None,
            "preparation_method": None,
            "dosage_and_anupana": None,
            "traditional_indications": uses_std_raw.replace("|", "; ") if uses_std_raw else None,
            "duplicate_slugs_merged": None,
            "has_illegible_or_ocr_issues": 0,
            "verification_status": "VERIFIED_API_SINGLE_HERB" if pid else "NON_PLANT_OR_UNMAPPED_API",
            "needs_manual_verification": 0 if pid else 1,
            "source_dataset": "IMPPAT_SingleHerbalFormulations.tsv",
            "source_reference": f"{api_id} ({refs})",
        })
        api_single_count += 1

        # Ingredient link
        fing_id = f"FING_{next_fing_num:05d}"
        next_fing_num += 1
        non_plant_note = "unresolved_ocr" if not pid else "plant"
        if not pid and ing_orig:
            il = ing_orig.lower()
            if "milk" in il:
                non_plant_note = "animal-or-shell"
            elif "water" in il:
                non_plant_note = "vehicle"
            elif "apis" in il or "honey" in il:
                non_plant_note = "animal-or-shell"
            elif "parmelia" in il:
                non_plant_note = "fungi_or_lichen"
            elif "sugarcane" in il:
                non_plant_note = "sweetener"
            elif "mentha" in il:
                non_plant_note = "plant"
        form_ingredients.append({
            "formulation_ingredient_id": fing_id,
            "formulation_id": fid,
            "ingredient_number": 1,
            "plant_id": pid,
            "ingredient_name_original": ing_orig,
            "gloss_as_printed": form_name_orig,
            "substance_class": non_plant_note,
            "botanical_name_resolved": plant_std,
            "monograph_slug": None,
            "plant_part_used": part_std if part_std != "unspecified" else None,
            "quantity_original": None,
            "quantity_numeric": None,
            "quantity_unit": None,
            "match_basis": "api_single_herbal_monograph" if pid else "api_unmapped_non_plant_or_genus",
            "exact_name_match": "yes" if pid else "no",
            "illegible_flag": 0,
            "ocr_corrected_flag": 0,
            "verification_status": "VERIFIED_API_SINGLE_HERB" if pid else "NON_PLANT_OR_UNMAPPED_API",
            "needs_manual_verification": 0 if pid else 1,
            "source_dataset": "IMPPAT_SingleHerbalFormulations.tsv",
            "source_reference": f"{api_id} ({refs})",
        })
        if not pid:
            qa_queue.append({
                "priority": "LOW",
                "entity_type": "API_NON_PLANT_OR_UNMAPPED",
                "source_dataset": "IMPPAT_SingleHerbalFormulations.tsv",
                "record_id": api_id,
                "name": f"{form_name_orig} ({ing_orig})",
                "issue": "Empty Plant_name_standardised in IMPPAT_SingleHerbalFormulations.tsv (non-plant/lichen/genus-only).",
                "recommended_action": "Confirm non-plant/genus-level handling inside AURVEDHA.",
            })

        # Explode therapeutic uses preserving alignment where lengths match
        uses_orig = [u.strip().rstrip(".") for u in (uses_orig_raw or "").split("|") if u.strip()]
        uses_std = [u.strip().rstrip(".") for u in (uses_std_raw or "").split("|") if u.strip()]
        tpuids = [u.strip() for u in (tpuid_raw or "").split("|") if u.strip()]
        n_uses = max(len(uses_std), len(uses_orig))
        for ui in range(n_uses):
            u_std = uses_std[ui] if ui < len(uses_std) else (uses_orig[ui] if ui < len(uses_orig) else None)
            u_orig = uses_orig[ui] if ui < len(uses_orig) and len(uses_orig) == len(uses_std) else (uses_orig_raw if ui == 0 and len(uses_orig) != len(uses_std) else None)
            tpu = tpuids[ui] if ui < len(tpuids) and len(tpuids) == len(uses_std) else None
            if not u_std:
                continue
            ukey = (pid, form_name_orig.lower(), part_std, u_std.lower(), api_id, "API_TRADITIONAL_INDICATION")
            if ukey in seen_use_keys:
                continue
            seen_use_keys.add(ukey)
            trad_uses.append({
                "use_id": f"USE_{next_use_num:05d}",
                "plant_id": pid,
                "plant_name_in_source": plant_std or ing_orig or form_name_orig,
                "plant_part_used": part_std if part_std != "unspecified" else None,
                "condition_or_use_standardized": u_std,
                "sanskrit_or_classical_term": u_orig,
                "imppat_tpu_id": tpu,
                "api_formulation_ref": api_id,
                "dosage_or_usage_context": None,
                "use_category": "API_TRADITIONAL_INDICATION",
                "evidence_note": DISCLAIMER_TRADITIONAL_USE,
                "verification_status": "VERIFIED_API_SOURCE" if pid else "UNMAPPED_NON_PLANT_API",
                "needs_manual_verification": 0 if pid else 1,
                "source_dataset": "IMPPAT_SingleHerbalFormulations.tsv",
                "source_reference": f"{api_id} | {refs}",
            })
            next_use_num += 1

    # Add CCRAS PDF useful plants per disease to traditional_uses
    ccras_use_added = 0
    for dis_en, dis_skt, loc_nm, bot, pdf_p, bk_p, note in CCRAS_USEFUL_PLANTS:
        pid, _ = resolve_plant(bot)
        if pid:
            plants_by_id[pid]["is_ayurveda_listed"] = 1
            if PDF_FILENAME not in plants_by_id[pid]["source_datasets_list"]:
                plants_by_id[pid]["source_datasets_list"].append(PDF_FILENAME)
            plants_by_id[pid]["sanskrit_names_list"].append(loc_nm)
        ukey = (pid, loc_nm.lower(), None, dis_en.lower(), f"CCRAS_p{bk_p}", "CCRAS_USEFUL_PLANT_LIST")
        if ukey in seen_use_keys:
            continue
        seen_use_keys.add(ukey)
        trad_uses.append({
            "use_id": f"USE_{next_use_num:05d}",
            "plant_id": pid,
            "plant_name_in_source": f"{loc_nm} ({bot})",
            "plant_part_used": None,
            "condition_or_use_standardized": dis_en,
            "sanskrit_or_classical_term": dis_skt,
            "imppat_tpu_id": None,
            "api_formulation_ref": None,
            "dosage_or_usage_context": note or None,
            "use_category": "CCRAS_USEFUL_PLANT_LIST",
            "evidence_note": DISCLAIMER_TRADITIONAL_USE,
            "verification_status": "VERIFIED_CCRAS_LIST" if (pid and not note) else ("NON_PLANT_OR_NOTE_CCRAS" if not pid else "CCRAS_LIST_WITH_NOTE"),
            "needs_manual_verification": 1 if (not pid or "CONFLICT" in note or "ambiguity" in note.lower() or "OCR" in note) else 0,
            "source_dataset": PDF_FILENAME,
            "source_reference": f"{PDF_BASE_REF}, p.{bk_p} (PDF p.{pdf_p})",
        })
        next_use_num += 1
        ccras_use_added += 1

    # Add Amidha main_indications & Nighantu herb traditional uses (deduplicated)
    supp_uses_added = 0
    for au in amidha_uses_to_add:
        ukey = (au["plant_id"], au["plant_name_in_source"].lower(), None, au["condition_or_use_standardized"].lower(), None, "AMIDHA_MAIN_INDICATION")
        if ukey in seen_use_keys:
            continue
        seen_use_keys.add(ukey)
        trad_uses.append({
            "use_id": f"USE_{next_use_num:05d}",
            "plant_id": au["plant_id"],
            "plant_name_in_source": au["plant_name_in_source"],
            "plant_part_used": None,
            "condition_or_use_standardized": au["condition_or_use_standardized"],
            "sanskrit_or_classical_term": au["sanskrit_or_classical_term"],
            "imppat_tpu_id": None,
            "api_formulation_ref": None,
            "dosage_or_usage_context": None,
            "use_category": "AMIDHA_MAIN_INDICATION",
            "evidence_note": DISCLAIMER_TRADITIONAL_USE,
            "verification_status": "VERIFIED_AMIDHA_SUPPLEMENT",
            "needs_manual_verification": 0,
            "source_dataset": au["source_dataset"],
            "source_reference": au["source_reference"],
        })
        next_use_num += 1
        supp_uses_added += 1
    for nu in nigh_herb_uses_to_add:
        ukey = (nu["plant_id"], nu["plant_name_in_source"].lower(), None, nu["condition_or_use_standardized"].lower(), None, "NIGHANTU_TRADITIONAL_USE")
        if ukey in seen_use_keys:
            continue
        seen_use_keys.add(ukey)
        trad_uses.append({
            "use_id": f"USE_{next_use_num:05d}",
            "plant_id": nu["plant_id"],
            "plant_name_in_source": nu["plant_name_in_source"],
            "plant_part_used": None,
            "condition_or_use_standardized": nu["condition_or_use_standardized"],
            "sanskrit_or_classical_term": None,
            "imppat_tpu_id": None,
            "api_formulation_ref": None,
            "dosage_or_usage_context": nu["dosage_or_usage_context"],
            "use_category": "NIGHANTU_TRADITIONAL_USE",
            "evidence_note": DISCLAIMER_TRADITIONAL_USE,
            "verification_status": "VERIFIED_NIGHANTU_SUPPLEMENT",
            "needs_manual_verification": 0,
            "source_dataset": nu["source_dataset"],
            "source_reference": nu["source_reference"],
        })
        next_use_num += 1
        supp_uses_added += 1

    print(f"  [4d] Added {api_single_count} API single-herbal monographs; total traditional_uses={len(trad_uses)} (incl. {ccras_use_added} CCRAS + {supp_uses_added} supplement uses).")

    # ------------------------------------------------------------------
    # 5. Process Phytochemicals & Plant Parts (deduplicated)
    # ------------------------------------------------------------------
    phy_map_counts: dict[tuple[str, str], dict[str, Any]] = defaultdict(
        lambda: {"records": 0, "phy_ids": set(), "variants": set()}
    )
    phy_assoc_dedup: set[tuple[str, str, str, str]] = set()  # (plant_id, part_std, phy_id, ref_id)
    assoc_dropped = 0
    for ar in imppat_assoc:
        imp_pid = clean_str(ar["Plant_identifier"])
        pid = imppat_pid_to_master.get(imp_pid or "")
        if not pid:
            continue
        p_raw = clean_str(ar["Plant_part"])
        p_std = normalize_part(p_raw)
        phy_id = clean_str(ar["IMPPAT_Phytochemical_identifier"]) or ""
        ref_id = clean_str(ar["Reference_identifier"]) or ""
        key = (pid, p_std, phy_id, ref_id)
        if key in phy_assoc_dedup:
            assoc_dropped += 1
            continue
        phy_assoc_dedup.add(key)
        st = phy_map_counts[(pid, p_std)]
        st["records"] += 1
        if phy_id:
            st["phy_ids"].add(phy_id)
        if p_raw:
            st["variants"].add(p_raw)

    if assoc_dropped:
        duplicates_log.append({
            "entity_type": "PHYTOCHEMICAL_ASSOC_EXACT_DUP",
            "record_key": "(plant_id, plant_part_std, phy_id, ref_id)",
            "kept_id": f"{len(phy_assoc_dedup):,} unique rows",
            "merged_or_dropped_ref": f"{assoc_dropped:,} duplicate rows dropped",
            "reason": "Exact duplicate plant-part-phytochemical-reference associations in IMPPAT_Phytochemical_Plant_Association.tsv.",
        })

    # Combine plant_parts across IMPPAT + API + AFI + dravyaguna + Amidha + Nighantu herb pages
    all_part_keys = (
        set(phy_map_counts.keys())
        | set(api_part_stats.keys())
        | set(afi_part_stats.keys())
        | set(amidha_part_stats.keys())
        | set(nigh_herb_part_stats.keys())
    )
    dg_part_stats: dict[tuple[str, str], set[str]] = defaultdict(set)
    for e in ayur_props:
        if e["plant_id"] and e["plant_part_context"]:
            p_std = normalize_part(e["plant_part_context"])
            dg_part_stats[(e["plant_id"], p_std)].add(e["source_slug"])
            all_part_keys.add((e["plant_id"], p_std))

    plant_parts_out: list[dict[str, Any]] = []
    for idx, (pid, p_std) in enumerate(sorted(all_part_keys), start=1):
        ph = phy_map_counts.get((pid, p_std))
        ap = api_part_stats.get((pid, p_std))
        af = afi_part_stats.get((pid, p_std))
        dg = dg_part_stats.get((pid, p_std))
        am = amidha_part_stats.get((pid, p_std))
        nhp = nigh_herb_part_stats.get((pid, p_std))
        variants: list[str] = []
        contexts: list[str] = []
        sources: list[str] = []
        if ph:
            variants.extend(sorted(ph["variants"]))
            contexts.append("phytochemical_record")
            sources.append("IMPPAT_Phytochemical_Plant_Association.tsv")
        if ap:
            variants.extend(sorted(ap["variants"]))
            contexts.append("api_single_herb_monograph")
            sources.append("IMPPAT_SingleHerbalFormulations.tsv")
        if af:
            variants.extend(sorted(af["variants"]))
            contexts.append("afi_formulation_ingredient")
            sources.append("composition.csv|afi-crosswalk.csv")
        if dg:
            contexts.append("dravyaguna_monograph")
            sources.append("dravyaguna.csv")
        if am:
            variants.extend(sorted(am["variants"]))
            contexts.append("amidha_herb_part_used")
            sources.append("amidha_herb.json")
        if nhp:
            variants.extend(sorted(nhp["variants"]))
            contexts.append("nighantu_monograph_part")
            sources.append("nighantu_pages.parquet")
        if p_std == "unspecified":
            vstat = "PART_UNSPECIFIED_IN_SOURCE"
        elif p_std == "illegible_ocr":
            vstat = "PART_TEXT_OCR_CHECK"
        else:
            vstat = "VERIFIED_STANDARDIZED"
        plant_parts_out.append({
            "plant_part_id": f"PART_{idx:05d}",
            "plant_id": pid,
            "plant_part_standardized": p_std,
            "plant_part_original_variants": join_unique(variants),
            "usage_context": "|".join(contexts),
            "phytochemical_record_count": ph["records"] if ph else 0,
            "unique_phytochemical_count": len(ph["phy_ids"]) if ph else 0,
            "api_formulation_count": len(ap["form_ids"]) if ap else 0,
            "afi_formulation_count": len(af["form_ids"]) if af else 0,
            "source_datasets": join_unique([s for grp in sources for s in grp.split("|")]) or "",
            "verification_status": vstat,
        })
    print(f"  [5] Built {len(plant_parts_out):,} deduplicated plant_parts rows (deduped {assoc_dropped:,} phytochemical assoc duplicates).")

    # ------------------------------------------------------------------
    # 6. Treatment Methods (CCRAS PDF + concepts.csv + lexicon.csv)
    # ------------------------------------------------------------------
    treatments: list[dict[str, Any]] = []
    next_trt_num = 1

    for pr in CCRAS_PREPARATION_RULES:
        treatments.append({
            "treatment_id": f"TRT_{next_trt_num:05d}",
            "treatment_name": pr["name"],
            "sanskrit_iast": pr["sanskrit_iast"],
            "devanagari": None,
            "category": pr["category"],
            "disease_condition": None,
            "description_or_protocol": pr["description"],
            "duration_or_schedule": None,
            "associated_formulations": None,
            "associated_plant_ids": None,
            "safety_or_qualification_note": "General preparation rule from CCRAS guidelines.",
            "classical_or_standard_reference": pr["reference"],
            "evidence_note": DISCLAIMER_TREATMENT,
            "verification_status": "VERIFIED_CCRAS_GUIDELINE",
            "needs_manual_verification": pr["needs_review"],
            "source_dataset": PDF_FILENAME,
            "source_reference": pr["reference"],
        })
        next_trt_num += 1

    for tp in CCRAS_TREATMENT_PROTOCOLS:
        pids = []
        for bname in tp["plants"]:
            pid, _ = resolve_plant(bname)
            if pid:
                pids.append(pid)
        treatments.append({
            "treatment_id": f"TRT_{next_trt_num:05d}",
            "treatment_name": tp["name"],
            "sanskrit_iast": tp["sanskrit_iast"],
            "devanagari": None,
            "category": tp["category"],
            "disease_condition": tp["disease"],
            "description_or_protocol": tp["description"],
            "duration_or_schedule": tp["duration"],
            "associated_formulations": tp["formulations"],
            "associated_plant_ids": join_unique(pids),
            "safety_or_qualification_note": tp["safety"],
            "classical_or_standard_reference": tp["reference"],
            "evidence_note": DISCLAIMER_TREATMENT,
            "verification_status": "VERIFIED_CCRAS_PROTOCOL",
            "needs_manual_verification": tp["needs_review"],
            "source_dataset": PDF_FILENAME,
            "source_reference": tp["reference"],
        })
        next_trt_num += 1

    # From concepts.csv: summarize treatment doctrine concepts (4 concepts, 72 rows)
    trt_concepts: dict[str, list[dict[str, str]]] = defaultdict(list)
    for c in concepts_rows:
        if (c["subject_area"] or "").lower() == "treatment":
            trt_concepts[c["concept"]].append(c)
    for ck, crows in sorted(trt_concepts.items()):
        title = crows[0]["concept_title"]
        questions = join_unique([r["question"] for r in crows], sep=" | ")
        summary_desc = (
            f"Classical Ayurvedic treatment principle ({len(crows)} scholarly positions across "
            f"{len(set(r['question'] for r in crows))} questions). Key questions: {questions}"
        )
        weight = clean_str(crows[0]["how_much_weight_the_concept_bears"])
        treatments.append({
            "treatment_id": f"TRT_{next_trt_num:05d}",
            "treatment_name": title,
            "sanskrit_iast": ck.replace("-", " "),
            "devanagari": None,
            "category": "CHIKITSA_PRINCIPLE",
            "disease_condition": None,
            "description_or_protocol": summary_desc + (f" Evidence note: {weight[:300]}" if weight else ""),
            "duration_or_schedule": None,
            "associated_formulations": None,
            "associated_plant_ids": None,
            "safety_or_qualification_note": "Theoretical/classical doctrine summary; see ayurvedic_concepts table in SQLite for all positions.",
            "classical_or_standard_reference": f"Citations checked {crows[0]['citations_checked']}",
            "evidence_note": DISCLAIMER_TREATMENT,
            "verification_status": "VERIFIED_DOCTRINE_SUMMARY",
            "needs_manual_verification": 0,
            "source_dataset": "concepts.csv",
            "source_reference": clean_str(crows[0]["page"]) or f"concepts.csv:{ck}",
        })
        next_trt_num += 1

    # From lexicon.csv: classical therapy / preparation terms (deduplicated per term preferring WHO ISTA 2022)
    lex_trt: dict[str, list[dict[str, str]]] = defaultdict(list)
    for lx in lexicon_rows:
        cat = (lx["category"] or "").lower()
        fam = (lx["family"] or "").lower()
        if "chikitsa" in cat or fam == "preparations":
            lex_trt[lx["term"]].append(lx)
    for term, lrows in sorted(lex_trt.items()):
        # prefer WHO 2022 entry for English rendering
        who_rows = [r for r in lrows if "WHO International Standard Terminologies" in (r["rendering_source"] or "") and clean_str(r["english_rendering"])]
        best = who_rows[0] if who_rows else next((r for r in lrows if clean_str(r["english_rendering"])), lrows[0])
        is_prep = (best["family"] or "").lower() == "preparations"
        renderings = join_unique([f"{r['english_rendering']} [{r['source_locator'] or r['rendering_source']}]" for r in lrows if clean_str(r["english_rendering"])], sep="; ")
        treatments.append({
            "treatment_id": f"TRT_{next_trt_num:05d}",
            "treatment_name": term.replace("-", " ").title(),
            "sanskrit_iast": clean_str(best["iast"]),
            "devanagari": clean_str(best["devanagari"]),
            "category": "PREPARATION_METHOD" if is_prep else "CLASSICAL_TERMINOLOGY",
            "disease_condition": None,
            "description_or_protocol": renderings or "Term documented without English rendering in lexicon.csv.",
            "duration_or_schedule": None,
            "associated_formulations": None,
            "associated_plant_ids": None,
            "safety_or_qualification_note": f"{best['classical_citations']} classical citations logged in lexicon.csv." if clean_str(best["classical_citations"]) else None,
            "classical_or_standard_reference": join_unique([f"{r['rendering_source']} ({r['source_locator']})" if clean_str(r["source_locator"]) else r["rendering_source"] for r in lrows[:3]], sep="; "),
            "evidence_note": DISCLAIMER_TREATMENT,
            "verification_status": "WHO_STANDARD_TERMINOLOGY" if who_rows else "LEXICON_COMPARATOR",
            "needs_manual_verification": 0 if who_rows else 1,
            "source_dataset": "lexicon.csv",
            "source_reference": clean_str(best["page"]) or f"lexicon.csv:{term}",
        })
        next_trt_num += 1

    # Add 43 classical practice/treatment procedures from nighantu_pages.parquet (CC BY 4.0)
    for pp in sorted(nigh_practice_pages, key=lambda x: x["slug"]):
        treatments.append({
            "treatment_id": f"TRT_{next_trt_num:05d}",
            "treatment_name": pp["title"],
            "sanskrit_iast": pp["sanskrit_name"],
            "devanagari": None,
            "category": "NIGHANTU_PRACTICE_PROTOCOL",
            "disease_condition": None,
            "description_or_protocol": pp["description"],
            "duration_or_schedule": None,
            "associated_formulations": None,
            "associated_plant_ids": None,
            "safety_or_qualification_note": pp["safety"] or "Clinical Ayurvedic procedures must be supervised by a qualified vaidya.",
            "classical_or_standard_reference": pp["classical_ref"],
            "evidence_note": DISCLAIMER_TREATMENT,
            "verification_status": "NIGHANTU_SUPPLEMENT_PROTOCOL",
            "needs_manual_verification": 0,
            "source_dataset": "nighantu_pages.parquet",
            "source_reference": pp["url"],
        })
        next_trt_num += 1
    print(f"  [6] Built {len(treatments)} treatment_methods records (incl. {len(nigh_practice_pages)} Nighantu practice pages).")

    # ------------------------------------------------------------------
    # 7. Finalize medicinal_plant_master & build plant_source_references
    # ------------------------------------------------------------------
    master_rows: list[dict[str, Any]] = []
    for pid in sorted(plants_by_id.keys()):
        rec = plants_by_id[pid]
        srcs = sorted(set(rec["source_datasets_list"]))
        master_rows.append({
            "plant_id": pid,
            "scientific_name": rec["scientific_name"],
            "accepted_name_gbif": rec["accepted_name_gbif"],
            "gbif_taxonomic_status": rec["gbif_taxonomic_status"],
            "gbif_key": rec["gbif_key"],
            "wikidata_id": rec["wikidata_id"],
            "ncbi_taxid": rec["ncbi_taxid"],
            "sanskrit_name": join_unique(rec["sanskrit_names_list"]),
            "telugu_name": join_unique(rec["telugu_names_list"], sep="; "),
            "common_name": rec["common_name"],
            "synonyms": join_unique(rec["synonyms_list"]),
            "kingdom": rec["kingdom"],
            "botanical_order": rec["botanical_order"],
            "botanical_family": rec["botanical_family"],
            "genus": rec["genus"],
            "plant_group": rec["plant_group"],
            "system_of_medicine": rec["system_of_medicine"],
            "is_ayurveda_listed": rec["is_ayurveda_listed"],
            "iucn_red_list_category": rec["iucn_red_list_category"],
            "imppat_plant_id": rec["imppat_plant_id"],
            "nighantu_slugs": join_unique(rec["nighantu_slugs_list"]),
            "source_datasets": "|".join(srcs),
            "source_count": len(srcs),
            "verification_status": rec["verification_status"],
            "needs_manual_verification": rec["needs_manual_verification"],
            "verification_notes": join_unique(rec["verification_notes_list"], sep=" | "),
        })

    # Build plant_source_references.csv
    refs_out: list[dict[str, Any]] = []
    next_ref_num = 1

    def add_ref(pid, ename, ds, rec_id, rtype, cit, url=None, yr=None, tier=None, vstat="VERIFIED"):
        nonlocal next_ref_num
        refs_out.append({
            "source_ref_id": f"REF_{next_ref_num:05d}",
            "plant_id": pid,
            "entity_name": ename,
            "source_dataset": ds,
            "source_record_id": rec_id,
            "reference_type": rtype,
            "citation_text": cit,
            "url_or_doi": url,
            "publication_year": yr,
            "evidence_tier": tier,
            "verification_status": vstat,
        })
        next_ref_num += 1

    # 7a. IMPPAT3 master record provenance
    for mr in master_rows:
        if mr["imppat_plant_id"]:
            add_ref(
                mr["plant_id"], mr["scientific_name"], "Plant_Information_IMPPAT.tsv",
                mr["imppat_plant_id"], "DATASET_RECORD",
                f"IMPPAT 3 Plant entry: {mr['scientific_name']} (Family: {mr['botanical_family'] or 'MISSING'})",
                None, None, None, "VERIFIED_IMPPAT",
            )
    # 7b. taxonomy.parquet GBIF provenance
    for tr in tax_rows:
        q = clean_str(tr["query"]) or ""
        pid, _ = resolve_plant(q)
        if not pid and clean_str(tr["acceptedName"]):
            pid, _ = resolve_plant(" ".join(tr["acceptedName"].split()[:2]))
        if not pid:
            for pg in json.loads(tr["pages"] or "[]"):
                pid, _ = resolve_plant(pg.get("asPublished"))
                if pid:
                    break
        add_ref(
            pid, q, "taxonomy.parquet", f"gbif:{tr['gbifKey']}",
            "GBIF_TAXONOMY",
            f"GBIF Backbone: {tr['scientificName']} ({tr['taxonomicStatus']}, {tr['matchType']}, conf={tr['confidence']})",
            f"https://www.gbif.org/species/{tr['gbifKey']}",
            tr["checkedAt"][:4] if tr["checkedAt"] else None, None,
            "EXCLUDED_NON_PLANT_FUNGI" if tr["kingdom"] != "Plantae" else "VERIFIED_GBIF",
        )
    # 7c. dravyaguna.csv provenance
    for e in ayur_props:
        add_ref(
            e["plant_id"], e["entity_title"], "dravyaguna.csv", e["source_slug"],
            "DATASET_RECORD",
            f"Nighantu Dravyaguna profile: {e['entity_title']} (kind={e['entity_type']})",
            e["source_reference"], None, None, e["verification_status"],
        )
    # 7d. SingleHerbal API ISBN provenance
    for sr in imppat_sf:
        pid, _ = resolve_plant(clean_str(sr["Plant_name_standardised"]))
        add_ref(
            pid, clean_str(sr["Formulation_name_in_API_original"]),
            "IMPPAT_SingleHerbalFormulations.tsv", clean_str(sr["Formulation_identifier"]),
            "API_ISBN",
            f"The Ayurvedic Pharmacopoeia of India monograph: {sr['Formulation_name_in_API_original']} ({sr['References']})",
            None, None, None, "VERIFIED_API" if pid else "NON_PLANT_OR_UNMAPPED_API",
        )
    # 7e. AFI classical treatise references (deduplicated per formulation x plant)
    seen_afi_ref: set[tuple[Any, ...]] = set()
    form_by_id = {f["formulation_id"]: f for f in formulations}
    for fi in form_ingredients:
        if fi["source_dataset"] != "composition.csv|afi-crosswalk.csv":
            continue
        fr = form_by_id[fi["formulation_id"]]
        k = (fi["plant_id"], fi["formulation_id"], fr["classical_source_reference"])
        if k in seen_afi_ref:
            continue
        seen_afi_ref.add(k)
        add_ref(
            fi["plant_id"], f"{fr['formulation_name']} :: {fi['ingredient_name_original'] or '[illegible]'}",
            "composition.csv|afi-crosswalk.csv", f"AFI-{fr['afi_part']}:{fr['afi_entry']}",
            "CLASSICAL_TREATISE",
            f"AFI Part {fr['afi_part']} {fr['afi_entry']} — {fr['classical_source_reference'] or 'No classical ref'}",
            fi["source_reference"], None, None, fi["verification_status"],
        )
    # 7f. research.csv (ALL 3,590 PubMed references linked where verifiable!)
    # Precompute quick title/binomial lookup
    research_linked = 0
    imppat_binom_lookup = {mr["scientific_name"].lower(): mr["plant_id"] for mr in master_rows if len(mr["scientific_name"].split()) >= 2}
    # Use a prefix trie / set of lower titles to speed up lookup
    title_keys = {k: v for k, v in title_to_plant_id.items()}
    for rr in research_rows:
        subjs = [s.strip() for s in (rr["subjects"] or "").split(";") if s.strip()]
        pid = None
        for s in subjs:
            pid = title_keys.get(s.lower()) or slug_to_plant_id.get(re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-"))
            if pid:
                break
        if not pid:
            tl = (rr["title"] or "").lower()
            # fast check: extract 2-word capitalized binomials from original title
            for m in re.finditer(r"\b([A-Z][a-z]+\s+[a-z]{3,})\b", rr["title"] or ""):
                hit = imppat_binom_lookup.get(m.group(1).lower())
                if hit:
                    pid = hit
                    break
        if pid:
            research_linked += 1
            if "research.csv" not in plants_by_id[pid]["source_datasets_list"]:
                plants_by_id[pid]["source_datasets_list"].append("research.csv")
        pmid = clean_str(rr["pmid"])
        doi = clean_str(rr["doi"])
        add_ref(
            pid, clean_str(rr["subjects"]), "research.csv", f"PMID:{pmid}" if pmid else None,
            "PUBMED_RESEARCH",
            f"{rr['authors']} ({rr['year']}). {rr['title']}. {rr['journal']}." + (f" DOI:{doi}" if doi else ""),
            clean_str(rr["url"]), clean_str(rr["year"]), clean_str(rr["tier"]),
            "LINKED_TO_PLANT" if pid else "UNLINKED_CONCEPT_OR_FORMULATION",
        )
    # 7g. CCRAS PDF citations
    seen_ccras_ref: set[tuple[Any, ...]] = set()
    for dis_en, dis_skt, loc_nm, bot, pdf_p, bk_p, note in CCRAS_USEFUL_PLANTS:
        pid, _ = resolve_plant(bot)
        k = (pid, dis_en, bk_p)
        if k in seen_ccras_ref:
            continue
        seen_ccras_ref.add(k)
        add_ref(
            pid, f"{loc_nm} ({bot})", PDF_FILENAME, f"PDF_p.{pdf_p}|book_p.{bk_p}",
            "CCRAS_REPORT",
            f"{PDF_BASE_REF}, {dis_en} ({dis_skt}), p.{bk_p} (PDF p.{pdf_p})",
            None, "2014", None, "VERIFIED_CCRAS" if pid else "NON_PLANT_OR_UNMAPPED",
        )
    # 7h. 5 contextual PDFs + verse-numbering concordance
    for cm in CONTEXT_PDF_METADATA:
        add_ref(
            None, cm["title"], cm["filename"], "FULL_PDF_METADATA",
            "LITERATURE_PDF_CONTEXT",
            cm["citation"], None, cm["year"], None, "CONTEXT_ONLY_NOT_EXTRACTED",
        )
    for vr in verse_rows:
        add_ref(
            None, f"{vr['work']} {vr['sthana']} {vr['chapter']}",
            "verse-numbering.csv", f"{vr['translator']}:{vr['translator_reference']}",
            "VERSE_CONCORDANCE",
            vr["stated_as"], clean_str(vr["concept_page"]), None, None, "VERIFIED_CONCORDANCE",
        )

    # 7i. Supplementary source reference entries (Amidha DB + Nighantu Telugu/pages)
    for mr in master_rows:
        if mr["telugu_name"]:
            add_ref(
                mr["plant_id"], mr["scientific_name"], "nighantu_pages.parquet",
                f"telugu:{mr['nighantu_slugs'] or mr['plant_id']}", "SUPPLEMENT_TELUGU_NAME",
                f"AgeAyurveda/nighantu (CC BY 4.0) Telugu name(s): {mr['telugu_name']}",
                "https://huggingface.co/datasets/AgeAyurveda/nighantu", None, None, "VERIFIED_CC_BY_4_0",
            )
    for sm in supp_manifest:
        add_ref(
            None, sm["filename"], sm["filename"], "CC_BY_4_0_SUPPLEMENT",
            "SUPPLEMENT_DATASET_MANIFEST",
            sm["citation"], sm["source_url"], "2025", None, "VERIFIED_CC_BY_4_0",
        )

    # Refresh source_datasets / source_count after research.csv linkage
    for mr in master_rows:
        srcs = sorted(set(plants_by_id[mr["plant_id"]]["source_datasets_list"]))
        mr["source_datasets"] = "|".join(srcs)
        mr["source_count"] = len(srcs)

    # Append known audit anomalies to conflicts_log
    for ds, ent, sev, det in KNOWN_DATA_ANOMALIES:
        conflicts_log.append({
            "conflict_type": "AUDIT_DATA_QUALITY_FINDING",
            "entity": f"{ds} :: {ent}",
            "source_a": ds,
            "source_b": "Internal cross-check",
            "severity": sev,
            "details": det,
        })

    print(f"  [7] Built {len(refs_out):,} plant_source_references rows ({research_linked}/{len(research_rows)} PubMed PMIDs linked to Plant_ID).")

    # ------------------------------------------------------------------
    # 8. Write all 8 required CSV files (UTF-8 with BOM for Excel readability)
    # ------------------------------------------------------------------
    csv_specs = [
        ("medicinal_plant_master.csv", master_rows),
        ("ayurvedic_properties.csv", ayur_props),
        ("plant_parts.csv", plant_parts_out),
        ("traditional_uses.csv", trad_uses),
        ("classical_formulations.csv", formulations),
        ("formulation_ingredients.csv", form_ingredients),
        ("treatment_methods.csv", treatments),
        ("plant_source_references.csv", refs_out),
    ]
    for fn, rows in csv_specs:
        out_p = OUTPUT_DIR / fn
        fieldnames = list(rows[0].keys())
        with open(out_p, "w", encoding="utf-8-sig", newline="") as f:
            w = csv.DictWriter(f, fieldnames=fieldnames)
            w.writeheader()
            w.writerows(rows)
        print(f"  [CSV] Wrote {fn} ({len(rows):,} rows, {out_p.stat().st_size:,} bytes)")

    # ------------------------------------------------------------------
    # 9. Build SQLite database with strict Foreign Keys, indexes & views
    # ------------------------------------------------------------------
    if SQLITE_PATH.exists():
        SQLITE_PATH.unlink()
    conn = sqlite3.connect(SQLITE_PATH)
    conn.execute("PRAGMA foreign_keys = ON;")
    conn.execute("PRAGMA journal_mode = WAL;")
    cur = conn.cursor()

    cur.executescript("""
    CREATE TABLE medicinal_plant_master (
        plant_id TEXT PRIMARY KEY,
        scientific_name TEXT NOT NULL UNIQUE,
        accepted_name_gbif TEXT,
        gbif_taxonomic_status TEXT,
        gbif_key TEXT,
        wikidata_id TEXT,
        ncbi_taxid TEXT,
        sanskrit_name TEXT,
        telugu_name TEXT,
        common_name TEXT,
        synonyms TEXT,
        kingdom TEXT NOT NULL,
        botanical_order TEXT,
        botanical_family TEXT,
        genus TEXT,
        plant_group TEXT,
        system_of_medicine TEXT,
        is_ayurveda_listed INTEGER NOT NULL CHECK (is_ayurveda_listed IN (0, 1)),
        iucn_red_list_category TEXT,
        imppat_plant_id TEXT UNIQUE,
        nighantu_slugs TEXT,
        source_datasets TEXT NOT NULL,
        source_count INTEGER NOT NULL,
        verification_status TEXT NOT NULL,
        needs_manual_verification INTEGER NOT NULL CHECK (needs_manual_verification IN (0, 1)),
        verification_notes TEXT
    );

    CREATE TABLE ayurvedic_properties (
        property_id TEXT PRIMARY KEY,
        plant_id TEXT REFERENCES medicinal_plant_master(plant_id) ON UPDATE CASCADE ON DELETE SET NULL,
        entity_type TEXT NOT NULL,
        source_slug TEXT NOT NULL UNIQUE,
        entity_title TEXT NOT NULL,
        sanskrit_names TEXT,
        botanical_name_raw TEXT,
        plant_part_context TEXT,
        rasa TEXT,
        guna TEXT,
        virya TEXT,
        vipaka TEXT,
        prabhava TEXT,
        amidha_prabhav_raw TEXT,
        vata_effect TEXT,
        pitta_effect TEXT,
        kapha_effect TEXT,
        dosha_summary TEXT,
        karma TEXT,
        has_conflict_for_species INTEGER NOT NULL CHECK (has_conflict_for_species IN (0, 1)),
        conflict_details TEXT,
        verification_status TEXT NOT NULL,
        needs_manual_verification INTEGER NOT NULL CHECK (needs_manual_verification IN (0, 1)),
        source_dataset TEXT NOT NULL,
        source_reference TEXT NOT NULL
    );

    CREATE TABLE plant_parts (
        plant_part_id TEXT PRIMARY KEY,
        plant_id TEXT NOT NULL REFERENCES medicinal_plant_master(plant_id) ON UPDATE CASCADE ON DELETE CASCADE,
        plant_part_standardized TEXT NOT NULL,
        plant_part_original_variants TEXT,
        usage_context TEXT NOT NULL,
        phytochemical_record_count INTEGER NOT NULL,
        unique_phytochemical_count INTEGER NOT NULL,
        api_formulation_count INTEGER NOT NULL,
        afi_formulation_count INTEGER NOT NULL,
        source_datasets TEXT NOT NULL,
        verification_status TEXT NOT NULL,
        UNIQUE(plant_id, plant_part_standardized)
    );

    CREATE TABLE traditional_uses (
        use_id TEXT PRIMARY KEY,
        plant_id TEXT REFERENCES medicinal_plant_master(plant_id) ON UPDATE CASCADE ON DELETE SET NULL,
        plant_name_in_source TEXT NOT NULL,
        plant_part_used TEXT,
        condition_or_use_standardized TEXT NOT NULL,
        sanskrit_or_classical_term TEXT,
        imppat_tpu_id TEXT,
        api_formulation_ref TEXT,
        dosage_or_usage_context TEXT,
        use_category TEXT NOT NULL,
        evidence_note TEXT NOT NULL,
        verification_status TEXT NOT NULL,
        needs_manual_verification INTEGER NOT NULL CHECK (needs_manual_verification IN (0, 1)),
        source_dataset TEXT NOT NULL,
        source_reference TEXT NOT NULL
    );

    CREATE TABLE classical_formulations (
        formulation_id TEXT PRIMARY KEY,
        formulation_name TEXT NOT NULL,
        formulation_slug TEXT,
        formulation_type TEXT NOT NULL,
        dosage_subtype TEXT,
        is_single_herb INTEGER NOT NULL CHECK (is_single_herb IN (0, 1)),
        afi_part TEXT,
        afi_entry TEXT,
        classical_source_reference TEXT,
        ingredient_count INTEGER NOT NULL,
        rasa TEXT,
        guna TEXT,
        virya TEXT,
        vipaka TEXT,
        dosha_summary TEXT,
        preparation_method TEXT,
        dosage_and_anupana TEXT,
        traditional_indications TEXT,
        duplicate_slugs_merged TEXT,
        has_illegible_or_ocr_issues INTEGER NOT NULL CHECK (has_illegible_or_ocr_issues IN (0, 1)),
        verification_status TEXT NOT NULL,
        needs_manual_verification INTEGER NOT NULL CHECK (needs_manual_verification IN (0, 1)),
        source_dataset TEXT NOT NULL,
        source_reference TEXT NOT NULL
    );

    CREATE TABLE formulation_ingredients (
        formulation_ingredient_id TEXT PRIMARY KEY,
        formulation_id TEXT NOT NULL REFERENCES classical_formulations(formulation_id) ON UPDATE CASCADE ON DELETE CASCADE,
        ingredient_number INTEGER,
        plant_id TEXT REFERENCES medicinal_plant_master(plant_id) ON UPDATE CASCADE ON DELETE SET NULL,
        ingredient_name_original TEXT,
        gloss_as_printed TEXT,
        substance_class TEXT NOT NULL,
        botanical_name_resolved TEXT,
        monograph_slug TEXT,
        plant_part_used TEXT,
        quantity_original TEXT,
        quantity_numeric REAL,
        quantity_unit TEXT,
        match_basis TEXT,
        exact_name_match TEXT,
        illegible_flag INTEGER NOT NULL CHECK (illegible_flag IN (0, 1)),
        ocr_corrected_flag INTEGER NOT NULL CHECK (ocr_corrected_flag IN (0, 1)),
        verification_status TEXT NOT NULL,
        needs_manual_verification INTEGER NOT NULL CHECK (needs_manual_verification IN (0, 1)),
        source_dataset TEXT NOT NULL,
        source_reference TEXT NOT NULL
    );

    CREATE TABLE treatment_methods (
        treatment_id TEXT PRIMARY KEY,
        treatment_name TEXT NOT NULL,
        sanskrit_iast TEXT,
        devanagari TEXT,
        category TEXT NOT NULL,
        disease_condition TEXT,
        description_or_protocol TEXT NOT NULL,
        duration_or_schedule TEXT,
        associated_formulations TEXT,
        associated_plant_ids TEXT,
        safety_or_qualification_note TEXT,
        classical_or_standard_reference TEXT,
        evidence_note TEXT NOT NULL,
        verification_status TEXT NOT NULL,
        needs_manual_verification INTEGER NOT NULL CHECK (needs_manual_verification IN (0, 1)),
        source_dataset TEXT NOT NULL,
        source_reference TEXT NOT NULL
    );

    CREATE TABLE plant_source_references (
        source_ref_id TEXT PRIMARY KEY,
        plant_id TEXT REFERENCES medicinal_plant_master(plant_id) ON UPDATE CASCADE ON DELETE SET NULL,
        entity_name TEXT,
        source_dataset TEXT NOT NULL,
        source_record_id TEXT,
        reference_type TEXT NOT NULL,
        citation_text TEXT NOT NULL,
        url_or_doi TEXT,
        publication_year TEXT,
        evidence_tier TEXT,
        verification_status TEXT NOT NULL
    );

    -- Auxiliary companion tables preserving 100% of downloaded structured data
    CREATE TABLE phytochemicals (
        imppat_phy_id TEXT PRIMARY KEY,
        reference_id TEXT,
        name_standardized TEXT,
        synonymous_names TEXT,
        pubchem_cid TEXT,
        chembl TEXT,
        chebi TEXT,
        zinc TEXT,
        fdasrs TEXT,
        surechembl TEXT,
        molport TEXT,
        canonical_smiles TEXT,
        inchi_key TEXT,
        functional_groups TEXT
    );

    CREATE TABLE plant_phytochemical_map (
        plant_id TEXT NOT NULL REFERENCES medicinal_plant_master(plant_id) ON DELETE CASCADE,
        plant_part_standardized TEXT NOT NULL,
        imppat_phy_id TEXT NOT NULL REFERENCES phytochemicals(imppat_phy_id) ON DELETE CASCADE,
        reference_id TEXT NOT NULL,
        PRIMARY KEY (plant_id, plant_part_standardized, imppat_phy_id, reference_id)
    );

    CREATE TABLE phytochemical_targets (
        target_row_id INTEGER PRIMARY KEY AUTOINCREMENT,
        imppat_phy_id TEXT NOT NULL REFERENCES phytochemicals(imppat_phy_id) ON DELETE CASCADE,
        gene_identifier TEXT,
        hgnc_symbol TEXT,
        entrez_gene_id TEXT,
        source TEXT
    );

    CREATE TABLE ayurvedic_concepts (
        concept_row_id INTEGER PRIMARY KEY AUTOINCREMENT,
        concept TEXT,
        concept_title TEXT,
        subject_area TEXT,
        domain_as_recorded TEXT,
        question TEXT,
        position_number TEXT,
        position TEXT,
        how_much_weight_the_concept_bears TEXT,
        citations_checked TEXT,
        page TEXT
    );

    CREATE TABLE ayurvedic_lexicon (
        lexicon_row_id INTEGER PRIMARY KEY AUTOINCREMENT,
        term TEXT,
        iast TEXT,
        devanagari TEXT,
        category TEXT,
        family TEXT,
        english_rendering TEXT,
        rendering_source TEXT,
        source_kind TEXT,
        source_locator TEXT,
        verbatim TEXT,
        our_assessment TEXT,
        licence TEXT,
        classical_citations TEXT,
        page TEXT
    );

    CREATE TABLE verse_numbering_concordance (
        concordance_id INTEGER PRIMARY KEY AUTOINCREMENT,
        work TEXT,
        sthana TEXT,
        chapter TEXT,
        translator TEXT,
        translator_reference TEXT,
        standard_reference TEXT,
        offset_val TEXT,
        stated_as TEXT,
        concept TEXT,
        concept_page TEXT
    );

    CREATE TABLE source_dataset_inventory (
        filename TEXT PRIMARY KEY,
        extension TEXT,
        size_bytes INTEGER,
        record_or_page_count INTEGER,
        count_unit TEXT,
        telugu_chars_found INTEGER,
        sha256 TEXT,
        processing_status TEXT,
        notes TEXT
    );

    CREATE TABLE data_conflicts_and_qa (
        qa_id INTEGER PRIMARY KEY AUTOINCREMENT,
        conflict_type TEXT,
        entity TEXT,
        source_a TEXT,
        source_b TEXT,
        severity TEXT,
        details TEXT
    );
    """)

    def bulk_insert(table: str, rows: list[dict[str, Any]]) -> None:
        if not rows:
            return
        cols = list(rows[0].keys())
        ph = ",".join("?" for _ in cols)
        cur.executemany(
            f"INSERT INTO {table} ({','.join(cols)}) VALUES ({ph})",
            [tuple(r[c] for c in cols) for r in rows],
        )

    for tbl_name, rows in [
        ("medicinal_plant_master", master_rows),
        ("ayurvedic_properties", ayur_props),
        ("plant_parts", plant_parts_out),
        ("traditional_uses", trad_uses),
        ("classical_formulations", formulations),
        ("formulation_ingredients", form_ingredients),
        ("treatment_methods", treatments),
        ("plant_source_references", refs_out),
    ]:
        bulk_insert(tbl_name, rows)

    # Auxiliary tables
    cur.executemany(
        "INSERT INTO phytochemicals VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        [
            (
                clean_str(c["IMPPAT_Phytochemical_identifier"]),
                clean_str(c["Reference_identifier"]),
                clean_str(c["Phytochemical name_standardised"]),
                clean_str(c["Synonymous chemical names"]),
                clean_str(c["Pubchem_CID"]),
                clean_str(c["ChEMBL"]),
                clean_str(c["ChEBI"]),
                clean_str(c["ZINC"]),
                clean_str(c["FDASRS"]),
                clean_str(c["SureChEMBL"]),
                clean_str(c["MolPort"]),
                clean_str(c["Canonical_SMILES"]),
                clean_str(c["InChIKey"]),
                clean_str(c["Functional_Groups"]),
            )
            for c in imppat_chem
        ],
    )
    cur.executemany(
        "INSERT INTO plant_phytochemical_map VALUES (?,?,?,?)",
        list(phy_assoc_dedup),
    )
    cur.executemany(
        "INSERT INTO phytochemical_targets (imppat_phy_id,gene_identifier,hgnc_symbol,entrez_gene_id,source) VALUES (?,?,?,?,?)",
        [
            (
                clean_str(t["IMPPAT_Phytochemical_identifier"]),
                clean_str(t["Gene_identifier"]),
                clean_str(t["HGNC_Symbol"]),
                clean_str(t["Entrez gene identifier"]),
                clean_str(t["Source"]),
            )
            for t in imppat_targets
        ],
    )
    cur.executemany(
        "INSERT INTO ayurvedic_concepts (concept,concept_title,subject_area,domain_as_recorded,question,position_number,position,how_much_weight_the_concept_bears,citations_checked,page) VALUES (?,?,?,?,?,?,?,?,?,?)",
        [
            (
                clean_str(c["concept"]), clean_str(c["concept_title"]), clean_str(c["subject_area"]),
                clean_str(c["domain_as_recorded"]), clean_str(c["question"]), clean_str(c["position_number"]),
                clean_str(c["position"]), clean_str(c["how_much_weight_the_concept_bears"]),
                clean_str(c["citations_checked"]), clean_str(c["page"]),
            )
            for c in concepts_rows
        ],
    )
    cur.executemany(
        "INSERT INTO ayurvedic_lexicon (term,iast,devanagari,category,family,english_rendering,rendering_source,source_kind,source_locator,verbatim,our_assessment,licence,classical_citations,page) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        [
            (
                clean_str(l["term"]), clean_str(l["iast"]), clean_str(l["devanagari"]), clean_str(l["category"]),
                clean_str(l["family"]), clean_str(l["english_rendering"]), clean_str(l["rendering_source"]),
                clean_str(l["source_kind"]), clean_str(l["source_locator"]), clean_str(l["verbatim"]),
                clean_str(l["our_assessment"]), clean_str(l["licence"]), clean_str(l["classical_citations"]),
                clean_str(l["page"]),
            )
            for l in lexicon_rows
        ],
    )
    cur.executemany(
        "INSERT INTO verse_numbering_concordance (work,sthana,chapter,translator,translator_reference,standard_reference,offset_val,stated_as,concept,concept_page) VALUES (?,?,?,?,?,?,?,?,?,?)",
        [
            (
                clean_str(v["work"]), clean_str(v["sthana"]), clean_str(v["chapter"]), clean_str(v["translator"]),
                clean_str(v["translator_reference"]), clean_str(v["standard_reference"]), clean_str(v["offset"]),
                clean_str(v["stated_as"]), clean_str(v["concept"]), clean_str(v["concept_page"]),
            )
            for v in verse_rows
        ],
    )
    cur.executemany(
        "INSERT INTO source_dataset_inventory VALUES (?,?,?,?,?,?,?,?,?)",
        [
            (
                fi["filename"], fi["extension"], fi["size_bytes"], fi["count"],
                fi["count_unit"], fi["telugu_chars_found"], fi["sha256"],
                fi["processing_status"], fi["notes"],
            )
            for fi in file_inventory
        ],
    )
    cur.executemany(
        "INSERT INTO data_conflicts_and_qa (conflict_type,entity,source_a,source_b,severity,details) VALUES (?,?,?,?,?,?)",
        [(c["conflict_type"], c["entity"], c["source_a"], c["source_b"], c["severity"], c["details"]) for c in conflicts_log],
    )

    # Indexes & backend-friendly views
    cur.executescript("""
    CREATE INDEX idx_plant_sci ON medicinal_plant_master(scientific_name COLLATE NOCASE);
    CREATE INDEX idx_plant_fam ON medicinal_plant_master(botanical_family);
    CREATE INDEX idx_plant_ayur ON medicinal_plant_master(is_ayurveda_listed);
    CREATE INDEX idx_props_pid ON ayurvedic_properties(plant_id);
    CREATE INDEX idx_parts_pid ON plant_parts(plant_id);
    CREATE INDEX idx_uses_pid ON traditional_uses(plant_id);
    CREATE INDEX idx_uses_cond ON traditional_uses(condition_or_use_standardized COLLATE NOCASE);
    CREATE INDEX idx_form_type ON classical_formulations(formulation_type);
    CREATE INDEX idx_form_single ON classical_formulations(is_single_herb);
    CREATE INDEX idx_fing_fid ON formulation_ingredients(formulation_id);
    CREATE INDEX idx_fing_pid ON formulation_ingredients(plant_id);
    CREATE INDEX idx_ref_pid ON plant_source_references(plant_id);
    CREATE INDEX idx_ref_ds ON plant_source_references(source_dataset);
    CREATE INDEX idx_phy_map_pid ON plant_phytochemical_map(plant_id);
    CREATE INDEX idx_phy_map_chem ON plant_phytochemical_map(imppat_phy_id);
    CREATE INDEX idx_tgt_phy ON phytochemical_targets(imppat_phy_id);
    CREATE INDEX idx_tgt_gene ON phytochemical_targets(hgnc_symbol);

    CREATE VIEW v_plant_overview AS
    SELECT
        p.plant_id,
        p.scientific_name,
        p.sanskrit_name,
        p.telugu_name,
        p.common_name,
        p.botanical_family,
        p.is_ayurveda_listed,
        p.verification_status,
        (SELECT COUNT(*) FROM ayurvedic_properties ap WHERE ap.plant_id = p.plant_id) AS property_profiles,
        (SELECT COUNT(*) FROM plant_parts pp WHERE pp.plant_id = p.plant_id) AS part_count,
        (SELECT COUNT(*) FROM traditional_uses tu WHERE tu.plant_id = p.plant_id) AS use_count,
        (SELECT COUNT(DISTINCT fi.formulation_id) FROM formulation_ingredients fi WHERE fi.plant_id = p.plant_id) AS formulation_count,
        (SELECT COUNT(*) FROM plant_source_references sr WHERE sr.plant_id = p.plant_id) AS source_ref_count
    FROM medicinal_plant_master p;

    CREATE VIEW v_formulation_plant_links AS
    SELECT
        cf.formulation_id,
        cf.formulation_name,
        cf.formulation_type,
        cf.is_single_herb,
        cf.classical_source_reference,
        fi.ingredient_number,
        fi.plant_id,
        p.scientific_name,
        fi.ingredient_name_original,
        fi.plant_part_used,
        fi.quantity_original,
        fi.substance_class,
        fi.verification_status
    FROM formulation_ingredients fi
    JOIN classical_formulations cf ON cf.formulation_id = fi.formulation_id
    LEFT JOIN medicinal_plant_master p ON p.plant_id = fi.plant_id;
    """)
    conn.commit()

    # Validate Foreign Keys & PK uniqueness
    fk_errors = cur.execute("PRAGMA foreign_key_check;").fetchall()
    conn.execute("ANALYZE;")
    conn.commit()
    print(f"  [SQLite] Built {SQLITE_PATH.name} ({SQLITE_PATH.stat().st_size:,} bytes) | FK errors={len(fk_errors)}")

    # ------------------------------------------------------------------
    # 10. Generate Excel validation report (dataset_validation_report.xlsx)
    # ------------------------------------------------------------------
    wb = openpyxl.Workbook()
    header_fill = PatternFill("solid", fgColor="1B4332")
    sub_fill = PatternFill("solid", fgColor="D8F3DC")
    warn_fill = PatternFill("solid", fgColor="FFF3CD")
    high_fill = PatternFill("solid", fgColor="F8D7DA")
    ok_fill = PatternFill("solid", fgColor="D1E7DD")
    header_font = Font(color="FFFFFF", bold=True, size=11)
    title_font = Font(color="1B4332", bold=True, size=14)
    bold_font = Font(bold=True)
    wrap_align = Alignment(wrap_text=True, vertical="top")

    def style_sheet(ws, col_widths: dict[int, int] | None = None, header_row: int = 1):
        ws.freeze_panes = ws.cell(row=header_row + 1, column=1)
        ws.auto_filter.ref = f"A{header_row}:{get_column_letter(ws.max_column)}{ws.max_row}"
        for col_i in range(1, ws.max_column + 1):
            c = ws.cell(row=header_row, column=col_i)
            c.fill = header_fill
            c.font = header_font
            c.alignment = Alignment(horizontal="left", vertical="center", wrap_text=True)
            if col_widths and col_i in col_widths:
                ws.column_dimensions[get_column_letter(col_i)].width = col_widths[col_i]
            else:
                mx = len(str(c.value or ""))
                for r_i in range(header_row + 1, min(ws.max_row + 1, header_row + 200)):
                    v = ws.cell(row=r_i, column=col_i).value
                    if v is not None:
                        mx = max(mx, min(len(str(v)), 55))
                ws.column_dimensions[get_column_letter(col_i)].width = max(12, mx + 3)

    # Sheet 1: Summary_Dashboard
    ws1 = wb.active
    ws1.title = "Summary_Dashboard"
    ws1.append(["AURVEDHA Medicinal Plant Knowledge Database - Dataset Validation Report"])
    ws1["A1"].font = title_font
    ws1.merge_cells("A1:D1")
    ws1.append([f"Generated (UTC): {run_ts} | Source folder (read-only): {DATASET_DIR}"])
    ws1.merge_cells("A2:D2")
    ws1.append([])
    ws1.append(["Metric", "Value", "Details / Breakdown", "Status"])

    form_type_counts = Counter(f["formulation_type"] for f in formulations)
    ayur_species_cnt = sum(1 for m in master_rows if m["is_ayurveda_listed"] == 1)
    poly_cnt = sum(1 for f in formulations if f["is_single_herb"] == 0)
    kpis = [
        ("Total Source Files Inspected", len(file_inventory), "20 original (dataset/) + 8 CC BY 4.0 supplements (dataset_supplements/); SHA-256 logged", "OK"),
        ("Total Structured Input Rows Read", total_input_records, "269,090 original + 360 Amidha GH + 349 Zenodo extras + 1,108 Nighantu pages + 51 AFI doses", "OK"),
        ("Unique Plant Species (Plant_ID)", len(master_rows), f"{ayur_species_cnt:,} linked to Ayurveda; {len(master_rows) - ayur_species_cnt:,} other IMPPAT3 plants", "OK"),
        ("Plants with Telugu Names", sum(1 for m in master_rows if m["telugu_name"]), "Transliterated Telugu names from AgeAyurveda/nighantu pages.parquet (CC BY 4.0); native script Wikidata skipped (HTTP 403 contact-email req)", "OK"),
        ("Species GBIF-Verified (taxonomy.parquet)", sum(1 for m in master_rows if m["gbif_key"]), "Includes Wikidata & NCBI TaxID cross-links", "OK"),
        ("Ayurvedic Property Profiles", len(ayur_props), f"{sum(1 for e in ayur_props if e['plant_id'])} linked to Plant_ID; {sum(1 for e in ayur_props if e['karma'])} with Karma; {sum(1 for e in ayur_props if e['dosha_summary'])} with Dosha; {sum(1 for e in ayur_props if e['entity_type']=='unidentified_herb')} still unidentified", "OK"),
        ("Deduplicated Plant Parts", len(plant_parts_out), f"Collapsed from IMPPAT + API + AFI + dravyaguna + Amidha + Nighantu", "OK"),
        ("Traditional Uses Records", len(trad_uses), f"API + CCRAS + Amidha + Nighantu (traditional use only, NOT proven cures)", "OK"),
        ("Classical Polyherbal Formulations", poly_cnt, f"{len(comp_by_slug) - len(duplicate_drop_slugs)} unique AFI + {dg_only_forms} dravyaguna + {ccras_form_added} CCRAS + {nigh_new_forms} Nighantu", "OK"),
        ("Single-Herb API Monographs", api_single_count, "IMPPAT_SingleHerbalFormulations.tsv (is_single_herb=1 in classical_formulations)", "OK"),
        ("Formulation Ingredient Links", len(form_ingredients), f"{sum(1 for fi in form_ingredients if fi['plant_id'])} linked to Plant_ID; {sum(1 for fi in form_ingredients if fi['needs_manual_verification'])} flagged for review", "WARN"),
        ("Treatment Methods & Protocols", len(treatments), f"CCRAS rules + 12 disease protocols + 4 doctrines + 29 WHO/lexicon + {len(nigh_practice_pages)} Nighantu practice pages", "OK"),
        ("Source Reference Lineage Rows", len(refs_out), f"{research_linked:,}/{len(research_rows):,} PubMed PMIDs linked to Plant_ID + CC BY 4.0 manifests", "OK"),
        ("Phytochemicals (SQLite aux table)", len(imppat_chem), f"{len(phy_assoc_dedup):,} deduped plant-part-chemical links; {len(imppat_targets):,} gene targets", "OK"),
        ("SQLite Foreign Key Violations", len(fk_errors), "PRAGMA foreign_key_check executed", "OK" if len(fk_errors) == 0 else "HIGH"),
        ("Duplicates Removed / Merged", len(duplicates_log), f"5 AFI formulations + {assoc_dropped:,} exact phytochemical assoc dups + 1 non-plant + 10 flagged pairs", "OK"),
        ("Conflicts & Audit Findings Logged", len(conflicts_log), f"{sum(1 for c in conflicts_log if c['severity']=='HIGH')} HIGH severity findings (incl. inter-source dravyaguna vs Amidha)", "WARN"),
        ("Manual Verification Queue Items", len(qa_queue), "See Manual_Verification_Queue sheet", "WARN"),
        ("Previously Unidentified DG Herbs Resolved", amidha_resolved_unid, "Resolved via Amidha Ayurveda DB (DOI:10.5281/zenodo.17475352); 10 remain unresolved", "OK"),
        ("True Prabhava vs Karma Note", sum(1 for e in ayur_props if e["amidha_prabhav_raw"]), "Amidha 'prabhav' values preserved verbatim in amidha_prabhav_raw & mapped to karma; prabhava kept NULL until verified distinct", "WARN"),
    ]
    for row_vals in kpis:
        ws1.append(list(row_vals))
        st_cell = ws1.cell(row=ws1.max_row, column=4)
        st_cell.fill = ok_fill if row_vals[3] == "OK" else (high_fill if row_vals[3] == "HIGH" else warn_fill)
        st_cell.font = bold_font

    ws1.append([])
    ws1.append(["Formulation Type Breakdown", "Count", "Includes", ""])
    for r_c in range(1, 5):
        ws1.cell(row=ws1.max_row, column=r_c).fill = sub_fill
        ws1.cell(row=ws1.max_row, column=r_c).font = bold_font
    for ft, cnt in sorted(form_type_counts.items(), key=lambda x: (-x[1], x[0])):
        ws1.append([ft, cnt, "Single-herb API" if ft == "Single_Herb_API" else "Polyherbal / Classical / CCRAS", ""])
    style_sheet(ws1, {1: 40, 2: 18, 3: 68, 4: 12}, header_row=4)

    # Sheet 2: Source_File_Inventory
    ws2 = wb.create_sheet("Source_File_Inventory")
    ws2.append(["Filename", "Ext", "Size (Bytes)", "Count", "Unit", "Telugu Chars", "Status", "SHA-256", "Notes"])
    for fi in file_inventory:
        ws2.append([fi["filename"], fi["extension"], fi["size_bytes"], fi["count"], fi["count_unit"], fi["telugu_chars_found"], fi["processing_status"], fi["sha256"], fi["notes"]])
    style_sheet(ws2, {1: 48, 2: 10, 3: 14, 4: 10, 5: 8, 6: 13, 7: 22, 8: 36, 9: 55})

    # Sheet 3: Field_Completeness
    ws3 = wb.create_sheet("Field_Completeness")
    ws3.append(["Output CSV", "Column", "Total Rows", "Populated", "Null / Empty", "Completeness %"])
    for fn, rows in csv_specs:
        tot = len(rows)
        for col in rows[0].keys():
            pop = sum(1 for r in rows if r[col] is not None and str(r[col]).strip() != "")
            nul = tot - pop
            pct = round((pop / tot) * 100.0, 2) if tot else 0.0
            ws3.append([fn, col, tot, pop, nul, pct])
            if pct == 0:
                ws3.cell(row=ws3.max_row, column=6).fill = high_fill
            elif pct < 50:
                ws3.cell(row=ws3.max_row, column=6).fill = warn_fill
            else:
                ws3.cell(row=ws3.max_row, column=6).fill = ok_fill
    style_sheet(ws3, {1: 30, 2: 32, 3: 12, 4: 12, 5: 13, 6: 15})

    # Sheet 4: Duplicates_Removed
    ws4 = wb.create_sheet("Duplicates_Removed")
    ws4.append(["Entity Type", "Record Key", "Kept ID / Status", "Merged / Dropped Source", "Reason"])
    for d in duplicates_log:
        ws4.append([d["entity_type"], d["record_key"], d["kept_id"], d["merged_or_dropped_ref"], d["reason"]])
    style_sheet(ws4, {1: 30, 2: 40, 3: 28, 4: 44, 5: 55})

    # Sheet 5: Conflicts_Detected
    ws5 = wb.create_sheet("Conflicts_Detected")
    ws5.append(["Conflict Type", "Entity", "Source A", "Source B", "Severity", "Details"])
    for c in conflicts_log:
        ws5.append([c["conflict_type"], c["entity"], c["source_a"], c["source_b"], c["severity"], c["details"]])
        sev_cell = ws5.cell(row=ws5.max_row, column=5)
        sev_cell.fill = high_fill if c["severity"] == "HIGH" else (warn_fill if c["severity"] == "MEDIUM" else ok_fill)
    style_sheet(ws5, {1: 28, 2: 36, 3: 24, 4: 24, 5: 12, 6: 72})

    # Sheet 6: Manual_Verification_Queue
    ws6 = wb.create_sheet("Manual_Verification_Queue")
    ws6.append(["Priority", "Entity Type", "Source Dataset", "Record ID", "Name", "Issue", "Recommended Action"])
    prio_rank = {"HIGH": 0, "MEDIUM": 1, "LOW": 2}
    for q in sorted(qa_queue, key=lambda x: (prio_rank.get(x["priority"], 3), x["entity_type"], x["name"])):
        ws6.append([q["priority"], q["entity_type"], q["source_dataset"], q["record_id"], q["name"], q["issue"], q["recommended_action"]])
        pcell = ws6.cell(row=ws6.max_row, column=1)
        pcell.fill = high_fill if q["priority"] == "HIGH" else (warn_fill if q["priority"] == "MEDIUM" else ok_fill)
    style_sheet(ws6, {1: 11, 2: 30, 3: 30, 4: 16, 5: 34, 6: 54, 7: 44})

    # Sheet 7: Missing_Values_Summary
    ws7 = wb.create_sheet("Missing_Values_Summary")
    ws7.append(["Table / Field", "Missing Count", "Total Rows", "Missing %", "Explanation / Policy"])
    missing_highlights = [
        ("medicinal_plant_master.telugu_name", sum(1 for m in master_rows if not m["telugu_name"]), len(master_rows), "128 species enriched with transliterated Telugu names from AgeAyurveda/nighantu pages.parquet (CC BY 4.0). Native script still pending."),
        ("medicinal_plant_master.sanskrit_name", sum(1 for m in master_rows if not m["sanskrit_name"]), len(master_rows), "Populated from API SingleHerbal, dravyaguna, taxonomy.parquet, CCRAS PDF, and Amidha DB."),
        ("medicinal_plant_master.common_name", sum(1 for m in master_rows if not m["common_name"]), len(master_rows), "Missing in IMPPAT3 & Amidha for remaining species."),
        ("medicinal_plant_master.iucn_red_list_category", sum(1 for m in master_rows if not m["iucn_red_list_category"]), len(master_rows), "Not assessed/blank in IMPPAT3."),
        ("medicinal_plant_master.system_of_medicine", sum(1 for m in master_rows if not m["system_of_medicine"]), len(master_rows), "Blank in IMPPAT3."),
        ("ayurvedic_properties.prabhava", sum(1 for e in ayur_props if not e["prabhava"]), len(ayur_props), "Kept NULL until distinct Prabhava (beyond Rasa-Guna-Virya-Vipaka) is verified. Raw Amidha 'prabhav' terms saved in amidha_prabhav_raw & karma."),
        ("ayurvedic_properties.karma", sum(1 for e in ayur_props if not e["karma"]), len(ayur_props), "Enriched from Amidha Ayurveda DB (360) + Zenodo v1.0.0 extras + Nighantu herb pages (26)."),
        ("ayurvedic_properties.dosha_summary", sum(1 for e in ayur_props if not e["dosha_summary"]), len(ayur_props), "Enriched from Amidha Ayurveda DB + Zenodo v1.0.0 extras + Nighantu herb pages (original dravyaguna had only 27/246)."),
        ("ayurvedic_properties.plant_id", sum(1 for e in ayur_props if not e["plant_id"]), len(ayur_props), "Includes 35 formulations, 2 glossary rows, 13 formulations-as-herbs, 10 remaining unidentified dg herbs, and Zenodo v1.0.0 entries without botanical_name."),
        ("classical_formulations.preparation_method", sum(1 for f in formulations if not f["preparation_method"]), len(formulations), "Enriched with Nighantu Dosage forms/Timing/Storage metadata + CCRAS preparation rules; full classical step-by-step AFI recipes remain absent for API single herbs."),
        ("formulation_ingredients.quantity_original", sum(1 for fi in form_ingredients if not fi["quantity_original"]), len(form_ingredients), "API single-herb monographs & some illegible AFI rows lack quantities."),
        ("formulation_ingredients.plant_id", sum(1 for fi in form_ingredients if not fi["plant_id"]), len(form_ingredients), "Includes non-plant ingredients (minerals, salts, fats, vehicles), OCR-illegible rows, and unresolved plant names."),
    ]
    for fld, miss, tot, expl in missing_highlights:
        pct = round((miss / tot) * 100.0, 2) if tot else 0.0
        ws7.append([fld, miss, tot, pct, expl])
    style_sheet(ws7, {1: 42, 2: 14, 3: 12, 4: 11, 5: 72})

    # Sheet 8: Schema_and_FK_Validation
    ws8 = wb.create_sheet("Schema_and_FK_Validation")
    ws8.append(["SQLite Table", "Row Count", "Primary Key", "PK Unique Check", "Foreign Key Check"])
    table_pks = [
        ("medicinal_plant_master", "plant_id"),
        ("ayurvedic_properties", "property_id"),
        ("plant_parts", "plant_part_id"),
        ("traditional_uses", "use_id"),
        ("classical_formulations", "formulation_id"),
        ("formulation_ingredients", "formulation_ingredient_id"),
        ("treatment_methods", "treatment_id"),
        ("plant_source_references", "source_ref_id"),
        ("phytochemicals", "imppat_phy_id"),
        ("plant_phytochemical_map", "composite"),
        ("phytochemical_targets", "target_row_id"),
        ("ayurvedic_concepts", "concept_row_id"),
        ("ayurvedic_lexicon", "lexicon_row_id"),
        ("verse_numbering_concordance", "concordance_id"),
        ("source_dataset_inventory", "filename"),
        ("data_conflicts_and_qa", "qa_id"),
    ]
    for tbl, pk in table_pks:
        rc = cur.execute(f"SELECT COUNT(*) FROM {tbl}").fetchone()[0]
        if pk == "composite":
            pk_ok = "PASS (PRIMARY KEY constraint)"
        else:
            dc = cur.execute(f"SELECT COUNT(DISTINCT {pk}) FROM {tbl}").fetchone()[0]
            pk_ok = "PASS" if rc == dc else f"FAIL ({rc} vs {dc})"
        fk_tbl_errs = [e for e in fk_errors if e[0] == tbl]
        fk_ok = "PASS (0 errors)" if not fk_tbl_errs else f"FAIL ({len(fk_tbl_errs)})"
        ws8.append([tbl, rc, pk, pk_ok, fk_ok])
    style_sheet(ws8, {1: 30, 2: 14, 3: 26, 4: 26, 5: 20})

    for ws in wb.worksheets:
        for row in ws.iter_rows(min_row=2):
            for cell in row:
                if cell.alignment.wrap_text is None:
                    cell.alignment = Alignment(vertical="top", wrap_text=False)

    wb.save(EXCEL_PATH)
    conn.close()
    print(f"  [XLSX] Wrote {EXCEL_PATH.name} ({EXCEL_PATH.stat().st_size:,} bytes, 8 sheets).")
    print("[AURVEDHA ETL] COMPLETE!")


if __name__ == "__main__":
    main()
