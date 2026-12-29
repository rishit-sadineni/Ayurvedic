"""
Loader & parser for verified open-license (CC BY 4.0) supplementary datasets
stored in: c:\\Users\\Admin\\OneDrive\\Desktop\\dataset_supplements

Original user files in c:\\Users\\Admin\\OneDrive\\Desktop\\dataset are NEVER modified.
"""

from __future__ import annotations

import hashlib
import json
import re
import zipfile
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import pyarrow.parquet as pq

SUPP_DIR = Path(r"c:\Users\Admin\OneDrive\Desktop\dataset_supplements")

SUPP_METADATA = {
    "amidha_herb.json": {
        "source_url": "https://raw.githubusercontent.com/sciencewithsaucee-sudo/herb-database/main/herb.json",
        "license": "CC BY 4.0",
        "citation": "Varshney, S. (2025). Amidha Ayurveda Herb Database (GitHub main, 360 enriched herb entries). DOI: 10.5281/zenodo.17475352",
        "role": "Rasa, Guna, Virya, Vipaka, Dosha (pacify/aggravate/tridosha), Karma/Prabhav raw actions, Sanskrit synonyms, part_used, main_indications, botanical names (resolves 35 previously unidentified dravyaguna herbs).",
    },
    "amidha_zenodo_v1.0.0.zip": {
        "source_url": "https://zenodo.org/api/records/17475352/files/sciencewithsaucee-sudo/herb-database-v1.0.0.zip/content",
        "license": "CC BY 4.0",
        "citation": "Varshney, S. (2025). Amidha Ayurveda Herb Database v1.0.0 (704 entries). Zenodo. DOI: 10.5281/zenodo.17475352",
        "role": "349 additional herb/formulation Dravyaguna entries not in the 360-entry GitHub file (flagged for botanical verification where missing botanical_name).",
    },
    "nighantu_pages.parquet": {
        "source_url": "https://huggingface.co/datasets/AgeAyurveda/nighantu/resolve/main/data/pages.parquet",
        "license": "CC BY 4.0",
        "citation": "Age Ayurveda Nighantu Corpus (Hugging Face: AgeAyurveda/nighantu, 1,108 pages).",
        "role": "128 herb monographs with transliterated Telugu names, 26 Karma & Dosha sections, 265 herb traditional uses, 143 formulation monographs (dosage, prep/storage, classical refs, uses, ~24 new formulations), and 43 classical practice/treatment pages.",
    },
    "nighantu_qa.parquet": {
        "source_url": "https://huggingface.co/datasets/AgeAyurveda/nighantu/resolve/main/data/qa.parquet",
        "license": "CC BY 4.0",
        "citation": "Age Ayurveda Nighantu QA (Hugging Face: AgeAyurveda/nighantu, 185 rows).",
        "role": "51 AFI formulary dose Q&As + ingredient/safety/traditional-use Q&A provenance.",
    },
    "hf_nighantu_composition.parquet": {
        "source_url": "https://huggingface.co/datasets/AgeAyurveda/nighantu/resolve/main/data/composition.parquet",
        "license": "CC BY 4.0",
        "citation": "Age Ayurveda Nighantu Composition v2 (Hugging Face: AgeAyurveda/nighantu, 2,158 rows).",
        "role": "Official AFI formulary_dose (51 formulations) and decoction reduction ratios (reduced_to_amount/unit).",
    },
    "hf_nighantu_dravyaguna.parquet": {
        "source_url": "https://huggingface.co/datasets/AgeAyurveda/nighantu/resolve/main/data/dravyaguna.parquet",
        "license": "CC BY 4.0",
        "citation": "Age Ayurveda Nighantu Dravyaguna (Hugging Face mirror, 245 rows).",
        "role": "Cross-check mirror; original user dravyaguna.csv (246 rows) remains primary.",
    },
    "hf_nighantu_taxonomy.parquet": {
        "source_url": "https://huggingface.co/datasets/AgeAyurveda/nighantu/resolve/main/data/taxonomy.parquet",
        "license": "CC BY 4.0",
        "citation": "Age Ayurveda Nighantu Taxonomy (Hugging Face mirror, 241 rows; identical to user taxonomy.parquet).",
        "role": "Cross-check mirror; identical checksum to user dataset/taxonomy.parquet.",
    },
    "nighantu_kg.jsonld": {
        "source_url": "https://nighantu.ageayurveda.com/knowledge-graph.jsonld",
        "license": "CC BY 4.0",
        "citation": "Age Ayurveda Nighantu Linked Data Knowledge Graph (1,193 JSON-LD nodes: 353 Plant + 838 ChemicalSubstance).",
        "role": "Supplementary plant taxonomy/order/family/sameAs cross-references.",
    },
}

