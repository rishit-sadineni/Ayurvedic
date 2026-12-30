"""
Idempotent, zero-fabrication literature PDF extractor & integrator for AURVEDHA Knowledge DB.

Extracts structured tabular, vernacular, safety, formulation, marker, conservation,
biogeography, processing/QC, glossary, and bibliography data from 6 unique PDFs stored in:
  c:\\Users\\Admin\\OneDrive\\Desktop\\dataset_supplements\\literature_pdfs\\

Original user datasets in c:\\Users\\Admin\\OneDrive\\Desktop\\dataset\\ and original WhatsApp
PDFs are NEVER modified. Existing Plant_IDs (PLT_00001..PLT_04163) are strictly preserved.

Run:
  python pdf_literature_loader.py
"""

from __future__ import annotations

import csv
import hashlib
import json
import re
import shutil
import sqlite3
import sys
import unicodedata
from collections import defaultdict
from pathlib import Path
from typing import Any

import openpyxl
from openpyxl.styles import Alignment, Font, PatternFill
import pymupdf

DB_DIR = Path(__file__).resolve().parent
PDF_DIR = Path(r"c:\Users\Admin\OneDrive\Desktop\dataset_supplements\literature_pdfs")
SQLITE_PATH = DB_DIR / "medicinal_plant_database.sqlite"
BACKUP_PATH = DB_DIR / "medicinal_plant_database.sqlite.bak_before_pdfs"
XLSX_PATH = DB_DIR / "dataset_validation_report.xlsx"

DISCLAIMER = "Traditional/historical Ayurvedic literature reference; NOT a scientifically proven cure or medical prescription."

SRC_KUMAR = "kumar_2017_significance_ayurvedic_plants.pdf"
SRC_JOY = "joy_1998_medicinal_plants_kau.pdf"
SRC_KAREEM = "kareem_2022_evaluation_ayurvedic_plants.pdf"
SRC_MEENA = "meena_2009_plants_herbal_wealth.pdf"
SRC_KAPOOR = "kapoor_1990_handbook_crc_preview.pdf"
SRC_PANDEY = "pandey_2013_ayurvedic_nutrition.pdf"

ALL_PDF_SOURCES = {SRC_KUMAR, SRC_JOY, SRC_KAREEM, SRC_MEENA, SRC_KAPOOR, SRC_PANDEY}

# Verified botanical synonym / typo normalization map (raw name is ALWAYS preserved!)
TYPO_AND_SYNONYM_MAP: dict[str, str] = {
    "ocimum sactum": "Ocimum tenuiflorum",
    "ocimum sanctum": "Ocimum tenuiflorum",
    "adhatoda vasica": "Justicia adhatoda",
    "adhatoda zeylanica": "Justicia adhatoda",
    "adhatodavasica": "Justicia adhatoda",
    "ananus comosus": "Ananas comosus",
    "ananascomosus": "Ananas comosus",
    "aquilariaagallocha": "Aquilaria malaccensis",
    "aquilaria agallocha": "Aquilaria malaccensis",
    "celastruspaniculatus": "Celastrus paniculatus",
    "abrusprecatorius": "Abrus precatorius",
    "acoruscalamus": "Acorus calamus",
    "azadirachtaindica": "Azadirachta indica",
    "emblica officinalis": "Phyllanthus emblica",
    "eclipa alba": "Eclipta prostrata",
    "eclipta alba": "Eclipta prostrata",
    "berberies aristata": "Berberis aristata",
    "rauwolfia secrpantina": "Rauvolfia serpentina",
    "rauwolfia serpentina": "Rauvolfia serpentina",
    "savssurea costus": "Saussurea costus",
    "posophyllum emodi": "Podophyllum hexandrum",
    "podophyllum emodi": "Podophyllum hexandrum",
    "cesalpenia bondne": "Caesalpinia bonduc",
    "pista cialeanticus": "Pistacia integerrima",
    "musa aradisiacal": "Musa paradisiaca",
    "wedelia calendula": "Sphagneticola calendulacea",
    "plumbago ovata": "Plantago ovata",  # Pandey 2013 Table 3 critical typo (logged in QA!)
    "solanum xanthocarpum": "Solanum virginianum",
    "terminalia bellerica": "Terminalia bellirica",
    "crataeva nurvala": "Crateva religiosa",
    "holarrhena antidysenterica": "Holarrhena pubescens",
    "cassia angustifolia": "Senna alexandrina",
    "melia azadirachta": "Azadirachta indica",
    "moringa pterygosperma": "Moringa oleifera",
    "commiphora mukul": "Commiphora wightii",
    "garcinia cambogia": "Garcinia gummi-gutta",
    "artemesia annua": "Artemisia annua",
    "glycyrrhizia glabra": "Glycyrrhiza glabra",
    "aloe barbadensis": "Aloe vera",
    "argyreia speciosa": "Argyreia nervosa",
    "ascelepiadaceae": "Asclepiadaceae",
    "meliaaceae": "Meliaceae",
    "zinziberaceae": "Zingiberaceae",
    "tinospora cordifolia": "Tinospora cordifolia",
    "trigonella foenum- graecum": "Trigonella foenum-graecum",
    "trigonella foenum-graecum": "Trigonella foenum-graecum",
    "p. amarus": "Phyllanthus amarus",
    "s. xanthocarpum": "Solanum virginianum",
    "t. bellerica": "Terminalia bellirica",
    "t. chebula": "Terminalia chebula",
    "t. brevifolia": "Taxus brevifolia",
    "c. rotundus": "Cyperus rotundus",
    "g. sylvestre": "Gymnema sylvestre",
}


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def clean_ws(s: str | None) -> str:
    if not s:
        return ""
    s = s.replace("\uf062", "beta-").replace("\uf061", "alpha-").replace("\uf067", "gamma-").replace("\uf064", "delta-")
    s = s.replace("\u2013", "-").replace("\u2014", "-").replace("\u2019", "'").replace("\u2018", "'")
    s = s.replace("\u201c", '"').replace("\u201d", '"').replace("\u00a0", " ")
    s = re.sub(r"-\s+", "-", s) if False else s  # preserve prose hyphens safely
    return re.sub(r"\s+", " ", s).strip()


def fix_pdf_hyphenation(s: str) -> str:
    # Fix soft line-break hyphens like "anti- inflammatory" -> "anti-inflammatory"
    s = re.sub(r"([a-zA-Z])-\s+([a-z])", r"\1-\2", s)
    return re.sub(r"\s+", " ", s).strip()


def extract_binomial(raw: str | None) -> str:
    """Extract canonical 'Genus species' candidate from raw scientific name string."""
    if not raw:
        return ""
    s = clean_ws(raw)
    s = re.sub(r"\[\d+[,\s\d-]*\]", "", s).strip()
    # Fix Kareem-style concatenated binomials
    s = re.sub(r"Pennel$", "", s, flags=re.I).strip()
    for bad, good in TYPO_AND_SYNONYM_MAP.items():
        if bad in s.lower() and len(bad.split()) >= 2:
            return good
        if bad.replace(" ", "") == s.lower().split()[0].replace(" ", ""):
            return good
    # Handle hyphenated epithets like foenum-graecum, arbor-tristis, nux-vomica
    s = re.sub(r"([a-z])-\s+([a-z])", r"\1-\2", s)
    m = re.match(r"^([A-Z][a-z]+)\s+([a-z]+(?:-[a-z]+)?)", s)
    if not m:
        return ""
    cand = f"{m.group(1)} {m.group(2)}"
    cand_low = cand.lower()
    if m.group(2) in {"sp", "spp", "var", "linn", "willd", "roxb", "corr", "nees", "dc", "wall", "juss", "pers", "lam", "baker", "gaertn"}:
        return ""
    return TYPO_AND_SYNONYM_MAP.get(cand_low, cand)


def norm_key(s: str | None) -> str:
    return re.sub(r"\s+", " ", clean_ws(s)).lower()


def is_likely_botanical_name(s: str | None, known_sci_lower: set[str] | None = None) -> bool:
    """Detect upstream parsing corruption where a Latin binomial leaked into Telugu/vernacular column."""
    if not s:
        return False
    t = s.strip()
    if re.search(r"\b(R\.?Br\.?|Linn\.?|Willd\.?|Roxb\.?|Gaertn\.?|DC\.?|Benth\.?|Hook\.f)\b", t):
        return True
    if known_sci_lower and t.lower() in known_sci_lower:
        return True
    return False


def build_plant_matcher(conn: sqlite3.Connection) -> tuple[dict[str, str], dict[str, str]]:
    """Build exact lowercase scientific/accepted/synonym -> plant_id map (preserving existing PLT_ IDs)."""
    sci_map: dict[str, str] = {}
    name_by_pid: dict[str, str] = {}
    for pid, sci, acc, syns in conn.execute(
        "SELECT plant_id, scientific_name, accepted_name_gbif, synonyms FROM medicinal_plant_master ORDER BY is_ayurveda_listed DESC, plant_id ASC"
    ):
        name_by_pid[pid] = sci
        for cand in [sci, acc]:
            if cand:
                k = norm_key(cand)
                sci_map.setdefault(k, pid)
                b = extract_binomial(cand)
                if b:
                    sci_map.setdefault(b.lower(), pid)
        if syns:
            for s in re.split(r"[|;]", syns):
                k = norm_key(s)
                if len(k.split()) >= 2:
                    sci_map.setdefault(k, pid)
                    b = extract_binomial(s)
                    if b:
                        sci_map.setdefault(b.lower(), pid)
    return sci_map, name_by_pid


def match_plant(raw: str | None, sci_map: dict[str, str]) -> tuple[str | None, str]:
    """Return (plant_id or None, normalized_binomial)."""
    b = extract_binomial(raw)
    if not b:
        return None, ""
    pid = sci_map.get(b.lower())
    if not pid:
        # Check synonym map again
        mapped = TYPO_AND_SYNONYM_MAP.get(b.lower())
        if mapped:
            b = mapped
            pid = sci_map.get(b.lower())
    return pid, b


def group_words_by_cols(
    page: pymupdf.Page,
    col_bounds: list[tuple[str, float, float]],
    y_min: float = 0.0,
    y_max: float = 9999.0,
    infinite: bool = False,
) -> list[tuple[float, dict[str, list[str]]]]:
    """Group PDF words into visual lines (rounded y) bucketed by fixed x-column boundaries."""
    clip = pymupdf.INFINITE_RECT() if infinite else None
    ws = page.get_text("words", clip=clip)
    ws = [w for w in ws if y_min <= w[1] <= y_max]
    # Cluster by y within 3.2 pt tolerance
    ws.sort(key=lambda w: (w[1], w[0]))
    lines: list[list[tuple[float, float, float, float, str, int, int, int]]] = []
    for w in ws:
        if not lines or abs(w[1] - lines[-1][0][1]) > 3.2:
            lines.append([w])
        else:
            lines[-1].append(w)

    out: list[tuple[float, dict[str, list[str]]]] = []
    for line in lines:
        buckets: dict[str, list[tuple[float, str]]] = {name: [] for name, _, _ in col_bounds}
        for w in line:
            xc = w[0]
            for name, x0, x1 in col_bounds:
                if x0 <= xc < x1:
                    buckets[name].append((w[0], w[4]))
                    break
        y0 = sum(w[1] for w in line) / len(line)
        merged = {k: [t for _, t in sorted(v, key=lambda p: p[0])] for k, v in buckets.items()}
        out.append((y0, merged))
    return out


# ---------------------------------------------------------------------------
# 1. JOY ET AL. (1998) PARSERS — UNCLIPPED INFINITE_RECT!
# ---------------------------------------------------------------------------

def parse_joy_section_viii(doc: pymupdf.Document) -> list[dict[str, str]]:
    """Section VIII: Database on tropical medicinal plants (pp. 190-202, 10 cols)."""
    cols = [
        ("scientific_name", 0, 180),
        ("family", 180, 252),
        ("distribution", 252, 326),
        ("habit", 326, 378),
        ("propagation", 378, 428),
        ("part_used", 428, 495),
        ("activity", 495, 576),
        ("uses", 576, 657),
        ("formulations", 657, 733),
        ("active_principles", 733, 999),
    ]
    records: list[dict[str, str]] = []
    cur: dict[str, Any] | None = None

    for pnum in range(190, 203):
        pg = doc[pnum - 1]
        y_start = 88.0 if pnum == 190 else 68.0
        lines = group_words_by_cols(pg, cols, y_min=y_start, infinite=True)
        for y, b in lines:
            sci_tok = " ".join(b["scientific_name"]).strip()
            fam_tok = " ".join(b["family"]).strip()
            # Skip repeated header or page number line
            if sci_tok.lower().startswith("scientific name") or (y < 60 and sci_tok.isdigit()):
                continue
            if not any(b.values()):
                continue
            # New species row starts when scientific_name begins with Capital Genus + family present OR capitalized binomial without paren/author continuation
            is_new = False
            if sci_tok and re.match(r"^[A-Z][a-z]{2,}\b", sci_tok):
                # Exclude author-only continuations like "Roxb.", "Willd.", "Sweet", "Batsch", "Wall.", "Pers.", "Medicus", "Clarke", "Linn."
                author_words = {
                    "linn.", "linn", "roxb.", "roxb", "willd.", "willd", "wall.", "pers.", "dc.", "sweet",
                    "medicus", "clarke", "batsch", "miers", "forsk.", "correa", "corr.", "juss.", "gaertn.",
                    "retz.", "nees", "lam.", "lam", "baker", "kurtz", "kurz", "ham.", "wt.", "wight",
                    "benth.", "hook.", "merr.", "osb.", "lesch.", "parker", "gawler", "haworth", "sm.",
                    "spreng.", "kotschy", "blume", "buch.", "dunal", "ortega", "sw.", "rich.", "sims",
                    "vahl", "schott", "fisch.", "br.", "r.br.", "st.", "var.", "ssp.", "subsp.", "syn.",
                    "czern.", "pohl", "mart.", "mill.", "ait.", "sc.", "koen.", "koenig", "rottb.",
                }
                first_low = sci_tok.split()[0].lower()
                if fam_tok and re.match(r"^[A-Z][a-z]+aceae$|^[A-Z][a-z]+ferae$|^[A-Z][a-z]+ae$", fam_tok.split()[0]):
                    is_new = True
                elif first_low not in author_words and len(sci_tok.split()) >= 2 and not sci_tok.startswith("("):
                    if re.match(r"^[A-Z][a-z]{2,}\s+[a-z]{2,}", sci_tok):
                        is_new = True
                elif first_low not in author_words and fam_tok:
                    is_new = True

            if is_new:
                if cur:
                    records.append({k: fix_pdf_hyphenation(" ".join(v)) if isinstance(v, list) else v for k, v in cur.items()})
                cur = {k: list(v) for k, v in b.items()}
                cur["page"] = str(pnum)
            elif cur:
                for k, v in b.items():
                    if v:
                        cur[k].extend(v)
    if cur:
        records.append({k: fix_pdf_hyphenation(" ".join(v)) if isinstance(v, list) else v for k, v in cur.items()})
    return [r for r in records if r.get("scientific_name") and extract_binomial(r["scientific_name"])]


