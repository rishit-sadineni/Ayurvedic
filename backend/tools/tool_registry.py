"""Central registry aggregating all DSH-aligned tool adapters and their live/mock status."""

from __future__ import annotations

from functools import lru_cache
from typing import Any

from .browser_tool import BrowserToolAdapter
from .filesystem_tool import FilesystemToolAdapter
from .mcp_tool import McpToolAdapter
from .terminal_tool import TerminalToolAdapter
from .tool_status import ToolCapabilityStatus, inspect_dsh_environment
from .web_search_tool import WebSearchToolAdapter
from .website_reader_tool import WebsiteReaderToolAdapter


class ToolRegistry:
    """Registry exposing real local adapters, DSH environment facts, and labelled mock fallbacks."""

    def __init__(self) -> None:
        self.filesystem = FilesystemToolAdapter()
        self.terminal = TerminalToolAdapter()
        self.browser = BrowserToolAdapter()
        self.web_search = WebSearchToolAdapter()
        self.website_reader = WebsiteReaderToolAdapter()
        self.mcp = McpToolAdapter()
        self._last_results: dict[str, dict[str, Any]] = {}

    def adapters(self) -> dict[str, Any]:
        return {
            "filesystem": self.filesystem,
            "terminal": self.terminal,
            "browser": self.browser,
            "web_search": self.web_search,
            "website_reader": self.website_reader,
            "mcp": self.mcp,
        }

    def get_all_statuses(self) -> list[ToolCapabilityStatus]:
        """Return current capability statuses, including last recorded self-test outcomes."""
        statuses: list[ToolCapabilityStatus] = []
        for name, adapter in self.adapters().items():
            st = adapter.status()
            if name in self._last_results:
                res = self._last_results[name]
                if st.is_mock:
                    st.last_test_status = "mock_only" if res.get("ok") else "failed"
                else:
                    st.last_test_status = "passed" if res.get("ok") else "failed"
                st.last_test_detail = str(res)
            statuses.append(st)
        return statuses

    def run_all_self_tests(self) -> dict[str, Any]:
        """Execute harmless self-checks for every adapter and record results."""
        results: dict[str, dict[str, Any]] = {}
        for name, adapter in self.adapters().items():
            try:
                results[name] = adapter.run_self_test()
            except Exception as exc:
                results[name] = {"ok": False, "error": str(exc)}
        self._last_results = results
        return {
            "environment": inspect_dsh_environment(),
            "results": results,
            "statuses": [s.model_dump() for s in self.get_all_statuses()],
        }


@lru_cache(maxsize=1)
def get_tool_registry() -> ToolRegistry:
    """Return a cached singleton ToolRegistry."""
    return ToolRegistry()
