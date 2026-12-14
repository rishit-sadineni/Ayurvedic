# DeepSeek Harness (DSH) Tool & Environment Audit

**Audit Date:** 2026-12-14  
**Audited Host Environment:** Windows (`win32`), Python `3.12.10`, Node.js `v26.15.0`, pnpm `11.28.5`  
**Project Workspace:** `C:\Users\Home\.gemini\antigravity\scratch\ayurvedic-plant-id`

> **Important Scope Note:**  
> - **Google Antigravity** is the IDE/agent environment performing this audit and build.  
> - **DeepSeek Harness (DSH)** is the separate downloaded agent harness inspected below.  
> - **Existing Repository Check:** A filesystem check across `C:\Users\Home` (`Desktop`, `Documents`, `Downloads`, `OneDrive`), `C:\Project`, `D:\`, and `G:\` found **no existing Ayurvedic Medicinal Plant Identification repository** and **no existing A4 (Symptom Identification) or A5 (Plant Identification) agent code** on disk. Therefore, this test environment is initialized at `C:\Users\Home\.gemini\antigravity\scratch\ayurvedic-plant-id`, and A4/A5 will use clearly labelled mock adapters until real implementations are provided.

---

## 1. DSH Installation & Runtime Status

| Property | Observed Value |
|---|---|
| **Installation Directory** | `C:\Users\Home\.gemini\antigravity\scratch\deepseek-harness` |
| **Installation Type** | Git source checkout (commit `bb6cdc3826`, release `0.3.0-rc.1`) |
| **DSH Version** | `0.3.0-rc.1` (from `package.json`) |
| **Node.js / pnpm** | Node.js `v26.15.0`, pnpm `11.28.5` (installed; engine floor `^24.22.3 \|\| >=26.13.1`) |
| **Dependencies Built (`node_modules` / `lib/`)** | **No** (`node_modules` does not exist yet; `pnpm install` and `pnpm run build` have not been run) |
| **DSH Home (`~/.dsh` / `%APPDATA%\dsh` / `$DSH_HOME`)** | **Not initialized** (no `~/.dsh` or `DSH_HOME` exists yet) |
| **Active Profile** | **None** (no profile directory initialized yet) |
| **Installed Profile Plugins** | **0** in active profiles; all shipped workspace packages exist as unbuilt source in `packages/*/*` |
| **Python SDK (`deepseek-harness-sdk`)** | Present in source at `python/sdk` (`deepseek_harness`), **not installed** in Python `3.12.10` |
| **LLM API Keys (`DEEPSEEK_API_KEY`, `OPENAI_API_KEY`)** | **Not set** in process environment |
| **Local Browsers Detected** | Chrome (`C:\Program Files\Google\Chrome\Application\chrome.exe`) and Edge (`C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe`) |

---

## 2. Available DSH Profiles & Agent Presets

Defined in `packages/util/official-bundles/src/bundles.ts` and `apps/cli/README.md`:

| Profile Name | Bundle Stack | Purpose | Active Now? |
|---|---|---|---|
| `web` | `@deepseek-ai/dsh-base`, `@deepseek-ai/dsh-web-app` | Local Web UI (`127.0.0.1:3080`) + Typert Remote controllers | No (not initialized/built) |
| `headless` | `@deepseek-ai/dsh-base`, `@deepseek-ai/dsh-headless` | One-shot CLI task runner | No |
| `sdk` | `@deepseek-ai/dsh-base`, `@deepseek-ai/dsh-sdk-app` | JSON-RPC stdio server for Python/TS SDK (`DeepSeekHarness`) | No |
| `sdk-preset` | `@deepseek-ai/dsh-base`, `@deepseek-ai/dsh-sdk-app`, `@deepseek-ai/dsh-sdk-preset` | SDK server mounting Web agent presets (`standard`, `ptc`, `cordis`, `minimal`, `chat`) | No |
| `sdk-minimal` | `@deepseek-ai/dsh-sdk-minimal` | Standalone minimal agent tree | No |
| `acp` | `@deepseek-ai/dsh-base`, `@deepseek-ai/dsh-acp-app` | Agent Client Protocol (ACP v1) stdio automation server | No |
| `desktop` | Electron-owned (`@deepseek-ai/dsh-desktop-host`) | Reserved for Desktop app; rejected by `dsh` CLI | No |
| `cua-mcp` | `@deepseek-ai/dsh-cua-mcp` (manual standalone profile) | Exposes Computer Use (`cua_*`) as an MCP stdio server | No |

---

## 3. Architectural Boundary: DSH Runtime vs. Python FastAPI Backend

DSH tools (`read`, `write`, `pwsh`, `web_search`, `web_fetch`, browser MCP providers, MCP servers) are **Cordis TypeScript plugins** executed inside a Node.js DSH agent loop (`dsh`). They are **not** importable Python functions.

- **Direct Python Invocation:** Not directly callable from FastAPI without launching a DSH subprocess.
- **Official Python Bridge:** `python/sdk` (`deepseek-harness-sdk`) spawns `dsh --profile sdk` over JSON-RPC stdio (`DeepSeekHarness.run(...)`), which runs a full LLM-driven agent turn (requiring built DSH artifacts + `DEEPSEEK_API_KEY` or DeepSeek account login).
- **Implication for `backend/tools/`:** Python tool adapters in `backend/tools/` will:
  1. Interface with real local capabilities where Python can execute them directly and safely (workspace-scoped filesystem, local subprocess test/script execution, anonymous HTTP public page fetching).
  2. Probe/report real DSH runtime/profile/SDK availability without faking DSH tool execution.
  3. Explicitly mark DSH-only tools (such as `web_search` via DeepSeek API, Stagehand/Playwright DSH MCP providers, and DSH Cordis inspection) as **available only inside a built/configured DSH session** or provide clearly labelled **MOCK** adapters for offline test-harness verification.

---

## 4. Complete DSH Tool & Capability Catalog Audit

### 4.1 Filesystem & Workspace Tools

| Tool Name | DSH Package | Purpose | Installed (Source / Built) | Enabled in Base/Standard? | Accessible from Current Env? | Configuration Required | Use in Project |
|---|---|---|---|---|---|---|---|
| `read`, `write`, `edit`, `apply_patch`, `read_image` | `@deepseek-ai/dsh-tool-fs` + `@deepseek-ai/dsh-fs-sandbox` + `@deepseek-ai/dsh-sandbox-policy` | Read/write/patch workspace files and inspect images within `workspaceRoot` | Source present; unbuilt | **Yes** (`dsh-base` & `standard`) | Inside DSH only once built (Python uses local `pathlib` adapter) | `pnpm install && pnpm run build`; pin `workspaceRoot` to project directory (`mode: workspace-write`) | Create/edit Python backend, test fixtures, datasets strictly inside project root |
| `glob`, `grep` | `@deepseek-ai/dsh-tool-fs-search` | Fast file globbing and regex search via `@vscode/ripgrep` | Source present; unbuilt | **Yes** (`dsh-base` & `standard`) | Inside DSH only once built | `pnpm install && pnpm run build` | Search project code, schemas, and datasets |
| `str_replace_editor` | `@deepseek-ai/dsh-tool-str-replace-editor` | Standalone literal string replace/view/insert tool | Source present; unbuilt | **No** (opt-in) | No | Mount package in profile `cordis.patch.yml` | Not needed (`tool-fs` covers editing) |
| Workspace Files API | `@deepseek-ai/dsh-api-workspace-files` | Bounded file read, listing, and write feed over Typert Remote | Source present; unbuilt | **Yes** (`web-app`) | Inside `web` profile only | Build + run `dsh web` | Web UI file tree inspection |

### 4.2 Terminal & Command Execution Tools

| Tool Name | DSH Package | Purpose | Installed (Source / Built) | Enabled in Base/Standard? | Accessible from Current Env? | Configuration Required | Use in Project |
|---|---|---|---|---|---|---|---|
| `pwsh` | `@deepseek-ai/dsh-tool-pwsh` + `@deepseek-ai/dsh-pwsh-sandbox` + `@deepseek-ai/dsh-sandbox-windows-acl` | Windows PowerShell one-shot command execution confined to workspace | Source present; unbuilt | **Yes on Windows** (`disabled: process.platform !== 'win32'`) | Inside DSH only once built (Python uses sandboxed `subprocess` adapter) | Build DSH; Windows ACL sandbox (`workspace-write` + `approval: ask`) | Run pytest, FastAPI/uvicorn, DB init scripts |
| `bash` | `@deepseek-ai/dsh-tool-bash` | POSIX Bash command execution | Source present; unbuilt | **No on Windows** (`disabled: process.platform === 'win32'`) | No (Linux/macOS/WSL2 only) | Run under WSL2/Linux if needed | N/A on native Windows |
| `job_list`, `job_output`, `job_kill` | `@deepseek-ai/dsh-tool-jobs` | Manage background shell/terminal jobs | Source present; unbuilt | **Yes** (`dsh-base` & `standard`) | Inside DSH only once built | Build DSH | Monitor FastAPI server launched in background |
| `terminal_open`, `terminal_send`, `terminal_read`, `terminal_signal`, `terminal_close`, `terminal_list` | `@deepseek-ai/dsh-tool-terminal` + `@deepseek-ai/dsh-experimental-terminal-bundle` | Persistent PTY sessions | Source present; unbuilt | **No** (opt-in experimental bundle) | No | Enable `@deepseek-ai/dsh-experimental-terminal-bundle` in profile | Optional for interactive REPLs |

### 4.3 Browser Automation Integrations

| Tool / Integration | DSH Package | Purpose | Installed (Source / Built) | Enabled in Base/Standard? | Accessible from Current Env? | Configuration Required | Use in Project |
|---|---|---|---|---|---|---|---|
| Browser-Use Registry | `@deepseek-ai/dsh-browser-use` | Exclusive provider slot (1 active browser provider per deployment) | Source present; unbuilt | **No** | No | Mount alongside one chosen provider | Required base service for DSH browser tools |
| Playwright MCP (`mcp__playwright-mcp__*`) | `@deepseek-ai/dsh-experimental-browser-use-playwright-mcp` (`@playwright/mcp` `0.0.80`) | Chromium navigation, DOM inspection, clicks, screenshots via Playwright MCP | Source present; unbuilt (`@playwright/mcp` not installed yet) | **No** (experimental opt-in) | **No** (not built/mounted; Python Playwright also not installed) | `pnpm install && pnpm run build`, mount `dsh-browser-use` + `dsh-experimental-browser-use-playwright-mcp` with `executablePath` pointing to Chrome/Edge | Best candidate for testing local frontend + Swagger UI |
| Chrome DevTools MCP (`mcp__chrome-devtools-mcp__*`) | `@deepseek-ai/dsh-experimental-browser-use-chrome-devtools-mcp` (`chrome-devtools-mcp` `1.9.0`) | Chromium inspection & DevTools automation | Source present; unbuilt | **No** (experimental opt-in) | **No** | Mount `dsh-browser-use` + `dsh-experimental-browser-use-chrome-devtools-mcp`; attach or launch Chrome | Alternative to Playwright MCP for DevTools inspection |
| Stagehand Native (`stagehand_*`) | `@deepseek-ai/dsh-experimental-browser-use-stagehand-native` | AI-assisted browser actions (`navigate`, `act`, `extract`, `observe`, `screenshot`, `tabs`) | Source present; unbuilt | **No** (experimental opt-in) | **No** | Requires `OPENAI_API_KEY` (or Anthropic/Google/Groq/Cerebras); DeepSeek API unsupported | Not recommended for offline/local test env |

### 4.4 Web Search & Website Reading / Extraction

| Tool Name | DSH Package | Purpose | Installed (Source / Built) | Enabled in Base/Standard? | Accessible from Current Env? | Configuration Required | Use in Project |
|---|---|---|---|---|---|---|---|
| `web_search` | `@deepseek-ai/dsh-tool-web` + `@deepseek-ai/dsh-web-search-deepseek` + `@deepseek-ai/dsh-web-deepseek-api` | Server-side web search returning URLs, titles, snippets | Source present; unbuilt | **Yes** in `dsh-base` & `standard`, **withheld until credential present** | **No** (`DEEPSEEK_API_KEY` missing & DSH unbuilt) | Build DSH + configure `DEEPSEEK_API_KEY` or DeepSeek account sign-in | Search peer-reviewed / `.gov` / `.edu` medicinal plant research (unverified, separate from Dataset 4) |
| `web_fetch` | `@deepseek-ai/dsh-tool-web` + `@deepseek-ai/dsh-web-fetch-http` | Anonymous HTTP(S) retrieval converting HTML to bounded Markdown (`text`/`html`, max 5 MB / 100k chars, same-origin redirects only) | Source present; unbuilt | **Yes** (`fetchProvider: http`, needs no API key) | Inside DSH only once built (Python uses direct `httpx` + HTML parser adapter with same safety rules) | Build DSH for in-harness use; Python `httpx` already installed for backend | Fetch public research pages safely as untrusted input with retrieval date |

### 4.5 MCP Integration & Bridge Analysis

| Component | DSH Package | Purpose | Installed (Source / Built) | Enabled in Base/Standard? | Accessible from Current Env? | Configuration Required | Use in Project |
|---|---|---|---|---|---|---|---|
| MCP Server Manager (`ctx.mcpManager`) | `@deepseek-ai/dsh-mcp-manager` + `@deepseek-ai/dsh-mcp-client` | Manages `stdio` and `streamable-http` MCP servers; registers `mcp__<server>__<tool>` | Source present; unbuilt | Mounted in `web-app`, `sdk`, `sdk-preset` (`servers: {}` empty by default) | **No** (no servers configured; DSH unbuilt) | Add server entries to profile `cordis.patch.yml` or Web Settings | Connect local MCP tools (e.g., Playwright MCP or custom local plant-DB MCP server) |
| MCP Resources (`list_mcp_resources`, `list_mcp_resource_templates`, `read_mcp_resource`) | `@deepseek-ai/dsh-mcp-resources` | Discover and read resources from connected MCP servers | Source present; unbuilt | **Yes** (`dsh-base`) | **No** (no MCP servers connected) | Configure at least one MCP server | Read structured MCP resources |
| Computer Use MCP Server (`cua_get_api_reference`, `cua_run_code`, `cua_reset`) | `@deepseek-ai/dsh-cua-mcp` | Exposes Windows/macOS desktop automation as an MCP stdio server | Source present; unbuilt | **No** (standalone `cua-mcp` profile) | **No** | Build DSH + .NET 10 SDK (for Windows helper) + create `cua-mcp` profile | Not needed for backend/API testing |
| **Antigravity ↔ DSH MCP Bridge** | **None shipped** | Expose live DSH agent sessions as an MCP server to Antigravity | **Not present in DSH** | N/A | **No** | DSH exposes `sdk` (JSON-RPC stdio, `python/sdk`) and `acp` (ACP v1 stdio), not a general DSH-session MCP bridge | Do **not** install unverified third-party MCP bridges; use `dsh --profile sdk` or `dsh --profile acp` if live DSH orchestration is needed |

### 4.6 Plugin Management & Marketplace

| Component | DSH Package | Purpose | Installed (Source / Built) | Enabled in Base/Standard? | Accessible from Current Env? | Configuration Required | Use in Project |
|---|---|---|---|---|---|---|---|
| `plugin_manager` | `@deepseek-ai/dsh-plugin-manager` | Install, enable, disable, update profile plugins/bundles via pnpm | Source present; unbuilt | Service enabled when `profileContext` exists; tool disabled in `dsh-base`, enabled in `sdk-app` & Creator | Inside DSH profile only | Initialize a profile under `$DSH_HOME/profiles/<name>` | Manage optional DSH bundles cleanly |
| `plugin_market` | `@deepseek-ai/dsh-plugin-market` + `@deepseek-ai/dsh-experimental-plugin-market-bundle` | Browse/search configured JSON/Git plugin index URLs | Source present; unbuilt | **No** (`indexes: []`, bundle disabled) | **No** | Enable bundle + configure trusted index URLs | Not required for local test environment |

### 4.7 Other Notable DSH Tools (Catalog Summary)

- **Delegation & Workflows:** `subagent`, `subagent_fork`, `list_agents`, `send_message`, `wait_agent`, `interrupt_agent`, `list_subagent_models`, `workflow` (`workflow-ptc`), `ralph` (experimental).
- **Planning & Interaction:** `todo_write`, `create_goal`, `get_goal`, `update_goal`, `exit_plan_mode`, `ask_user_question`.
- **Skills, Scheduling & Deliverables:** `skill`, `schedule_create`/`edit`/`list`/`view`, `present`, `document_convert`/`recalculate`/`render` (requires LibreOffice Kit), `cordis_inspect`, `lsp` (requires `lsp-stdio`), `enter_worktree`/`exit_worktree` (optional).

---

## 5. Summary of Configuration Decisions for This Test Environment

1. **Workspace Isolation:** Create a dedicated DSH home (`$DSH_HOME = .dsh-home/` inside the project) and workspace-scoped profile configuration (`sandbox-policy` `mode: workspace-write`, `workspaceRoot` pinned to `C:\Users\Home\.gemini\antigravity\scratch\ayurvedic-plant-id`), keeping unrelated personal folders isolated.
2. **Python Backend Tool Adapters (`backend/tools/`):**
   - `filesystem_tool.py`: Real adapter enforcing strict workspace root confinement (mirroring `dsh-sandbox-policy`).
   - `terminal_tool.py`: Real adapter executing bounded workspace commands (mirroring `dsh-tool-pwsh` rules, rejecting destructive/out-of-workspace targets).
   - `website_reader_tool.py`: Real anonymous HTTP(S) fetcher via `httpx` with HTML-to-text/title extraction, retrieval date, and untrusted-content labelling (mirroring `dsh-web-fetch-http` / `dsh-tool-web`).
   - `web_search_tool.py`: Reports DSH `web_search` unavailability (`DEEPSEEK_API_KEY` missing / DSH unbuilt); provides clearly labelled **MOCK** search adapter for offline tests.
   - `browser_tool.py`: Reports DSH Playwright/Chrome DevTools MCP unavailability and probes local Chrome/Edge/Playwright; provides clearly labelled **MOCK** browser adapter when live browser automation is unavailable.
   - `mcp_tool.py`: Reads real DSH profile/MCP config (`.dsh-home/` and `dsh-mcp-manager` schema) and reports connection status (`0` connected servers); provides clearly labelled **MOCK** MCP echo/probe only for testing.
3. **Avoid Unnecessary Installs:** Do not install unverified third-party MCP servers or run heavyweight full-monorepo DSH frontend/desktop builds unless explicitly required; keep DSH configuration clean, reproducible, and documented.
