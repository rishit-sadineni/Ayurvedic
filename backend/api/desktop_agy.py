"""Desktop compatibility API powered by persistent Antigravity CLI (`agy`) sessions
with pooled HTTP, batched Wikipedia images, overlapped parallel OSM lookups, and TTL caching."""

from __future__ import annotations

import json
import re
import threading
import time
from concurrent.futures import Future, ThreadPoolExecutor
from typing import Any
from urllib.parse import quote_plus

import httpx
from fastapi import APIRouter, HTTPException, Query
from pydantic import BaseModel, Field

from ..knowledge.leaf_catalog import load_species_catalog
from ..llm.agy_service import (
    DEFAULT_AGY_EFFORT,
    DEFAULT_AGY_MODEL,
    AgyAuthRequiredError,
    AgyExecutionError,
    AgyLLMService,
    get_agy_status,
    reset_stream_session,
)

desktop_router = APIRouter(prefix="/api", tags=["desktop-agy"])

_USER_AGENT = "AUSHIQ-Ayurvedic-Assistant/1.0 (https://github.com/rishit-sadineni/Ayurvedic)"
_HTTP_POOL = httpx.Client(
    headers={"User-Agent": _USER_AGENT},
    timeout=httpx.Timeout(4.5, connect=2.0),
    limits=httpx.Limits(max_connections=24, max_keepalive_connections=12),
    follow_redirects=True,
)
_TOOL_EXECUTOR = ThreadPoolExecutor(max_workers=8, thread_name_prefix="aushiq-tool")

# Thread-safe TTL caches
_CACHE_LOCK = threading.Lock()
_IMAGE_CACHE: dict[str, tuple[float, dict[str, str]]] = {}
_IMAGE_TTL_SECS = 3600.0
_LOCATION_CACHE: dict[str, tuple[float, list[dict[str, str]]]] = {}
_LOCATION_TTL_SECS = 1800.0
_AGY_STATUS_CACHE: dict[str, Any] = {"ts": 0.0, "status": None}

# Track which session_keys have already received the system schema prompt
_INITIALIZED_SESSIONS_LOCK = threading.Lock()
_INITIALIZED_SESSIONS: set[str] = set()

_DISEASE_SCHEMA_PROMPT = (
    "You are AUSHIQ, a fast Ayurvedic research assistant with live web search and access to the user's conversation context.\n"
    "For every disease/condition query in this conversation, read the user's message and context (including their consented location if provided), "
    "search the web as needed, and reply with ONLY raw valid JSON (no markdown fences, no commentary) using this schema:\n"
    "{\n"
    '  "diseaseName": "string",\n'
    '  "twoLineSummary": "EXACTLY 2 concise lines describing this disease only",\n'
    '  "location": "ONLY a real geographical city, town, district, or area explicitly stated by the user or in user context; otherwise MUST be empty string \\"\\". NEVER put a disease, symptom, or non-place phrase here.",\n'
    '  "plants": [\n'
    '    {"commonName": "string", "scientificName": "string", "sanskritName": "string", '
    '"preparationMethods": ["concise bullet"], "caution": "one short line"}\n'
    "  ],\n"
    '  "medicines": [\n'
    '    {"name": "classical Ayurvedic medicine", "form": "powder/decoction/oil/tablet", '
    '"availability": "where sold", "url": "real http/https URL from search or empty string"}\n'
    "  ],\n"
    '  "sources": [{"title": "string", "url": "real http/https URL"}],\n'
    '  "disclaimer": "One-line educational medical disclaimer"\n'
    "}\n"
    "Return 2-4 medicinal plants traditionally used for supportive care. Never fabricate URLs or street addresses."
)


class DesktopDiseaseFlowRequest(BaseModel):
    query: str = Field(..., min_length=2)
    location: str | None = None
    language: str = "en"
    conversation_id: str | None = None


class DesktopChatRequest(BaseModel):
    message: str = Field(..., min_length=1)
    conversation_id: str | None = None
    language: str = "en"


class DesktopPlantChatRequest(BaseModel):
    plant_name: str = Field(..., min_length=1)
    scientific_name: str | None = None
    question: str = Field(..., min_length=1)
    conversation_id: str | None = None
    language: str = "en"
    model: str | None = None


