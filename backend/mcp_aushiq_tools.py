#!/usr/bin/env python3
"""Minimal stdio MCP server exposing real AUSHIQ tools directly to the `agy` CLI agent.

Tools exposed (no hardcoded disease/location rules):
- lookup_herb_catalog(query)
- search_plant_images(plant_names)
- search_locations(location)
- verify_real_place(candidate)
"""

from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any

PROJECT_ROOT = Path(__file__).resolve().parents[1]
if str(PROJECT_ROOT) not in sys.path:
    sys.path.insert(0, str(PROJECT_ROOT))

from backend.api.desktop_agy import (
    _fetch_plant_images_batch,
    _search_all_locations_parallel,
    _verify_real_place,
)
from backend.knowledge.leaf_catalog import load_species_catalog

TOOLS_SCHEMA = [
    {
        "name": "lookup_herb_catalog",
        "description": "Search the local 391-species Ayurvedic medicinal plant catalog by plant name, disease, or use.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "query": {"type": "string", "description": "Plant name, symptom, or condition to search"}
            },
            "required": ["query"],
        },
    },
    {
        "name": "search_plant_images",
        "description": "Batch-fetch real licensed plant photos from Wikipedia/Wikimedia Commons for a list of plant names.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "plant_names": {
                    "type": "array",
                    "items": {"type": "string"},
                    "description": "Scientific or common plant names",
                }
            },
            "required": ["plant_names"],
        },
    },
    {
        "name": "search_locations",
        "description": "Find real Ayurvedic pharmacies, plant nurseries, and botanical gardens in a geographical location via OpenStreetMap Nominatim.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "location": {"type": "string", "description": "Real city, town, district, or area name"}
            },
            "required": ["location"],
        },
    },
    {
        "name": "verify_real_place",
        "description": "Verify whether a string is a real geographical place on OpenStreetMap before using it as a location.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "candidate": {"type": "string", "description": "Candidate location string"}
            },
            "required": ["candidate"],
        },
    },
]


def _call_tool(name: str, args: dict[str, Any]) -> dict[str, Any]:
    if name == "lookup_herb_catalog":
        q = str(args.get("query") or "").strip().lower()
        species = load_species_catalog()
        matches = []
        for row in species:
            haystack = " ".join(str(row.get(k) or "") for k in ("common_name", "scientific_name", "medicinal_uses", "health_conditions")).lower()
            if q and q in haystack:
                matches.append(
                    {
                        "common_name": row.get("common_name"),
                        "scientific_name": row.get("scientific_name"),
                        "medicinal_uses": row.get("medicinal_uses"),
                        "health_conditions": row.get("health_conditions"),
                    }
                )
            if len(matches) >= 6:
                break
        return {"count": len(matches), "matches": matches}

    if name == "search_plant_images":
        names = [str(n) for n in (args.get("plant_names") or []) if str(n).strip()]
        img_map, cache_hits = _fetch_plant_images_batch(names)
        return {"images": img_map, "cache_hits": cache_hits}

    if name == "search_locations":
        loc = str(args.get("location") or "").strip()
        verified = _verify_real_place(loc)
        if not verified:
            return {"valid_location": False, "places": []}
        places, cache_hits, elapsed_ms = _search_all_locations_parallel(verified)
        return {
            "valid_location": True,
            "location": verified,
            "places": places,
            "cache_hits": cache_hits,
            "elapsed_ms": elapsed_ms,
        }

    if name == "verify_real_place":
        cand = str(args.get("candidate") or "").strip()
        verified = _verify_real_place(cand)
        return {"valid": bool(verified), "location": verified}

    raise ValueError(f"Unknown tool: {name}")


def _send(obj: dict[str, Any]) -> None:
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()


def main() -> None:
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except json.JSONDecodeError:
            continue

        req_id = req.get("id")
        method = req.get("method")
        params = req.get("params") or {}

        if method == "initialize":
            _send(
                {
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "protocolVersion": "2024-11-05",
                        "capabilities": {"tools": {}},
                        "serverInfo": {"name": "aushiq-tools", "version": "1.0.0"},
                    },
                }
            )
        elif method == "notifications/initialized":
            continue
        elif method == "tools/list":
            _send({"jsonrpc": "2.0", "id": req_id, "result": {"tools": TOOLS_SCHEMA}})
        elif method == "tools/call":
            try:
                out = _call_tool(str(params.get("name") or ""), params.get("arguments") or {})
                _send(
                    {
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "result": {
                            "content": [{"type": "text", "text": json.dumps(out)}],
                            "isError": False,
                        },
                    }
                )
            except Exception as exc:
                _send(
                    {
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "result": {
                            "content": [{"type": "text", "text": json.dumps({"error": str(exc)})}],
                            "isError": True,
                        },
                    }
                )
        elif req_id is not None:
            _send(
                {
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "error": {"code": -32601, "message": f"Method not found: {method}"},
                }
            )


if __name__ == "__main__":
    main()