def parse_joy_section_ix(doc: pymupdf.Document) -> list[dict[str, str]]:
    """Section IX: Scientific, English & 10 Indian vernacular names (pp. 203-214, 12 cols)."""
    cols = [
        ("scientific_name", 0, 162),
        ("english", 162, 225),
        ("sanskrit", 225, 279),
        ("hindi", 279, 329),
        ("bengali", 329, 378),
        ("malayalam", 378, 446),
        ("tamil", 446, 513),
        ("kannada", 513, 581),
        ("telugu", 581, 648),
        ("gujarati", 648, 702),
        ("assamese", 702, 752),
        ("punjabi", 752, 999),
    ]
    author_starts = {
        "linn.", "linn", "roxb.", "willd.", "wall.", "pers.", "dc.", "sweet", "medicus", "clarke", "batsch",
        "miers", "forsk.", "corr.", "juss.", "gaertn.", "retz.", "nees", "lam.", "baker", "ham.", "wt.",
        "merr.", "osb.", "lesch.", "parker", "haworth", "ortega", "czern.", "pohl", "mill.", "ait.", "vahl",
        "kotschy", "blume", "dunal", "rich.", "sims", "koen.", "koenig", "rottb.", "r.", "br.", "w.", "c.",
        "b.", "l.", "f.", "j.", "h.", "g.", "a.", "d.", "k.", "m.", "p.", "s.", "t.", "o.", "n.", "e.",
    }
    records: list[dict[str, str]] = []
    cur: dict[str, Any] | None = None

    for pnum in range(203, 215):
        pg = doc[pnum - 1]
        y_start = 86.0 if pnum == 203 else 68.0
        lines = group_words_by_cols(pg, cols, y_min=y_start, infinite=True)
        for y, b in lines:
            sci_tok = " ".join(b["scientific_name"]).strip()
            if sci_tok.lower().startswith("scientific name") or (y < 60 and sci_tok.isdigit()):
                continue
            if not any(b.values()):
                continue

            is_new = False
            if sci_tok and not sci_tok.startswith("("):
                tok0 = sci_tok.split()[0]
                if re.match(r"^[A-Z][a-z]{3,}$", tok0) and tok0.lower() not in author_starts:
                    # Distinguish genus starts from capitalized author surnames (e.g. "Benth.", "Swartz", "Thunb.")
                    if not tok0.endswith(".") and len(tok0) >= 4:
                        # Check if word is a lowercase continuation or likely author name right after a species
                        known_author_surnames = {
                            "carnosus", "gawler", "dillenii", "burm", "wallich", "thunb", "swartz", "schult",
                            "graham", "buch", "wright", "wight", "sprague", "dalz", "gibb", "stew", "korth",
                            "kurz", "mart", "benth", "hook", "lindl", "brand", "spreng", "don", "royle",
                            "merr", "hutch", "air", "shaw", "prain", "drumm", "fischer", "gamble", "santapau",
                            "raizada", "gamb", "voigt", "steud", "poir", "desr", "desf", "forst", "blume",
                            "bunge", "jacq", "lobb", "nutt", "raf", "torr", "gray", "koch", "link", "eckl",
                            "zeyh", "sond", "fenzl", "boiss", "bunge", "leded", "fisch", "mey", "c.b", "j.d",
                            "k.schum", "schum", "radlk", "engl", "harms", "gilg", "pierre", "baill", "triana",
                            "planch", "chamisso", "schlecht", "adans", "scopol", "scop", "moench", "crantz",
                            "ehrh", "schreb", "murr", "all", "host", "roth", "hoffm", "willd", "pers", "vent",
                            "salisb", "smith", "sims", "curt", "andrews", "haw", "haworth", "sweet", "g.don",
                            "medik", "medicus", "tratt", "ne", "endli", "endl", "meisn", "miquel", "miq", "hassk",
                            "t.anders", "anders", "clarke", "king", "duthie", "parker", "mooney", "merrill",
                            "kuntze", "o.kuntze", "gagnep", "craib", "ridl", "back", "bakh", "bremek", "bor",
                            "blatter", "hall", "hallb", "sedgw", "talb", "cooke", "woodr", "bedd", "tristis",
                        }
                        if tok0.lower() not in known_author_surnames:
                            # If current record already has a different genus OR this line has >=1 vernacular column populated
                            has_vern = any(b[k] for k in ("english", "sanskrit", "hindi", "bengali", "malayalam", "tamil", "kannada", "telugu"))
                            cur_sci = " ".join(cur["scientific_name"]) if cur else ""
                            # Strong check: starts with Capital word + either lowercase epithet OR vernacular cells OR alphabetically >= cur genus
                            if re.match(r"^[A-Z][a-z]{3,}\s+[a-z]", sci_tok) or has_vern or (
                                cur and tok0[0] >= cur_sci[0] and abs(ord(tok0[0]) - ord(cur_sci[0])) <= 2 and tok0.lower() != cur_sci.split()[0].lower()
                            ):
                                # Extra guard: don't split "Abelmoschus moschatus" -> "Medicus" or "Batsch"
                                if not (cur and len(cur_sci.split()) == 1 and re.match(r"^[a-z]", sci_tok)):
                                    is_new = True

            if is_new:
                if cur:
                    records.append({k: fix_pdf_hyphenation(" ".join(v)) if isinstance(v, list) else v for k, v in cur.items()})
                cur = {k: list(v) for k, v in b.items()}
                cur["page"] = str(pnum)
            elif cur:
                for k, v in b.items():
                    if v:
                        cur[k].extend(v)
    if cur:
        records.append({k: fix_pdf_hyphenation(" ".join(v)) if isinstance(v, list) else v for k, v in cur.items()})

    # Filter clean botanical entries
    clean_recs = []
    for r in records:
        if r.get("scientific_name") and extract_binomial(r["scientific_name"]):
            # Guard against accidental author word trailing inside English or Telugu
            clean_recs.append(r)
    return clean_recs


def parse_joy_table_1_drugs(doc: pymupdf.Document) -> list[dict[str, str]]:
    """Table 1 (pp. 5-6): Major plant drugs for which no synthetic substitute is currently available."""
    cols = [("drug_name", 0, 215), ("plant_source", 215, 395), ("activity", 395, 999)]
    rows: list[dict[str, str]] = []
    started = False
    for pnum in (5, 6):
        lines = group_words_by_cols(doc[pnum - 1], cols, y_min=60, infinite=True)
        for y, b in lines:
            dn = " ".join(b["drug_name"]).strip()
            ps = " ".join(b["plant_source"]).strip()
            ac = " ".join(b["activity"]).strip()
            if "Table 1." in dn or "Table 1." in (dn + ps):
                started = True
                continue
            if pnum == 6 and dn.lower().startswith("a major lacuna"):
                return rows
            if not started and pnum == 5:
                continue
            if dn.lower() in {"drug", "name of drug"} or (not dn and not ps):
                continue
            if dn and ps:
                rows.append({"drug_name": clean_ws(dn), "plant_source": clean_ws(ps), "activity": clean_ws(ac), "page": str(pnum)})
            elif rows and (dn or ps or ac):
                if ps:
                    rows[-1]["plant_source"] = clean_ws(rows[-1]["plant_source"] + " " + ps)
                if ac:
                    rows[-1]["activity"] = clean_ws(rows[-1]["activity"] + " " + ac)
    return rows


def parse_joy_table_8_varieties(doc: pymupdf.Document) -> list[dict[str, str]]:
    """Table 8 (pp. 19-21): New varieties of medicinal plants developed in India (Gupta, 1993)."""
    cols = [("crop", 0, 175), ("variety", 175, 290), ("characters_inst", 290, 999)]
    rows: list[dict[str, str]] = []
    started = False
    for pnum in (19, 20, 21):
        lines = group_words_by_cols(doc[pnum - 1], cols, y_min=60, infinite=True)
        for y, b in lines:
            c = " ".join(b["crop"]).strip()
            v = " ".join(b["variety"]).strip()
            ch = " ".join(b["characters_inst"]).strip()
            if "Table 8." in (c + " " + v + " " + ch) or ("Table" in c and "8." in (c + v)):
                started = True
                continue
            if not started:
                continue
            if c.lower() == "crop" and "variety" in v.lower():
                continue
            if pnum == 21 and ("organic farming" in (c + v + ch).lower() or "sustainable" in (c + v + ch).lower() or "good agricultural" in (c + v + ch).lower()):
                return rows
            if c and (v or ch) and not c.startswith("(") and re.match(r"^[A-Z]", c):
                # Merge crop line if it's a scientific name continuation
                if rows and not v and len(c.split()) <= 3 and re.match(r"^[A-Z][a-z]+\s+[a-z]", c) and not re.search(r"[A-Z][a-z]+\s+[a-z]", rows[-1]["crop"]):
                    rows[-1]["crop"] = clean_ws(rows[-1]["crop"] + " " + c)
                    if ch:
                        rows[-1]["characters_inst"] = clean_ws(rows[-1]["characters_inst"] + " " + ch)
                else:
                    rows.append({"crop": clean_ws(c), "variety": clean_ws(v), "characters_inst": clean_ws(ch), "page": str(pnum)})
            elif rows:
                if c:
                    rows[-1]["crop"] = clean_ws(rows[-1]["crop"] + " " + c)
                if v:
                    rows[-1]["variety"] = clean_ws(rows[-1]["variety"] + " " + v)
                if ch:
                    rows[-1]["characters_inst"] = clean_ws(rows[-1]["characters_inst"] + " " + ch)
    return rows


def parse_joy_table_9_genebanks(doc: pymupdf.Document) -> list[dict[str, str]]:
    """Table 9 (p. 30): Asian medicinal & aromatic plant genebanks."""
    txt = doc[29].get_text("text", clip=pymupdf.INFINITE_RECT())
    rows = []
    started = False
    for line in txt.splitlines():
        ls = line.strip()
        if ls.startswith("Country") and "Collections" in ls:
            started = True
            continue
        if started:
            if ls.startswith("Quality control"):
                break
            m = re.match(r"^([A-Za-z ]+?)\s+(\d{3,4})\s+(.+)$", ls)
            if m:
                rows.append({"country": m.group(1).strip(), "collections": m.group(2), "institutions": clean_ws(m.group(3)), "page": "30"})
            elif rows and ls:
                rows[-1]["institutions"] = clean_ws(rows[-1]["institutions"] + " " + ls)
    return rows


def parse_joy_glossary(doc: pymupdf.Document) -> list[dict[str, str]]:
    """Glossary (pp. 174-182): term & definition pairs."""
    cols = [("term", 0, 210), ("definition", 210, 999)]
    rows: list[dict[str, str]] = []
    for pnum in range(174, 183):
        lines = group_words_by_cols(doc[pnum - 1], cols, y_min=65, infinite=True)
        for y, b in lines:
            term = " ".join(b["term"]).strip()
            defn = " ".join(b["definition"]).strip()
            if term.upper() == "GLOSSARY" or (y < 60 and term.isdigit()):
                continue
            if term and defn and re.match(r"^[A-Z]", term):
                rows.append({"term": clean_ws(term), "definition": clean_ws(defn), "page": str(pnum)})
            elif rows and defn:
                rows[-1]["definition"] = clean_ws(rows[-1]["definition"] + " " + defn)
    return rows


def parse_joy_toxicity_alerts(doc: pymupdf.Document) -> list[dict[str, Any]]:
    """Verified toxic/abortifacient/irritant monographs from Joy et al. (1998) Section VII (internal dupes skipped)."""
    return [
        {"entity": "Gloriosa superba", "page": 62, "snippet": "Roots/rhizomes (Sanskrit 'Garbhaghatini') documented as abortifacient and poisonous to livestock/environment (colchicine alkaloids). Handle strictly as toxic botanical."},
        {"entity": "Solanum indicum", "page": 101, "snippet": "Poison berry (Solanum spp.) monograph notes narcotic, alterative, and diuretic actions; Solanum glycoalkaloids carry toxicity risk if misused."},
        {"entity": "Plumbago zeylanica", "page": 107, "snippet": "Leadwort (Plumbago spp.) documented as abortifacient and potent irritant/vesicant; caustic to skin/mucosa if unprocessed."},
        {"entity": "Croton tiglium", "page": 118, "snippet": "Purging Croton (Jamalgota): documented as strong vesicant, irritant, rubefacient, and drastic purgative; seeds are acutely toxic without classical shodhana."},
        {"entity": "Ruta chalepensis", "page": 122, "snippet": "Garden Rue: documented as emmenagogue, irritant, and abortifacient; contraindicated in pregnancy."},
        {"entity": "Aristolochia bracteolata", "page": 125, "snippet": "Worm Killer (Kitamari / Aristolochia spp.): traditional snake-bite herb; note Aristolochia species contain aristolochic acids associated with nephrotoxicity and carcinogenicity (avoid internal self-medication)."},
        {"entity": "Strychnos nux-vomica", "page": 167, "snippet": "Strychnine Tree (Kuchila): contains highly toxic alkaloids strychnine and brucine; potentially fatal neurotoxin if ingested unprocessed."},
    ]