_PLANT_DEFAULT_MODEL = "gemini-helium-low"
_PLANT_SYSTEM_PROMPT = (
    "You are AUSHIQ Botanical Research Desk — a dedicated Ayurvedic phytochemistry, monograph, "
    "and clinical-evidence assistant for the Explore Plants section.\n"
    "Answer questions strictly about the specified medicinal plant using accurate botanical, "
    "Dravyaguna (Rasa/Guna/Virya/Vipaka), preparation, safety/contraindication, and research details. "
    "Keep answers clear, concise, well-structured, and never fabricate citations or URLs."
)


def _normalize_session_key(conversation_id: str | None) -> str:
    cleaned = (conversation_id or "").strip()
    return cleaned if cleaned else "default"


def _verify_real_place(candidate: str) -> str:
    """Verify via OpenStreetMap Nominatim that an LLM-extracted location is a real geographical place."""
    cleaned = candidate.strip()
    if not cleaned:
        return ""
    try:
        resp = _HTTP_POOL.get(
            "https://nominatim.openstreetmap.org/search",
            params={
                "q": cleaned,
                "format": "jsonv2",
                "limit": "1",
            },
        )
        items = resp.json()
        if isinstance(items, list) and items:
            first = items[0]
            cls = str(first.get("class") or "").lower()
            typ = str(first.get("type") or "").lower()
            if cls in {"boundary", "place"} or typ in {
                "city",
                "town",
                "village",
                "suburb",
                "neighbourhood",
                "administrative",
                "state",
                "county",
                "district",
                "municipality",
            }:
                return cleaned
    except Exception:
        pass
    return ""


def _fetch_plant_images_batch(plant_names: list[str]) -> tuple[dict[str, dict[str, str]], int]:
    """Fetch plant thumbnails for ALL plants in ONE batched Wikipedia API call + TTL cache.
    Returns (mapping[lowercase_name -> {thumb_url, page_url, title}], cache_hits)."""
    result: dict[str, dict[str, str]] = {}
    missing: list[str] = []
    cache_hits = 0
    now = time.monotonic()

    with _CACHE_LOCK:
        for raw in plant_names:
            name = raw.strip()
            if not name:
                continue
            key = name.lower()
            cached = _IMAGE_CACHE.get(key)
            if cached and (now - cached[0]) < _IMAGE_TTL_SECS:
                result[key] = cached[1]
                cache_hits += 1
            else:
                missing.append(name)

    if not missing:
        return result, cache_hits

    # Deduplicate preserving order
    unique_missing = list(dict.fromkeys(missing))
    try:
        wp_resp = _HTTP_POOL.get(
            "https://en.wikipedia.org/w/api.php",
            params={
                "action": "query",
                "titles": "|".join(unique_missing),
                "prop": "pageimages|info",
                "inprop": "url",
                "pithumbsize": "640",
                "redirects": "1",
                "format": "json",
            },
        )
        query_block = (wp_resp.json().get("query") or {})
        pages = query_block.get("pages") or {}
        # Map redirects & normalizations back to requested titles
        alias_map: dict[str, str] = {}
        for item in query_block.get("normalized") or []:
            alias_map[str(item.get("to") or "").lower()] = str(item.get("from") or "").lower()
        for item in query_block.get("redirects") or []:
            alias_map[str(item.get("to") or "").lower()] = str(item.get("from") or "").lower()

        by_title_lower: dict[str, dict[str, str]] = {}
        for page in pages.values():
            title = str(page.get("title") or "")
            thumb = (page.get("thumbnail") or {}).get("source") or ""
            if thumb:
                by_title_lower[title.lower()] = {
                    "thumb_url": str(thumb),
                    "page_url": str(page.get("fullurl") or ""),
                    "title": title,
                }

        def _resolve_requested(req_name: str) -> dict[str, str] | None:
            k = req_name.lower()
            if k in by_title_lower:
                return by_title_lower[k]
            for dest, src in alias_map.items():
                if src == k and dest in by_title_lower:
                    return by_title_lower[dest]
                # handle chained normalization -> redirect
                if src in alias_map and alias_map[src] == k and dest in by_title_lower:
                    return by_title_lower[dest]
            return None

        still_missing: list[str] = []
        with _CACHE_LOCK:
            for req_name in unique_missing:
                hit = _resolve_requested(req_name)
                if hit:
                    result[req_name.lower()] = hit
                    _IMAGE_CACHE[req_name.lower()] = (now, hit)
                else:
                    still_missing.append(req_name)
    except Exception:
        still_missing = unique_missing

    # Fallback Commons search in parallel ONLY for titles missing from batch Wikipedia
    if still_missing:
        def _commons_one(plant: str) -> tuple[str, dict[str, str] | None]:
            try:
                r = _HTTP_POOL.get(
                    "https://commons.wikimedia.org/w/api.php",
                    params={
                        "action": "query",
                        "generator": "search",
                        "gsrnamespace": "6",
                        "gsrlimit": "2",
                        "gsrsearch": f"{plant} plant",
                        "prop": "imageinfo",
                        "iiprop": "url|mime",
                        "iiurlwidth": "640",
                        "format": "json",
                    },
                )
                pages = ((r.json().get("query") or {}).get("pages")) or {}
                for page in pages.values():
                    infos = page.get("imageinfo") or []
                    if not infos:
                        continue
                    info = infos[0]
                    mime = str(info.get("mime") or "")
                    if not any(mime.startswith(p) for p in ("image/jpeg", "image/png", "image/webp")):
                        continue
                    thumb = str(info.get("thumburl") or info.get("url") or "")
                    if thumb:
                        return plant, {
                            "thumb_url": thumb,
                            "page_url": str(info.get("descriptionurl") or ""),
                            "title": str(page.get("title") or "").removeprefix("File:"),
                        }
            except Exception:
                pass
            return plant, None

        futures = [_TOOL_EXECUTOR.submit(_commons_one, p) for p in still_missing]
        with _CACHE_LOCK:
            for f in futures:
                plant, hit = f.result()
                if hit:
                    result[plant.lower()] = hit
                    _IMAGE_CACHE[plant.lower()] = (now, hit)

    return result, cache_hits


