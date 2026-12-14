# Tool Test Report (Phase 3 Verification)

**Date:** 2026-12-14  
**Command Executed:** `python -c "from backend.tools.tool_registry import get_tool_registry; ..."` and `python -m pytest backend/tests -v`  
**Workspace:** `C:\Users\Home\.gemini\antigravity\scratch\ayurvedic-plant-id`

---

## 1. Per-Tool Verification Summary

| Tool Adapter | DSH Package | Python Accessible? | Live DSH Ready? | Execution Mode | Test Status | Observed Output / Notes |
|---|---|---|---|---|---|---|
| `filesystem` | `@deepseek-ai/dsh-tool-fs` + `@deepseek-ai/dsh-sandbox-policy` | **Yes** | No (`node_modules` / `lib/` unbuilt) | `real_local` | **PASSED** | `top_level_count: 6`, read `docs/DSH_TOOL_AUDIT.md`, blocked `../../../Windows/System32` (`outside_workspace_blocked: true`) |
| `terminal` | `@deepseek-ai/dsh-tool-pwsh` + `@deepseek-ai/dsh-pwsh-sandbox` | **Yes** | No (unbuilt) | `real_local` | **PASSED** | Executed `python --version` (`Python 3.12.10`), blocked `del C:\Windows\system.ini` (`destructive_command_blocked: true`) |
| `website_reader` | `@deepseek-ai/dsh-tool-web` + `@deepseek-ai/dsh-web-fetch-http` | **Yes** | No (unbuilt) | `real_local` | **PASSED** | Blocked `http://127.0.0.1:8000/secret`, stripped `<script>` tags, fetched live `https://example.com` (`200`, title `Example Domain`), stamped UTC `retrieved_at` |
| `web_search` | `@deepseek-ai/dsh-tool-web` + `@deepseek-ai/dsh-web-search-deepseek` | **No** (DSH-only) | No (`DEEPSEEK_API_KEY` missing & DSH unbuilt) | `mock` | **MOCK_ONLY** | Returned `MOCK_UNVERIFIED_SEARCH_RESULTS` (`is_mock: true`, `live_available: false`) |
| `browser` | `@deepseek-ai/dsh-browser-use` + `@deepseek-ai/dsh-experimental-browser-use-playwright-mcp` | **No** (`playwright` missing) | No (unbuilt & unmounted) | `mock` | **MOCK_ONLY** | Chrome (`158.0.8127.108`) & Edge (`159.0.4402.55`) detected, CLI `chrome.exe --headless` probe produced no screenshot, executed `MOCK` probe (`is_mock: true`) |
| `mcp` | `@deepseek-ai/dsh-mcp-manager` + `@deepseek-ai/dsh-mcp-client` | **No** (DSH-only) | No (0 servers & DSH unbuilt) | `mock` | **MOCK_ONLY** | Verified `.dsh-home/profiles/ayurvedic-test/cordis.patch.yml` (`configured_server_count: 0`), returned `MOCK_NOT_CONNECTED` |

---

## 2. Configuration Problems & Gaps Identified

1. **DSH Build Pending:** `C:\Users\Home\.gemini\antigravity\scratch\deepseek-harness` is a fresh git clone without `node_modules` or compiled `lib/` artifacts. DSH-native tools (`read`, `write`, `pwsh`, `web_search`, `web_fetch`, `mcp-manager`) cannot run inside DSH until `pnpm install && pnpm run build` completes.
2. **Missing Credentials:** `DEEPSEEK_API_KEY` is not set in the environment, so DSH `web_search` and LLM model turns are unavailable.
3. **Python DSH SDK Not Installed:** `deepseek-harness-sdk` (`python/sdk`) is not installed into Python `3.12.10`.
4. **Browser Automation Not Enabled:** Python `playwright` is absent and DSH `@deepseek-ai/dsh-experimental-browser-use-playwright-mcp` is not yet built/installed into `.dsh-home/profiles/ayurvedic-test`.
5. **No General DSH Session MCP Bridge:** DSH ships `@deepseek-ai/dsh-cua-mcp` (Computer Use MCP stdio server only) and `sdk`/`acp` stdio servers, not a general Antigravity-to-DSH session MCP bridge.
