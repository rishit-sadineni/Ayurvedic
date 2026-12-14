"""DSH environment inspection and per-tool capability status models."""

from __future__ import annotations

import importlib.util
import json
import os
import shutil
from pathlib import Path
from typing import Any, Literal

from pydantic import BaseModel, Field

PROJECT_ROOT = Path(__file__).resolve().parents[2]
DSH_REPO_DIR = Path(
    os.environ.get(
        "DSH_REPO_DIR",
        r"C:\Users\Home\.gemini\antigravity\scratch\deepseek-harness",
    )
)
DSH_HOME_DIR = Path(os.environ.get("DSH_HOME", str(PROJECT_ROOT / ".dsh-home")))
DSH_PROFILE_NAME = os.environ.get("DSH_PROFILE", "ayurvedic-test")


class ToolCapabilityStatus(BaseModel):
    """Structured status for a single DSH capability or Python backend tool adapter."""

    name: str
    category: str
    dsh_package: str
    dsh_tool_names: list[str] = Field(default_factory=list)
    purpose: str
    dsh_installed: bool
    dsh_enabled: bool
    python_accessible: bool
    execution_mode: Literal["real_local", "dsh_only", "mock"]
    is_mock: bool
    available_in_dsh_only: bool
    configuration_required: list[str] = Field(default_factory=list)
    notes: str = ""
    last_test_status: Literal["untested", "passed", "failed", "mock_only"] = "untested"
    last_test_detail: str = ""


def _module_installed(module_name: str) -> bool:
    return importlib.util.find_spec(module_name) is not None


def _read_dsh_version(repo_dir: Path) -> str | None:
    pkg_json = repo_dir / "package.json"
    if not pkg_json.is_file():
        return None
    try:
        data = json.loads(pkg_json.read_text(encoding="utf-8"))
        return data.get("version")
    except (OSError, json.JSONDecodeError):
        return None


def inspect_dsh_environment() -> dict[str, Any]:
    """Inspect the actual DeepSeek Harness installation and runtime readiness on disk."""
    repo_exists = DSH_REPO_DIR.is_dir()
    node_modules_exists = (DSH_REPO_DIR / "node_modules").is_dir()
    cli_built = (DSH_REPO_DIR / "apps" / "cli" / "lib" / "bin.js").is_file()
    profile_dir = DSH_HOME_DIR / "profiles" / DSH_PROFILE_NAME
    profile_pkg = profile_dir / "package.json"
    profile_patch = profile_dir / "cordis.patch.yml"

    chrome_path = Path(r"C:\Program Files\Google\Chrome\Application\chrome.exe")
    edge_path = Path(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")

    return {
        "dsh_repo_dir": str(DSH_REPO_DIR),
        "dsh_repo_detected": repo_exists,
        "dsh_version": _read_dsh_version(DSH_REPO_DIR) if repo_exists else None,
        "dsh_node_modules_installed": node_modules_exists,
        "dsh_cli_built": cli_built,
        "dsh_runtime_ready": repo_exists and node_modules_exists and cli_built,
        "dsh_home_dir": str(DSH_HOME_DIR),
        "dsh_profile_name": DSH_PROFILE_NAME,
        "dsh_profile_configured": profile_pkg.is_file() and profile_patch.is_file(),
        "dsh_python_sdk_installed": _module_installed("deepseek_harness"),
        "deepseek_api_key_present": bool(os.environ.get("DEEPSEEK_API_KEY")),
        "openai_api_key_present": bool(os.environ.get("OPENAI_API_KEY")),
        "node_on_path": shutil.which("node") is not None,
        "pnpm_on_path": shutil.which("pnpm") is not None,
        "playwright_python_installed": _module_installed("playwright"),
        "httpx_installed": _module_installed("httpx"),
        "bs4_installed": _module_installed("bs4"),
        "chrome_binary_present": chrome_path.is_file(),
        "edge_binary_present": edge_path.is_file(),
        "workspace_root": str(PROJECT_ROOT),
    }
