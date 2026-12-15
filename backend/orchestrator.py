"""Orchestrator for Ayurvedic Medicinal Plant Identification, real `agy` subagents, and research."""

from __future__ import annotations

import json
import os
import re
import uuid
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

from .agents.a1_input_processing import A1InputProcessor
from .agents.a2_detail_analysis import A2DetailAnalyzer
from .agents.a3_explainable_ai import A3ExplainableAI
from .agents.a4_a5_adapters import A4AdapterResult, A5AdapterResult, run_a4_adapter, run_a5_adapter
from .agents.a6_symptom_plant_mapping import A6SymptomPlantMapper
from .llm.agy_service import (
    DEFAULT_AGY_MODEL,
    AgyExecutionError,
    AgyLLMService,
    get_agy_status,
    resolve_agy_executable,
)
from .logging_system.execution_tracker import ExecutionTracker
from .tools.tool_registry import get_tool_registry

PROJECT_ROOT = Path(__file__).resolve().parents[1]
DEFAULT_ARTIFACTS_DIR = Path(
    os.environ.get("ARTIFACTS_DIR", str(PROJECT_ROOT / "data" / "artifacts"))
)
SAFE_ARTIFACT_ID_RE = re.compile(r"^[A-Za-z0-9_-]{4,64}$")

SUBAGENT_SCHEMA: dict[str, Any] = {
    "type": "object",
    "properties": {
        "role": {"type": "string"},
        "findings": {"type": "string"},
        "key_points": {"type": "array", "items": {"type": "string"}},
        "missing_or_risks": {"type": "array", "items": {"type": "string"}},
    },
    "required": ["role", "findings", "key_points", "missing_or_risks"],
}


class PipelineValidationError(ValueError):
    """Raised when A1 rejects the submitted inputs."""

    def __init__(
        self,
        errors: list[str],
        a1_output: dict[str, Any],
        request_id: str | None = None,
    ) -> None:
        super().__init__("; ".join(errors))
        self.errors = errors
        self.a1_output = a1_output
        self.request_id = request_id