# Sanskrit plant-part vocabulary used in amidha_herb.json -> standardized English plant part
AMIDHA_PART_MAP = {
    "moola": "root",
    "mool": "root",
    "patra": "leaf",
    "bija": "seed",
    "beeja": "seed",
    "phala": "fruit",
    "twak": "bark",
    "tvak": "bark",
    "panchanga": "whole plant",
    "kanda": "rhizome",
    "pushpa": "flower",
    "niryasa": "plant exudate",
    "moola twak": "root bark",
    "kandasara": "heart wood",
    "taila": "oil",
    "ksheera": "latex",
    "phala majja": "fruit pulp",
    "bija taila": "seed oil",
    "swarasa": "juice",
    "bija majja": "seed kernel",
    "pushpagra": "flower tip",
    "kshara": "alkali/ash",
    "phalatwak": "fruit rind",
    "phala twak": "fruit rind",
    "phalaraja": "fruit powder/trichomes",
    "pushpakalika": "flower bud",
    "pumkeshara": "stamen/flower",
    "jatipatri": "aril (mace)",
    "galla": "gall",
    "phala (gall)": "gall",
    "patra majja": "leaf pulp",
    "phala asthi": "fruit stone/seed",
    "bija twak": "seed coat",
    "bhavana taila": "oil",
    "jala": "water/liquid",
}


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def write_manifest() -> list[dict[str, Any]]:
    manifest = []
    ts = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    for fname, meta in SUPP_METADATA.items():
        fp = SUPP_DIR / fname
        if not fp.exists():
            continue
        manifest.append({
            "filename": fname,
            "size_bytes": fp.stat().st_size,
            "sha256": sha256_file(fp),
            "downloaded_utc": ts,
            **meta,
        })
    (SUPP_DIR / "SOURCES_MANIFEST.json").write_text(
        json.dumps(
            {
                "note": "Authoritative open-license (CC BY 4.0) supplementary datasets fetched to fill missing fields. Original dataset/ folder was NOT modified.",
                "not_available_openly": [
                    {
                        "item": "Ayurvedic Management of Common Disease Conditions - Treatment Protocols & Costing Guidelines Vol. 1 (full 155-page PDF)",
                        "reason": "Only the 4-page excerpt is in dataset/; no open direct PDF URL found on ccras.nic.in (third-party copies sit behind Scribd/ResearchGate walls).",
                    },
                    {
                        "item": "Wikidata SPARQL API native Telugu script labels",
                        "reason": "query.wikidata.org returned HTTP 403 requiring a real user contact address in User-Agent; skipped rather than spoofing a fake email.",
                    },
                ],
                "files": manifest,
            },
            indent=2,
            ensure_ascii=False,
        ),
        encoding="utf-8",
    )
    return manifest


def get_md_section(text: str, heading_pattern: str) -> str | None:
    m = re.search(
        rf"^##\s+{heading_pattern}\s*\n(.*?)(?=\n##\s+|\Z)",
        text or "",
        re.MULTILINE | re.DOTALL | re.IGNORECASE,
    )
    return m.group(1).strip() if m else None


def strip_md_links(text: str) -> str:
    return re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", text).strip()


def extract_bullets(sec: str | None) -> list[str]:
    if not sec:
        return []
    out = []
    for line in sec.splitlines():
        s = line.strip()
        if s.startswith("- "):
            val = strip_md_links(s[2:].strip())
            if val:
                out.append(val)
    return out


def extract_kv_bold(sec: str | None, key: str) -> str | None:
    if not sec:
        return None
    m = re.search(rf"\*\*{re.escape(key)}:\*\*\s*([^\n]+)", sec, re.IGNORECASE)
    return strip_md_links(m.group(1).strip()) if m else None


def load_amidha_github() -> list[dict[str, Any]]:
    fp = SUPP_DIR / "amidha_herb.json"
    if not fp.exists():
        return []
    return json.loads(fp.read_text(encoding="utf-8"))


