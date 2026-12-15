"""Real LLM & subagent execution service backed by Google Antigravity CLI (`agy`)."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import tempfile
import time
from pathlib import Path
from typing import Any, Callable

from pydantic import BaseModel, Field

from ..logging_system.logger import log_agy_event, log_error_event

PROJECT_ROOT = Path(__file__).resolve().parents[2]
DEFAULT_AGY_MODEL = "gemini-4-hydrogen-medium"


class AgyExecutionError(RuntimeError):
    """Raised when invoking `agy` fails."""


class AgyAuthRequiredError(AgyExecutionError):
    """Raised when `agy` is installed but not signed in and no GEMINI_API_KEY is configured."""


class AgyStatus(BaseModel):
    """Real inspection status of the local Antigravity CLI (`agy`) runtime."""

    installed: bool
    executable_path: str | None = None
    version: str | None = None
    authenticated: bool = False
    gemini_api_key_present: bool = False
    auth_mode: str = "unauthenticated"
    available_models: list[str] = Field(default_factory=list)
    available_model_ids: list[str] = Field(default_factory=list)
    default_model: str = DEFAULT_AGY_MODEL
    message: str = ""


class AgyInvocationResult(BaseModel):
    """Structured output returned from a headless `agy -p --output-format json` call."""

    conversation_id: str | None = None
    status: str
    response: str = ""
    structured_output: Any = None
    duration_seconds: float | None = None
    duration_ms: float | None = None
    num_turns: int | None = None
    usage: dict[str, Any] = Field(default_factory=dict)
    model: str | None = None
    exit_code: int = 0
    retry_count: int = 0
    command_preview: list[str] = Field(default_factory=list)


CommandRunner = Callable[[list[str], Path, int], subprocess.CompletedProcess[str]]


def resolve_agy_executable() -> Path | None:
    """Locate `agy` executable on PATH or standard Windows WinGet/AppData install folders."""
    override = os.environ.get("AGY_CLI_PATH")
    if override and Path(override).is_file():
        return Path(override)

    found = shutil.which("agy")
    if found:
        return Path(found)

    local_app = os.environ.get("LOCALAPPDATA")
    if local_app:
        local_path = Path(local_app)
        candidates = [
            local_path / "agy" / "bin" / "agy.exe",
            *sorted((local_path / "Microsoft" / "WinGet" / "Packages").glob("Google.AntigravityCLI_*/agy.exe")),
        ]
        for candidate in candidates:
            if candidate.is_file():
                return candidate
    return None


def _default_runner(cmd: list[str], cwd: Path, timeout_seconds: int) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        cmd,
        cwd=str(cwd),
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout_seconds,
        shell=False,
        check=False,
    )


def get_agy_status(
    runner: CommandRunner | None = None,
    workspace_root: Path | None = None,
) -> AgyStatus:
    """Inspect real `agy` installation, version, and authentication state."""
    exe = resolve_agy_executable()
    gemini_key = bool(os.environ.get("GEMINI_API_KEY"))
    if exe is None:
        return AgyStatus(
            installed=False,
            gemini_api_key_present=gemini_key,
            message="Antigravity CLI (agy) executable not found on PATH or WinGet packages.",
        )

    run = runner or _default_runner
    cwd = (workspace_root or PROJECT_ROOT).resolve()

    version_str: str | None = None
    try:
        ver_proc = run([str(exe), "--version"], cwd, 10)
        if ver_proc.returncode == 0:
            version_str = (ver_proc.stdout or ver_proc.stderr).strip() or None
    except Exception:
        version_str = None

    if gemini_key:
        return AgyStatus(
            installed=True,
            executable_path=str(exe),
            version=version_str,
            authenticated=True,
            gemini_api_key_present=True,
            auth_mode="gemini_api_key",
            available_models=["(configured via GEMINI_API_KEY / modelProvider=gemini)"],
            available_model_ids=[DEFAULT_AGY_MODEL],
            message="agy installed and GEMINI_API_KEY is present.",
        )

    try:
        models_proc = run([str(exe), "models"], cwd, 15)
        combined = f"{models_proc.stdout}\n{models_proc.stderr}".strip()
        if models_proc.returncode == 0 and "please sign in" not in combined.lower():
            lines = [
                ln.strip()
                for ln in models_proc.stdout.splitlines()
                if ln.strip() and not ln.lower().startswith("fetching available models")
            ]
            model_ids = [ln.split()[0] for ln in lines if ln.split()]
            default_model = (
                DEFAULT_AGY_MODEL
                if DEFAULT_AGY_MODEL in model_ids
                else (model_ids[0] if model_ids else DEFAULT_AGY_MODEL)
            )
            return AgyStatus(
                installed=True,
                executable_path=str(exe),
                version=version_str,
                authenticated=True,
                gemini_api_key_present=False,
                auth_mode="google_oauth",
                available_models=lines,
                available_model_ids=model_ids,
                default_model=default_model,
                message="agy installed and authenticated via Google OAuth.",
            )
        return AgyStatus(
            installed=True,
            executable_path=str(exe),
            version=version_str,
            authenticated=False,
            gemini_api_key_present=False,
            auth_mode="unauthenticated",
            message=(
                "agy is installed, but not signed in yet. Run 'agy' in a terminal to complete "
                "Google OAuth sign-in, or set GEMINI_API_KEY in the environment."
            ),
        )
    except Exception as exc:
        return AgyStatus(
            installed=True,
            executable_path=str(exe),
            version=version_str,
            authenticated=False,
            gemini_api_key_present=False,
            auth_mode="error",
            message=f"Failed to probe agy models: {exc}",
        )


class AgyLLMService:
    """Real LLM invocation wrapper around `agy -p --output-format json`."""

    def __init__(
        self,
        workspace_root: Path | None = None,
        runner: CommandRunner | None = None,
    ) -> None:
        self.workspace_root = (workspace_root or PROJECT_ROOT).resolve()
        self._runner = runner or _default_runner

    def invoke(
        self,
        prompt: str,
        *,
        json_schema: dict[str, Any] | None = None,
        model: str | None = None,
        effort: str | None = None,
        mode: str | None = None,
        conversation_id: str | None = None,
        sandbox: bool = True,
        timeout_seconds: int = 120,
        max_retries: int = 1,
        request_id: str | None = None,
        agent_name: str = "AgyLLMService",
    ) -> AgyInvocationResult:
        """Execute a real headless `agy -p` turn with safe retry and structured JSONL logging."""
        exe = resolve_agy_executable()
        if exe is None:
            raise AgyExecutionError("Antigravity CLI (agy) is not installed or could not be located.")

        clean_prompt = prompt.strip()
        if not clean_prompt:
            raise ValueError("Prompt must not be empty.")

        selected_model = model or DEFAULT_AGY_MODEL

        cmd: list[str] = [
            str(exe),
            "-p",
            clean_prompt,
            "--output-format",
            "json",
            "--disable-slash-commands",
            "--print-timeout",
            f"{timeout_seconds}s",
        ]
        if sandbox:
            cmd.append("--sandbox")
        if conversation_id:
            cmd.extend(["--conversation", conversation_id])
        if mode:
            cmd.extend(["--mode", mode])
        if selected_model:
            cmd.extend(["--model", selected_model])
        if effort:
            cmd.extend(["--effort", effort])
        if os.environ.get("GEMINI_API_KEY"):
            cmd.extend(["--settings", json.dumps({"modelProvider": "gemini"})])

        schema_file: Path | None = None
        if json_schema is not None:
            with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False, encoding="utf-8") as fh:
                json.dump(json_schema, fh)
                schema_file = Path(fh.name)
            cmd.extend(["--json-schema", str(schema_file)])

        last_exc: AgyExecutionError | None = None
        try:
            for attempt in range(max_retries + 1):
                t0 = time.perf_counter()
                exit_code: int | None = None
                try:
                    proc = self._runner(cmd, self.workspace_root, timeout_seconds + 10)
                    exit_code = proc.returncode
                except subprocess.TimeoutExpired as exc:
                    duration_ms = round((time.perf_counter() - t0) * 1000.0, 2)
                    err_msg = f"agy timed out after {timeout_seconds}s."
                    self._log_attempt(
                        request_id=request_id,
                        agent_name=agent_name,
                        exe=exe,
                        selected_model=selected_model,
                        status="TIMEOUT",
                        duration_ms=duration_ms,
                        exit_code=None,
                        retry_count=attempt,
                        error_message=err_msg,
                    )
                    last_exc = AgyExecutionError(err_msg)
                    continue

                duration_ms = round((time.perf_counter() - t0) * 1000.0, 2)
                stdout = (proc.stdout or "").strip()
                stderr = (proc.stderr or "").strip()
                combined = f"{stdout}\n{stderr}".lower()

                if "please sign in" in combined or "authentication required" in combined:
                    err_msg = (
                        "Antigravity CLI (agy) requires authentication. Run 'agy' interactively in a terminal "
                        "to sign in via Google OAuth, or set GEMINI_API_KEY."
                    )
                    self._log_attempt(
                        request_id=request_id,
                        agent_name=agent_name,
                        exe=exe,
                        selected_model=selected_model,
                        status="AUTH_REQUIRED",
                        duration_ms=duration_ms,
                        exit_code=exit_code,
                        retry_count=attempt,
                        error_message=err_msg,
                    )
                    raise AgyAuthRequiredError(err_msg)

                if proc.returncode != 0 and not stdout:
                    err_msg = f"agy exited with code {proc.returncode}: {stderr or 'no output'}"
                    self._log_attempt(
                        request_id=request_id,
                        agent_name=agent_name,
                        exe=exe,
                        selected_model=selected_model,
                        status="CLI_ERROR",
                        duration_ms=duration_ms,
                        exit_code=exit_code,
                        retry_count=attempt,
                        error_message=err_msg,
                    )
                    last_exc = AgyExecutionError(err_msg)
                    continue

                try:
                    payload = json.loads(stdout)
                except json.JSONDecodeError:
                    err_msg = (
                        f"Expected JSON from agy --output-format json, got: {stdout[:300]} "
                        f"(stderr: {stderr[:200]})"
                    )
                    self._log_attempt(
                        request_id=request_id,
                        agent_name=agent_name,
                        exe=exe,
                        selected_model=selected_model,
                        status="PARSE_ERROR",
                        duration_ms=duration_ms,
                        exit_code=exit_code,
                        retry_count=attempt,
                        error_message=err_msg,
                    )
                    last_exc = AgyExecutionError(err_msg)
                    continue

                if payload.get("error"):
                    err_msg = str(payload["error"])
                    self._log_attempt(
                        request_id=request_id,
                        agent_name=agent_name,
                        exe=exe,
                        selected_model=selected_model,
                        status="MODEL_ERROR",
                        duration_ms=duration_ms,
                        exit_code=exit_code,
                        retry_count=attempt,
                        error_message=err_msg,
                    )
                    if "auth" in err_msg.lower() or "sign in" in err_msg.lower():
                        raise AgyAuthRequiredError(err_msg)
                    last_exc = AgyExecutionError(err_msg)
                    continue

                response_text = str(payload.get("response", ""))
                structured = payload.get("structured_output")
                if not response_text.strip() and structured is None:
                    err_msg = f"agy returned empty response with status={payload.get('status')}"
                    self._log_attempt(
                        request_id=request_id,
                        agent_name=agent_name,
                        exe=exe,
                        selected_model=selected_model,
                        status="EMPTY_RESPONSE",
                        duration_ms=duration_ms,
                        exit_code=exit_code,
                        retry_count=attempt,
                        conversation_id=payload.get("conversation_id"),
                        usage=payload.get("usage") or {},
                        error_message=err_msg,
                    )
                    last_exc = AgyExecutionError(err_msg)
                    continue

                result = AgyInvocationResult(
                    conversation_id=payload.get("conversation_id"),
                    status=str(payload.get("status", "UNKNOWN")),
                    response=response_text,
                    structured_output=structured,
                    duration_seconds=payload.get("duration_seconds"),
                    duration_ms=duration_ms,
                    num_turns=payload.get("num_turns"),
                    usage=payload.get("usage") or {},
                    model=selected_model,
                    exit_code=exit_code or 0,
                    retry_count=attempt,
                    command_preview=[exe.name, "-p", "<prompt>", "--output-format", "json", "--model", selected_model],
                )
                self._log_attempt(
                    request_id=request_id,
                    agent_name=agent_name,
                    exe=exe,
                    selected_model=selected_model,
                    status=result.status,
                    duration_ms=duration_ms,
                    exit_code=result.exit_code,
                    retry_count=attempt,
                    conversation_id=result.conversation_id,
                    usage=result.usage,
                    response_chars=len(result.response),
                )
                return result

            assert last_exc is not None
            raise last_exc
        finally:
            if schema_file is not None:
                schema_file.unlink(missing_ok=True)

    @staticmethod
    def _log_attempt(
        *,
        request_id: str | None,
        agent_name: str,
        exe: Path,
        selected_model: str,
        status: str,
        duration_ms: float,
        exit_code: int | None,
        retry_count: int,
        conversation_id: str | None = None,
        usage: dict[str, Any] | None = None,
        error_message: str | None = None,
        response_chars: int = 0,
    ) -> None:
        record = {
            "request_id": request_id or "standalone_agy_call",
            "agent_name": agent_name,
            "agy_executable_path": str(exe),
            "selected_model": selected_model,
            "status": status,
            "execution_mode": "REAL_MODEL" if status == "SUCCESS" else "FAILED",
            "duration_ms": duration_ms,
            "exit_code": exit_code,
            "retry_count": retry_count,
            "conversation_id": conversation_id,
            "usage": usage or {},
            "response_chars": response_chars,
            "fallback_used": False,
            "error_message": error_message,
        }
        log_agy_event(record)
        if error_message or status != "SUCCESS":
            log_error_event(record)
