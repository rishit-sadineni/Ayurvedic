"""Tests for tool adapters including real WebSearchToolAdapter and WebsiteReaderToolAdapter."""

from __future__ import annotations

from pathlib import Path

import httpx
import pytest

from backend.tools.filesystem_tool import FilesystemToolAdapter, WorkspacePathError
from backend.tools.terminal_tool import CommandPolicyError, TerminalToolAdapter
from backend.tools.tool_registry import ToolRegistry
from backend.tools.web_search_tool import WebSearchToolAdapter
from backend.tools.website_reader_tool import UnsafeUrlError, WebsiteReaderToolAdapter


def test_filesystem_adapter_confines_to_workspace(tmp_path: Path):
    fs = FilesystemToolAdapter(workspace_root=tmp_path)
    written = fs.write_text("sub/hello.txt", "neem note")
    assert written["created_or_updated"] is True
    read_back = fs.read_text("sub/hello.txt")
    assert read_back["content"] == "neem note"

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


def test_real_web_search_adapter_parses_results_and_sanitizes_pii():
    def handler(request: httpx.Request) -> httpx.Response:
        if "duckduckgo.com" in str(request.url):
            html = """
            <html><body>
              <div class="result">
                <a class="result__a" href="https://duckduckgo.com/l/?uddg=https%3A%2F%2Fnccih.nih.gov%2Fhealth%2Fturmeric">Turmeric - NCCIH</a>
                <a class="result__snippet">Public clinical and botanical overview of Curcuma longa.</a>
              </div>
            </body></html>
            """
            return httpx.Response(200, text=html)
        return httpx.Response(404)

    search = WebSearchToolAdapter(transport=httpx.MockTransport(handler))
    assert search.status().is_mock is False
    assert search.status().python_accessible is True

    res = search.search("patient medical record Curcuma longa benefits")
    assert res["is_mock"] is False
    assert "patient" not in res["query"].lower()
    assert len(res["results"]) == 1
    assert res["results"][0]["url"] == "https://nccih.nih.gov/health/turmeric"


def test_tool_registry_statuses():
    reg = ToolRegistry()
    statuses = {s.name: s for s in reg.get_all_statuses()}
    assert set(statuses.keys()) == {"filesystem", "terminal", "browser", "web_search", "website_reader", "mcp"}
    assert statuses["filesystem"].is_mock is False
    assert statuses["terminal"].is_mock is False
    assert statuses["web_search"].is_mock is False
    assert statuses["website_reader"].is_mock is False