def load_amidha_zenodo_extras(github_names: set[str]) -> list[dict[str, Any]]:
    fp = SUPP_DIR / "amidha_zenodo_v1.0.0.zip"
    if not fp.exists():
        return []
    with zipfile.ZipFile(fp) as zf:
        data = json.loads(zf.read("sciencewithsaucee-sudo-herb-database-35460d5/herb.json").decode("utf-8"))
    return [h for h in data if (h.get("name") or "").strip().lower() not in github_names]


def load_nighantu_pages() -> list[dict[str, Any]]:
    fp = SUPP_DIR / "nighantu_pages.parquet"
    if not fp.exists():
        return []
    d = pq.read_table(fp).to_pydict()
    cols = list(d.keys())
    return [{c: d[c][i] for c in cols} for i in range(len(d["slug"]))]


def parse_nighantu_herb_page(row: dict[str, Any]) -> dict[str, Any]:
    txt = row.get("text") or ""
    url = row.get("url") or ""
    slug = row.get("slug") or ""
    title = row.get("title") or ""

    # Botanical name
    bot = None
    mb = re.search(r"\*\*Botanical name:\*\*\s*([^\n]+)", txt)
    if mb:
        bot = strip_md_links(mb.group(1)).replace("*", "").strip()
    else:
        mb2 = re.search(r"^\|\s*Latin/Botanical\s*\|\s*([^|\n]+?)\s*\|$", txt, re.M)
        if mb2:
            bot = strip_md_links(mb2.group(1)).replace("*", "").strip()

    # Telugu name (transliterated)
    telugu = None
    mt = re.search(r"^\|\s*Telugu\s*\|\s*([^|\n]+?)\s*\|$", txt, re.M)
    if mt:
        val = strip_md_links(mt.group(1)).strip()
        if val and val.lower() not in {"-", "n/a", "none"}:
            telugu = val

    # Other key fields
    family = None
    mf = re.search(r"\*\*Family:\*\*\s*([^\n]+)", txt)
    if mf:
        family = strip_md_links(mf.group(1)).strip()

    ayur_cat = None
    mc = re.search(r"\*\*Ayurvedic category:\*\*\s*([^\n]+)", txt)
    if mc:
        ayur_cat = strip_md_links(mc.group(1)).strip()

    karma_list = extract_bullets(get_md_section(txt, r"Therapeutic Actions \(Karma\)"))
    parts_list = extract_bullets(get_md_section(txt, r"Parts Used"))
    dosage_sec = get_md_section(txt, r"Recommended Dosage")
    safety_sec = get_md_section(txt, r"Safety, contraindications and cautions")
    trad_uses = extract_bullets(get_md_section(txt, r"Which traditional uses are supported by research\?"))
    trad_uses += extract_bullets(get_md_section(txt, r"How is it used traditionally\?"))

    # Dosha table
    dosha = {}
    dsec = get_md_section(txt, r"Dosha Effects")
    if dsec:
        for dname in ("Vata", "Pitta", "Kapha"):
            md = re.search(rf"^\|\s*\*\*{dname}\*\*\s*\|\s*([^|\n]+?)\s*\|$", dsec, re.M | re.I)
            if md:
                dosha[dname.lower()] = strip_md_links(md.group(1)).strip()

    return {
        "slug": slug,
        "title": title,
        "url": url,
        "botanical_name": bot,
        "telugu_name": telugu,
        "family": family,
        "ayurvedic_category": ayur_cat,
        "karma_list": karma_list,
        "parts_list": parts_list,
        "dosha": dosha,
        "dosage_text": strip_md_links(dosage_sec)[:500] if dosage_sec else None,
        "safety_text": strip_md_links(safety_sec)[:500] if safety_sec else None,
        "traditional_uses": trad_uses,
    }


