"""Pydantic request and response schemas for the AUSHIQ (Nature Meets Intelligence) backend."""

from __future__ import annotations

from typing import Any

from pydantic import BaseModel, Field


class HealthResponse(BaseModel):
    status: str
    service: str
    models_ready: dict[str, Any]
    datasets_ready: dict[str, Any]
    llm_status: dict[str, Any]


class ToolsStatusResponse(BaseModel):
    tools: list[dict[str, Any]]
    summary: dict[str, int]


class ChatJsonRequest(BaseModel):
    message: str = Field(..., min_length=1, description="User question or symptom/plant inquiry.")
    conversation_id: str | None = Field(default=None, description="Session ID for multi-turn follow-ups.")
    use_web_search: bool = Field(default=False, description="Force public web search enrichment.")
    model: str | None = Field(default=None, description="Optional model override for the configured LLM provider.")


class SourceLink(BaseModel):
    title: str
    url: str | None = None
    source: str | None = None
    snippet: str | None = None


class ChatAnalysisResponse(BaseModel):
    request_id: str
    artifact_id: str
    conversation_id: str
    created_at: str
    routing_mode: str
    answer: str
    plant_identification: dict[str, Any] | None = None
    symptom_analysis: dict[str, Any] | None = None
    knowledge_mapping: dict[str, Any] | None = None
    sources: list[SourceLink] = Field(default_factory=list)
    safety_notices: list[str] = Field(default_factory=list)
    llm_provider: str = "unconfigured"
    selected_model: str | None = None
    llm_configured: bool = False
    llm_error: str | None = None
    execution_mode: str = "REAL_AGENT"
    execution_flow: list[str] = Field(default_factory=list)
    execution_trace: dict[str, Any] = Field(default_factory=dict)
    agents: dict[str, Any] = Field(default_factory=dict)


class ResearchRequest(BaseModel):
    url: str | None = Field(default=None, description="Public http(s) URL to fetch and extract.")
    query: str | None = Field(default=None, description="Public research search query.")
    summarize: bool = Field(default=True, description="Summarize results if an LLM provider is configured.")


class ResearchResponse(BaseModel):
    request_id: str
    verified: bool = False
    verification_label: str = "EXTERNAL_PUBLIC_WEB"
    privacy_notice: str
    retrieved_at: str
    query: str | None = None
    requested_url: str | None = None
    summary: str | None = None
    search_result: dict[str, Any] | None = None
    page_extraction: dict[str, Any] | None = None
    sources: list[SourceLink] = Field(default_factory=list)
    errors: list[str] = Field(default_factory=list)
