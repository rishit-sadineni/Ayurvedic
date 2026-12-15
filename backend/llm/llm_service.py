"""Conversation memory store and LLM runtime status (no Ollama or external API keys)."""

from __future__ import annotations

import threading
import uuid
from datetime import datetime, timezone
from typing import Any

from pydantic import BaseModel


class LLMUnavailableError(RuntimeError):
    """Raised when general-purpose LLM chat is requested without an active LLM backend."""


class LLMExecutionError(RuntimeError):
    """Raised when an LLM backend execution fails."""


class LLMStatus(BaseModel):
    """Honest status of general-purpose LLM availability."""

    configured: bool = False
    provider: str = "none"
    model: str | None = None
    message: str = (
        "No general-purpose LLM backend is configured. Local ML models (BioCLIP 2.5 plant ID, "
        "DenseNet201 skin analysis, symptom retrieval, botanical mapping, and web search) are active."
    )


class LLMResponse(BaseModel):
    """Normalized LLM completion payload."""

    provider: str = "none"
    model: str = ""
    text: str
    usage: dict[str, Any] = {}
    duration_ms: float = 0.0
    conversation_id: str | None = None


class ConversationStore:
    """Thread-safe multi-turn conversation history and analysis context store."""

    def __init__(self, max_turns_per_session: int = 30) -> None:
        self._lock = threading.RLock()
        self._sessions: dict[str, dict[str, Any]] = {}
        self._max_turns = max_turns_per_session

    def ensure_session(self, conversation_id: str | None = None) -> str:
        with self._lock:
            cid = (
                conversation_id.strip()
                if conversation_id and conversation_id.strip()
                else f"conv_{uuid.uuid4().hex[:12]}"
            )
            if cid not in self._sessions:
                self._sessions[cid] = {
                    "created_at": datetime.now(timezone.utc).isoformat(),
                    "messages": [],
                    "last_analysis_context": None,
                }
            return cid

    def append_turn(self, conversation_id: str, role: str, content: str) -> None:
        with self._lock:
            cid = self.ensure_session(conversation_id)
            msgs: list[dict[str, str]] = self._sessions[cid]["messages"]
            msgs.append(
                {
                    "role": role,
                    "content": content,
                    "timestamp": datetime.now(timezone.utc).isoformat(),
                }
            )
            max_msgs = self._max_turns * 2
            if len(msgs) > max_msgs:
                self._sessions[cid]["messages"] = msgs[-max_msgs:]

    def get_messages(self, conversation_id: str) -> list[dict[str, str]]:
        with self._lock:
            sess = self._sessions.get(conversation_id)
            if not sess:
                return []
            return [{"role": m["role"], "content": m["content"]} for m in sess["messages"]]

    def set_last_analysis_context(self, conversation_id: str, context: dict[str, Any]) -> None:
        with self._lock:
            cid = self.ensure_session(conversation_id)
            self._sessions[cid]["last_analysis_context"] = context

    def get_last_analysis_context(self, conversation_id: str) -> dict[str, Any] | None:
        with self._lock:
            sess = self._sessions.get(conversation_id)
            return sess.get("last_analysis_context") if sess else None

    def clear_session(self, conversation_id: str) -> None:
        with self._lock:
            self._sessions.pop(conversation_id, None)


_GLOBAL_CONVERSATIONS = ConversationStore()


def get_conversation_store() -> ConversationStore:
    return _GLOBAL_CONVERSATIONS


class LocalLLMService:
    """Placeholder-free LLM service reporting unavailable until a supported runtime is selected."""

    def get_status(self) -> LLMStatus:
        return LLMStatus()

    def generate_chat(
        self,
        messages: list[dict[str, str]],
        *,
        system_prompt: str | None = None,
        model: str | None = None,
        temperature: float = 0.3,
        max_tokens: int = 1024,
        timeout_seconds: float = 60.0,
        request_id: str | None = None,
        conversation_id: str | None = None,
        agent_name: str = "LocalLLMService",
    ) -> LLMResponse:
        raise LLMUnavailableError(
            "General-purpose conversational LLM is not enabled. Antigravity does not provide a standalone "
            "model-free backend for website visitors, and external APIs/Ollama are disabled. "
            "You can still analyze plant images, skin images, symptoms, botanical queries, and public web URLs."
        )