def parse_nighantu_formulation_page(row: dict[str, Any]) -> dict[str, Any]:
    txt = row.get("text") or ""
    url = row.get("url") or ""
    slug = row.get("slug") or ""
    title = row.get("title") or ""
    prep_sec = get_md_section(txt, r"Dosage forms and preparation")
    classical_sec = get_md_section(txt, r"Where is it described in the classical texts\?")
    trad_uses = extract_bullets(get_md_section(txt, r"Which traditional uses are supported by research\?"))
    trad_uses += extract_bullets(get_md_section(txt, r"How is it used traditionally\?"))
    key_ings = extract_bullets(get_md_section(txt, r"Key Ingredients"))
    safety_sec = get_md_section(txt, r"Safety, contraindications and cautions")

    std_dose = extract_kv_bold(prep_sec, "Standard Dosage")
    dosage_forms = extract_kv_bold(prep_sec, "Dosage Forms")
    timing = extract_kv_bold(prep_sec, "Optimal Timing")
    storage = extract_kv_bold(prep_sec, "Storage")

    prep_summary_parts = []
    if dosage_forms:
        prep_summary_parts.append(f"Dosage forms: {dosage_forms}")
    if timing:
        prep_summary_parts.append(f"Timing: {timing}")
    if storage:
        prep_summary_parts.append(f"Storage: {storage}")

    # Dravyaguna table if present
    dg = {}
    dg_sec = get_md_section(txt, r"Ayurvedic pharmacology \(Dravyaguna\)")
    if dg_sec:
        for fld in ("Rasa", "Guna", "Virya", "Vipaka"):
            m = re.search(rf"^\|\s*\*\*{fld}\*\*[^|]*\|\s*([^|\n]+?)\s*\|", dg_sec, re.M | re.I)
            if m:
                dg[fld.lower()] = strip_md_links(m.group(1)).strip()

    return {
        "slug": slug,
        "title": title,
        "url": url,
        "summary": strip_md_links(row.get("summary") or ""),
        "std_dose": std_dose,
        "prep_metadata": "; ".join(prep_summary_parts) if prep_summary_parts else None,
        "classical_text": strip_md_links(classical_sec)[:600] if classical_sec else None,
        "traditional_uses": trad_uses,
        "key_ingredients": key_ings,
        "safety_text": strip_md_links(safety_sec)[:400] if safety_sec else None,
        "dravyaguna": dg,
    }


def parse_nighantu_practice_page(row: dict[str, Any]) -> dict[str, Any]:
    txt = row.get("text") or ""
    url = row.get("url") or ""
    slug = row.get("slug") or ""
    title = row.get("title") or ""
    skt = extract_kv_bold(get_md_section(txt, r"Key facts"), "Sanskrit name")
    what_is = get_md_section(txt, r"What it is")
    involves = get_md_section(txt, r"What it involves") or get_md_section(txt, r"What a session involves")
    used = get_md_section(txt, r"What is used")
    classical = get_md_section(txt, r"Where it comes from in the classical literature") or get_md_section(txt, r"Where it sits in the classical literature")
    avoid = get_md_section(txt, r"Who should avoid it") or get_md_section(txt, r"Why it needs a vaidya") or get_md_section(txt, r"Why it is vaidya-only")

    desc_bits = []
    for sec in (what_is, involves, used):
        if sec:
            desc_bits.append(strip_md_links(re.sub(r"\s+", " ", sec))[:550])
    description = " | ".join(desc_bits) if desc_bits else strip_md_links(row.get("summary") or title)

    return {
        "slug": slug,
        "title": title,
        "url": url,
        "sanskrit_name": skt,
        "description": description[:1400],
        "classical_ref": strip_md_links(re.sub(r"\s+", " ", classical))[:500] if classical else None,
        "safety": strip_md_links(re.sub(r"\s+", " ", avoid))[:450] if avoid else None,
    }


def load_hf_composition_doses() -> dict[str, str]:
    fp = SUPP_DIR / "hf_nighantu_composition.parquet"
    if not fp.exists():
        return {}
    d = pq.read_table(fp).to_pydict()
    out: dict[str, str] = {}
    for i in range(len(d["formulation"])):
        slug = (d["formulation"][i] or "").strip()
        dose = (d["formulary_dose"][i] or "").strip()
        if slug and dose and slug not in out:
            out[slug] = dose
    return out


def load_nighantu_kg_plants() -> list[dict[str, Any]]:
    fp = SUPP_DIR / "nighantu_kg.jsonld"
    if not fp.exists():
        return []
    kg = json.loads(fp.read_text(encoding="utf-8"))
    out = []
    for node in kg.get("@graph", []):
        t = node.get("@type")
        if (isinstance(t, list) and "Plant" in t) or t == "Plant":
            out.append(node)
    return out
