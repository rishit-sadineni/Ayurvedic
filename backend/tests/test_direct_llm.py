"""Tests for LocalLLMService status and ConversationStore (no Ollama or external APIs)."""

from __future__ import annotations

import pytest

from backend.llm.llm_service import (
    ConversationStore,
    LLMUnavailableError,
    LocalLLMService,
)


def test_local_llm_reports_unavailable_honestly():
    svc = LocalLLMService()
    st = svc.get_status()
    assert st.configured is False
    assert st.provider == "none"
    assert "ollama" not in st.message.lower()

    with pytest.raises(LLMUnavailableError) as exc_info:
        svc.generate_chat([{"role": "user", "content": "What is 1+1?"}])
    assert "antigravity" in str(exc_info.value).lower()


def test_conversation_store_history():
    store = ConversationStore(max_turns_per_session=5)
    cid = store.ensure_session()
    store.append_turn(cid, "user", "Check Neem leaf")
    store.append_turn(cid, "assistant", "Azadirachta indica")
    msgs = store.get_messages(cid)
    assert len(msgs) == 2
    assert msgs[0]["content"] == "Check Neem leaf"
    store.clear_session(cid)
    assert store.get_messages(cid) == []