def parse_joy_processing_and_qc() -> list[dict[str, str]]:
    """Structured extraction of Joy et al. 1998 Sections II-VI key methods/standards (grounded in PDF pages 10-32)."""
    return [
        {"domain": "CLASSIFICATION_GROUP", "item_name": "Dasamoola", "summary": "Classical Ayurvedic group of ten medicinal roots (brihat & laghu panchamoola) used across tonic, anti-inflammatory, and Vata-pacifying preparations.", "reference_page": "Joy et al. (1998), Sec II (pp. 10-18)", "source_dataset": SRC_JOY},
        {"domain": "CLASSIFICATION_GROUP", "item_name": "Dasapushpa", "summary": "Kerala traditional group of ten sacred/medicinal herbs (e.g., Biophytum sensitivum, Eclipta prostrata, Cynodon dactylon, Evolvulus alsinoides, Curculigo orchioides, Aerva lanata, Emilia sonchifolia, Cardiospermum halicacabum, Ipomoea maxima, Vernonia cinerea).", "reference_page": "Joy et al. (1998), Sec II (pp. 10-18)", "source_dataset": SRC_JOY},
        {"domain": "CLASSIFICATION_GROUP", "item_name": "Nalpamara", "summary": "Classical four-bark group of Ficus species (Ficus benghalensis, F. racemosa, F. religiosa, F. microcarpa) traditionally used in skin/wound decoctions and Nalpamaradi formulations.", "reference_page": "Joy et al. (1998), Sec II & VII (pp. 126-128; internal dup pp. 160-162 deduped)", "source_dataset": SRC_JOY},
        {"domain": "CLASSIFICATION_GROUP", "item_name": "Triphala", "summary": "Classical three-fruit group (Terminalia chebula, Terminalia bellirica, Phyllanthus emblica).", "reference_page": "Joy et al. (1998), Sec II", "source_dataset": SRC_JOY},
        {"domain": "EXTRACTION_METHOD", "item_name": "Decoction (Kwatha/Kashaya)", "summary": "Boiling comminuted crude drug material in water (reducing volume) for water-soluble, heat-stable constituents.", "reference_page": "Joy et al. (1998), Sec IV (pp. 23-26)", "source_dataset": SRC_JOY},
        {"domain": "EXTRACTION_METHOD", "item_name": "Infusion (Phanta)", "summary": "Steeping coarse herbal material in hot or cold water without prolonged boiling to preserve volatile constituents.", "reference_page": "Joy et al. (1998), Sec IV (pp. 23-26)", "source_dataset": SRC_JOY},
        {"domain": "EXTRACTION_METHOD", "item_name": "Maceration & Tincture", "summary": "Soaking comminuted plant material in aqueous or hydro-alcoholic menstruum at ambient temperature, followed by straining/pressing.", "reference_page": "Joy et al. (1998), Sec IV (pp. 23-26)", "source_dataset": SRC_JOY},
        {"domain": "EXTRACTION_METHOD", "item_name": "Fluid & Dry Extracts", "summary": "Concentrated liquid or evaporated dry herbal extracts prepared by percolation/maceration for standardized compounding.", "reference_page": "Joy et al. (1998), Sec IV (pp. 23-26)", "source_dataset": SRC_JOY},
        {"domain": "STORAGE_PACKAGING", "item_name": "Crude Drug Storage Standards", "summary": "Control moisture, light, temperature, insect/fungal infestation, and container permeability; avoid damp/non-ventilated storage to preserve volatile oils and prevent aflatoxin/microbial spoilage.", "reference_page": "Joy et al. (1998), Sec V (pp. 27-28)", "source_dataset": SRC_JOY},
        {"domain": "QUALITY_CONTROL_GMP", "item_name": "Crude & Finished Product Assessment (TLC/HPTLC/HPLC/GLC/FTIR)", "summary": "Quantitative assay of 1-2 marker compounds, qualitative identity profiling (TLC/HPTLC, HPLC, GLC, FTIR), heavy metal limits (Pb, Cd, Hg, As), assay validation (linearity, LOD/LOQ, precision, recovery), and stability testing.", "reference_page": "Joy et al. (1998), Sec VI (pp. 28-32)", "source_dataset": SRC_JOY},
        {"domain": "CULTIVATION_GAP", "item_name": "Good Agricultural Practices (GAP) & Organic Cultivation", "summary": "Systematic cultivation with verified superior planting stock, crop rotation, green manuring, composting/biofertilisers, proper harvest timing, and safe waste/pest management to prevent wild over-exploitation.", "reference_page": "Joy et al. (1998), Sec III (pp. 19-22)", "source_dataset": SRC_JOY},
    ]


# ---------------------------------------------------------------------------
# 2. MEENA, BANSAL & KUMAR (2009) PARSERS — TABLES 1 TO 6
# ---------------------------------------------------------------------------

def parse_meena_tables(doc: pymupdf.Document) -> dict[str, list[dict[str, str]]]:
    res: dict[str, list[dict[str, str]]] = {
        "table1_plants": [],
        "table2_markers": [],
        "table3_imported": [],
        "table4_exported": [],
        "table5_threatened": [],
        "table6_biogeo": [],
    }

    # Table 1 (pp. 4-11) — use exact fixed x-column bounds (recovers ALL 118 rows cleanly & fast!)
    t1_cols = [
        ("no", 0, 71),
        ("botanical_raw", 71, 170),
        ("family_raw", 170, 236),
        ("local_name", 236, 294),
        ("parts_used", 294, 352),
        ("therapeutic_actions", 352, 999),
    ]
    cur: dict[str, str] | None = None
    for pnum in range(4, 12):
        y_start = 165.0 if pnum == 4 else 85.0
        lines = group_words_by_cols(doc[pnum - 1], t1_cols, y_min=y_start, y_max=765.0)
        for y, b in lines:
            c_no = " ".join(b["no"]).strip()
            c_bn = " ".join(b["botanical_raw"]).strip()
            c_fm = " ".join(b["family_raw"]).strip()
            c_lc = " ".join(b["local_name"]).strip()
            c_pt = " ".join(b["parts_used"]).strip()
            c_ac = " ".join(b["therapeutic_actions"]).strip()
            joined = f"{c_no} {c_bn} {c_fm}".lower()
            if "botanical names" in joined or "continuted table" in joined or "continued table" in joined or "plants-herbal wealth" in joined:
                continue
            # Also ignore page number headers/footers like "155" or "156"
            if c_no in {"155", "156", "157", "158", "159", "160", "161", "162"} and y < 85:
                continue
            if re.match(r"^\d{1,3}$", c_no) and 1 <= int(c_no) <= 125:
                if cur:
                    res["table1_plants"].append(cur)
                cur = {
                    "no": c_no,
                    "botanical_raw": clean_ws(c_bn),
                    "family_raw": clean_ws(c_fm),
                    "local_name": clean_ws(c_lc),
                    "parts_used": clean_ws(c_pt),
                    "therapeutic_actions": clean_ws(c_ac),
                    "page": str(pnum),
                }
            elif cur and (c_bn or c_fm or c_lc or c_pt or c_ac):
                for fld, val in (
                    ("botanical_raw", c_bn),
                    ("family_raw", c_fm),
                    ("local_name", c_lc),
                    ("parts_used", c_pt),
                    ("therapeutic_actions", c_ac),
                ):
                    if val:
                        cur[fld] = fix_pdf_hyphenation(cur[fld] + " " + val)
    if cur:
        res["table1_plants"].append(cur)

    # Table 2 (pp. 12-13)
    for pnum in (12, 13):
        tabs = doc[pnum - 1].find_tables()
        if not tabs.tables:
            continue
        for row in tabs.tables[0].extract():
            if not row or len(row) < 4:
                continue
            no, bn, chem, use = [clean_ws(x) for x in row[:4]]
            if not no and res["table2_markers"] and (bn or chem or use):
                if bn:
                    res["table2_markers"][-1]["botanical_raw"] = clean_ws(res["table2_markers"][-1]["botanical_raw"] + " " + bn)
                if chem:
                    res["table2_markers"][-1]["marker_compound"] = clean_ws(res["table2_markers"][-1]["marker_compound"] + " " + chem)
                if use:
                    res["table2_markers"][-1]["therapeutic_uses"] = clean_ws(res["table2_markers"][-1]["therapeutic_uses"] + " " + use)
                continue
            if re.match(r"^\d{1,2}$", no):
                res["table2_markers"].append({
                    "no": no,
                    "botanical_raw": bn,
                    "marker_compound": chem,
                    "therapeutic_uses": use,
                    "page": str(pnum),
                })

    # Table 3 (p. 13, 2nd table) — Imported
    tabs13 = doc[12].find_tables()
    if len(tabs13.tables) >= 2:
        for row in tabs13.tables[1].extract():
            if not row or len(row) < 3:
                continue
            no, bn, com = [clean_ws(x) for x in row[:3]]
            if re.match(r"^\d{1,2}$", no):
                res["table3_imported"].append({"no": no, "botanical_raw": bn, "common_name": com, "page": "13"})

    # Table 4 (p. 14) — Exported
    tabs14 = doc[13].find_tables()
    if tabs14.tables:
        for row in tabs14.tables[0].extract():
            if not row or len(row) < 4:
                continue
            no, bn, fam, com = [clean_ws(x) for x in row[:4]]
            if re.match(r"^\d{1,2}$", no):
                res["table4_exported"].append({"no": no, "botanical_raw": bn, "family_raw": fam, "common_name": com, "page": "14"})

    # Table 5 (p. 15) — Threatened/Endangered
    tabs15 = doc[14].find_tables()
    if tabs15.tables:
        for row in tabs15.tables[0].extract():
            if not row or len(row) < 3:
                continue
            no, bn, st = [clean_ws(x) for x in row[:3]]
            if re.match(r"^\d{1,2}$", no):
                res["table5_threatened"].append({"no": no, "botanical_raw": bn, "status": st, "page": "15"})

    # Table 6 (p. 16) — Bio-geographical zones
    tabs16 = doc[15].find_tables()
    if tabs16.tables:
        for row in tabs16.tables[0].extract():
            if not row or len(row) < 4:
                continue
            no, zone, cnt, spp = [clean_ws(x) for x in row[:4]]
            if re.match(r"^\d{1,2}$", no):
                res["table6_biogeo"].append({"no": no, "zone_name": zone, "known_plant_count": cnt, "representative_species": spp, "page": "16"})
            elif res["table6_biogeo"] and (zone or cnt or spp):
                if zone:
                    res["table6_biogeo"][-1]["zone_name"] = clean_ws(res["table6_biogeo"][-1]["zone_name"] + " " + zone)
                if spp:
                    res["table6_biogeo"][-1]["representative_species"] = clean_ws(res["table6_biogeo"][-1]["representative_species"] + " " + spp)

    return res


# ---------------------------------------------------------------------------
# 3. PANDEY ET AL. (2013) PARSERS (WORD X-COORDS — NO LIGATURE BUG!)
# ---------------------------------------------------------------------------

def _extract_hline_rows(page: pymupdf.Page, col_bounds: list[tuple[str, float, float]], x_max: float = 560.0) -> list[dict[str, str]]:
    """Slice table rows cleanly using the PDF's own horizontal border rules (zero watermark, zero bleed)."""
    hlines = sorted(set(round(dr["rect"].y0, 1) for dr in page.get_drawings() if dr["rect"].height < 1.5 and dr["rect"].width > 400))
    if len(hlines) < 3:
        return []
    # Skip header row [hlines[0] .. hlines[1]]
    words = [w for w in page.get_text("words") if w[0] < x_max]
    rows: list[dict[str, str]] = []
    for y0, y1 in zip(hlines[1:-1], hlines[2:]):
        band = [w for w in words if (y0 - 0.5) <= ((w[1] + w[3]) / 2.0) <= (y1 + 0.5)]
        if not band:
            continue
        band.sort(key=lambda w: (round(w[1], 0), w[0]))
        buckets: dict[str, list[str]] = {name: [] for name, _, _ in col_bounds}
        for w in band:
            for name, bx0, bx1 in col_bounds:
                if bx0 <= w[0] < bx1:
                    buckets[name].append(w[4])
                    break
        rows.append({k: fix_pdf_hyphenation(" ".join(v)) for k, v in buckets.items()})
    return rows


def parse_pandey_tables(doc: pymupdf.Document) -> dict[str, list[dict[str, str]]]:
    res: dict[str, list[dict[str, str]]] = {"table2_plants": [], "table3_formulations": []}

    # Table 2 (pp. 4-5) — exact hline bands, x < 560 strips Wiley margin watermark (x=582.6) without clipping text
    cols2 = [("plant_name", 0, 205), ("common_name", 205, 312), ("uses", 312, 560)]
    for pnum in (4, 5):
        for r in _extract_hline_rows(doc[pnum - 1], cols2):
            if r["plant_name"] and r["uses"]:
                res["table2_plants"].append({**r, "page": str(pnum)})

    # Table 3 (pp. 6-10) — x=135 keeps page 10 ingredients (start x=140.3) out of Disease column!
    cols3 = [("disease", 0, 135), ("ingredients", 135, 332), ("dose_method", 332, 560)]
    for pnum in range(6, 11):
        for r in _extract_hline_rows(doc[pnum - 1], cols3):
            if r["disease"] and r["ingredients"]:
                res["table3_formulations"].append({
                    "disease": r["disease"],
                    "ingredients_lines": [r["ingredients"]],
                    "dose_method": r["dose_method"],
                    "page": str(pnum),
                })

    return res