def _search_osm_single(place_query: str, location: str, limit: int = 4) -> tuple[list[dict[str, str]], bool]:
    cache_key = f"{place_query.lower()}::{location.lower()}::{limit}"
    now = time.monotonic()
    with _CACHE_LOCK:
        cached = _LOCATION_CACHE.get(cache_key)
        if cached and (now - cached[0]) < _LOCATION_TTL_SECS:
            return cached[1], True

    out: list[dict[str, str]] = []
    try:
        resp = _HTTP_POOL.get(
            "https://nominatim.openstreetmap.org/search",
            params={
                "q": f"{place_query} {location}".strip(),
                "format": "jsonv2",
                "limit": str(limit),
            },
        )
        items = resp.json()
        if isinstance(items, list):
            for item in items:
                display = str(item.get("display_name") or "").strip()
                if not display:
                    continue
                name = str(item.get("name") or "").strip() or display.split(",")[0].strip()
                lat = str(item.get("lat") or "")
                lon = str(item.get("lon") or "")
                maps_url = (
                    f"https://www.google.com/maps/search/?api=1&query={lat},{lon}"
                    if lat and lon
                    else f"https://www.google.com/maps/search/?api=1&query={quote_plus(display)}"
                )
                osm_url = (
                    f"https://www.openstreetmap.org/?mlat={lat}&mlon={lon}#map=16/{lat}/{lon}"
                    if lat and lon
                    else ""
                )
                out.append(
                    {
                        "name": name,
                        "address": display,
                        "lat": lat,
                        "lon": lon,
                        "mapsUrl": maps_url,
                        "osmUrl": osm_url,
                    }
                )
    except Exception:
        pass

    with _CACHE_LOCK:
        _LOCATION_CACHE[cache_key] = (now, out)
    return out, False


def _search_all_locations_parallel(location: str) -> tuple[list[dict[str, str]], int, float]:
    """Run pharmacy, nursery, and botanical garden lookups concurrently in parallel."""
    t0 = time.perf_counter()
    if not location.strip():
        return [], 0, 0.0

    jobs = [
        ("pharmacy", "Ayurvedic pharmacy", 4),
        ("nursery", "plant nursery", 4),
        ("botanical_garden", "botanical garden", 2),
    ]
    futures: list[tuple[str, Future[tuple[list[dict[str, str]], bool]]]] = [
        (cat, _TOOL_EXECUTOR.submit(_search_osm_single, pq, location, lim))
        for cat, pq, lim in jobs
    ]

    out: list[dict[str, str]] = []
    cache_hits = 0
    seen_addresses: set[str] = set()
    for cat, fut in futures:
        places, hit = fut.result()
        if hit:
            cache_hits += 1
        for p in places:
            addr_key = p["address"].lower()
            if addr_key in seen_addresses:
                continue
            seen_addresses.add(addr_key)
            out.append({**p, "category": cat})

    elapsed_ms = round((time.perf_counter() - t0) * 1000.0, 2)
    return out, cache_hits, elapsed_ms


