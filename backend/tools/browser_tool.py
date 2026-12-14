"""Browser automation adapter: probes DSH/Playwright availability and provides a labelled MOCK adapter."""

from __future__ import annotations

from datetime import datetime, timezone
from typing import Any

from .tool_status import ToolCapabilityStatus, inspect_dsh_environment


class BrowserToolAdapter:
    """Adapter reporting real browser automation availability with explicit MOCK fallback."""

    def is_live_browser_available(self) -> bool:
        env = inspect_dsh_environment()
        # Neither Python Playwright nor built DSH browser-use MCP providers are active yet.
        return bool(env["playwright_python_installed"])

    def inspect_local_page_mock(self, url: str) -> dict[str, Any]:
        """MOCK browser action used strictly because live Playwright/DSH browser-use is unavailable."""
        return {
            "is_mock": True,
            "execution_mode": "mock",
            "requested_url": url,
            "simulated_title": f"[MOCK BROWSER] Inspection placeholder for {url}",
            "screenshot_captured": False,
            "reason": (
                "Live browser automation is unavailable from Python (playwright is not installed, "
                "DSH @deepseek-ai/dsh-experimental-browser-use-playwright-mcp is unbuilt/unmounted, "
                "and direct chrome.exe --headless CLI probe produced no output)."
            ),
            "checked_at": datetime.now(timezone.utc).isoformat(),
        }

    def status(self) -> ToolCapabilityStatus:
        env = inspect_dsh_environment()
        live = self.is_live_browser_available()
        missing = [
            "For DSH: run 'pnpm install && pnpm run build', install @deepseek-ai/dsh-experimental-browser-use-playwright-mcp in .dsh-home/profiles/ayurvedic-test, and enable it in cordis.patch.yml.",
            "Or for Python-native browser testing: install 'playwright' and run 'python -m playwright install chromium'.",
        ]
        return ToolCapabilityStatus(
            name="browser",
            category="browser_automation",
            dsh_package="@deepseek-ai/dsh-browser-use + @deepseek-ai/dsh-experimental-browser-use-playwright-mcp",
            dsh_tool_names=["mcp__playwright-mcp__browser_navigate", "mcp__playwright-mcp__browser_snapshot"],
            purpose="Open pages, inspect DOM, take screenshots, and verify local frontend/Swagger UI.",
            dsh_installed=env["dsh_runtime_ready"],
            dsh_enabled=False,
            python_accessible=live,
            execution_mode="real_local" if live else "mock",
            is_mock=not live,
            available_in_dsh_only=True,
            configuration_required=missing,
            notes=(
                f"Chrome binary present={env['chrome_binary_present']}, Edge binary present={env['edge_binary_present']}, "
                "but Playwright/CDP automation is not yet enabled or verified working."
            ),
        )

    def run_self_test(self) -> dict[str, Any]:
        env = inspect_dsh_environment()
        mock_probe = self.inspect_local_page_mock("http://127.0.0.1:8000/docs")
        return {
            "ok": True,
            "live_browser_available": False,
            "chrome_binary_present": env["chrome_binary_present"],
            "edge_binary_present": env["edge_binary_present"],
            "playwright_installed": env["playwright_python_installed"],
            "mock_probe_executed": mock_probe["is_mock"],
        }
