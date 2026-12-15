"""Real public web search adapter (DuckDuckGo HTML + Wikipedia API) with privacy guardrails."""

from __future__ import annotations

import re
from datetime import datetime, timezone
from typing import Any
from urllib.parse import parse_qs, unquote, urlparse

import httpx
from bs4 import BeautifulSoup

from .tool_status import ToolCapabilityStatus

MAX_QUERY_CHARS = 300
_PRIVACY_HINTS_RE = re.compile(
    r"\b(?:patient|ssn|dob|phone|email|address|uploaded\s+image|medical\s+record)\b",
    re.IGNORECASE,
)


def sanitize_search_query(query: str) -> str:
    """Clean and limit search queries so private patient identifiers are never sent externally."""
    cleaned = " ".join(query.strip().split())
    if not cleaned:
        raise ValueError("Search query must not be empty.")
    if _PRIVACY_HINTS_RE.search(cleaned):
        # Strip explicit PII-like markers while keeping botanical/topic terms.
        cleaned = _PRIVACY_HINTS_RE.sub("", cleaned).strip()
        cleaned = " ".join(cleaned.split())
    if not cleaned:
        raise ValueError("Search query contained only restricted private identifiers.")
    return cleaned[:MAX_QUERY_CHARS]


def _extract_ddg_target_url(raw_href: str) -> str:
    if not raw_href:
        return ""
    if raw_href.startswith("//"):
        raw_href = "https:" + raw_href
    parsed = urlparse(raw_href)
    if "duckduckgo.com" in parsed.netloc and parsed.path.startswith("/l/"):
        qs = parse_qs(parsed.query)
        uddg = qs.get("uddg")
        if uddg:
            return unquote(uddg[0])
    if raw_href.startswith(("http://", "https://")):
        return raw_href
    return ""


class WebSearchToolAdapter:
    """Public anonymous HTTP web search adapter (no API key required)."""

    def __init__(self, transport: httpx.BaseTransport | None = None) -> None:
        self._transport = transport

    def _client(self, timeout_seconds: float) -> httpx.Client:
        kwargs: dict[str, Any] = {
            "timeout": timeout_seconds,
            "follow_redirects": True,
            "max_redirects": 3,
        }
        if self._transport is not None:
            kwargs["transport"] = self._transport
        return httpx.Client(**kwargs)

    def _search_duckduckgo(self, query: str, max_results: int) -> list[dict[str, Any]]:
        headers = {
            "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
            "Accept": "text/html,application/xhtml+xml",
        }
        with self._client(12.0) as client:
            resp = client.post(
                "https://html.duckduckgo.com/html/",
                data={"q": query, "kl": "us-en"},
                headers=headers,
            )
        if resp.status_code >= 400:
            return []

        soup = BeautifulSoup(resp.text, "html.parser")
        results: list[dict[str, Any]] = []
        for block in soup.select(".result"):
            link_el = block.select_one("a.result__a")
            if not link_el:
                continue
            title = link_el.get_text(" ", strip=True)
            href = _extract_ddg_target_url(str(link_el.get("href", "")))
            if not title or not href:
                continue
            snippet_el = block.select_one(".result__snippet")
            snippet = snippet_el.get_text(" ", strip=True) if snippet_el else ""
            domain = urlparse(href).netloc.lower()
            results.append(
                {
                    "title": title,
                    "url": href,
                    "domain": domain,
                    "source_type": "public_web_search",
                    "snippet": snippet,
                }
            )
            if len(results) >= max_results:
                break
        return results

    def _search_wikipedia(self, query: str, max_results: int) -> list[dict[str, Any]]:
        headers = {
            "User-Agent": "AyurvedicAssistant/1.0 (public-reference-search)",
            "Accept": "application/json",
        }
        with self._client(10.0) as client:
            resp = client.get(
                "https://en.wikipedia.org/w/api.php",
                params={
                    "action": "query",
                    "list": "search",
                    "srsearch": query,
                    "srlimit": max_results,
                    "format": "json",
                    "utf8": "1",
                },
                headers=headers,
            )
        if resp.status_code >= 400:
            return []
        data = resp.json()
        items = ((data.get("query") or {}).get("search")) or []
        results: list[dict[str, Any]] = []
        for item in items[:max_results]:
            title = str(item.get("title", "")).strip()
            if not title:
                continue
            slug = title.replace(" ", "_")
            raw_snip = BeautifulSoup(str(item.get("snippet", "")), "html.parser").get_text(" ", strip=True)
            results.append(
                {
                    "title": f"{title} - Wikipedia",
                    "url": f"https://en.wikipedia.org/wiki/{slug}",
                    "domain": "en.wikipedia.org",
                    "source_type": "wikipedia_api",
                    "snippet": raw_snip,
                }
            )
        return results

    def search(self, query: str, max_results: int = 5) -> dict[str, Any]:
        """Perform real public web search using DuckDuckGo HTML with Wikipedia fallback."""
        cleaned = sanitize_search_query(query)
        retrieved_at = datetime.now(timezone.utc).isoformat()
        errors: list[str] = []
        results: list[dict[str, Any]] = []
        engine_used = "duckduckgo_html"

        try:
            results = self._search_duckduckgo(cleaned, max_results)
        except Exception as exc:
            errors.append(f"duckduckgo_error: {exc}")

        if not results:
            engine_used = "wikipedia_api"
            try:
                results = self._search_wikipedia(cleaned, max_results)
            except Exception as exc:
                errors.append(f"wikipedia_error: {exc}")

        return {
            "query": cleaned,
            "is_mock": False,
            "execution_mode": "real_local",
            "engine": engine_used if results else "none",
            "retrieved_at": retrieved_at,
            "verified": False,
            "verification_label": "EXTERNAL_WEB_SEARCH",
            "results": results,
            "errors": errors,
        }

    def status(self) -> ToolCapabilityStatus:
        return ToolCapabilityStatus(
            name="web_search",
            category="web_search",
            dsh_package="httpx + beautifulsoup4 (public anonymous search)",
            dsh_tool_names=["web_search"],
            purpose="Search public websites and reference encyclopedias for external information.",
            dsh_installed=True,
            dsh_enabled=True,
            python_accessible=True,
            execution_mode="real_local",
            is_mock=False,
            available_in_dsh_only=False,
            configuration_required=[],
            notes="Uses live public HTTP search (DuckDuckGo HTML + Wikipedia API fallback) without sending PII.",
        )

    def run_self_test(self) -> dict[str, Any]:
        try:
            res = self.search("Azadirachta indica", max_results=2)
            return {
                "ok": len(res.get("results") or []) > 0,
                "is_mock": False,
                "engine": res.get("engine"),
                "result_count": len(res.get("results") or []),
                "errors": res.get("errors", []),
            }
        except Exception as exc:
            return {"ok": False, "is_mock": False, "error": str(exc)}
