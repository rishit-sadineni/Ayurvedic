"""
Idempotent, non-destructive integrator:
  medicinal_plant_database.sqlite  --->  Ayurvedic-unified/data/rust_backend.sqlite

Populates ONLY the existing RAG tables in rust_backend.sqlite:
  - botanical_rag_profiles  (4,163 OpenWorldBotanicalProfile JSON records)
  - rag_knowledge_chunks    (prefixed 'aurvedha_db_*' chunks for Ayurveda plants,
                             classical formulations, and treatment protocols)

Preserves 100% of existing conversations, messages, saved_reports, user_profiles,
existing 'ext_*' RAG chunks, and medicinal_plant_dataset/species_catalog.csv.

Usage (from the cloned repo root, works on Windows/Mac/Linux):
  python real_ayurvedic_datasets/processed_database/integrate_into_aushiq.py
  python real_ayurvedic_datasets/processed_database/integrate_into_aushiq.py --rollback

Optional overrides:
  python integrate_into_aushiq.py --source-db PATH --target-db PATH --species-csv PATH
"""

from __future__ import annotations

import argparse
import csv
import json
import re
import sqlite3
import sys
import unicodedata
from collections import defaultdict
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
PREFIX = "aurvedha_db_"
DISCLAIMER = "Traditional/historical Ayurvedic data; NOT a scientifically proven cure or medical prescription."


def detect_paths() -> tuple[Path, Path, Path]:
    src_db = SCRIPT_DIR / "medicinal_plant_database.sqlite"
    candidates = [SCRIPT_DIR.parent.parent, Path.cwd()]
    repo_root = next((c for c in candidates if (c / "rust-backend").is_dir()), SCRIPT_DIR.parent.parent)
    dst_db = repo_root / "data" / "rust_backend.sqlite"
    species_csv = repo_root / "medicinal_plant_dataset" / "species_catalog.csv"
    return src_db, dst_db, species_csv


def ensure_rag_schema(conn: sqlite3.Connection) -> None:
    """Match rust-backend/src/db/mod.rs schema exactly so this works on a brand-new clone."""
    conn.execute("PRAGMA journal_mode = WAL;")
    conn.executescript(
        """
        CREATE TABLE IF NOT EXISTS botanical_rag_profiles (
            scientific_name_key TEXT PRIMARY KEY,
            common_name TEXT NOT NULL DEFAULT '',
            profile_json TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS rag_knowledge_chunks (
            chunk_id TEXT PRIMARY KEY,
            entity_key TEXT NOT NULL,
            source_type TEXT NOT NULL,
            title TEXT NOT NULL,
            content TEXT NOT NULL,
            source_url TEXT,
            updated_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_rag_chunks_entity ON rag_knowledge_chunks (entity_key);
        """
    )


def table_exists(conn: sqlite3.Connection, name: str) -> bool:
    return (
        conn.execute(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?", (name,)
        ).fetchone()
        is not None
    )


def load_391_set(species_csv: Path) -> set[str]:
    if not species_csv.exists():
        return set()
    with open(species_csv, "r", encoding="utf-8-sig", newline="") as f:
        return {
            (r.get("scientific_name") or r.get("Scientific_Name") or "").strip().lower()
            for r in csv.DictReader(f)
            if (r.get("scientific_name") or r.get("Scientific_Name") or "").strip()
        }


def split_clean(val: str | None, seps: tuple[str, ...] = ("|", ";")) -> list[str]:
    if not val:
        return []
    txt = val
    for s in seps[1:]:
        txt = txt.replace(s, seps[0])
    seen: dict[str, str] = {}
    for tok in txt.split(seps[0]):
        t = tok.strip()
        if t and t.lower() not in seen:
            seen[t.lower()] = t
    return list(seen.values())


