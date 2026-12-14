"""Web search adapter: probes DSH web_search availability and provides a clearly labelled MOCK fallback."""

from __future__ import annotations

from datetime import datetime, timezone
from typing import Any

from .tool_status import ToolCapabilityStatus, inspect_dsh_environment

MOCK_SEARCH_CATALOG = [
    {
        "title": "[MOCK] Azadirachta indica (Neem) - NCCIH / NIH Herbs at a Glance",
        "url": "https://www.nccih.nih.gov/health/neem",
        "source_type": "government_health_portal",
        "snippet": (
            "MOCK SEARCH RESULT: Public overview placeholder for Neem research. "
            "Requires live DSH web_search or manual retrieval for real literature."
        ),
    },
    {
        "title": "[MOCK] Curcuma longa (Turmeric) - PubMed / PMC Reference Portal",
        "url": "https://www.ncbi.nlm.nih.gov/pmc/",
        "source_type": "scientific_database",
        "snippet": (
            "MOCK SEARCH RESULT: Placeholder scientific literature pointer for Curcuma longa. "
            "Not verified against Dataset 4."
        ),
    },
    {
        "title": "[MOCK] Ocimum tenuiflorum (Tulsi) - Ministry of AYUSH Research Portal",
        "url": "https://ayush.gov.in/",
        "source_type": "government_ayush_portal",
        "snippet": (
            "MOCK SEARCH RESULT: Placeholder government reference pointer for Tulsi research."
        ),
    },
]


class WebSearchToolAdapter:
    """Adapter for DSH web_search (DSH-only when configured; MOCK fallback offline)."""

    def is_live_dsh_search_available(self) -> bool:
        env = inspect_dsh_environment()
        return (
            env["dsh_runtime_ready"]
            and env["dsh_python_sdk_installed"]
            and env["deepseek_api_key_present"]
        )

    def search(self, query: str, max_results: int = 3) -> dict[str, Any]:
        """Search via live DSH if configured, otherwise return clearly labelled MOCK results."""
        cleaned = query.strip()
        if not cleaned:
            raise ValueError("Search query must not be empty.")

        if self.is_live_dsh_search_available():
            # Live SDK bridge would execute `dsh --profile ayurvedic-test` here.
            return {
                "query": cleaned,
                "is_mock": False,
                "execution_mode": "dsh_only",
                "results": [],
                "retrieved_at": datetime.now(timezone.utc).isoformat(),
                "verified": False,
                "verification_label": "UNVERIFIED_EXTERNAL_SEARCH",
                "note": "Live DSH SDK invocation not wired in offline test harness.",
            }

        q_lower = cleaned.lower()
        matched = [
            item
            for item in MOCK_SEARCH_CATALOG
            if any(tok in item["title"].lower() or tok in item["snippet"].lower() for tok in q_lower.split())
        ]
        results = (matched or MOCK_SEARCH_CATALOG)[:max_results]
        return {
            "query": cleaned,
            "is_mock": True,
            "execution_mode": "mock",
            "dsh_live_available": False,
            "reason": (
                "DSH web_search (@deepseek-ai/dsh-web-search-deepseek) is available only inside a built DSH "
                "runtime with DEEPSEEK_API_KEY configured."
            ),
            "retrieved_at": datetime.now(timezone.utc).isoformat(),
            "verified": False,
            "verification_label": "MOCK_UNVERIFIED_SEARCH_RESULTS",
            "results": results,
        }

    def status(self) -> ToolCapabilityStatus:
        env = inspect_dsh_environment()
        live = self.is_live_dsh_search_available()
        missing: list[str] = []
        if not env["dsh_runtime_ready"]:
            missing.append("Build DSH ('pnpm install && pnpm run build' in deepseek-harness).")
        if not env["dsh_python_sdk_installed"]:
            missing.append("Install deepseek-harness-sdk from deepseek-harness/python/sdk.")
        if not env["deepseek_api_key_present"]:
            missing.append("Configure DEEPSEEK_API_KEY or DeepSeek account sign-in.")
        return ToolCapabilityStatus(
            name="web_search",
            category="web_search",
            dsh_package="@deepseek-ai/dsh-tool-web + @deepseek-ai/dsh-web-search-deepseek",
            dsh_tool_names=["web_search"],
            purpose="Search scientific, government, and university sources for medicinal plant research.",
            dsh_installed=env["dsh_runtime_ready"],
            dsh_enabled=env["dsh_profile_configured"] and env["deepseek_api_key_present"],
            python_accessible=False,
            execution_mode="dsh_only" if env["dsh_runtime_ready"] else "mock",
            is_mock=not live,
            available_in_dsh_only=True,
            configuration_required=missing,
            notes=(
                "DSH web_search runs only inside DSH sessions with DeepSeek credentials. "
                "Python backend provides a clearly labelled MOCK search adapter for offline workflow testing."
            ),
        )

    def run_self_test(self) -> dict[str, Any]:
        res = self.search("Azadirachta indica neem")
        return {
            "ok": True,
            "live_available": self.is_live_dsh_search_available(),
            "is_mock": res["is_mock"],
            "result_count": len(res["results"]),
            "verification_label": res["verification_label"],
        }
