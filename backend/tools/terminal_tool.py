"""Bounded local command execution adapter mirroring DSH dsh-tool-pwsh safety boundaries."""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path
from typing import Any

from .tool_status import PROJECT_ROOT, ToolCapabilityStatus, inspect_dsh_environment

# Allowlist of safe read/test prefixes when executed automatically without destructive flags.
SAFE_COMMAND_PREFIXES = (
    "python --version",
    "python -V",
    "python -m pytest",
    "python -c",
    "pytest",
    "node --version",
    "pnpm --version",
    "git status",
    "git --version",
)

DESTRUCTIVE_PATTERNS = (
    re.compile(r"\b(rm|del|erase|rmdir|rd|format|diskpart|shutdown|reboot|reg)\b", re.IGNORECASE),
    re.compile(r"\bRemove-Item\b", re.IGNORECASE),
    re.compile(r"\bgit\s+(reset\s+--hard|clean\s+-fdx?|push\s+--force)\b", re.IGNORECASE),
    re.compile(r"\.\.[\\/]"),
)


class CommandPolicyError(PermissionError):
    """Raised when a command violates workspace or destructive-command policy."""


class TerminalToolAdapter:
    """Real subprocess execution adapter scoped to the project workspace (not a fake terminal)."""

    def __init__(self, workspace_root: Path | None = None) -> None:
        self.workspace_root = (workspace_root or PROJECT_ROOT).resolve()

    def validate_command(self, command: list[str], allow_unlisted: bool = False) -> None:
        """Reject destructive commands or parent-traversal paths."""
        if not command:
            raise CommandPolicyError("Command cannot be empty.")
        joined = " ".join(command)
        for pattern in DESTRUCTIVE_PATTERNS:
            if pattern.search(joined):
                raise CommandPolicyError(
                    f"Command blocked by safety policy (destructive or out-of-workspace pattern): {joined}"
                )
        if not allow_unlisted and not any(joined.startswith(prefix) for prefix in SAFE_COMMAND_PREFIXES):
            raise CommandPolicyError(
                f"Command '{joined}' requires explicit approval (not in harmless read/test allowlist)."
            )

    def execute(
        self,
        command: list[str],
        timeout_seconds: int = 15,
        allow_unlisted: bool = False,
    ) -> dict[str, Any]:
        """Run a bounded subprocess inside workspace_root."""
        self.validate_command(command, allow_unlisted=allow_unlisted)
        executable = sys.executable if command[0] == "python" else command[0]
        args = [executable, *command[1:]]
        completed = subprocess.run(
            args,
            cwd=str(self.workspace_root),
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            timeout=timeout_seconds,
            shell=False,
            check=False,
        )
        return {
            "command": command,
            "cwd": str(self.workspace_root),
            "returncode": completed.returncode,
            "stdout": completed.stdout.strip(),
            "stderr": completed.stderr.strip(),
        }

    def status(self) -> ToolCapabilityStatus:
        env = inspect_dsh_environment()
        return ToolCapabilityStatus(
            name="terminal",
            category="command_execution",
            dsh_package="@deepseek-ai/dsh-tool-pwsh + @deepseek-ai/dsh-pwsh-sandbox",
            dsh_tool_names=["pwsh", "job_list", "job_output", "job_kill"],
            purpose="Execute Python scripts, pytest suites, FastAPI server, and version checks inside workspace.",
            dsh_installed=env["dsh_runtime_ready"],
            dsh_enabled=env["dsh_profile_configured"],
            python_accessible=True,
            execution_mode="real_local",
            is_mock=False,
            available_in_dsh_only=False,
            configuration_required=(
                []
                if env["dsh_runtime_ready"]
                else ["Build DSH ('pnpm install && pnpm run build') to run commands through DSH pwsh-sandbox."]
            ),
            notes=(
                "Python backend executes allowlisted non-destructive commands via subprocess.run(shell=False) "
                "confined to workspace_root. DSH native 'pwsh' runs inside DSH with Windows ACL sandbox."
            ),
        )

    def run_self_test(self) -> dict[str, Any]:
        """Run a harmless Python version check and verify destructive commands are blocked."""
        res = self.execute(["python", "--version"])
        destructive_blocked = False
        try:
            self.validate_command(["del", "C:\\Windows\\system.ini"])
        except CommandPolicyError:
            destructive_blocked = True
        return {
            "ok": res["returncode"] == 0 and destructive_blocked,
            "python_version_output": res["stdout"] or res["stderr"],
            "destructive_command_blocked": destructive_blocked,
        }