def ascii_fold(s: str | None) -> str:
    if not s:
        return ""
    t = s.replace("ś", "sh").replace("Ś", "Sh").replace("ṣ", "sh").replace("Ṣ", "Sh").replace("ṛ", "ri").replace("Ṛ", "Ri")
    t = unicodedata.normalize("NFKD", t).encode("ascii", "ignore").decode("ascii")
    return re.sub(r"\s+", " ", t).strip().lower()


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    def_src, def_dst, def_csv = detect_paths()
    parser = argparse.ArgumentParser(description="Integrate AURVEDHA SQLite knowledge DB into AUSHIQ rust_backend.sqlite")
    parser.add_argument("--source-db", type=Path, default=def_src, help=f"Path to medicinal_plant_database.sqlite (default: {def_src})")
    parser.add_argument("--target-db", type=Path, default=def_dst, help=f"Path to rust_backend.sqlite (default: {def_dst})")
    parser.add_argument("--species-csv", type=Path, default=def_csv, help=f"Path to 391-species catalog CSV (default: {def_csv})")
    parser.add_argument("--rollback", action="store_true", help="Remove only aurvedha_db_* imported rows")
    args = parser.parse_args()

    src_db: Path = args.source_db.resolve()
    dst_db: Path = args.target_db.resolve()
    species_csv: Path = args.species_csv.resolve()

    if not args.rollback and not src_db.exists():
        raise SystemExit(f"[ERROR] Source DB not found: {src_db}")

    dst_db.parent.mkdir(parents=True, exist_ok=True)
    dst = sqlite3.connect(str(dst_db))
    dst.execute("PRAGMA foreign_keys = ON;")
    ensure_rag_schema(dst)

    if args.rollback:
        c1 = dst.execute("DELETE FROM rag_knowledge_chunks WHERE chunk_id LIKE ?", (f"{PREFIX}%",)).rowcount
        c2 = dst.execute(
            "DELETE FROM botanical_rag_profiles WHERE profile_json LIKE '%\"aurvedha_knowledge_db\"%'"
        ).rowcount
        dst.commit()
        print(f"[ROLLBACK] Removed {c1} rag_knowledge_chunks and {c2} botanical_rag_profiles from {dst_db}.")
        dst.close()
        return

    now = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    in_391 = load_391_set(species_csv)
    print(f"[INTEGRATE] Source DB : {src_db}")
    print(f"[INTEGRATE] Target DB : {dst_db}")
    print(f"[INTEGRATE] Loaded {len(in_391)} BioCLIP 391-species names from {species_csv} (untouched).")

    src = sqlite3.connect(f"file:{src_db}?mode=ro", uri=True)
    src.row_factory = sqlite3.Row

    # Pre-load relational maps keyed by plant_id
    props_by_pid: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for r in src.execute("SELECT * FROM ayurvedic_properties WHERE plant_id IS NOT NULL"):
        props_by_pid[r["plant_id"]].append(dict(r))

    parts_by_pid: dict[str, list[str]] = defaultdict(list)
    for r in src.execute("SELECT plant_id, plant_part_standardized FROM plant_parts ORDER BY unique_phytochemical_count DESC"):
        p = r["plant_part_standardized"]
        if p and p not in {"unspecified", "illegible_ocr"} and p not in parts_by_pid[r["plant_id"]]:
            parts_by_pid[r["plant_id"]].append(p)

    uses_by_pid: dict[str, list[str]] = defaultdict(list)
    for r in src.execute("SELECT plant_id, condition_or_use_standardized FROM traditional_uses WHERE plant_id IS NOT NULL"):
        u = (r["condition_or_use_standardized"] or "").strip()
        if u and u not in uses_by_pid[r["plant_id"]]:
            uses_by_pid[r["plant_id"]].append(u)

    forms_by_pid: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for r in src.execute("""
        SELECT fi.plant_id, cf.formulation_id, cf.formulation_name, cf.formulation_type,
               cf.is_single_herb, cf.dosage_and_anupana, cf.preparation_method,
               fi.plant_part_used, fi.quantity_original
        FROM formulation_ingredients fi
        JOIN classical_formulations cf ON cf.formulation_id = fi.formulation_id
        WHERE fi.plant_id IS NOT NULL
        ORDER BY cf.is_single_herb ASC, cf.formulation_type ASC, cf.formulation_name ASC
    """):
        forms_by_pid[r["plant_id"]].append(dict(r))

    refs_by_pid: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for r in src.execute("""
        SELECT plant_id, source_record_id, citation_text, url_or_doi, publication_year, evidence_tier
        FROM plant_source_references
        WHERE plant_id IS NOT NULL AND reference_type = 'PUBMED_RESEARCH'
        ORDER BY CASE evidence_tier WHEN 'A' THEN 0 WHEN 'B' THEN 1 WHEN 'C' THEN 2 ELSE 3 END,
                 COALESCE(publication_year, '0') DESC
    """):
        if len(refs_by_pid[r["plant_id"]]) < 8:
            refs_by_pid[r["plant_id"]].append(dict(r))

    # Optional literature PDF enrichment tables (guarded so older DBs still work)
    safety_by_pid: dict[str, list[dict[str, Any]]] = defaultdict(list)
    safety_unlinked: list[dict[str, Any]] = []
    if table_exists(src, "herb_safety_interactions"):
        for r in src.execute("SELECT * FROM herb_safety_interactions ORDER BY safety_id"):
            d = dict(r)
            if d["plant_id"]:
                safety_by_pid[d["plant_id"]].append(d)
            else:
                safety_unlinked.append(d)

    markers_by_pid: dict[str, list[dict[str, Any]]] = defaultdict(list)
    if table_exists(src, "chemical_standardization_markers"):
        for r in src.execute("SELECT * FROM chemical_standardization_markers ORDER BY marker_id"):
            d = dict(r)
            if d["plant_id"]:
                markers_by_pid[d["plant_id"]].append(d)

    consv_by_pid: dict[str, list[dict[str, Any]]] = defaultdict(list)
    if table_exists(src, "conservation_and_trade_status"):
        for r in src.execute("SELECT * FROM conservation_and_trade_status ORDER BY record_id"):
            d = dict(r)
            if d["plant_id"]:
                consv_by_pid[d["plant_id"]].append(d)

    vern_by_pid: dict[str, dict[str, Any]] = {}
    if table_exists(src, "vernacular_names_multilingual"):
        for r in src.execute("SELECT * FROM vernacular_names_multilingual WHERE plant_id IS NOT NULL ORDER BY vn_id"):
            vern_by_pid.setdefault(r["plant_id"], dict(r))

    # Build 4,163 botanical_rag_profiles + Ayurveda plant RAG chunks
    profile_rows = []
    chunk_rows = []

    plants = [dict(r) for r in src.execute("SELECT * FROM medicinal_plant_master ORDER BY plant_id")]
    for p in plants:
        pid = p["plant_id"]
        sci = p["scientific_name"]
        sci_key = sci.strip().lower()
        common_names: list[str] = []
        for nm in (
            [p["common_name"]]
            + split_clean(p["sanskrit_name"])
            + split_clean(p["telugu_name"], seps=(";", "|"))
        ):
            if nm and nm.strip() and nm.strip().lower() not in {x.lower() for x in common_names}:
                common_names.append(nm.strip())

        props = props_by_pid.get(pid, [])
        chars: list[str] = []
        safety_warnings: list[str] = []
        if p["iucn_red_list_category"]:
            chars.append(f"IUCN Red List: {p['iucn_red_list_category']}")
        if parts_by_pid.get(pid):
            chars.append(f"Parts used: {', '.join(parts_by_pid[pid][:10])}")
        if p["telugu_name"]:
            chars.append(f"Telugu name(s): {p['telugu_name']}")
        if p["sanskrit_name"]:
            chars.append(f"Sanskrit name(s): {p['sanskrit_name'][:180]}")

        for pr in props:
            bits = []
            if pr["rasa"]:
                bits.append(f"Rasa: {pr['rasa']}")
            if pr["guna"]:
                bits.append(f"Guna: {pr['guna']}")
            if pr["virya"]:
                bits.append(f"Virya: {pr['virya']}")
            if pr["vipaka"]:
                bits.append(f"Vipaka: {pr['vipaka']}")
            if pr["dosha_summary"]:
                bits.append(f"Dosha: {pr['dosha_summary']}")
            if pr["karma"]:
                bits.append(f"Karma: {pr['karma']}")
            if pr["amidha_prabhav_raw"]:
                bits.append(f"Amidha prabhav (raw): {pr['amidha_prabhav_raw']}")
            if bits:
                label = f"Dravyaguna ({pr['entity_title']}{' - ' + pr['plant_part_context'] if pr['plant_part_context'] else ''}): "
                chars.append(label + "; ".join(bits))
            if pr["has_conflict_for_species"] and pr["conflict_details"]:
                safety_warnings.append(f"Source property conflict flagged for review: {pr['conflict_details'][:260]}")

        if p["verification_notes"]:
            safety_warnings.append(f"Verification note: {p['verification_notes'][:260]}")

        saf_list = safety_by_pid.get(pid, [])
        contra_bits = []
        for srec in saf_list:
            seg = f"[{srec['severity']}] {srec['entity_name']}: {srec['improper_usage_and_risks']}"
            if srec["contraindications"]:
                seg += f" | Contraindications: {srec['contraindications']}"
            if srec["drug_interactions"]:
                seg += f" | Interactions: {srec['drug_interactions']}"
            contra_bits.append(seg)
            safety_warnings.append(f"[{srec['severity']} SAFETY] {(srec['contraindications'] or srec['improper_usage_and_risks'])[:220]}")
        contra_str = " || ".join(contra_bits)

        mrk_list = markers_by_pid.get(pid, [])
        for mk in mrk_list[:4]:
            tag = f"Marker/Active ({mk['percentage_or_class']}): {mk['marker_or_drug'][:140]}"
            if mk["qa_flag"]:
                tag += f" [QA: {mk['qa_flag'][:120]}]"
                safety_warnings.append(f"Marker QA: {mk['qa_flag'][:200]}")
            chars.append(tag)

        cv_list = consv_by_pid.get(pid, [])
        for cv in cv_list[:3]:
            chars.append(f"Conservation/Trade: {cv['status_category']} — {cv['status_detail']}")

        vn = vern_by_pid.get(pid)
        if vn:
            vn_pairs = [f"{lang.title()}: {vn[lang]}" for lang in ("hindi", "tamil", "malayalam", "kannada", "telugu") if vn.get(lang)]
            if vn_pairs:
                chars.append("Vernacular (Joy 1998): " + "; ".join(vn_pairs[:5]))

        u_list = uses_by_pid.get(pid, [])
        trad_uses_str = (
            f"{', '.join(u_list[:20])}. ({DISCLAIMER})"
            if u_list
            else ""
        )

        f_poly = [f for f in forms_by_pid.get(pid, []) if f["is_single_herb"] == 0]
        f_prep_parts = []
        for f in f_poly[:12]:
            d = f" [{f['dosage_and_anupana'][:90]}]" if f["dosage_and_anupana"] else ""
            q = f" ({f['quantity_original']})" if f["quantity_original"] else ""
            f_prep_parts.append(f"{f['formulation_name']} ({f['formulation_type']}){q}{d}")
        prep_str = "; ".join(f_prep_parts)

        pubmed_articles = []
        for ref in refs_by_pid.get(pid, []):
            pmid = (ref["source_record_id"] or "").replace("PMID:", "").strip()
            pubmed_articles.append({
                "pmid": pmid,
                "title": (ref["citation_text"] or "")[:240],
                "journal": "PubMed / AURVEDHA Research Index",
                "pubdate": str(ref["publication_year"] or ""),
                "url": ref["url_or_doi"] or (f"https://pubmed.ncbi.nlm.nih.gov/{pmid}/" if pmid else ""),
                "abstract_snippet": f"Evidence tier {ref['evidence_tier'] or 'unranked'} (from research.csv).",
                "study_type": f"Tier {ref['evidence_tier']}" if ref["evidence_tier"] else "Indexed study",
                "relevance_note": f"Linked to {sci} in aurvedha_knowledge_db.",
            })

        sources = ["aurvedha_knowledge_db"] + split_clean(p["source_datasets"])
        summary_bits = [f"{sci} (Family: {p['botanical_family'] or 'Unknown'})."]
        if common_names:
            summary_bits.append(f"Names: {', '.join(common_names[:8])}.")
        if p["system_of_medicine"]:
            summary_bits.append(f"Systems: {p['system_of_medicine']}.")
        if f_poly:
            summary_bits.append(f"Found in {len(f_poly)} classical polyherbal formulations.")
        if u_list:
            summary_bits.append(f"{len(u_list)} documented traditional uses.")

        profile_obj = {
            "scientific_name": sci,
            "common_names": common_names[:20],
            "kingdom": p["kingdom"],
            "phylum": None,
            "class_name": p["plant_group"],
            "order": p["botanical_order"],
            "family": p["botanical_family"],
            "genus": p["genus"],
            "growth_form": None,
            "botanical_characteristics": chars[:16],
            "geographic_distribution": [],
            "traditional_uses": trad_uses_str,
            "preparation_methods": prep_str,
            "traditional_routes_of_use": "",
            "contraindications_and_interactions": contra_str,
            "safety_warnings": safety_warnings[:8] + [DISCLAIMER],
            "in_391_catalog": sci_key in in_391,
            "literature_papers": pubmed_articles,
            "external_summary": " ".join(summary_bits),
            "sources": sources,
            "updated_at": now,
        }

        primary_common = p["common_name"] or (common_names[0] if common_names else sci)
        profile_rows.append((sci_key, primary_common, json.dumps(profile_obj, ensure_ascii=False), now))

        # Add rich searchable RAG chunk for Ayurveda-listed species
        if p["is_ayurveda_listed"] == 1 or props or f_poly or u_list:
            content_parts = [f"Plant_ID: {pid} | Scientific: {sci} | Family: {p['botanical_family'] or 'Unknown'}"]
            if p["sanskrit_name"]:
                content_parts.append(f"Sanskrit: {p['sanskrit_name'][:200]}")
            if p["telugu_name"]:
                content_parts.append(f"Telugu: {p['telugu_name']}")
            if p["common_name"]:
                content_parts.append(f"Common: {p['common_name']}")
            if parts_by_pid.get(pid):
                content_parts.append(f"Parts used: {', '.join(parts_by_pid[pid][:12])}")
            for ch in chars:
                if ch.startswith("Dravyaguna"):
                    content_parts.append(ch)
            if trad_uses_str:
                content_parts.append(f"Traditional uses: {trad_uses_str[:450]}")
            if prep_str:
                content_parts.append(f"Classical formulations: {prep_str[:450]}")
            if contra_str:
                content_parts.append(f"Safety/Contraindications/Interactions: {contra_str[:500]}")
            if mrk_list:
                content_parts.append("Markers/Actives: " + "; ".join(f"{m['marker_or_drug'][:90]}" + (" [QA ANOMALY]" if m["qa_flag"] else "") for m in mrk_list[:3]))
            if cv_list:
                content_parts.append("Conservation/Trade: " + "; ".join(f"{c['status_category']} ({c['status_detail']})" for c in cv_list[:2]))
            if safety_warnings:
                content_parts.append(f"QA/Warnings: {' | '.join(safety_warnings[:3])}")
            url = f"https://www.gbif.org/species/{p['gbif_key']}" if p["gbif_key"] else None
            chunk_rows.append((
                f"{PREFIX}plant_{pid}",
                sci_key,
                "aurvedha_knowledge_db",
                f"{sci} ({primary_common}) — Ayurvedic Plant Profile",
                " | ".join(content_parts),
                url,
                now,
            ))

    # Add classical formulations chunks (all 721!)
    ings_by_fid: dict[str, list[str]] = defaultdict(list)
    for r in src.execute("""
        SELECT formulation_id, ingredient_name_original, botanical_name_resolved, plant_part_used, quantity_original
        FROM formulation_ingredients
        ORDER BY formulation_id, COALESCE(ingredient_number, 999)
    """):
        lbl = r["ingredient_name_original"] or r["botanical_name_resolved"] or "[illegible]"
        q = f" {r['quantity_original']}" if r["quantity_original"] else ""
        pt = f" ({r['plant_part_used']})" if r["plant_part_used"] else ""
        ings_by_fid[r["formulation_id"]].append(f"{lbl}{pt}{q}")

    for f in src.execute("SELECT * FROM classical_formulations ORDER BY formulation_id"):
        fid = f["formulation_id"]
        slug_alias = (f["formulation_slug"] or "").replace("-", " ").strip()
        dup_aliases = (f["duplicate_slugs_merged"] or "").replace("|", ", ").replace("-", " ").strip()
        parts = [f"Type: {f['formulation_type']} ({f['dosage_subtype'] or ''}) | Single-herb API: {bool(f['is_single_herb'])}"]
        if slug_alias and slug_alias.lower() != (f["formulation_name"] or "").lower():
            parts.append(f"Also known as: {slug_alias}" + (f", {dup_aliases}" if dup_aliases else ""))
        elif dup_aliases:
            parts.append(f"Also known as: {dup_aliases}")
        if f["classical_source_reference"]:
            parts.append(f"Classical source: {f['classical_source_reference'][:250]}")
        if f["dosage_and_anupana"]:
            parts.append(f"Dosage: {f['dosage_and_anupana'][:250]}")
        if f["preparation_method"]:
            parts.append(f"Preparation/storage: {f['preparation_method'][:350]}")
        if f["traditional_indications"]:
            parts.append(f"Traditional indications: {f['traditional_indications'][:300]}")
        ings = ings_by_fid.get(fid, [])
        if ings:
            parts.append(f"Ingredients ({len(ings)}): {', '.join(ings[:20])}" + ("..." if len(ings) > 20 else ""))
        parts.append(DISCLAIMER)
        src_url = f["source_reference"] if (f["source_reference"] or "").startswith("http") else None
        entity_k = " | ".join(x for x in [(f["formulation_name"] or fid).strip().lower(), slug_alias.lower(), dup_aliases.lower()] if x)
        chunk_rows.append((
            f"{PREFIX}form_{fid}",
            entity_k,
            "aurvedha_formulation_db",
            f"Formulation: {f['formulation_name']} ({f['formulation_type']})",
            " | ".join(parts),
            src_url,
            now,
        ))

    # Add treatment methods & Panchakarma/practice protocol chunks (all 91!)
    for t in src.execute("SELECT * FROM treatment_methods ORDER BY treatment_id"):
        tid = t["treatment_id"]
        parts = [f"Category: {t['category']}"]
        if t["sanskrit_iast"]:
            parts.append(f"Sanskrit: {t['sanskrit_iast']}")
        if t["disease_condition"]:
            parts.append(f"Condition: {t['disease_condition']}")
        parts.append(f"Protocol: {(t['description_or_protocol'] or '')[:700]}")
        if t["duration_or_schedule"]:
            parts.append(f"Duration: {t['duration_or_schedule']}")
        if t["associated_formulations"]:
            parts.append(f"Formulations: {t['associated_formulations']}")
        if t["safety_or_qualification_note"]:
            parts.append(f"Safety: {t['safety_or_qualification_note'][:250]}")
        if t["classical_or_standard_reference"]:
            parts.append(f"Reference: {t['classical_or_standard_reference'][:250]}")
        parts.append(DISCLAIMER)
        src_url = t["source_reference"] if (t["source_reference"] or "").startswith("http") else None
        entity_k = " | ".join(dict.fromkeys(x for x in [
            (t["treatment_name"] or tid).strip().lower(),
            ascii_fold(t["treatment_name"]),
            ascii_fold(t["sanskrit_iast"]),
            ascii_fold(t["source_reference"].split("/")[-2] if "/practice/" in (t["source_reference"] or "") else "").replace("-", " "),
        ] if x))
        ascii_alias = ascii_fold(t["treatment_name"])
        if ascii_alias and ascii_alias not in (t["treatment_name"] or "").lower():
            parts.insert(0, f"ASCII name: {ascii_alias}")
        chunk_rows.append((
            f"{PREFIX}trt_{tid}",
            entity_k,
            "aurvedha_treatment_db",
            f"Treatment Method: {t['treatment_name']} ({t['category']})",
            " | ".join(parts),
            src_url,
            now,
        ))

    # Add standalone safety/interaction RAG chunks (ALL 25 records incl. Triphala!)
    if table_exists(src, "herb_safety_interactions"):
        for srec in src.execute("SELECT * FROM herb_safety_interactions ORDER BY safety_id"):
            sid = srec["safety_id"]
            parts = [
                f"Severity: {srec['severity']} | Category: {srec['safety_category']}",
                f"Risks/Improper usage: {srec['improper_usage_and_risks']}",
            ]
            if srec["contraindications"]:
                parts.append(f"Contraindications: {srec['contraindications']}")
            if srec["drug_interactions"]:
                parts.append(f"Drug interactions: {srec['drug_interactions']}")
            parts.append(f"Source: {srec['source_dataset']} ({srec['source_page']})")
            parts.append(DISCLAIMER)
            ent = (srec["entity_name"] or sid).strip().lower()
            raw_ent = (srec["botanical_raw"] or "").strip().lower()
            entity_k = " | ".join(dict.fromkeys(x for x in [ent, raw_ent] if x))
            chunk_rows.append((
                f"{PREFIX}saf_{sid}",
                entity_k,
                "aurvedha_safety_db",
                f"Safety & Interactions: {srec['entity_name']} [{srec['severity']}]",
                " | ".join(parts),
                None,
                now,
            ))

    # Add extraction / processing / QC / GAP / nutrition chunks
    if table_exists(src, "extraction_processing_and_qc"):
        for pr in src.execute("SELECT * FROM extraction_processing_and_qc ORDER BY proc_id"):
            if pr["domain"] == "CROP_VARIETY_INDIA":
                continue  # keep RAG focused on clinical/processing/QC/pharmacology
            pid_r = pr["proc_id"]
            chunk_rows.append((
                f"{PREFIX}proc_{pid_r}",
                f"{pr['item_name'].strip().lower()} | {pr['domain'].strip().lower()}",
                "aurvedha_qc_db",
                f"{pr['domain']}: {pr['item_name']}",
                f"{pr['summary']} | Ref: {pr['reference_page']} | {DISCLAIMER}",
                None,
                now,
            ))

    # Add biogeographical zones chunks
    if table_exists(src, "biogeographical_zones"):
        for bz in src.execute("SELECT * FROM biogeographical_zones ORDER BY zone_id"):
            chunk_rows.append((
                f"{PREFIX}bio_{bz['zone_id']}",
                f"{bz['zone_name'].strip().lower()} | biogeographical zone",
                "aurvedha_biogeo_db",
                f"India Biogeographical Zone: {bz['zone_name']}",
                f"Known medicinal plants: {bz['known_plant_count']} | Representative species: {bz['representative_species']} | Source: {bz['source_dataset']} ({bz['source_page']})",
                None,
                now,
            ))

    src.close()

    # Single atomic transaction on rust_backend.sqlite
    with dst:
        dst.executemany(
            """
            INSERT INTO botanical_rag_profiles (scientific_name_key, common_name, profile_json, updated_at)
            VALUES (?, ?, ?, ?)
            ON CONFLICT(scientific_name_key) DO UPDATE SET
                common_name = excluded.common_name,
                profile_json = excluded.profile_json,
                updated_at = excluded.updated_at
            """,
            profile_rows,
        )
        dst.executemany(
            """
            INSERT INTO rag_knowledge_chunks (chunk_id, entity_key, source_type, title, content, source_url, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(chunk_id) DO UPDATE SET
                entity_key = excluded.entity_key,
                source_type = excluded.source_type,
                title = excluded.title,
                content = excluded.content,
                source_url = excluded.source_url,
                updated_at = excluded.updated_at
            """,
            chunk_rows,
        )

    tot_prof = dst.execute("SELECT COUNT(*) FROM botanical_rag_profiles").fetchone()[0]
    tot_chunks = dst.execute("SELECT COUNT(*) FROM rag_knowledge_chunks").fetchone()[0]
    conv_cnt = dst.execute("SELECT COUNT(*) FROM conversations").fetchone()[0] if table_exists(dst, "conversations") else 0
    msg_cnt = dst.execute("SELECT COUNT(*) FROM conversation_messages").fetchone()[0] if table_exists(dst, "conversation_messages") else 0
    ext_cnt = dst.execute("SELECT COUNT(*) FROM rag_knowledge_chunks WHERE chunk_id NOT LIKE ?", (f"{PREFIX}%",)).fetchone()[0]
    fk_err = dst.execute("PRAGMA foreign_key_check;").fetchall()
    integ = dst.execute("PRAGMA integrity_check;").fetchone()
    dst.close()

    print(f"[DONE] Upserted {len(profile_rows):,} botanical_rag_profiles (table total: {tot_prof:,})")
    print(f"[DONE] Upserted {len(chunk_rows):,} aurvedha_db_* rag_knowledge_chunks (table total: {tot_chunks:,}; preserved {ext_cnt} existing ext_* chunks)")
    print(f"[SAFE] Preserved conversations={conv_cnt}, messages={msg_cnt} | integrity={integ[0]} | fk_errors={len(fk_err)}")


if __name__ == "__main__":
    main()
