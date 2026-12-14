"""MCP integration adapter: inspects real DSH profile MCP config and exposes a labelled MOCK probe."""

from __future__ import annotations

import re
from typing import Any

from .tool_status import DSH_HOME_DIR, DSH_PROFILE_NAME, ToolCapabilityStatus, inspect_dsh_environment


class McpToolAdapter:
    """Inspects configured DSH MCP servers; live MCP sessions require the built DSH runtime."""

    def read_configured_servers(self) -> dict[str, Any]:
        """Parse configured MCP server blocks from the project's DSH cordis.patch.yml."""
        patch_path = DSH_HOME_DIR / "profiles" / DSH_PROFILE_NAME / "cordis.patch.yml"
        if not patch_path.is_file():
            return {"patch_found": False, "servers": [], "raw_note": "Profile cordis.patch.yml not found."}
        text = patch_path.read_text(encoding="utf-8")
        # Detect active `servers: {}` vs non-empty server keys under `id: mcp-manager`.
        empty_match = re.search(r"id:\s*mcp-manager[\s\S]*?servers:\s*\{\s*\}", text)
        return {
            "patch_found": True,
            "patch_path": str(patch_path),
            "servers": [] if empty_match else ["(custom servers configured in cordis.patch.yml)"],
        }

    def mock_invoke(self, server_name: str, tool_name: str, arguments: dict[str, Any] | None = None) -> dict[str, Any]:
        """MOCK MCP invocation placeholder used only when no live MCP servers are connected."""
        return {
            "is_mock": True,
            "execution_mode": "mock",
            "server_name": server_name,
            "tool_name": tool_name,
            "arguments": arguments or {},
            "status": "MOCK_NOT_CONNECTED",
            "message": (
                "No live MCP server is connected. DSH MCP manager runs inside built DSH sessions, "
                "and Antigravity has no built-in general DSH-session MCP bridge."
            ),
        }

    def status(self) -> ToolCapabilityStatus:
        env = inspect_dsh_environment()
        cfg = self.read_configured_servers()
        return ToolCapabilityStatus(
            name="mcp",
            category="mcp_integration",
            dsh_package="@deepseek-ai/dsh-mcp-manager + @deepseek-ai/dsh-mcp-client + @deepseek-ai/dsh-mcp-resources",
            dsh_tool_names=["list_mcp_resources", "list_mcp_resource_templates", "read_mcp_resource"],
            purpose="Connect local stdio/HTTP MCP servers and expose MCP tools/resources.",
            dsh_installed=env["dsh_runtime_ready"],
            dsh_enabled=env["dsh_profile_configured"],
            python_accessible=False,
            execution_mode="dsh_only" if env["dsh_runtime_ready"] else "mock",
            is_mock=True,
            available_in_dsh_only=True,
            configuration_required=[
                "Build DSH runtime and add local stdio/streamable-http server entries under mcp-manager.config.servers.",
                "Note: DSH ships no general session MCP bridge for Antigravity (only @deepseek-ai/dsh-cua-mcp for Computer Use).",
            ],
            notes=f"Configured MCP servers in profile '{DSH_PROFILE_NAME}': {len(cfg['servers'])}.",
        )

    def run_self_test(self) -> dict[str, Any]:
        cfg = self.read_configured_servers()
        mock_res = self.mock_invoke("none", "ping")
        return {
            "ok": cfg["patch_found"] and mock_res["is_mock"],
            "configured_server_count": len(cfg["servers"]),
            "patch_found": cfg["patch_found"],
            "mock_probe_status": mock_res["status"],
        }