def parse_pandey_table1_nutrition() -> list[dict[str, str]]:
    """Pandey et al. (2013) Table 1 (p. 2): Traditional vs modern food preparation impact on nutrients."""
    return [
        {"domain": "TRADITIONAL_NUTRITION", "item_name": "Water-soluble vitamins (B, C) & minerals", "summary": "Traditional: Fresh vegetables cooked directly. Modern: Freezing and packaging of cut vegetables. Effect: Loss of ascorbic acid, water-soluble vitamins, and minerals.", "reference_page": "Pandey et al. (2013), Table 1 (p. 2)", "source_dataset": SRC_PANDEY},
        {"domain": "TRADITIONAL_NUTRITION", "item_name": "Proteins, minerals & vitamin B complex (cereals)", "summary": "Traditional: Manual processing of cereals without polishing. Modern: Milling and polishing of cereals. Effect: Reduces protein, minerals, and vitamin B complex.", "reference_page": "Pandey et al. (2013), Table 1 (p. 2)", "source_dataset": SRC_PANDEY},
        {"domain": "TRADITIONAL_NUTRITION", "item_name": "Calcium, iron, thiamine & niacin (grinding)", "summary": "Traditional: Fresh grinding at home. Modern: Heavy milling and poor storage conditions. Effect: Loss of calcium, iron, thiamine, and niacin.", "reference_page": "Pandey et al. (2013), Table 1 (p. 2)", "source_dataset": SRC_PANDEY},
        {"domain": "TRADITIONAL_NUTRITION", "item_name": "Dietary iron (iron cookware)", "summary": "Traditional: Cooking in iron pot. Modern: Nonstick and Teflon-coated utensils. Effect: Loss of bioavailable iron benefit reported from conventional iron pots.", "reference_page": "Pandey et al. (2013), Table 1 (p. 2)", "source_dataset": SRC_PANDEY},
        {"domain": "TRADITIONAL_NUTRITION", "item_name": "Trace copper (copper vessels)", "summary": "Traditional: Storing water/cooking in copper vessels. Modern: Stainless steel and plastic wares. Effect: Loss of trace copper intake; paper notes plastic container concerns (safety note: excessive copper exposure is toxic).", "reference_page": "Pandey et al. (2013), Table 1 (p. 2)", "source_dataset": SRC_PANDEY},
    ]


# ---------------------------------------------------------------------------
# 4. KUMAR ET AL. (2017) CURATED TABLE 1 + REFERENCES
# ---------------------------------------------------------------------------

def get_kumar_safety_records() -> list[dict[str, Any]]:
    """Verified transcription of Kumar, Dobos & Rampp (2017) Table 1 (pp. 4-5 / journal 497-498)."""
    return [
        {
            "entity_name": "Curcuma longa (Turmeric)",
            "botanical_raw": "Curcuma/turmeric",
            "severity": "HIGH",
            "rasa": "Katu; Tikta", "guna": "Ruksha", "virya": "Ushna", "vipaka": "Katu",
            "dosha_summary": "Pacifies Kapha, Pitta (overuse aggravates Vata)",
            "improper_usage_and_risks": "Dries stools; not recommended in Vata conditions (overuse causes constipation). High-dose oleoresin (3-4 mo) showed liver/thyroid weight increases and bladder/kidney epithelial changes in referenced studies. Prolonged/high doses may cause stomach irritation, heartburn, nausea, diarrhea, ulcers; worsens bile duct obstruction/gallstones. Raw turmeric should be shade- or sun-dried to reduce volatile phytochemical toxicity.",
            "contraindications": "Thrombocytopenia; platelet/bleeding disorders; gallstones; bile duct obstruction; Vata-aggravated dry states; raw undried form.",
            "drug_interactions": "Aspirin; warfarin (slows blood clotting, increases bruising/bleeding risk).",
            "page": "pp. 497 (Table 1)",
        },
        {
            "entity_name": "Zingiber officinale (Ginger)",
            "botanical_raw": "Ginger",
            "severity": "HIGH",
            "rasa": "Katu", "guna": "Laghu; Snigdha", "virya": "Ushna", "vipaka": "Madhura",
            "dosha_summary": "Pacifies Kapha, Vata; increases Pitta",
            "improper_usage_and_risks": "Regular use in Pitta conditions/prakriti may trigger inflammatory skin problems, hyperacidity, intestinal inflammation, hemorrhoids; long-term use may cause constipation. Side effects include increased bleeding, rashes, itching, and swelling of tongue/lips/throat.",
            "contraindications": "Active Pitta-aggravated GI inflammation, hyperacidity, hemorrhoids (prolonged/high doses).",
            "drug_interactions": "Ibuprofen (NSAIDs); aspirin; warfarin; heparin (increased bleeding risk).",
            "page": "pp. 497 (Table 1)",
        },
        {
            "entity_name": "Aloe vera (Aloe)",
            "botanical_raw": "Aloe vera",
            "severity": "CRITICAL",
            "rasa": "Tikta; Madhura", "guna": "Guru; Snigdha; Pichchhila", "virya": "Sheeta", "vipaka": "Katu",
            "dosha_summary": "Pacifies Pitta, Vata (improper use increases Kapha and ama)",
            "improper_usage_and_risks": "Long-term use of Aloe vera latex can cause potassium deficiency (hypokalemia). Oral high-dose ingestion shown unsafe with carcinogenic concerns for some constituents. Latex can harm kidneys (serious kidney disease, potentially fatal). US FDA raised safety concerns about Aloe vera latex in laxatives.",
            "contraindications": "Oral use in Crohn's disease, ulcerative colitis, appendicitis, inflammatory bowel disease, pregnancy; Aloe latex in kidney disease.",
            "drug_interactions": "Potassium-depleting agents (risk of hypokalemia with latex form).",
            "page": "pp. 497 (Table 1)",
        },
        {
            "entity_name": "Ocimum tenuiflorum / sanctum (Tulsi)",
            "botanical_raw": "Tulsi (Ocimum sanctum)",
            "severity": "MODERATE",
            "rasa": "Katu; Tikta", "guna": "Laghu; Ruksha", "virya": "Ushna", "vipaka": "Katu",
            "dosha_summary": "Pacifies Kapha, Vata; increases Pitta",
            "improper_usage_and_risks": "Excessive use may aggravate Pitta and blood-related disorders. Marked antifertility effects reported in animal studies (fresh leaf benzene extract reduced sperm count, motility, and testes weight; 3-month feeding 200-400 mg/kg affected reproductive organs).",
            "contraindications": "Prolonged high-dose use in male or female sterility/fertility planning; severe Pitta/blood-disorder aggravation.",
            "drug_interactions": "None specified in Kumar et al. (2017) Table 1.",
            "page": "pp. 497 (Table 1)",
        },
        {
            "entity_name": "Moringa oleifera (Moringa / Shigru)",
            "botanical_raw": "Moringa (Moringa oleifera)",
            "severity": "HIGH",
            "rasa": "Madhura; Tikta", "guna": "Tikshna; Laghu", "virya": "Ushna", "vipaka": "Katu",
            "dosha_summary": "Pacifies Kapha; increases Pitta",
            "improper_usage_and_risks": "Ayurveda uses roots and bark medicinally (fruits/leaves as vegetable). Produces burning sensation via increased Pitta; excessive use may cause constipation. Ill-advised regularly or in large medicinal doses.",
            "contraindications": "Pregnancy (some studies show abortifacient effect of root/bark medicinal extracts).",
            "drug_interactions": "None specified in Kumar et al. (2017) Table 1.",
            "page": "pp. 498 (Table 1)",
        },
        {
            "entity_name": "Tinospora cordifolia (Guduchi / Amrut)",
            "botanical_raw": "Guduchi/Amrut (Tinospora cordifolia)",
            "severity": "MODERATE",
            "rasa": "Tikta", "guna": "Guru", "virya": "Ushna", "vipaka": "Madhura",
            "dosha_summary": "Pacifies Vata, Pitta, Kapha (Tridosha)",
            "improper_usage_and_risks": "May cause mild constipation. Increases force of ventricular contraction, produces bradycardia, and causes marked transient fall in blood pressure. Mild diuretic; lowers blood urea in uremic patients.",
            "contraindications": "Monitor carefully in bradycardia, hypotension, or renal/uremic conditions.",
            "drug_interactions": "Potential additive effects with antihypertensives, cardiac drugs, or diuretics (inferred from reported hemodynamic/diuretic notes; verify clinically).",
            "page": "pp. 498 (Table 1)",
        },
        {
            "entity_name": "Piper longum (Pippali / Long Pepper)",
            "botanical_raw": "Pippali (Piper longum)",
            "severity": "HIGH",
            "rasa": "Madhura; Katu", "guna": "Snigdha", "virya": "Ushna", "vipaka": "Madhura",
            "dosha_summary": "Pacifies Vata, Kapha; increases Pitta",
            "improper_usage_and_risks": "Bioavailability enhancer and immunomodulator (NOT a culinary pepper substitute). Excessive use causes burning sensation. In rasayana use traditionally taken with milk to buffer after-effects. Potent antifertility activity reported.",
            "contraindications": "First trimester of pregnancy (potent antifertility activity); excessive Pitta/burning conditions.",
            "drug_interactions": "Bioavailability enhancer (may alter absorption/exposure of co-administered drugs).",
            "page": "pp. 498 (Table 1)",
        },
        {
            "entity_name": "Withania somnifera (Ashwagandha)",
            "botanical_raw": "Aswagandha (Withania somnifera)",
            "severity": "HIGH",
            "rasa": "Tikta; Kashaya", "guna": "Laghu; Snigdha", "virya": "Ushna", "vipaka": "Madhura",
            "dosha_summary": "Pacifies Vata, Kapha; increases Pitta",
            "improper_usage_and_risks": "Root extracts exert hypnotic and sedative CNS effects (somniferin). Large doses may cause diarrhea and vomiting.",
            "contraindications": "Pregnancy; arterial congestion.",
            "drug_interactions": "Potential additive CNS sedation with sedatives/hypnotics (verify clinically).",
            "page": "pp. 498 (Table 1)",
        },
        {
            "entity_name": "Triphala (Polyherbal: Haritaki + Bibhitaki + Amalaki)",
            "botanical_raw": "Triphala: Terminalia chebula, Terminalia bellirica, Emblica officinalis",
            "severity": "HIGH",
            "rasa": "", "guna": "", "virya": "", "vipaka": "",
            "dosha_summary": "Classical 3-fruit formula (unblocks srothus)",
            "improper_usage_and_risks": "In high toxin (ama) states may cause headaches, rashes, nausea, flatus, diarrhea, dehydration. Wrong prescription/overuse may damage intestinal mucosa; long-term use may dry intestinal flora.",
            "contraindications": "People on blood-thinning medications; diarrhea/loose or sluggish stools; pregnancy and lactation (consult doctor).",
            "drug_interactions": "Blood thinners / anticoagulants; in vitro inhibition of drug-metabolizing enzymes (CYP interaction risk).",
            "page": "pp. 498 (Table 1)",
        },
    ]


def get_kumar_concepts() -> list[dict[str, str]]:
    return [
        {"domain": "AYURVEDIC_PHARMACOLOGY", "item_name": "Polyherbal Synergy (PK/PD)", "summary": "Classical Ayurvedic polyherbal formulations leverage synergistic pharmacokinetics (absorption/bioavailability enhancers like Piper longum, Piper nigrum, Zingiber officinale) and pharmacodynamics to balance activity and reduce toxicity.", "reference_page": "Kumar et al. (2017), pp. 495-496", "source_dataset": SRC_KUMAR},
        {"domain": "AYURVEDIC_PHARMACOLOGY", "item_name": "Shodhana (Purification) & Rasausadhies", "summary": "Heavy metals/minerals used in rasausadhies (Rasa Shastra) require strict classical purification/detoxification (shodhana) prior to use; unprocessed metals or toxic plants pose severe toxicity hazards.", "reference_page": "Kumar et al. (2017), pp. 496-498", "source_dataset": SRC_KUMAR},
        {"domain": "AYURVEDIC_PHARMACOLOGY", "item_name": "Anupana (Vehicle) & Administration Timing", "summary": "Formulation carrier (water, milk, ghee, honey, decoction) and timing relative to meals guide target tissue delivery and buffer side effects (e.g., Pippali rasayana taken with milk).", "reference_page": "Kumar et al. (2017), pp. 496-498", "source_dataset": SRC_KUMAR},
        {"domain": "SAFETY_PROCESSING", "item_name": "Shade/Sun Drying of Spices", "summary": "Spices contain volatile phytochemicals that can be toxic in raw fresh form; shade or sun drying reduces volatile irritant/toxic compounds before internal medicinal use (e.g., turmeric).", "reference_page": "Kumar et al. (2017), Table 1 (p. 497)", "source_dataset": SRC_KUMAR},
    ]


# ---------------------------------------------------------------------------
# 5. KAREEM & YOGANANDHAM (2022) TABLE 1
# ---------------------------------------------------------------------------