def _extract_json_object(raw: str) -> dict[str, Any] | None:
    cleaned = raw.strip()
    if cleaned.startswith("```"):
        cleaned = re.sub(r"^```(?:json)?\s*", "", cleaned)
        cleaned = re.sub(r"\s*```$", "", cleaned)
    try:
        val = json.loads(cleaned)
        return val if isinstance(val, dict) else None
    except json.JSONDecodeError:
        start = cleaned.find("{")
        end = cleaned.rfind("}")
        if start != -1 and end > start:
            try:
                val = json.loads(cleaned[start : end + 1])
                return val if isinstance(val, dict) else None
            except json.JSONDecodeError:
                return None
    return None


@desktop_router.get("/health", summary="Desktop health & AGY CLI runtime status")
def desktop_health() -> dict[str, Any]:
    now = time.monotonic()
    agy = _AGY_STATUS_CACHE.get("status")
    if agy is None or (now - float(_AGY_STATUS_CACHE.get("ts", 0.0))) > 120.0:
        agy = get_agy_status()
        _AGY_STATUS_CACHE["status"] = agy
        _AGY_STATUS_CACHE["ts"] = now
    return {
        "status": "ok",
        "backend": "python-fastapi-agy",
        "version": "1.1.0",
        "models_ready": {
            "agy_cli_installed": agy.installed,
            "agy_authenticated": agy.authenticated,
            "gemini_configured": agy.gemini_api_key_present,
        },
        "agy_status": agy.model_dump(),
        "datasets_ready": {
            "plant_species": len(load_species_catalog()),
        },
    }


@desktop_router.get("/assistant/verify-location", summary="Verify whether a location string is a real geographical place")
def desktop_verify_location(q: str = Query(..., min_length=1)) -> dict[str, Any]:
    verified = _verify_real_place(q)
    return {"valid": bool(verified), "location": verified}


@desktop_router.post("/assistant/reset", summary="Reset a persistent AGY conversation session")
def desktop_reset_session(conversation_id: str | None = Query(default=None)) -> dict[str, Any]:
    if conversation_id:
        key = _normalize_session_key(conversation_id)
        cleared = reset_stream_session(key)
        with _INITIALIZED_SESSIONS_LOCK:
            _INITIALIZED_SESSIONS.discard(key)
    else:
        cleared = reset_stream_session(None)
        with _INITIALIZED_SESSIONS_LOCK:
            _INITIALIZED_SESSIONS.clear()
    return {"cleared": cleared}


@desktop_router.post("/chat", summary="General chat over a persistent AGY CLI session")
def desktop_chat(payload: DesktopChatRequest) -> dict[str, Any]:
    service = AgyLLMService()
    session_key = _normalize_session_key(payload.conversation_id)
    with _INITIALIZED_SESSIONS_LOCK:
        reused = session_key in _INITIALIZED_SESSIONS
    try:
        result = service.invoke_persistent(
            payload.message,
            session_key=session_key,
            model=DEFAULT_AGY_MODEL,
            effort=DEFAULT_AGY_EFFORT,
            timeout_seconds=120,
            agent_name="DesktopAgyChat",
        )
        with _INITIALIZED_SESSIONS_LOCK:
            _INITIALIZED_SESSIONS.add(session_key)
    except AgyAuthRequiredError as exc:
        raise HTTPException(status_code=401, detail=str(exc)) from exc
    except AgyExecutionError as exc:
        raise HTTPException(status_code=503, detail=str(exc)) from exc

    return {
        "reply": result.response,
        "conversation_id": result.conversation_id or session_key,
        "session_reused": reused,
        "duration_ms": result.duration_ms,
        "sources": [],
    }


