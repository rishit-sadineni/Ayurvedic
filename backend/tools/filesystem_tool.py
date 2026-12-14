"""Workspace-confined filesystem adapter mirroring DSH dsh-tool-fs / dsh-sandbox-policy."""

from __future__ import annotations

from pathlib import Path
from typing import Any

from .tool_status import PROJECT_ROOT, ToolCapabilityStatus, inspect_dsh_environment


class WorkspacePathError(PermissionError):
    """Raised when a path escapes the configured project workspace root."""


class FilesystemToolAdapter:
    """Real local filesystem adapter strictly confined to the project workspace."""

    def __init__(self, workspace_root: Path | None = None) -> None:
        self.workspace_root = (workspace_root or PROJECT_ROOT).resolve()

    def resolve_safe_path(self, relative_or_subpath: str | Path) -> Path:
        """Resolve a path and ensure it remains strictly inside workspace_root."""
        candidate = Path(relative_or_subpath)
        resolved = (
            candidate.resolve()
            if candidate.is_absolute()
            else (self.workspace_root / candidate).resolve()
        )
        try:
            resolved.relative_to(self.workspace_root)
        except ValueError as exc:
            raise WorkspacePathError(
                f"Access denied: path '{resolved}' is outside workspace root '{self.workspace_root}'."
            ) from exc
        return resolved

    def read_text(self, path: str | Path, max_chars: int = 50_000) -> dict[str, Any]:
        """Read UTF-8 text from a file inside the workspace."""
        target = self.resolve_safe_path(path)
        if not target.is_file():
            raise FileNotFoundError(f"File not found inside workspace: {target}")
        content = target.read_text(encoding="utf-8", errors="replace")
        truncated = len(content) > max_chars
        return {
            "path": str(target.relative_to(self.workspace_root)),
            "content": content[:max_chars],
            "truncated": truncated,
            "bytes": target.stat().st_size,
        }

    def write_text(self, path: str | Path, content: str, overwrite: bool = True) -> dict[str, Any]:
        """Write UTF-8 text to a file inside the workspace."""
        target = self.resolve_safe_path(path)
        if target.exists() and not overwrite:
            raise FileExistsError(f"File already exists and overwrite=False: {target}")
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content, encoding="utf-8")
        return {
            "path": str(target.relative_to(self.workspace_root)),
            "bytes_written": len(content.encode("utf-8")),
            "created_or_updated": True,
        }

    def list_dir(self, path: str | Path = ".") -> dict[str, Any]:
        """List directory entries inside the workspace."""
        target = self.resolve_safe_path(path)
        if not target.is_dir():
            raise NotADirectoryError(f"Directory not found inside workspace: {target}")
        entries = sorted(
            (
                {
                    "name": entry.name,
                    "type": "dir" if entry.is_dir() else "file",
                    "size": entry.stat().st_size if entry.is_file() else None,
                }
                for entry in target.iterdir()
            ),
            key=lambda item: (item["type"] != "dir", item["name"].lower()),
        )
        return {
            "path": str(target.relative_to(self.workspace_root)) if target != self.workspace_root else ".",
            "entries": entries,
        }

    def glob_files(self, pattern: str) -> list[str]:
        """Find files matching a glob pattern strictly inside the workspace."""
        matches: list[str] = []
        for match in self.workspace_root.glob(pattern):
            try:
                resolved = match.resolve()
                rel = resolved.relative_to(self.workspace_root)
                matches.append(str(rel))
            except ValueError:
                continue
        return sorted(matches)

    def status(self) -> ToolCapabilityStatus:
        env = inspect_dsh_environment()
        return ToolCapabilityStatus(
            name="filesystem",
            category="workspace_filesystem",
            dsh_package="@deepseek-ai/dsh-tool-fs + @deepseek-ai/dsh-sandbox-policy",
            dsh_tool_names=["read", "write", "edit", "apply_patch", "read_image", "glob", "grep"],
            purpose="Workspace-confined file read, write, directory listing, and search.",
            dsh_installed=env["dsh_runtime_ready"],
            dsh_enabled=env["dsh_profile_configured"],
            python_accessible=True,
            execution_mode="real_local",
            is_mock=False,
            available_in_dsh_only=False,
            configuration_required=(
                []
                if env["dsh_runtime_ready"]
                else ["Run 'pnpm install && pnpm run build' in deepseek-harness to invoke DSH-native fs tools."]
            ),
            notes=(
                "Python backend uses WorkspacePathError-enforced pathlib adapter pinned to project root; "
                "DSH native tools (@deepseek-ai/dsh-tool-fs) execute inside DSH Node sessions."
            ),
        )

    def run_self_test(self) -> dict[str, Any]:
        """Run a harmless read/list self-check inside the workspace."""
        listing = self.list_dir(".")
        audit = self.read_text("docs/DSH_TOOL_AUDIT.md", max_chars=200)
        outside_blocked = False
        try:
            self.resolve_safe_path("../../../Windows/System32")
        except WorkspacePathError:
            outside_blocked = True
        return {
            "ok": outside_blocked and len(listing["entries"]) > 0,
            "workspace_root": str(self.workspace_root),
            "top_level_count": len(listing["entries"]),
            "audit_preview_chars": len(audit["content"]),
            "outside_workspace_blocked": outside_blocked,
        }