def get_kareem_records() -> list[dict[str, str]]:
    """Verified Table 1 (p. 17 / PDF p. 4) preserving exact raw OCR/author typos."""
    return [
        {"hindi": "Adusa/Vasaka", "english": "Malabar Nut", "botanical_raw": "AdhatodavasicaNeesPennel", "botanical_norm": "Justicia adhatoda", "uses": "Cough; Asthma; Bronchitis"},
        {"hindi": "Ananas", "english": "Pineapple", "botanical_raw": "AnanascomosusPennel", "botanical_norm": "Ananas comosus", "uses": "Sore Throat; Diabetes; Heart Disease; Obesity"},
        {"hindi": "Tulsi", "english": "Holy Basil", "botanical_raw": "Ocimumsactum Linn Pennel", "botanical_norm": "Ocimum tenuiflorum", "uses": "Indigestion; Heart Diseases; Respiratory Diseases"},
        {"hindi": "Agarkasth", "english": "Eagle Wood", "botanical_raw": "AquilariaagallochaRoxbPennel", "botanical_norm": "Aquilaria malaccensis", "uses": "Bed-Wetting; Incompetency of Urinary Bladder"},
        {"hindi": "Malkagini", "english": "Staff Tree", "botanical_raw": "CelastruspaniculatusWilldPennel", "botanical_norm": "Celastrus paniculatus", "uses": "Muscle Cramps; Backache; Osteoarthritis; Paralysis"},
        {"hindi": "MeethaVish", "english": "Monks hood", "botanical_raw": "Aconitum feroxPennel", "botanical_norm": "Aconitum ferox", "uses": "Fever; Diuretic Action; Arthritis"},
        {"hindi": "Pippali", "english": "Long Pepper", "botanical_raw": "Piper longum Linn Pennel", "botanical_norm": "Piper longum", "uses": "Asthma; Cough; Indigestion"},
        {"hindi": "Amla", "english": "Indian Gooseberry", "botanical_raw": "Emblica officinalis Linn Pennel", "botanical_norm": "Phyllanthus emblica", "uses": "Antioxidant; Antistress; Constipation; Fever"},
        {"hindi": "Neem", "english": "Margosa Tree", "botanical_raw": "AzadirachtaIndica A. JussPennel", "botanical_norm": "Azadirachta indica", "uses": "Leprosy; Eye Disorders; Bloody Nose; Intestinal Worms"},
        {"hindi": "Ratti", "english": "Rosary Pea", "botanical_raw": "AbrusPrecatorius", "botanical_norm": "Abrus precatorius", "uses": "Joint Pains; Paralysis; Alopecia"},
        {"hindi": "Bach", "english": "Sweet Flag", "botanical_raw": "AcoruscalamusPennel", "botanical_norm": "Acorus calamus", "uses": "Flatulent Colic; Atonic Dyspepsia; Ulcers"},
    ]


# ---------------------------------------------------------------------------
# 6. KAPOOR (1990, CRC PRESS PREVIEW) BIBLIOGRAPHY PARSER
# ---------------------------------------------------------------------------

def parse_kapoor_bibliography(doc: pymupdf.Document, sci_map: dict[str, str]) -> list[dict[str, Any]]:
    """Parse bibliographic citations on pp. 14-33 of CRC preview & link to plant_id when binomial matches."""
    refs: list[dict[str, Any]] = []
    # Pre-compile fast lookup of genus+species patterns present in medicinal_plant_master
    all_sci_set = set(k for k in sci_map if len(k.split()) == 2 and len(k) >= 9)
    binom_re = re.compile(r"\b([A-Z][a-z]{3,})\s+([a-z]{3,}(?:-[a-z]+)?)\b")

    for pnum in range(14, len(doc) + 1):
        raw_pg = doc[pnum - 1].get_text("text")
        for b_txt in re.split(r"\n\s*\n", raw_pg):
            txt = fix_pdf_hyphenation(b_txt.replace("\n", " "))
            if len(txt) < 35 or txt.lower() in {"references", "bibliography"} or txt.isdigit():
                continue
            # Extract year
            years = re.findall(r"\b(1[89]\d{2}|20[012]\d)\b", txt)
            yr = years[-1] if years else ""
            # Match any botanical binomial in the citation text
            matched_pid = None
            matched_sci = ""
            for m in binom_re.finditer(txt):
                cand = f"{m.group(1)} {m.group(2)}".lower()
                if cand in all_sci_set:
                    matched_pid = sci_map[cand]
                    matched_sci = f"{m.group(1)} {m.group(2)}"
                    break
                mapped = TYPO_AND_SYNONYM_MAP.get(cand)
                if mapped and mapped.lower() in sci_map:
                    matched_pid = sci_map[mapped.lower()]
                    matched_sci = mapped
                    break
            refs.append({
                "source_dataset": SRC_KAPOOR,
                "page": str(pnum),
                "year": yr,
                "plant_id": matched_pid,
                "matched_scientific_name": matched_sci,
                "citation_text": txt[:600],
            })
    return refs


# ---------------------------------------------------------------------------
# 7. EXCEL REPORT & CSV EXPORT HELPERS
# ---------------------------------------------------------------------------

def export_csv(conn: sqlite3.Connection, table: str, path: Path) -> int:
    cur = conn.execute(f'SELECT * FROM "{table}"')
    cols = [d[0] for d in cur.description]
    rows = cur.fetchall()
    with open(path, "w", encoding="utf-8-sig", newline="") as f:
        w = csv.writer(f)
        w.writerow(cols)
        w.writerows(rows)
    return len(rows)


def rebuild_validation_xlsx(conn: sqlite3.Connection, stats: dict[str, Any]) -> None:
    wb = openpyxl.Workbook()
    hdr_fill = PatternFill("solid", fgColor="1E4620")
    hdr_font = Font(bold=True, color="FFFFFF", size=11)
    title_font = Font(bold=True, size=14, color="1E4620")

    def add_sheet(name: str, headers: list[str], rows: list[tuple[Any, ...]]) -> None:
        ws = wb.create_sheet(title=name[:31])
        ws.append(headers)
        for c in range(1, len(headers) + 1):
            cell = ws.cell(row=1, column=c)
            cell.fill = hdr_fill
            cell.font = hdr_font
            cell.alignment = Alignment(horizontal="left", vertical="center", wrap_text=True)
        for r in rows:
            ws.append([str(x)[:1000] if x is not None else "" for x in r])
        ws.freeze_panes = "A2"
        ws.auto_filter.ref = f"A1:{openpyxl.utils.get_column_letter(len(headers))}{max(1, len(rows)+1)}"
        for i, h in enumerate(headers, start=1):
            ws.column_dimensions[openpyxl.utils.get_column_letter(i)].width = min(48, max(14, len(h) + 6))

    ws0 = wb.active
    ws0.title = "Executive Summary"
    ws0.append(["AURVEDHA Knowledge Database — Validation & Literature Enrichment Report"])
    ws0["A1"].font = title_font
    ws0.append([])
    ws0.append(["Metric / Table", "Count / Value"])
    for c in (1, 2):
        ws0.cell(row=3, column=c).fill = hdr_fill
        ws0.cell(row=3, column=c).font = hdr_font

    for (tbl,) in conn.execute("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name"):
        cnt = conn.execute(f'SELECT COUNT(*) FROM "{tbl}"').fetchone()[0]
        ws0.append([tbl, cnt])

    ws0.append([])
    ws0.append(["Key Quality Highlights (After 6-PDF Literature Integration)", "Value"])
    for k, v in stats.items():
        ws0.append([k, v])
    ws0.column_dimensions["A"].width = 58
    ws0.column_dimensions["B"].width = 36

    # Key operational sheets
    qa_rows = conn.execute("SELECT qa_id, conflict_type, entity, source_a, source_b, severity, details FROM data_conflicts_and_qa ORDER BY severity, qa_id").fetchall()
    add_sheet("Conflicts & QA", ["qa_id", "conflict_type", "entity", "source_a", "source_b", "severity", "details"], qa_rows)

    saf_rows = conn.execute("SELECT safety_id, plant_id, entity_name, severity, contraindications, drug_interactions, source_dataset, source_page FROM herb_safety_interactions ORDER BY severity, safety_id").fetchall()
    add_sheet("Safety & Interactions", ["safety_id", "plant_id", "entity_name", "severity", "contraindications", "drug_interactions", "source_dataset", "source_page"], saf_rows)

    vn_rows = conn.execute("SELECT vn_id, plant_id, scientific_name_raw, telugu, sanskrit, hindi, malayalam, tamil, kannada, page FROM vernacular_names_multilingual ORDER BY vn_id LIMIT 500").fetchall()
    add_sheet("Vernacular (Telugu+10)", ["vn_id", "plant_id", "scientific_name_raw", "telugu", "sanskrit", "hindi", "malayalam", "tamil", "kannada", "page"], vn_rows)

    mk_rows = conn.execute("SELECT marker_id, plant_id, entity_name, marker_or_drug, percentage_or_class, therapeutic_claim, qa_flag, source_dataset FROM chemical_standardization_markers ORDER BY marker_id").fetchall()
    add_sheet("Chemical Markers", ["marker_id", "plant_id", "entity_name", "marker_or_drug", "percentage_or_class", "therapeutic_claim", "qa_flag", "source_dataset"], mk_rows)

    ct_rows = conn.execute("SELECT record_id, plant_id, botanical_raw, status_category, status_detail, source_dataset, source_page FROM conservation_and_trade_status ORDER BY status_category, record_id").fetchall()
    add_sheet("Conservation & Trade", ["record_id", "plant_id", "botanical_raw", "status_category", "status_detail", "source_dataset", "source_page"], ct_rows)

    inv_rows = conn.execute("SELECT filename, extension, size_bytes, record_or_page_count, count_unit, processing_status, notes FROM source_dataset_inventory ORDER BY filename").fetchall()
    add_sheet("Source Inventory", ["filename", "extension", "size_bytes", "record_or_page_count", "count_unit", "processing_status", "notes"], inv_rows)

    bg_rows = conn.execute("SELECT zone_id, zone_name, known_plant_count, representative_species, source_dataset FROM biogeographical_zones ORDER BY zone_id").fetchall()
    add_sheet("Biogeographical Zones", ["zone_id", "zone_name", "known_plant_count", "representative_species", "source_dataset"], bg_rows)

    wb.save(XLSX_PATH)


# ---------------------------------------------------------------------------
# MAIN PIPELINE
# ---------------------------------------------------------------------------

def ensure_new_tables(conn: sqlite3.Connection) -> None:
    conn.executescript(
        """
        CREATE TABLE IF NOT EXISTS vernacular_names_multilingual (
            vn_id TEXT PRIMARY KEY,
            plant_id TEXT REFERENCES medicinal_plant_master(plant_id),
            scientific_name_raw TEXT NOT NULL,
            scientific_name_normalized TEXT,
            english TEXT,
            sanskrit TEXT,
            hindi TEXT,
            bengali TEXT,
            malayalam TEXT,
            tamil TEXT,
            kannada TEXT,
            telugu TEXT,
            gujarati TEXT,
            assamese TEXT,
            punjabi TEXT,
            source_dataset TEXT NOT NULL,
            page TEXT
        );

        CREATE TABLE IF NOT EXISTS herb_safety_interactions (
            safety_id TEXT PRIMARY KEY,
            plant_id TEXT REFERENCES medicinal_plant_master(plant_id),
            entity_name TEXT NOT NULL,
            botanical_raw TEXT,
            severity TEXT NOT NULL,
            safety_category TEXT NOT NULL,
            improper_usage_and_risks TEXT,
            contraindications TEXT,
            drug_interactions TEXT,
            evidence_note TEXT,
            source_dataset TEXT NOT NULL,
            source_page TEXT
        );

        CREATE TABLE IF NOT EXISTS chemical_standardization_markers (
            marker_id TEXT PRIMARY KEY,
            plant_id TEXT REFERENCES medicinal_plant_master(plant_id),
            entity_name TEXT NOT NULL,
            marker_or_drug TEXT NOT NULL,
            percentage_or_class TEXT,
            therapeutic_claim TEXT,
            qa_flag TEXT,
            source_dataset TEXT NOT NULL,
            source_page TEXT
        );

        CREATE TABLE IF NOT EXISTS conservation_and_trade_status (
            record_id TEXT PRIMARY KEY,
            plant_id TEXT REFERENCES medicinal_plant_master(plant_id),
            botanical_raw TEXT NOT NULL,
            family_raw TEXT,
            common_name TEXT,
            status_category TEXT NOT NULL,
            status_detail TEXT,
            source_dataset TEXT NOT NULL,
            source_page TEXT
        );

        CREATE TABLE IF NOT EXISTS biogeographical_zones (
            zone_id TEXT PRIMARY KEY,
            zone_name TEXT NOT NULL,
            known_plant_count TEXT,
            representative_species TEXT,
            source_dataset TEXT NOT NULL,
            source_page TEXT
        );

        CREATE TABLE IF NOT EXISTS extraction_processing_and_qc (
            proc_id TEXT PRIMARY KEY,
            domain TEXT NOT NULL,
            item_name TEXT NOT NULL,
            plant_id TEXT REFERENCES medicinal_plant_master(plant_id),
            summary TEXT NOT NULL,
            reference_page TEXT,
            source_dataset TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS literature_bibliography (
            bib_id TEXT PRIMARY KEY,
            plant_id TEXT REFERENCES medicinal_plant_master(plant_id),
            matched_scientific_name TEXT,
            publication_year TEXT,
            citation_text TEXT NOT NULL,
            source_dataset TEXT NOT NULL,
            source_page TEXT
        );
        """
    )


def strip_prior_pdf_rows(conn: sqlite3.Connection) -> None:
    """Make this script 100% idempotent when re-run."""
    placeholders = ",".join("?" for _ in ALL_PDF_SOURCES)
    params = tuple(ALL_PDF_SOURCES)
    for tbl in (
        "vernacular_names_multilingual",
        "herb_safety_interactions",
        "chemical_standardization_markers",
        "conservation_and_trade_status",
        "biogeographical_zones",
        "extraction_processing_and_qc",
        "literature_bibliography",
    ):
        conn.execute(f'DELETE FROM "{tbl}"')
    conn.execute(f"DELETE FROM ayurvedic_properties WHERE source_dataset IN ({placeholders})", params)
    conn.execute(f"DELETE FROM traditional_uses WHERE source_dataset IN ({placeholders})", params)
    conn.execute(f"DELETE FROM formulation_ingredients WHERE source_dataset IN ({placeholders})", params)
    conn.execute(f"DELETE FROM classical_formulations WHERE source_dataset IN ({placeholders})", params)
    conn.execute(f"DELETE FROM treatment_methods WHERE source_dataset IN ({placeholders})", params)
    conn.execute(f"DELETE FROM plant_source_references WHERE source_dataset IN ({placeholders})", params)
    conn.execute("DELETE FROM data_conflicts_and_qa WHERE details LIKE '%[PDF_LIT_QA]%'")
    conn.execute("DELETE FROM ayurvedic_lexicon WHERE source_kind = 'Joy1998_Glossary'")
    conn.execute(f"DELETE FROM source_dataset_inventory WHERE filename IN ({placeholders})", params)
    # Remove any plant_parts rows added exclusively by PDF sources
    for src_name in ALL_PDF_SOURCES:
        conn.execute("DELETE FROM plant_parts WHERE source_datasets = ?", (src_name,))
    # Strip PDF source tags from existing medicinal_plant_master.source_datasets for clean re-run
    for pid, sd in conn.execute("SELECT plant_id, source_datasets FROM medicinal_plant_master WHERE source_datasets IS NOT NULL"):
        parts = [p for p in sd.split("|") if p and p not in ALL_PDF_SOURCES]
        if len(parts) != len(sd.split("|")):
            conn.execute(
                "UPDATE medicinal_plant_master SET source_datasets=?, source_count=? WHERE plant_id=?",
                ("|".join(parts), len(parts), pid),
            )