@desktop_router.post(
    "/plants/chat",
    summary="Separate dedicated AGY LLM session for Explore Plants research chat",
)
def desktop_plant_chat(payload: DesktopPlantChatRequest) -> dict[str, Any]:
    t0 = time.perf_counter()
    service = AgyLLMService()
    plant_slug = re.sub(r"[^a-z0-9]+", "_", (payload.scientific_name or payload.plant_name).lower()).strip("_")
    raw_cid = _normalize_session_key(payload.conversation_id)
    session_key = f"plant_explorer::{plant_slug}::{raw_cid}"
    chosen_model = (payload.model or "").strip() or _PLANT_DEFAULT_MODEL

    with _INITIALIZED_SESSIONS_LOCK:
        is_reused = session_key in _INITIALIZED_SESSIONS

    plant_label = (
        f"{payload.plant_name} ({payload.scientific_name})"
        if payload.scientific_name
        else payload.plant_name
    )

    if not is_reused:
        prompt = (
            f"{_PLANT_SYSTEM_PROMPT}\n"
            f"Focal plant: {plant_label}\n"
            f"Language: {payload.language}\n"
            f"User question: {payload.question}"
        )
    else:
        prompt = (
            f"Focal plant: {plant_label} | Language: {payload.language}\n"
            f"Follow-up question: {payload.question}"
        )

    try:
        res = service.invoke_persistent(
            prompt,
            session_key=session_key,
            model=chosen_model,
            effort=DEFAULT_AGY_EFFORT,
            timeout_seconds=120,
            agent_name="ExplorePlantsDedicatedLLM",
        )
        with _INITIALIZED_SESSIONS_LOCK:
            _INITIALIZED_SESSIONS.add(session_key)
    except AgyAuthRequiredError as exc:
        raise HTTPException(status_code=401, detail=str(exc)) from exc
    except AgyExecutionError as exc:
        raise HTTPException(status_code=503, detail=str(exc)) from exc

    total_ms = round((time.perf_counter() - t0) * 1000.0, 2)
    return {
        "reply": res.response,
        "conversation_id": res.conversation_id or session_key,
        "session_key": session_key,
        "session_reused": is_reused,
        "model": f"agy ({res.model or chosen_model})",
        "duration_ms": total_ms,
        "sources": [],
    }


@desktop_router.post(
    "/plants/chat/reset",
    summary="Reset only the dedicated Explore Plants AGY chat session",
)
def desktop_plant_chat_reset(
    plant_name: str = Query(..., min_length=1),
    conversation_id: str | None = Query(default=None),
) -> dict[str, Any]:
    plant_slug = re.sub(r"[^a-z0-9]+", "_", plant_name.lower()).strip("_")
    raw_cid = _normalize_session_key(conversation_id)
    session_key = f"plant_explorer::{plant_slug}::{raw_cid}"
    cleared = reset_stream_session(session_key)
    with _INITIALIZED_SESSIONS_LOCK:
        _INITIALIZED_SESSIONS.discard(session_key)
    return {"cleared": cleared, "session_key": session_key}