class AyurvedicOrchestrator:
    """Coordinates A1 -> A2 -> (A4 / A5 / A4+A5) -> A6 -> A3, plus real `agy` subagent orchestration."""

    def __init__(
        self,
        db_path: Path | str | None = None,
        artifacts_dir: Path | str | None = None,
        llm_service: AgyLLMService | None = None,
        logs_dir: Path | str | None = None,
    ) -> None:
        self.a1 = A1InputProcessor()
        self.a2 = A2DetailAnalyzer()
        self.a6 = A6SymptomPlantMapper(db_path=db_path)
        self.a3 = A3ExplainableAI()
        self.artifacts_dir = Path(artifacts_dir) if artifacts_dir else DEFAULT_ARTIFACTS_DIR
        self.llm_service = llm_service or AgyLLMService()
        self.logs_dir = Path(logs_dir) if logs_dir is not None else None

    def _build_tracker(
        self,
        *,
        workflow: str,
        use_real_llm: bool,
        model: str | None,
    ) -> ExecutionTracker:
        exe = resolve_agy_executable()
        if use_real_llm:
            st = get_agy_status()
            agy_auth = st.auth_mode
            agy_ver = st.version
            agy_exe = st.executable_path
            selected_model = model or st.default_model or DEFAULT_AGY_MODEL
        else:
            agy_auth = "not_requested"
            agy_ver = None
            agy_exe = str(exe) if exe else None
            selected_model = None

        return ExecutionTracker(
            workflow=workflow,
            real_agy_enabled=use_real_llm,
            agy_auth_status=agy_auth,
            agy_executable_path=agy_exe,
            agy_version=agy_ver,
            selected_model=selected_model,
            logs_dir=self.logs_dir,
        )

    def run_analysis(
        self,
        plant_image_bytes: bytes | None = None,
        plant_filename: str | None = None,
        plant_content_type: str | None = None,
        skin_image_bytes: bytes | None = None,
        skin_filename: str | None = None,
        skin_content_type: str | None = None,
        symptoms_text: str | None = None,
        use_real_llm: bool = False,
        strict_real_llm: bool = True,
        model: str | None = None,
        conversation_id: str | None = None,
    ) -> dict[str, Any]:
        """Execute the routed agent pipeline and persist logs + non-sensitive JSON artifact."""
        tracker = self._build_tracker(
            workflow="pending_a1_routing",
            use_real_llm=use_real_llm,
            model=model,
        )
        selected_model = tracker.selected_model

        try:
            a1_out = self.a1.process(
                plant_image_bytes=plant_image_bytes,
                plant_filename=plant_filename,
                plant_content_type=plant_content_type,
                skin_image_bytes=skin_image_bytes,
                skin_filename=skin_filename,
                skin_content_type=skin_content_type,
                symptoms_text=symptoms_text,
                tracker=tracker,
            )
        except Exception as exc:
            tracker.finish(
                status="FAILED",
                output_status="VALIDATION_ERROR",
                execution_mode="REAL_AGENT",
                error_message=str(exc),
                summary=f"A1 threw unexpected exception: {exc}",
            )
            raise

        if not a1_out.valid:
            err_msg = "; ".join(a1_out.validation_errors)
            tracker.finish(
                status="FAILED",
                output_status="INVALID_INPUT",
                execution_mode="REAL_AGENT",
                error_message=err_msg,
                summary=f"Input validation failed: {err_msg}",
            )
            raise PipelineValidationError(
                a1_out.validation_errors,
                a1_out.model_dump(),
                request_id=tracker.request_id,
            )

        a2_out = self.a2.analyze(a1_out, tracker=tracker)

        fabricate_demo_scores = not use_real_llm

        def _execute_a4_a5() -> tuple[A4AdapterResult | None, A5AdapterResult | None, list[str]]:
            if a1_out.routing_mode == "plant_only":
                tracker.record_agent_stage(
                    "A4",
                    "OUTPUT_RETURNED",
                    execution_mode="SKIPPED",
                    output_status="SKIPPED",
                    summary="Skipped A4 for plant_only workflow",
                )
                assert a2_out.a5_payload is not None
                a5 = run_a5_adapter(
                    a2_out.a5_payload,
                    fabricate_demo_scores=fabricate_demo_scores,
                    tracker=tracker,
                )
                return None, a5, ["A1", "A2", "A5", "A6", "A3"]

            if a1_out.routing_mode == "symptoms_only":
                assert a2_out.a4_payload is not None
                a4 = run_a4_adapter(
                    a2_out.a4_payload,
                    fabricate_demo_scores=fabricate_demo_scores,
                    use_real_llm=use_real_llm,
                    strict_real_llm=strict_real_llm,
                    llm_service=self.llm_service if use_real_llm else None,
                    model=selected_model,
                    conversation_id=conversation_id,
                    request_id=tracker.request_id,
                    tracker=tracker,
                )
                tracker.record_agent_stage(
                    "A5",
                    "OUTPUT_RETURNED",
                    execution_mode="SKIPPED",
                    output_status="SKIPPED",
                    summary="Skipped A5 for symptoms_only workflow",
                )
                return a4, None, ["A1", "A2", "A4", "A6", "A3"]

            assert a2_out.a4_payload is not None and a2_out.a5_payload is not None
            with ThreadPoolExecutor(max_workers=2) as pool:
                f4 = pool.submit(
                    run_a4_adapter,
                    a2_out.a4_payload,
                    fabricate_demo_scores=fabricate_demo_scores,
                    use_real_llm=use_real_llm,
                    strict_real_llm=strict_real_llm,
                    llm_service=self.llm_service if use_real_llm else None,
                    model=selected_model,
                    conversation_id=conversation_id,
                    request_id=tracker.request_id,
                    tracker=tracker,
                )
                f5 = pool.submit(
                    run_a5_adapter,
                    a2_out.a5_payload,
                    fabricate_demo_scores=fabricate_demo_scores,
                    tracker=tracker,
                )
                return f4.result(), f5.result(), ["A1", "A2", "A4 + A5", "A6", "A3"]

        try:
            a4_out, a5_out, flow = _execute_a4_a5()
        except AgyExecutionError as exc:
            tracker.finish(
                status="FAILED",
                output_status="AGY_ERROR",
                execution_mode="FAILED",
                error_message=str(exc),
                summary=f"Real AGY execution failed in A4: {exc}",
            )
            raise

        a6_out = self.a6.map_records(a4_result=a4_out, a5_result=a5_out, tracker=tracker)

        llm_mode_actual = "REAL_MODEL" if use_real_llm else "MOCK_AGENT"
        real_agy_succeeded = False
        llm_error: str | None = None
        if a4_out and a4_out.execution_mode == "FALLBACK_RESPONSE":
            llm_mode_actual = "FALLBACK_RESPONSE"
            llm_error = a4_out.notes

        next_conv_id = (
            a4_out.agy_conversation_id
            if a4_out is not None and getattr(a4_out, "agy_conversation_id", None)
            else conversation_id
        )

        try:
            a3_out = self.a3.explain(
                a1_out,
                a4_out,
                a5_out,
                a6_out,
                llm_service=self.llm_service if use_real_llm else None,
                model=selected_model,
                conversation_id=next_conv_id,
                tracker=tracker,
            )
            real_agy_succeeded = bool(
                use_real_llm
                and (
                    a3_out.execution_mode == "REAL_MODEL"
                    or (a4_out is not None and a4_out.execution_mode == "REAL_MODEL")
                )
            )
        except AgyExecutionError as exc:
            llm_error = str(exc)
            if strict_real_llm or not use_real_llm:
                tracker.finish(
                    status="FAILED",
                    output_status="AGY_ERROR",
                    execution_mode="FAILED",
                    error_message=llm_error,
                    summary=f"Real AGY execution failed in A3: {llm_error}",
                )
                raise
            llm_mode_actual = "FALLBACK_RESPONSE"
            a3_out = self.a3.explain(
                a1_out,
                a4_out,
                a5_out,
                a6_out,
                llm_service=None,
                tracker=tracker,
            )
            a3_out.execution_mode = "FALLBACK_RESPONSE"
            a3_out.llm_provider = "fallback_after_agy_error"
            a3_out.is_placeholder = True

        artifact_id = f"run_{uuid.uuid4().hex[:12]}"
        created_at = datetime.now(timezone.utc).isoformat()

        overall_mode = (
            "FALLBACK_RESPONSE"
            if llm_mode_actual == "FALLBACK_RESPONSE"
            else ("REAL_MODEL" if real_agy_succeeded else "MOCK_AGENT")
        )
        tracker.finish(
            status="COMPLETED",
            output_status="SUCCESS",
            execution_mode=overall_mode,
            error_message=llm_error,
            summary=f"Completed {a1_out.routing_mode} pipeline ({overall_mode})",
        )

        result = {
            "request_id": tracker.request_id,
            "artifact_id": artifact_id,
            "demo_mode": True,
            "demo_banner": "DEMO MODE: Test environment output. Not medical advice.",
            "execution_mode": overall_mode,
            "llm_mode_requested": "REAL_MODEL" if use_real_llm else "MOCK_AGENT",
            "llm_mode_actual": llm_mode_actual,
            "real_agy_succeeded": real_agy_succeeded,
            "selected_model": a3_out.selected_model or selected_model,
            "agy_conversation_id": a3_out.agy_conversation_id or conversation_id,
            "agy_version": tracker.agy_version,
            "agy_auth_status": tracker.agy_auth_status,
            "llm_error": llm_error,
            "created_at": created_at,
            "routing_mode": a1_out.routing_mode,
            "execution_flow": flow,
            "execution_trace": tracker.to_dict(),
            "agents": {
                "a1_input_processing": a1_out.model_dump(),
                "a2_detail_analysis": a2_out.model_dump(),
                "a4_symptom_identification": a4_out.model_dump() if a4_out else None,
                "a5_plant_identification": a5_out.model_dump() if a5_out else None,
                "a6_symptom_plant_mapping": a6_out.model_dump(),
                "a3_explainable_ai": a3_out.model_dump(),
            },
        }
        self._save_artifact(artifact_id, result)
        return result

    def run_agy_orchestration(
        self,
        prompt: str,
        subagent_roles: list[str] | None = None,
        model: str | None = None,
        effort: str | None = None,
        mode: str | None = None,
        conversation_id: str | None = None,
    ) -> dict[str, Any]:
        """Run multi-subagent fan-out and coordinator synthesis using real `agy` CLI."""
        clean_prompt = prompt.strip()
        if not clean_prompt:
            raise ValueError("Orchestration prompt must not be empty.")

        tracker = self._build_tracker(
            workflow="agy_subagent_orchestration",
            use_real_llm=True,
            model=model,
        )
        selected_model = tracker.selected_model or DEFAULT_AGY_MODEL

        roles = [r.strip() for r in (subagent_roles or []) if r.strip()]
        if not roles:
            roles = ["symptom_analyst", "botanical_researcher", "safety_auditor"]

        def _run_worker(role: str) -> dict[str, Any]:
            agent_label = f"Subagent:{role}"
            tracker.record_agent_stage(
                agent_label,
                "STARTED",
                execution_mode="REAL_MODEL",
                summary=f"Invoking agy worker ({selected_model})",
            )
            try:
                worker_prompt = (
                    f"You are subagent '{role}' in an Ayurvedic Medicinal Plant ID test environment. "
                    "Do NOT scan workspace files unless required. Analyze the user task from your role's perspective. "
                    "Do NOT make clinical prescriptions or fabricate evidence.\n"
                    f"Task: {clean_prompt}"
                )
                tracker.record_agent_stage(
                    agent_label,
                    "PROCESSING",
                    execution_mode="REAL_MODEL",
                    summary=f"Waiting for agy response ({selected_model})",
                )
                res = self.llm_service.invoke(
                    worker_prompt,
                    json_schema=SUBAGENT_SCHEMA,
                    model=selected_model,
                    effort=effort,
                    mode=mode,
                    request_id=tracker.request_id,
                    agent_name=agent_label,
                )
                tracker.record_agent_stage(
                    agent_label,
                    "COMPLETED",
                    execution_mode="REAL_MODEL",
                    retry_count=res.retry_count,
                    output_status="REAL_AGY_RESPONSE",
                    summary=f"Completed in {res.duration_seconds}s",
                )
                return {
                    "role": role,
                    "execution_mode": "REAL_MODEL",
                    "conversation_id": res.conversation_id,
                    "status": res.status,
                    "exit_code": res.exit_code,
                    "retry_count": res.retry_count,
                    "duration_seconds": res.duration_seconds,
                    "usage": res.usage,
                    "output": res.structured_output if res.structured_output is not None else res.response,
                }
            except Exception as exc:
                tracker.record_agent_stage(
                    agent_label,
                    "FAILED",
                    execution_mode="REAL_MODEL",
                    error_message=str(exc),
                    summary=f"Subagent failed: {exc}",
                )
                raise

        try:
            with ThreadPoolExecutor(max_workers=min(len(roles), 4)) as pool:
                subagent_results = list(pool.map(_run_worker, roles))

            tracker.record_agent_stage(
                "Coordinator",
                "STARTED",
                execution_mode="REAL_MODEL",
                summary=f"Synthesizing {len(subagent_results)} subagent report(s)",
            )
            coordinator_prompt = (
                "You are the Coordinator Agent aggregating the parallel subagent outputs below into one concise, "
                "structured answer for the user (keep DEMO MODE / non-medical-advice guardrails):\n"
                f"Original task: {clean_prompt}\n"
                f"Subagent reports: {json.dumps(subagent_results, ensure_ascii=False)}"
            )
            coord_res = self.llm_service.invoke(
                coordinator_prompt,
                model=selected_model,
                effort=effort,
                mode=mode,
                conversation_id=conversation_id,
                request_id=tracker.request_id,
                agent_name="Coordinator",
            )
            tracker.record_agent_stage(
                "Coordinator",
                "COMPLETED",
                execution_mode="REAL_MODEL",
                retry_count=coord_res.retry_count,
                output_status="REAL_AGY_RESPONSE",
                summary="Coordinator synthesis complete",
            )
        except Exception as exc:
            tracker.finish(
                status="FAILED",
                output_status="AGY_ERROR",
                execution_mode="FAILED",
                error_message=str(exc),
                summary=f"agy orchestration failed: {exc}",
            )
            raise

        tracker.finish(
            status="COMPLETED",
            output_status="SUCCESS",
            execution_mode="REAL_MODEL",
            summary=f"agy orchestration completed with {len(subagent_results)} subagents",
        )

        artifact_id = f"orch_{uuid.uuid4().hex[:12]}"
        payload = {
            "request_id": tracker.request_id,
            "artifact_id": artifact_id,
            "demo_mode": True,
            "execution_mode": "REAL_MODEL",
            "real_agy_succeeded": True,
            "selected_model": selected_model,
            "agy_conversation_id": coord_res.conversation_id or conversation_id,
            "agy_version": tracker.agy_version,
            "agy_auth_status": tracker.agy_auth_status,
            "llm_provider": "agy_cli_headless",
            "created_at": datetime.now(timezone.utc).isoformat(),
            "prompt": clean_prompt,
            "execution_flow": ["Coordinator", *[f"Subagent:{r}" for r in roles], "Coordinator:Synthesize"],
            "execution_trace": tracker.to_dict(),
            "subagent_results": subagent_results,
            "coordinator_result": {
                "conversation_id": coord_res.conversation_id,
                "status": coord_res.status,
                "exit_code": coord_res.exit_code,
                "retry_count": coord_res.retry_count,
                "duration_seconds": coord_res.duration_seconds,
                "usage": coord_res.usage,
                "response": coord_res.response,
            },
        }
        self._save_artifact(artifact_id, payload)
        return payload

    def _save_artifact(self, artifact_id: str, payload: dict[str, Any]) -> Path:
        self.artifacts_dir.mkdir(parents=True, exist_ok=True)
        path = self.artifacts_dir / f"{artifact_id}.json"
        path.write_text(json.dumps(payload, indent=2), encoding="utf-8")
        return path

    def get_artifact(self, artifact_id: str) -> dict[str, Any]:
        """Load a previously generated analysis or orchestration artifact by validated ID."""
        if not SAFE_ARTIFACT_ID_RE.match(artifact_id):
            raise ValueError("Invalid artifact ID format.")
        path = (self.artifacts_dir / f"{artifact_id}.json").resolve()
        if not path.is_file():
            raise FileNotFoundError(f"Artifact '{artifact_id}' not found.")
        return json.loads(path.read_text(encoding="utf-8"))

    def run_external_research(
        self,
        url: str | None = None,
        query: str | None = None,
    ) -> dict[str, Any]:
        """Run Phase 7/8 external website research workflow, strictly separate from Dataset 4."""
        clean_url = url.strip() if url else None
        clean_query = query.strip() if query else None
        if not clean_url and not clean_query:
            raise ValueError("Provide either a public website URL or a research search query.")

        tracker = self._build_tracker(
            workflow="external_research",
            use_real_llm=False,
            model=None,
        )
        registry = get_tool_registry()
        search_output: dict[str, Any] | None = None
        page_output: dict[str, Any] | None = None
        errors: list[str] = []

        if clean_query:
            tracker.record_agent_stage(
                "WebSearch",
                "STARTED",
                execution_mode="MOCK_AGENT",
                summary="Running external research search adapter",
            )
            search_output = registry.web_search.search(clean_query)
            tracker.record_agent_stage(
                "WebSearch",
                "COMPLETED",
                execution_mode="MOCK_AGENT" if search_output.get("is_mock") else "REAL_AGENT",
                fallback_used=bool(search_output.get("is_mock")),
                summary=f"Returned {len(search_output.get('results') or [])} unverified result(s)",
            )

        if clean_url:
            tracker.record_agent_stage(
                "WebsiteReader",
                "STARTED",
                execution_mode="REAL_AGENT",
                summary=f"Fetching public URL {clean_url}",
            )
            try:
                page_output = registry.website_reader.fetch_page(clean_url)
                tracker.record_agent_stage(
                    "WebsiteReader",
                    "COMPLETED",
                    execution_mode="REAL_AGENT",
                    summary=f"Extracted title='{page_output.get('title')}'",
                )
            except Exception as exc:
                err_msg = f"Website fetch failed: {exc}"
                errors.append(err_msg)
                tracker.record_agent_stage(
                    "WebsiteReader",
                    "FAILED",
                    execution_mode="REAL_AGENT",
                    error_message=err_msg,
                    summary=err_msg,
                )

        tracker.finish(
            status="COMPLETED" if not errors or page_output or search_output else "FAILED",
            output_status="UNVERIFIED_EXTERNAL_RESEARCH",
            execution_mode="REAL_AGENT" if page_output else "MOCK_AGENT",
            error_message="; ".join(errors) if errors else None,
            summary="External research completed (kept separate from Dataset 4)",
        )

        return {
            "request_id": tracker.request_id,
            "demo_mode": True,
            "verified": False,
            "verification_label": "UNVERIFIED_EXTERNAL_RESEARCH",
            "kept_separate_from_dataset4": True,
            "privacy_notice": "No private health data or uploaded images were sent to external sites.",
            "retrieved_at": datetime.now(timezone.utc).isoformat(),
            "query": clean_query,
            "requested_url": clean_url,
            "search_result": search_output,
            "page_extraction": page_output,
            "errors": errors,
        }
