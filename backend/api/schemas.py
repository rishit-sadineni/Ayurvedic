"""Pydantic request and response schemas for the FastAPI endpoints."""

from __future__ import annotations

from typing import Any

from pydantic import BaseModel, Field


class HealthResponse(BaseModel):
    status: str
    demo_mode: bool = True
    service: str
    dataset4_seeded: dict[str, int]
    dsh_environment: dict[str, Any]


class ToolsStatusResponse(BaseModel):
    demo_mode: bool = True
    dsh_environment: dict[str, Any]
    tools: list[dict[str, Any]]
    summary: dict[str, int]


class AnalyzeResponse(BaseModel):
    request_id: str
    artifact_id: str
    demo_mode: bool = True
    demo_banner: str
    execution_mode: str
    llm_mode_requested: str
    llm_mode_actual: str
    real_agy_succeeded: bool = False
    selected_model: str | None = None
    agy_conversation_id: str | None = None
    agy_version: str | None = None
    agy_auth_status: str | None = None
    llm_error: str | None = None
    created_at: str
    routing_mode: str
    execution_flow: list[str]
    execution_trace: dict[str, Any]
    agents: dict[str, Any]


class AgyOrchestrationRequest(BaseModel):
    prompt: str = Field(..., min_length=1, description="Task prompt for multi-subagent orchestration via `agy`.")
    subagent_roles: list[str] | None = Field(
        default=None,
        description="Optional list of subagent roles; defaults to symptom_analyst, botanical_researcher, safety_auditor.",
    )
    model: str | None = Field(default=None, description="Optional model override passed to `agy --model`.")
    effort: str | None = Field(default=None, description="Optional reasoning effort: none|low|medium|high|xhigh|max.")
    mode: str | None = Field(default=None, description="Optional agy execution mode: auto, accept-edits, or plan.")
    conversation_id: str | None = Field(default=None, description="Optional AGY conversation_id to continue one session.")


class AgyOrchestrationResponse(BaseModel):
    request_id: str
    artifact_id: str
    demo_mode: bool = True
    execution_mode: str = "REAL_MODEL"
    real_agy_succeeded: bool = True
    selected_model: str | None = None
    agy_conversation_id: str | None = None
    agy_version: str | None = None
    agy_auth_status: str | None = None
    llm_provider: str
    created_at: str
    prompt: str
    execution_flow: list[str]
    execution_trace: dict[str, Any]
    subagent_results: list[dict[str, Any]]
    coordinator_result: dict[str, Any]


class ResearchRequest(BaseModel):
    url: str | None = Field(default=None, description="Public http(s) URL to fetch and extract.")
    query: str | None = Field(default=None, description="Medicinal plant research query.")


class ChatResponse(BaseModel):
    request_id: str
    session_id: str
    conversation_id: str | None = None
    execution_mode: str
    model: str | None = None
    intent: str
    reply: str
    tool_calls: list[dict[str, Any]] = Field(default_factory=list)
    agent_messages: list[dict[str, Any]] = Field(default_factory=list)
    duration_ms: float | None = None
    usage: dict[str, Any] = Field(default_factory=dict)


class ResearchResponse(BaseModel):
    request_id: str
    demo_mode: bool = True
    verified: bool = False
    verification_label: str
    kept_separate_from_dataset4: bool = True
    privacy_notice: str
    retrieved_at: str
    query: str | None = None
    requested_url: str | None = None
    search_result: dict[str, Any] | None = None
    page_extraction: dict[str, Any] | None = None
    errors: list[str] = Field(default_factory=list)