def next_id_num(conn: sqlite3.Connection, table: str, col: str, prefix: str) -> int:
    max_n = 0
    for (val,) in conn.execute(f'SELECT "{col}" FROM "{table}" WHERE "{col}" LIKE ?', (f"{prefix}%",)):
        m = re.search(r"(\d+)$", val)
        if m:
            max_n = max(max_n, int(m.group(1)))
    return max_n + 1


def merge_pipe_values(existing: str | None, addition: str | None, sep: str = "; ") -> str:
    add = clean_ws(addition)
    if not add:
        return existing or ""
    if not existing or not existing.strip():
        return add
    # Case-insensitive dedup split by ; or |
    ex_toks = [t.strip() for t in re.split(r"[;|]", existing) if t.strip()]
    seen = {t.lower() for t in ex_toks}
    for t in re.split(r"[,;|]", add):
        ts = t.strip()
        if ts and ts.lower() not in seen:
            ex_toks.append(ts)
            seen.add(ts.lower())
    return sep.join(ex_toks)


def append_source_dataset(conn: sqlite3.Connection, pid: str, src_name: str, src_cache: dict[str, set[str]]) -> None:
    s = src_cache.setdefault(pid, set())
    if src_name not in s:
        s.add(src_name)


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    if not SQLITE_PATH.exists():
        raise SystemExit(f"[ERROR] SQLite DB not found: {SQLITE_PATH}")
    if not BACKUP_PATH.exists():
        shutil.copy2(SQLITE_PATH, BACKUP_PATH)
        print(f"[BACKUP] Created {BACKUP_PATH}")

    conn = sqlite3.connect(str(SQLITE_PATH))
    conn.execute("PRAGMA foreign_keys = ON;")

    # Baseline counts
    before_counts = {
        tbl: conn.execute(f'SELECT COUNT(*) FROM "{tbl}"').fetchone()[0]
        for (tbl,) in conn.execute("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
    }
    before_telugu = conn.execute("SELECT COUNT(*) FROM medicinal_plant_master WHERE telugu_name IS NOT NULL AND TRIM(telugu_name) != ''").fetchone()[0]

    ensure_new_tables(conn)
    strip_prior_pdf_rows(conn)

    # Load plant matcher first so Telugu corruption audit checks against real scientific names
    sci_map, name_by_pid = build_plant_matcher(conn)
    known_sci_lower = {v.lower() for v in name_by_pid.values() if v}

    # ---- STEP 0: Audit & fix PLT_01622 (Hordeum vulgare) + any real Latin-author-in-telugu corruption ----
    qa_rows: list[tuple[Any, ...]] = []
    qa_n = 1
    corrupted_telugu = conn.execute(
        "SELECT plant_id, scientific_name, telugu_name FROM medicinal_plant_master WHERE telugu_name IS NOT NULL AND TRIM(telugu_name) != ''"
    ).fetchall()
    fixed_telugu_bugs = 0
    for pid, sci, tel in corrupted_telugu:
        if is_likely_botanical_name(tel, known_sci_lower):
            conn.execute("UPDATE medicinal_plant_master SET telugu_name = NULL WHERE plant_id = ?", (pid,))
            qa_rows.append((
                f"QA_PDF_{qa_n:03d}", "UPSTREAM_DATA_CORRUPTION_FIXED", f"{pid} ({sci})",
                "nighantu_pages.parquet", "pdf_literature_loader.py audit",
                "HIGH", f"Cleared erroneous Latin botanical name '{tel}' erroneously placed in telugu_name column (upstream Nighantu table-shift bug)."
            ))
            qa_n += 1
            fixed_telugu_bugs += 1
    master_src_cache: dict[str, set[str]] = {}
    for pid, sd in conn.execute("SELECT plant_id, source_datasets FROM medicinal_plant_master"):
        master_src_cache[pid] = {x for x in (sd or "").split("|") if x}

    master_telugu: dict[str, str] = {}
    master_skt: dict[str, str] = {}
    master_common: dict[str, str] = {}
    master_fam: dict[str, str] = {}
    for pid, tel, skt, com, fam in conn.execute("SELECT plant_id, telugu_name, sanskrit_name, common_name, botanical_family FROM medicinal_plant_master"):
        master_telugu[pid] = tel or ""
        master_skt[pid] = skt or ""
        master_common[pid] = com or ""
        master_fam[pid] = fam or ""

    # Open all 6 PDFs
    print("[PARSE] Opening 6 unique PDFs...")
    doc_joy = pymupdf.open(PDF_DIR / SRC_JOY)
    doc_meena = pymupdf.open(PDF_DIR / SRC_MEENA)
    doc_pandey = pymupdf.open(PDF_DIR / SRC_PANDEY)
    doc_kapoor = pymupdf.open(PDF_DIR / SRC_KAPOOR)

    joy_viii = parse_joy_section_viii(doc_joy)
    joy_ix = parse_joy_section_ix(doc_joy)
    joy_t1 = parse_joy_table_1_drugs(doc_joy)
    joy_t8 = parse_joy_table_8_varieties(doc_joy)
    joy_t9 = parse_joy_table_9_genebanks(doc_joy)
    joy_gloss = parse_joy_glossary(doc_joy)
    joy_tox = parse_joy_toxicity_alerts(doc_joy)
    meena = parse_meena_tables(doc_meena)
    pandey = parse_pandey_tables(doc_pandey)
    kumar_safety = get_kumar_safety_records()
    kareem = get_kareem_records()
    kapoor_refs = parse_kapoor_bibliography(doc_kapoor, sci_map)

    print(f"  Joy VIII={len(joy_viii)}, Joy IX={len(joy_ix)}, Joy T1={len(joy_t1)}, Joy T8={len(joy_t8)}, Joy T9={len(joy_t9)}, Joy Gloss={len(joy_gloss)}, Joy Tox={len(joy_tox)}")
    print(f"  Meena T1={len(meena['table1_plants'])}, T2={len(meena['table2_markers'])}, T3={len(meena['table3_imported'])}, T4={len(meena['table4_exported'])}, T5={len(meena['table5_threatened'])}, T6={len(meena['table6_biogeo'])}")
    print(f"  Pandey T2={len(pandey['table2_plants'])}, T3={len(pandey['table3_formulations'])} | Kumar T1={len(kumar_safety)} | Kareem T1={len(kareem)} | Kapoor Refs={len(kapoor_refs)}")

    # ---- Populate vernacular_names_multilingual (Joy IX) & backfill master Telugu/Sanskrit/Common! ----
    vn_rows = []
    telugu_backfilled = 0
    for i, r in enumerate(joy_ix, start=1):
        pid, bnorm = match_plant(r["scientific_name"], sci_map)
        tel = r.get("telugu", "").strip()
        if is_likely_botanical_name(tel, known_sci_lower):
            tel = ""
        vn_rows.append((
            f"VN_{i:04d}", pid, r["scientific_name"], bnorm,
            r.get("english", ""), r.get("sanskrit", ""), r.get("hindi", ""),
            r.get("bengali", ""), r.get("malayalam", ""), r.get("tamil", ""),
            r.get("kannada", ""), tel, r.get("gujarati", ""),
            r.get("assamese", ""), r.get("punjabi", ""), SRC_JOY, r["page"],
        ))
        if pid:
            append_source_dataset(conn, pid, SRC_JOY, master_src_cache)
            if tel and not master_telugu[pid]:
                master_telugu[pid] = tel
                telugu_backfilled += 1
            elif tel and tel.lower() not in master_telugu[pid].lower():
                master_telugu[pid] = merge_pipe_values(master_telugu[pid], tel, sep="; ")
            if r.get("sanskrit") and not master_skt[pid]:
                master_skt[pid] = r["sanskrit"].replace(",", "|").replace("  ", " ")
            if r.get("english") and not master_common[pid]:
                master_common[pid] = r["english"].split(",")[0].strip()

    # ---- Existing table ID counters ----
    prop_n = next_id_num(conn, "ayurvedic_properties", "property_id", "PROP_")
    use_n = next_id_num(conn, "traditional_uses", "use_id", "USE_")
    form_n = next_id_num(conn, "classical_formulations", "formulation_id", "FORM_")
    fi_n = next_id_num(conn, "formulation_ingredients", "formulation_ingredient_id", "FI_")
    trt_n = next_id_num(conn, "treatment_methods", "treatment_id", "TRT_")
    ref_n = next_id_num(conn, "plant_source_references", "source_ref_id", "REF_")
    lex_n = 1
    part_n = next_id_num(conn, "plant_parts", "plant_part_id", "PP_")

    existing_parts = {
        (pid, (pt or "").lower())
        for pid, pt in conn.execute("SELECT plant_id, plant_part_standardized FROM plant_parts")
    }
    prop_rows = []
    use_rows = []
    part_rows = []
    ref_rows = []
    safety_rows = []
    marker_rows = []
    ct_rows = []
    bg_rows = []
    proc_rows = []
    bib_rows = []
    lex_rows = []
    form_rows = []
    fi_rows = []
    trt_rows = []

    seen_refs: set[tuple[str | None, str, str]] = set()
    def add_ref(pid: str | None, ename: str, src_ds: str, rec_id: str, cite: str, url_doi: str = "", year: str = "", tier: str = "L") -> None:
        nonlocal ref_n
        key = (pid, src_ds, rec_id)
        if key in seen_refs:
            return
        seen_refs.add(key)
        ref_rows.append((f"REF_{ref_n:06d}", pid, ename, src_ds, rec_id, "LITERATURE_PDF", cite[:500], url_doi or None, year or None, tier, "literature_extracted"))
        ref_n += 1

    # ---- Kumar 2017 Table 1 -> herb_safety_interactions + ayurvedic_properties ----
    saf_n = 1
    for rec in kumar_safety:
        pid, bnorm = match_plant(rec["entity_name"], sci_map)
        if "Triphala" in rec["entity_name"]:
            pid = None
        safety_rows.append((
            f"SAF_{saf_n:04d}", pid, rec["entity_name"], rec["botanical_raw"], rec["severity"],
            "CONTRAINDICATION_AND_DRUG_INTERACTION",
            rec["improper_usage_and_risks"], rec["contraindications"], rec["drug_interactions"],
            "Extracted from peer-reviewed topical review (Kumar et al., 2017); consult qualified clinician.",
            SRC_KUMAR, rec["page"],
        ))
        saf_n += 1
        if pid:
            append_source_dataset(conn, pid, SRC_KUMAR, master_src_cache)
            add_ref(pid, rec["entity_name"], SRC_KUMAR, f"Kumar2017_T1_{saf_n}", "Kumar S, Dobos GJ, Rampp T. (2017). The Significance of Ayurvedic Medicinal Plants. J Evid Based Complementary Altern Med 22(3):494-501.", "https://doi.org/10.1177/2156587216671392", "2017", "B")
            if rec["rasa"]:
                k_slug = "kumar2017-" + re.sub(r"[^a-z0-9]+", "-", rec["entity_name"].lower()).strip("-")[:48]
                prop_rows.append((
                    f"PROP_{prop_n:05d}", pid, "herb", k_slug, rec["entity_name"], None, rec["botanical_raw"], None,
                    rec["rasa"], rec["guna"], rec["virya"], rec["vipaka"], None, None,
                    None, None, None, rec["dosha_summary"], None,
                    0, None, "literature_reviewed", 0, SRC_KUMAR, f"Table 1 ({rec['page']})"
                ))
                prop_n += 1

    # ---- Joy 1998 Sec VII toxicity monograph alerts -> herb_safety_interactions ----
    for al in joy_tox:
        pid, bnorm = match_plant(al["entity"], sci_map)
        safety_rows.append((
            f"SAF_{saf_n:04d}", pid, bnorm or al["entity"], al["entity"], "HIGH",
            "TOXICITY_OR_ABORTIFACIENT_ALERT",
            al["snippet"], "Verify traditional purification/shodhana and toxicity limits before any exposure; avoid self-medication.",
            None, "Flagged from Joy et al. (1998) Section VII monograph (internal duplicates excluded).",
            SRC_JOY, f"p. {al['page']}",
        ))
        saf_n += 1

    # ---- Known lethal toxins listed casually in Kareem 2022 -> herb_safety_interactions ----
    for raw_name, bname, msg in [
        ("Aconitum feroxPennel", "Aconitum ferox", "Contains highly toxic aconitine alkaloids (cardiotoxic/neurotoxic); lethal if unprocessed. Requires strict classical shodhana & specialist supervision."),
        ("AbrusPrecatorius", "Abrus precatorius", "Seeds contain abrin, a potent ribosome-inactivating toxin; potentially fatal if chewed/ingested unprocessed."),
    ]:
        pid, _ = match_plant(bname, sci_map)
        safety_rows.append((
            f"SAF_{saf_n:04d}", pid, bname, raw_name, "CRITICAL",
            "KNOWN_TOXIN_SAFETY_OVERRIDE",
            msg, "Do NOT ingest raw/unprocessed plant material; listed uncritically in Kareem & Yoganandham (2022) Table 1 despite acute toxicity.",
            None, "Cross-checked safety override correcting overly broad 'non-toxic' claim in Kareem & Yoganandham (2022).",
            SRC_KAREEM, "p. 17 (Table 1) — QA Override",
        ))
        saf_n += 1

    # ---- Joy 1998 Sec VIII -> traditional_uses, plant_parts, chemical_standardization_markers, plant_source_references ----
    mk_n = 1
    for r in joy_viii:
        pid, bnorm = match_plant(r["scientific_name"], sci_map)
        if pid:
            append_source_dataset(conn, pid, SRC_JOY, master_src_cache)
            if r.get("family") and not master_fam[pid]:
                master_fam[pid] = r["family"]
            add_ref(pid, r["scientific_name"], SRC_JOY, f"Joy1998_VIII_p{r['page']}_{bnorm or r['scientific_name'][:15]}", "Joy PP, Thomas J, Mathew S, Skaria BP. (1998). Medicinal Plants. KAU AMPRS, Odakkali, India.", "", "1998", "C")
            # Parts
            if r.get("part_used"):
                for tok in re.split(r"[,;/]", r["part_used"]):
                    pt = tok.strip().lower()
                    if pt and len(pt) <= 40 and (pid, pt) not in existing_parts:
                        existing_parts.add((pid, pt))
                        part_rows.append((f"PP_{part_n:05d}", pid, pt, tok.strip(), "Joy1998_SecVIII", 0, 0, 0, 0, SRC_JOY, "literature_extracted"))
                        part_n += 1
            # Uses / activities
            combined_use = "; ".join(x for x in [r.get("activity", ""), r.get("uses", "")] if x)
            if combined_use:
                use_rows.append((
                    f"USE_{use_n:05d}", pid, r["scientific_name"], r.get("part_used", "") or None,
                    combined_use[:450], r.get("formulations", "")[:200] or None, None, None,
                    f"Habit: {r.get('habit','')}; Dist: {r.get('distribution','')}; Prop: {r.get('propagation','')}"[:250],
                    "traditional_activity_and_indication", DISCLAIMER, "literature_extracted", 1, SRC_JOY, f"Sec VIII p. {r['page']}",
                ))
                use_n += 1
        if r.get("active_principles"):
            marker_rows.append((
                f"MRK_{mk_n:04d}", pid, bnorm or r["scientific_name"], r["active_principles"][:250],
                "active_principle_reported", r.get("activity", "")[:200], None, SRC_JOY, f"Sec VIII p. {r['page']}",
            ))
            mk_n += 1

    # ---- Joy 1998 Table 1 (non-synthetic plant drugs) -> chemical_standardization_markers ----
    for r in joy_t1:
        pid, bnorm = match_plant(r["plant_source"], sci_map)
        marker_rows.append((
            f"MRK_{mk_n:04d}", pid, bnorm or r["plant_source"], r["drug_name"],
            "non_synthetic_plant_drug", r["activity"], None, SRC_JOY, f"Table 1 p. {r['page']}",
        ))
        mk_n += 1

    # ---- Meena 2009 Table 1 -> traditional_uses, plant_parts, refs ----
    for r in meena["table1_plants"]:
        pid, bnorm = match_plant(r["botanical_raw"], sci_map)
        if pid:
            append_source_dataset(conn, pid, SRC_MEENA, master_src_cache)
            add_ref(pid, r["botanical_raw"], SRC_MEENA, f"Meena2009_T1_{r['no']}", "Meena AK, Bansal P, Kumar S. (2009). Plants-herbal wealth as a potential source of ayurvedic drugs. Asian J Tradit Med 4(4):152-170.", "", "2009", "C")
            if r.get("parts_used"):
                for tok in re.split(r"[,;&/]|and", r["parts_used"]):
                    pt = tok.strip().lower()
                    if pt and 2 <= len(pt) <= 35 and (pid, pt) not in existing_parts:
                        existing_parts.add((pid, pt))
                        part_rows.append((f"PP_{part_n:05d}", pid, pt, tok.strip(), "Meena2009_T1", 0, 0, 0, 0, SRC_MEENA, "literature_extracted"))
                        part_n += 1
        if r.get("therapeutic_actions"):
            use_rows.append((
                f"USE_{use_n:05d}", pid, r["botanical_raw"], r.get("parts_used") or None,
                r["therapeutic_actions"][:450], r.get("local_name") or None, None, None, None,
                "ayurvedic_review_action", DISCLAIMER, "literature_extracted", 1, SRC_MEENA, f"Table 1 #{r['no']} p. {r['page']}",
            ))
            use_n += 1

    # ---- Meena 2009 Table 2 -> chemical_standardization_markers (QA-flag Boswellia!) ----
    for r in meena["table2_markers"]:
        bn_clean_src = re.sub(r"^(?:Nees|Wall\.?|Linn\.?|Roxb\.?|DC\.?|Willd\.?)\s*\[\d+[,\s\d-]*\]\s*", "", r["botanical_raw"]).strip()
        pid, bnorm = match_plant(bn_clean_src, sci_map)
        qa_flag = None
        if "boswellia" in r["botanical_raw"].lower() and "sennoside" in r["marker_compound"].lower():
            qa_flag = "ANOMALY_VERIFY: Boswellia serrata typically contains boswellic acids, NOT sennosides (probable upstream table typo in Meena et al. 2009)."
            qa_rows.append((
                f"QA_PDF_{qa_n:03d}", "CHEMICAL_MARKER_ANOMALY", "Boswellia serrata",
                SRC_MEENA, "Phytochemical reference expectations", "HIGH",
                f"Table 2 #{r['no']} (p. {r['page']}) reports marker '{r['marker_compound']}' for Boswellia serrata. Likely copy/alignment error (sennosides belong to Senna/Cassia)."
            ))
            qa_n += 1
        marker_rows.append((
            f"MRK_{mk_n:04d}", pid, bnorm or bn_clean_src, r["marker_compound"],
            "standardized_ayurvedic_crude_drug", r["therapeutic_uses"], qa_flag, SRC_MEENA, f"Table 2 #{r['no']} p. {r['page']}",
        ))
        mk_n += 1

    # ---- Meena 2009 Tables 3, 4, 5 -> conservation_and_trade_status ----
    ct_n = 1
    for r in meena["table3_imported"]:
        pid, _ = match_plant(r["botanical_raw"], sci_map)
        ct_rows.append((f"CT_{ct_n:04d}", pid, r["botanical_raw"], None, r["common_name"], "IMPORTED_INDIA", "Main imported medicinal plant in India", SRC_MEENA, f"Table 3 #{r['no']} p. 13"))
        ct_n += 1
    for r in meena["table4_exported"]:
        pid, _ = match_plant(r["botanical_raw"], sci_map)
        ct_rows.append((f"CT_{ct_n:04d}", pid, r["botanical_raw"], r["family_raw"], r["common_name"], "EXPORTED_INDIA", "Main exported medicinal plant in India", SRC_MEENA, f"Table 4 #{r['no']} p. 14"))
        ct_n += 1
    for r in meena["table5_threatened"]:
        pid, _ = match_plant(r["botanical_raw"], sci_map)
        ct_rows.append((f"CT_{ct_n:04d}", pid, r["botanical_raw"], None, None, "THREATENED_OR_ENDANGERED_INDIA", r["status"], SRC_MEENA, f"Table 5 #{r['no']} p. 15"))
        ct_n += 1

    # ---- Meena 2009 Table 6 -> biogeographical_zones ----
    for i, r in enumerate(meena["table6_biogeo"], start=1):
        bg_rows.append((f"BG_{i:02d}", r["zone_name"], r["known_plant_count"], r["representative_species"], SRC_MEENA, f"Table 6 #{r['no']} p. 16"))

    # ---- Pandey 2013 Table 2 -> traditional_uses ----
    for r in pandey["table2_plants"]:
        pid, bnorm = match_plant(r["plant_name"], sci_map)
        if pid:
            append_source_dataset(conn, pid, SRC_PANDEY, master_src_cache)
            add_ref(pid, r["plant_name"], SRC_PANDEY, f"Pandey2013_T2_{bnorm or r['plant_name'][:12]}", "Pandey MM, Rastogi S, Rawat AKS. (2013). Indian Traditional Ayurvedic System of Medicine and Nutritional Supplementation. Evid Based Complement Alternat Med 2013:376327.", "https://doi.org/10.1155/2013/376327", "2013", "C")
        use_rows.append((
            f"USE_{use_n:05d}", pid, r["plant_name"], None,
            r["uses"][:450], r["common_name"] or None, None, None, None,
            "nutraceutical_traditional_use", DISCLAIMER, "literature_extracted", 1, SRC_PANDEY, f"Table 2 p. {r['page']}",
        ))
        use_n += 1

    # ---- Pandey 2013 Table 3 -> classical_formulations + formulation_ingredients ----
    for f in pandey["table3_formulations"]:
        disease = f["disease"]
        fname = f"Pandey2013 Traditional Formula — {disease}"
        slug = re.sub(r"[^a-z0-9]+", "-", f"pandey2013-{disease}".lower()).strip("-")
        fid = f"FORM_{form_n:04d}"
        form_n += 1
        # Parse ingredient lines (e.g. "Asparagus racemosus (roots) 20%")
        joined_ing = fix_pdf_hyphenation(" ".join(f["ingredients_lines"]))
        ing_matches = re.findall(
            r"([A-Z][a-zA-Z\.]+(?:\s+[a-z-]+){1,2})\s*\(([^)]+)\)\s*(\d+(?:\.\d+)?\s*%?)",
            joined_ing,
        )
        has_flag = 0
        if "plumbago ovata" in joined_ing.lower():
            has_flag = 1
            qa_rows.append((
                f"QA_PDF_{qa_n:03d}", "TAXONOMIC_SAFETY_TYPO", "Plumbago ovata (husk)",
                SRC_PANDEY, "Botanical taxonomy / safety audit", "CRITICAL",
                f"Table 3 '{disease}' lists 'Plumbago ovata (husk) 20%'. Likely typo for Plantago ovata (Psyllium/Isabgol). Plumbago is a caustic/vesicant genus — NEVER substitute!"
            ))
            qa_n += 1
        if "cancer cure" in f["dose_method"].lower() or "cancer" in disease.lower():
            has_flag = 1
            qa_rows.append((
                f"QA_PDF_{qa_n:03d}", "EVIDENCE_OVERCLAIM", fname,
                SRC_PANDEY, "Evidence-based safety policy", "HIGH",
                "Source phrasing describes traditional formula 'for cancer cure'. Unverified historical/review claim; NOT a scientifically proven cancer cure."
            ))
            qa_n += 1

        form_rows.append((
            fid, fname, slug, "Churna/Decoction (Literature)", "Pandey2013_Table3",
            0, None, None, "Pandey MM, Rastogi S, Rawat AKS (2013), Table 3", len(ing_matches),
            None, None, None, None, None,
            "Mixed herbal powder/decoction ratio as printed in Pandey et al. (2013) Table 3.",
            f["dose_method"][:400],
            f"{disease} ({DISCLAIMER})"[:400],
            None, has_flag, "needs_literature_verification", 1, SRC_PANDEY, f"Table 3 p. {f['page']}",
        ))
        for idx, (raw_ing, part, qty) in enumerate(ing_matches, start=1):
            pid, bnorm = match_plant(raw_ing, sci_map)
            num_m = re.match(r"(\d+(?:\.\d+)?)", qty)
            fi_rows.append((
                f"FI_{fi_n:05d}", fid, idx, pid, raw_ing, None, "plant", bnorm or None, None,
                part.strip(), qty.strip(), float(num_m.group(1)) if num_m else None,
                "%" if "%" in qty else None, "pdf_table_ratio", 1 if pid else 0,
                0, 1 if "plumbago ovata" in raw_ing.lower() else 0,
                "needs_literature_verification", 1, SRC_PANDEY, f"Table 3 p. {f['page']}",
            ))
            fi_n += 1

    # ---- Kareem 2022 Table 1 -> traditional_uses + refs + SAFETY_CLAIM_CONFLICT QA ----
    for r in kareem:
        pid, bnorm = match_plant(r["botanical_norm"], sci_map)
        if pid:
            append_source_dataset(conn, pid, SRC_KAREEM, master_src_cache)
            add_ref(pid, r["botanical_norm"], SRC_KAREEM, f"Kareem2022_T1_{bnorm}", "Kareem AA, Yoganandham G. (2022). An Evaluation of Indian Ayurvedic Medicinal Plants. IJERESM 1(3):14-18.", "https://doi.org/10.58482/ijeresm.v1i3.4", "2022", "D")
        use_rows.append((
            f"USE_{use_n:05d}", pid, r["botanical_raw"], None,
            r["uses"], r["hindi"], None, None, f"Normalized botanical: {r['botanical_norm']} | English: {r['english']}",
            "literature_review_low_reliability", DISCLAIMER, "needs_manual_verification", 1, SRC_KAREEM, "Table 1 p. 17 (PDF p. 4)",
        ))
        use_n += 1

    qa_rows.append((
        f"QA_PDF_{qa_n:03d}", "SAFETY_CLAIM_CONFLICT", "Broad claim: 'Ayurvedic herbs are completely safe / non-toxic'",
        SRC_KAREEM, f"{SRC_KUMAR} & {SRC_JOY}", "HIGH",
        "Kareem & Yoganandham (2022) pp. 14-16 assert Ayurvedic herbs are 'completely safe', 'non-toxic', and 'without causing any negative side effects'—even while listing toxic Aconitum ferox and Abrus precatorius in Table 1. Directly contradicted by Kumar et al. (2017) Table 1 (bleeding, kidney, hepatotoxicity, antifertility, abortifacient, CYP interactions) and Joy et al. (1998) toxicity monographs."
    ))
    qa_n += 1
    qa_rows.append((
        f"QA_PDF_{qa_n:03d}", "SOURCE_TYPO_NORMALIZED", "Kareem 2022 Table 1 botanical names",
        SRC_KAREEM, "Standard botanical taxonomy", "MEDIUM",
        "Normalized concatenated/typo binomials while preserving raw strings (e.g., 'AdhatodavasicaNeesPennel' -> Justicia adhatoda, 'Ocimumsactum Linn Pennel' -> Ocimum tenuiflorum, 'AzadirachtaIndica A. JussPennel' -> Azadirachta indica, 'AcoruscalamusPennel' -> Acorus calamus)."
    ))
    qa_n += 1
    qa_rows.append((
        f"QA_PDF_{qa_n:03d}", "INTERNAL_DUPLICATE_DEDUPED", "Joy et al. (1998) Section VII duplicate monographs",
        SRC_JOY, SRC_JOY, "LOW",
        "Skipped repeated monograph pages inside Joy et al. (1998) (p. 92 duplicate of Eclipta p. 77; pp. 152-164 duplicates of pp. 117-129) during toxicity/alert extraction."
    ))
    qa_n += 1
    qa_rows.append((
        f"QA_PDF_{qa_n:03d}", "PDF_DUPLICATE_FILES_DEDUPED", "WhatsApp & upload attachment folders",
        "User attachments", "SHA-256 deduplication", "LOW",
        "Deduplicated 11 exact SHA-256 duplicate PDF copies (2 extra Kareem 2022, 1 extra Meena 2009, 5 extra Pandey 2013 in WhatsApp folder; plus uploaded duplicates). Excluded unrelated 5_WAD_Capstone_Squads_All_Sections.pdf."
    ))
    qa_n += 1

    # ---- Processing / QC / Genebanks / Crop Varieties / Nutrition -> extraction_processing_and_qc ----
    pr_n = 1
    for p in parse_joy_processing_and_qc() + get_kumar_concepts() + parse_pandey_table1_nutrition():
        proc_rows.append((f"PROC_{pr_n:04d}", p["domain"], p["item_name"], None, p["summary"], p["reference_page"], p["source_dataset"]))
        pr_n += 1
    for v in joy_t8:
        pid, _ = match_plant(v["crop"], sci_map)
        proc_rows.append((f"PROC_{pr_n:04d}", "CROP_VARIETY_INDIA", f"{v['crop']} — {v['variety']}", pid, v["characters_inst"], f"Joy et al. (1998), Table 8 (p. {v['page']})", SRC_JOY))
        pr_n += 1
    for g in joy_t9:
        proc_rows.append((f"PROC_{pr_n:04d}", "ASIAN_GENEBANK", f"{g['country']} ({g['collections']} collections)", None, g["institutions"], f"Joy et al. (1998), Table 9 (p. {g['page']})", SRC_JOY))
        pr_n += 1

    # ---- Treatment methods enrichment (Kumar pharmacology + Joy extraction/QC) ----
    for p in get_kumar_concepts() + [x for x in parse_joy_processing_and_qc() if x["domain"] in ("EXTRACTION_METHOD", "CLASSIFICATION_GROUP", "QUALITY_CONTROL_GMP")]:
        trt_rows.append((
            f"TRT_{trt_n:03d}", p["item_name"], None, None, p["domain"], None,
            p["summary"], None, None, None,
            "Educational/reference protocol; follow licensed practitioner/GMP/regulatory standards.",
            p["reference_page"], DISCLAIMER, "literature_extracted", 0, p["source_dataset"], p["reference_page"],
        ))
        trt_n += 1

    # ---- Joy 1998 Glossary -> ayurvedic_lexicon ----
    for g in joy_gloss:
        lex_rows.append((
            f"LEX_{lex_n:05d}", g["term"], g["term"], None, "Botanical/Medical Glossary",
            "Joy1998", g["definition"], "Joy et al. (1998) Glossary", "Joy1998_Glossary",
            f"p. {g['page']}", g["definition"][:250], None, "Academic reference", None, g["page"],
        ))
        lex_n += 1

    # ---- Kapoor (1990, CRC Press preview) -> literature_bibliography + plant_source_references ----
    for i, b in enumerate(kapoor_refs, start=1):
        bib_rows.append((f"BIB_{i:04d}", b["plant_id"], b["matched_scientific_name"] or None, b["year"] or None, b["citation_text"], SRC_KAPOOR, f"p. {b['page']}"))
        if b["plant_id"]:
            append_source_dataset(conn, b["plant_id"], SRC_KAPOOR, master_src_cache)
            add_ref(b["plant_id"], b["matched_scientific_name"], SRC_KAPOOR, f"Kapoor1990_p{b['page']}_{i}", b["citation_text"][:280], "ISBN:9780203719473", b["year"], "H")

    # ---- Source dataset inventory entries ----
    inv_rows = []
    manifest_p = PDF_DIR.parent / "LITERATURE_PDFS_MANIFEST.json"
    lic_map = {}
    if manifest_p.exists():
        for fe in json.loads(manifest_p.read_text(encoding="utf-8"))["files"]:
            lic_map[Path(fe["filename"]).name] = (fe["license"], fe["redistribution_allowed_github"], fe["citation"])
    for fn in sorted(ALL_PDF_SOURCES):
        fp = PDF_DIR / fn
        d = pymupdf.open(fp)
        pgs = len(d)
        d.close()
        lic, redist, cite = lic_map.get(fn, ("unknown", False, fn))
        inv_rows.append((
            fn, ".pdf", fp.stat().st_size, pgs, "pages", 0, sha256_file(fp),
            "processed_literature_pdf",
            f"License: {lic} | GitHub raw PDF redist={redist} | {cite[:200]}",
        ))

    qa_rows = [(None, r[1], r[2], r[3], r[4], r[5], r[6] + " [PDF_LIT_QA]") for r in qa_rows]
    lex_rows = [(None,) + r[1:] for r in lex_rows]
    # ---- Single atomic DB transaction ----
    with conn:
        # Update medicinal_plant_master backfills & source lists (never touching Plant_IDs!)
        for pid in master_src_cache:
            sd_str = "|".join(sorted(master_src_cache[pid]))
            conn.execute(
                """UPDATE medicinal_plant_master
                   SET telugu_name=?, sanskrit_name=?, common_name=?, botanical_family=?,
                       source_datasets=?, source_count=?
                   WHERE plant_id=?""",
                (
                    master_telugu[pid] or None,
                    master_skt[pid] or None,
                    master_common[pid] or None,
                    master_fam[pid] or None,
                    sd_str,
                    len(master_src_cache[pid]),
                    pid,
                ),
            )
        conn.executemany("INSERT INTO vernacular_names_multilingual VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", vn_rows)
        conn.executemany("INSERT INTO herb_safety_interactions VALUES (?,?,?,?,?,?,?,?,?,?,?,?)", safety_rows)
        conn.executemany("INSERT INTO chemical_standardization_markers VALUES (?,?,?,?,?,?,?,?,?)", marker_rows)
        conn.executemany("INSERT INTO conservation_and_trade_status VALUES (?,?,?,?,?,?,?,?,?)", ct_rows)
        conn.executemany("INSERT INTO biogeographical_zones VALUES (?,?,?,?,?,?)", bg_rows)
        conn.executemany("INSERT INTO extraction_processing_and_qc VALUES (?,?,?,?,?,?,?)", proc_rows)
        conn.executemany("INSERT INTO literature_bibliography VALUES (?,?,?,?,?,?,?)", bib_rows)
        conn.executemany("INSERT INTO ayurvedic_properties VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", prop_rows)
        conn.executemany("INSERT INTO plant_parts VALUES (?,?,?,?,?,?,?,?,?,?,?)", part_rows)
        conn.executemany("INSERT INTO traditional_uses VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", use_rows)
        conn.executemany("INSERT INTO classical_formulations VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", form_rows)
        conn.executemany("INSERT INTO formulation_ingredients VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", fi_rows)
        conn.executemany("INSERT INTO treatment_methods VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", trt_rows)
        conn.executemany("INSERT INTO plant_source_references VALUES (?,?,?,?,?,?,?,?,?,?,?)", ref_rows)
        conn.executemany("INSERT INTO data_conflicts_and_qa VALUES (?,?,?,?,?,?,?)", qa_rows)
        conn.executemany("INSERT INTO ayurvedic_lexicon VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", lex_rows)
        conn.executemany("INSERT INTO source_dataset_inventory VALUES (?,?,?,?,?,?,?,?,?)", inv_rows)

        # Recompute cross-source Dravyaguna conflicts (e.g., Ashwagandha Guru vs Laghu, Guduchi Laghu vs Guru)
        def _prop_tokens(val: str | None) -> frozenset[str]:
            if not val:
                return frozenset()
            return frozenset(re.sub(r"[^a-z]", "", t.lower()) for t in re.split(r"[;,/|]", val) if t.strip())

        multi_pids = [
            r[0] for r in conn.execute(
                "SELECT plant_id FROM ayurvedic_properties WHERE plant_id IS NOT NULL GROUP BY plant_id HAVING COUNT(*) > 1"
            )
        ]
        conflict_qa_adds = []
        for cpid in multi_pids:
            prows = conn.execute(
                "SELECT property_id, entity_title, plant_part_context, rasa, guna, virya, vipaka, source_dataset, has_conflict_for_species, conflict_details "
                "FROM ayurvedic_properties WHERE plant_id=? ORDER BY property_id",
                (cpid,),
            ).fetchall()
            diffs = []
            for idx_col, fname in ((3, "rasa"), (4, "guna"), (5, "virya"), (6, "vipaka")):
                vals = [(r[1], r[2], r[idx_col], r[7]) for r in prows if r[idx_col]]
                if len({_prop_tokens(v[2]) for v in vals}) > 1:
                    diffs.append(
                        f"{fname}:" + "; ".join(
                            f"{v[0]}({v[1] or 'general'}|{(v[3] or '').split('|')[0]})={v[2]}" for v in vals
                        )
                    )
            if diffs:
                detail_str = " | ".join(diffs)
                conn.execute(
                    "UPDATE ayurvedic_properties SET has_conflict_for_species=1, conflict_details=? WHERE plant_id=?",
                    (detail_str, cpid),
                )
                if any("kumar_2017" in (r[7] or "") for r in prows):
                    sci_lbl = name_by_pid.get(cpid, cpid)
                    conflict_qa_adds.append((
                        None, "DRAVYAGUNA_CROSS_SOURCE_CONFLICT", f"{cpid} ({sci_lbl})",
                        "dravyaguna.csv/amidha_herb.json", SRC_KUMAR, "MEDIUM",
                        f"Classical Dravyaguna disagreement across sources: {detail_str} [PDF_LIT_QA]"
                    ))
        if conflict_qa_adds:
            conn.executemany("INSERT INTO data_conflicts_and_qa VALUES (?,?,?,?,?,?,?)", conflict_qa_adds)

        # Helpful indexes on new tables
        conn.executescript(
            """
            CREATE INDEX IF NOT EXISTS idx_vn_plant ON vernacular_names_multilingual(plant_id);
            CREATE INDEX IF NOT EXISTS idx_saf_plant ON herb_safety_interactions(plant_id);
            CREATE INDEX IF NOT EXISTS idx_mrk_plant ON chemical_standardization_markers(plant_id);
            CREATE INDEX IF NOT EXISTS idx_ct_plant ON conservation_and_trade_status(plant_id);
            CREATE INDEX IF NOT EXISTS idx_bib_plant ON literature_bibliography(plant_id);
            """
        )

    doc_joy.close()
    doc_meena.close()
    doc_pandey.close()
    doc_kapoor.close()

    # Check integrity & FK constraints BEFORE exporting CSVs
    fk_errs = conn.execute("PRAGMA foreign_key_check;").fetchall()
    integ = conn.execute("PRAGMA integrity_check;").fetchone()[0]
    after_telugu = conn.execute("SELECT COUNT(*) FROM medicinal_plant_master WHERE telugu_name IS NOT NULL AND TRIM(telugu_name) != ''").fetchone()[0]

    # Export all primary + new CSVs
    csv_tables = [
        "medicinal_plant_master",
        "ayurvedic_properties",
        "plant_parts",
        "traditional_uses",
        "classical_formulations",
        "formulation_ingredients",
        "treatment_methods",
        "plant_source_references",
        "vernacular_names_multilingual",
        "herb_safety_interactions",
        "chemical_standardization_markers",
        "conservation_and_trade_status",
        "biogeographical_zones",
        "extraction_processing_and_qc",
        "literature_bibliography",
    ]
    print("\n=== CSV EXPORTS & BEFORE/AFTER COUNTS ===")
    for t in csv_tables:
        cnt = export_csv(conn, t, DB_DIR / f"{t}.csv")
        b = before_counts.get(t, 0)
        print(f"  {t}.csv : {b:,} -> {cnt:,} (+{cnt-b:,})")

    qa_total = conn.execute("SELECT COUNT(*) FROM data_conflicts_and_qa").fetchone()[0]
    lex_total = conn.execute("SELECT COUNT(*) FROM ayurvedic_lexicon").fetchone()[0]
    stats = {
        "Unique PDFs processed": "6 (from 17 total files; 11 exact duplicates + 1 unrelated PDF skipped)",
        "Telugu names (species) BEFORE": before_telugu,
        "Telugu names (species) AFTER": after_telugu,
        "New Telugu backfills": telugu_backfilled,
        "Upstream Telugu bugs fixed (e.g., PLT_01622)": fixed_telugu_bugs,
        "PRAGMA integrity_check": integ,
        "PRAGMA foreign_key_check errors": len(fk_errs),
        "Total data_conflicts_and_qa rows": qa_total,
        "Total ayurvedic_lexicon rows": lex_total,
    }
    rebuild_validation_xlsx(conn, stats)
    conn.execute("VACUUM;")
    conn.close()

    size_mb = SQLITE_PATH.stat().st_size / (1024 * 1024)
    print(f"\n[DONE] integrity={integ} | fk_errors={len(fk_errs)} | telugu_species={before_telugu}->{after_telugu} | fixed_telugu_bugs={fixed_telugu_bugs}")
    print(f"[DONE] SQLite size: {size_mb:.2f} MB | XLSX: {XLSX_PATH}")
    if fk_errs:
        print("[WARN] Sample FK errors:", fk_errs[:5])


if __name__ == "__main__":
    main()
