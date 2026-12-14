"""Tests for DSH-aligned tool adapters in backend/tools/."""

from __future__ import annotations

from pathlib import Path

import httpx
import pytest

from backend.tools.browser_tool import BrowserToolAdapter
from backend.tools.filesystem_tool import FilesystemToolAdapter, WorkspacePathError
from backend.tools.mcp_tool import McpToolAdapter
from backend.tools.terminal_tool import CommandPolicyError, TerminalToolAdapter
from backend.tools.tool_registry import ToolRegistry
from backend.tools.web_search_tool import WebSearchToolAdapter
from backend.tools.website_reader_tool import UnsafeUrlError, WebsiteReaderToolAdapter


def test_filesystem_adapter_confines_to_workspace(tmp_path: Path):
    fs = FilesystemToolAdapter(workspace_root=tmp_path)
    written = fs.write_text("sub/hello.txt", "neem demo")
    assert written["created_or_updated"] is True
    read_back = fs.read_text("sub/hello.txt")
    assert read_back["content"] == "neem demo"

    with pytest.raises(WorkspacePathError):
        fs.resolve_safe_path("../outside_secret.txt")


def test_terminal_adapter_executes_safe_and_blocks_destructive(tmp_path: Path):
    term = TerminalToolAdapter(workspace_root=tmp_path)
    res = term.execute(["python", "--version"])
    assert res["returncode"] == 0
    assert "Python" in (res["stdout"] or res["stderr"])

    with pytest.raises(CommandPolicyError):
        term.execute(["del", "important.txt"])


def test_website_reader_extracts_html_and_blocks_loopback():
    def handler(request: httpx.Request) -> httpx.Response:
        html = (
            "<html><head><title>Medicinal Herb Note</title>"
            "<script>evil()</script></head>"
            "<body><h1>Azadirachta indica</h1><p>Public botanical overview.</p></body></html>"
        )
        return httpx.Response(200, headers={"content-type": "text/html"}, text=html)

    reader = WebsiteReaderToolAdapter(transport=httpx.MockTransport(handler))
    res = reader.fetch_page("https://example.org/neem")
    assert res["title"] == "Medicinal Herb Note"
    assert "Azadirachta indica" in res["extracted_text"]
    assert "evil()" not in res["extracted_text"]
    assert res["verified"] is False
    assert res["untrusted_input"] is True
    assert res["retrieved_at"]

    with pytest.raises(UnsafeUrlError):
        reader.fetch_page("http://127.0.0.1:8000/private")


def test_unavailable_dsh_tools_report_honest_mock_flags():
    browser = BrowserToolAdapter()
    search = WebSearchToolAdapter()
    mcp = McpToolAdapter()

    assert browser.status().is_mock is True
    assert browser.inspect_local_page_mock("http://127.0.0.1:8000")["is_mock"] is True

    assert search.status().available_in_dsh_only is True
    search_res = search.search("Curcuma longa")
    assert search_res["is_mock"] is True
    assert search_res["verified"] is False

    mcp_res = mcp.mock_invoke("none", "ping")
    assert mcp_res["is_mock"] is True


def test_tool_registry_statuses():
    reg = ToolRegistry()
    statuses = {s.name: s for s in reg.get_all_statuses()}
    assert set(statuses.keys()) == {"filesystem", "terminal", "browser", "web_search", "website_reader", "mcp"}
    assert statuses["filesystem"].is_mock is False
    assert statuses["terminal"].is_mock is False
    assert statuses["website_reader"].is_mock is False