@desktop_router.post(
    "/assistant/disease-flow",
    summary="5-step disease flow over a persistent AGY CLI session with batched/parallel tools",
)
def desktop_disease_flow(payload: DesktopDiseaseFlowRequest) -> dict[str, Any]:
    t_total = time.perf_counter()
    service = AgyLLMService()
    session_key = _normalize_session_key(payload.conversation_id)
    explicit_loc = (payload.location or "").strip()

    # Always verify candidate location via OpenStreetMap Nominatim so stale/invalid
    # values (e.g. a previously saved disease phrase) are never treated as real places.
    verified_explicit = _verify_real_place(explicit_loc) if explicit_loc else ""
    loc_future: Future[tuple[list[dict[str, str]], int, float]] | None = None
    if verified_explicit:
        loc_future = _TOOL_EXECUTOR.submit(_search_all_locations_parallel, verified_explicit)

    with _INITIALIZED_SESSIONS_LOCK:
        is_initialized = session_key in _INITIALIZED_SESSIONS

    user_context = (
        f"Language: {payload.language}\n"
        f"Consented saved location from user profile/cookie: {verified_explicit or 'not provided'}\n"
        f"User message: {payload.query}"
    )

    if not is_initialized:
        prompt = f"{_DISEASE_SCHEMA_PROMPT}\n\n{user_context}"
    else:
        prompt = (
            f"{user_context}\n"
            "Use our existing conversation context and reply with ONLY raw JSON matching the exact same schema. "
            "Set `location` ONLY to a real geographical city/area from the user message or saved location context, else empty string."
        )

    t_agy = time.perf_counter()
    try:
        res = service.invoke_persistent(
            prompt,
            session_key=session_key,
            model=DEFAULT_AGY_MODEL,
            effort=DEFAULT_AGY_EFFORT,
            timeout_seconds=120,
            agent_name="DesktopAgyDiseaseFlow",
        )
        with _INITIALIZED_SESSIONS_LOCK:
            _INITIALIZED_SESSIONS.add(session_key)
    except AgyAuthRequiredError as exc:
        raise HTTPException(status_code=401, detail=str(exc)) from exc
    except AgyExecutionError as exc:
        raise HTTPException(status_code=503, detail=str(exc)) from exc
    agy_ms = round((time.perf_counter() - t_agy) * 1000.0, 2)

    parsed = _extract_json_object(res.response) or {
        "diseaseName": payload.query,
        "twoLineSummary": " ".join(res.response.splitlines()[:2]).strip() or res.response[:260],
        "location": verified_explicit,
        "plants": [],
        "medicines": [],
        "sources": [],
        "disclaimer": "Educational Ayurvedic support only — not a medical diagnosis. Consult a qualified doctor.",
    }

    # Batched Wikipedia image lookup (ONE HTTP call for ALL plants + 1h TTL cache!)
    t_img = time.perf_counter()
    raw_plants = [p for p in (parsed.get("plants") or []) if isinstance(p, dict)]
    lookup_names = [
        str(p.get("scientificName") or p.get("commonName") or "").strip()
        for p in raw_plants
        if not str(p.get("imageUrl") or "").strip()
    ]
    image_map, img_cache_hits = _fetch_plant_images_batch(lookup_names)
    img_ms = round((time.perf_counter() - t_img) * 1000.0, 2)

    plants_out: list[dict[str, Any]] = []
    for p in raw_plants:
        sci = str(p.get("scientificName") or "").strip()
        common = str(p.get("commonName") or "").strip()
        img_url = str(p.get("imageUrl") or "").strip()
        img_src = str(p.get("imageSourceUrl") or "").strip()
        if not img_url:
            hit = image_map.get(sci.lower()) or image_map.get(common.lower())
            if hit:
                img_url = hit["thumb_url"]
                img_src = hit["page_url"]
        plants_out.append(
            {
                "commonName": common or sci,
                "scientificName": sci,
                "sanskritName": str(p.get("sanskritName") or ""),
                "imageUrl": img_url,
                "imageSourceUrl": img_src,
                "preparationMethods": list(p.get("preparationMethods") or []),
                "caution": str(p.get("caution") or ""),
            }
        )

    # Trust the LLM's contextual extraction; always verify via OSM Nominatim
    llm_loc = str(parsed.get("location") or "").strip()
    if llm_loc and verified_explicit and llm_loc.lower() == verified_explicit.lower():
        effective_loc = verified_explicit
    elif llm_loc:
        effective_loc = _verify_real_place(llm_loc)
    else:
        effective_loc = verified_explicit

    locations_out: list[dict[str, str]] = []
    loc_cache_hits = 0
    loc_ms = 0.0
    if loc_future is not None and effective_loc and effective_loc.lower() == verified_explicit.lower():
        locations_out, loc_cache_hits, loc_ms = loc_future.result()
    elif effective_loc:
        locations_out, loc_cache_hits, loc_ms = _search_all_locations_parallel(effective_loc)

    total_ms = round((time.perf_counter() - t_total) * 1000.0, 2)
    tools_used: list[dict[str, Any]] = [
        {
            "tool": "agy_persistent_stream",
            "args": {"session_key": session_key, "reused": is_initialized, "model": res.model},
            "summary": f"{'REUSED' if is_initialized else 'NEW'} session · {agy_ms:.0f} ms",
        },
        {
            "tool": "wikipedia_images_batch",
            "args": {"count": len(lookup_names)},
            "summary": f"{len([p for p in plants_out if p['imageUrl']])}/{len(plants_out)} images · {img_cache_hits} cached · {img_ms:.0f} ms",
        },
    ]
    if effective_loc:
        tools_used.append(
            {
                "tool": "osm_locations_parallel",
                "args": {"location": effective_loc, "overlapped_with_agy": loc_future is not None},
                "summary": f"{len(locations_out)} places · {loc_cache_hits}/3 cached · {loc_ms:.0f} ms",
            }
        )

    parsed["plants"] = plants_out
    parsed["locations"] = locations_out
    parsed["location"] = effective_loc
    parsed["toolsUsed"] = tools_used
    parsed["model"] = f"agy ({res.model or DEFAULT_AGY_MODEL})"
    parsed["conversationId"] = res.conversation_id or session_key
    parsed["sessionReused"] = is_initialized
    parsed["timingsMs"] = {
        "totalMs": total_ms,
        "agyMs": agy_ms,
        "imageLookupMs": img_ms,
        "locationLookupMs": loc_ms,
        "imageCacheHits": img_cache_hits,
        "locationCacheHits": loc_cache_hits,
        "overlappedLocations": loc_future is not None,
    }
    return parsed
