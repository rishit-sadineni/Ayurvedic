"""Unified conversational chatbot + 4-model cooperative agent service."""

from __future__ import annotations

from typing import Any

from .coordination import CoordinatedAgentPipeline
from .llm.agy_service import AgyLLMService
from .logging_system.logger import log_application_event


class UnifiedChatService:
    """Single-session conversational assistant routing general questions and 4-model cooperation."""

    def __init__(
        self,
        llm_service: AgyLLMService | None = None,
        db_path: str | None = None,
    ) -> None:
        self.llm_service = llm_service or AgyLLMService()
        self.pipeline = CoordinatedAgentPipeline(llm_service=self.llm_service, db_path=db_path)

    def handle_turn(
        self,
        *,
        message: str | None = None,
        plant_image_bytes: bytes | None = None,
        plant_filename: str | None = None,
        plant_content_type: str | None = None,
        skin_image_bytes: bytes | None = None,
        skin_filename: str | None = None,
        skin_content_type: str | None = None,
        session_id: str = "default",
        use_real_llm: bool = True,
        model: str | None = None,
        effort: str | None = None,
    ) -> dict[str, Any]:
        result = self.pipeline.run_turn(
            message=message,
            plant_image_bytes=plant_image_bytes,
            plant_filename=plant_filename,
            plant_content_type=plant_content_type,
            skin_image_bytes=skin_image_bytes,
            skin_filename=skin_filename,
            skin_content_type=skin_content_type,
            session_id=session_id,
            use_real_llm=use_real_llm,
            model=model,
            effort=effort,
        )
        log_application_event({
            "request_id": result["request_id"],
            "agent_name": "UnifiedChat",
            "event": "CHAT_TURN",
            "session_id": session_id,
            "conversation_id": result.get("conversation_id"),
            "intent": result.get("intent"),
            "tool_count": len(result.get("tool_calls") or []),
            "agent_message_count": len(result.get("agent_messages") or []),
            "duration_ms": result.get("duration_ms"),
        })
        return result
