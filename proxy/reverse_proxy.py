"""Local HTTP reverse proxy routing /dsh/* -> DSH (3080) and /* -> FastAPI (8000)."""

from __future__ import annotations

import os
from typing import Any

import httpx
import uvicorn
from fastapi import FastAPI, Request, Response
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import JSONResponse

DEFAULT_FASTAPI_UPSTREAM = os.environ.get("FASTAPI_UPSTREAM_URL", "http://127.0.0.1:8000").rstrip("/")
DEFAULT_DSH_UPSTREAM = os.environ.get("DSH_UPSTREAM_URL", "http://127.0.0.1:3080").rstrip("/")
DEFAULT_PROXY_HOST = os.environ.get("PROXY_HOST", "127.0.0.1")
DEFAULT_PROXY_PORT = int(os.environ.get("PROXY_PORT", "9000"))

HOP_BY_HOP_HEADERS = frozenset({
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailers",
    "transfer-encoding",
    "upgrade",
    "host",
    "content-length",
})


def _filter_headers(headers: Any) -> dict[str, str]:
    return {
        k: v
        for k, v in headers.items()
        if k.lower() not in HOP_BY_HOP_HEADERS
    }


def _rewrite_dsh_path(path: str) -> str:
    """Strip the /dsh prefix before forwarding to the DSH Web UI upstream."""
    if path == "/dsh" or path == "/dsh/":
        return "/"
    if path.startswith("/dsh/"):
        return path[len("/dsh"):]
    return path


async def _probe_upstream(
    client: httpx.AsyncClient,
    name: str,
    base_url: str,
    health_path: str,
) -> dict[str, Any]:
    target = f"{base_url}{health_path}"
    try:
        resp = await client.get(target, timeout=2.0)
        return {
            "name": name,
            "base_url": base_url,
            "reachable": True,
            "status_code": resp.status_code,
        }
    except httpx.HTTPError as exc:
        return {
            "name": name,
            "base_url": base_url,
            "reachable": False,
            "error": str(exc),
        }


def create_proxy_app(
    fastapi_upstream: str = DEFAULT_FASTAPI_UPSTREAM,
    dsh_upstream: str = DEFAULT_DSH_UPSTREAM,
    transport: httpx.AsyncBaseTransport | None = None,
) -> FastAPI:
    """Create a FastAPI-powered local HTTP reverse proxy application."""
    fastapi_base = fastapi_upstream.rstrip("/")
    dsh_base = dsh_upstream.rstrip("/")

    proxy_app = FastAPI(
        title="Local HTTP Reverse Proxy (FastAPI + DeepSeek Harness)",
        description=(
            f"Routes /dsh/* -> {dsh_base} and /api/*, /docs, / -> {fastapi_base}. "
            "DEMO MODE local development proxy."
        ),
        version="0.1.0",
    )

    proxy_app.add_middleware(
        CORSMiddleware,
        allow_origins=["*"],
        allow_credentials=False,
        allow_methods=["*"],
        allow_headers=["*"],
    )

    def _new_client() -> httpx.AsyncClient:
        kwargs: dict[str, Any] = {"timeout": 30.0, "follow_redirects": False}
        if transport is not None:
            kwargs["transport"] = transport
        return httpx.AsyncClient(**kwargs)

    @proxy_app.get("/proxy/health")
    async def proxy_health() -> dict[str, Any]:
        async with _new_client() as client:
            fastapi_probe = await _probe_upstream(client, "fastapi", fastapi_base, "/api/v1/health")
            dsh_probe = await _probe_upstream(client, "deepseek-harness", dsh_base, "/")
        return {
            "proxy_status": "ok",
            "routes": {
                "/dsh/*": dsh_base,
                "/api/*, /docs, /": fastapi_base,
            },
            "upstreams": {
                "fastapi": fastapi_probe,
                "deepseek_harness": dsh_probe,
            },
        }

    @proxy_app.api_route(
        "/{full_path:path}",
        methods=["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "HEAD"],
    )
    async def forward_request(request: Request, full_path: str) -> Response:
        raw_path = "/" + full_path if full_path else "/"
        if raw_path == "/dsh" or raw_path.startswith("/dsh/"):
            upstream_name = "deepseek-harness"
            upstream_base = dsh_base
            target_path = _rewrite_dsh_path(raw_path)
        else:
            upstream_name = "fastapi"
            upstream_base = fastapi_base
            target_path = raw_path

        query = request.url.query
        target_url = f"{upstream_base}{target_path}" + (f"?{query}" if query else "")
        fwd_headers = _filter_headers(request.headers)
        fwd_headers["X-Forwarded-Proto"] = request.url.scheme
        if request.client:
            fwd_headers["X-Forwarded-For"] = request.client.host
        fwd_headers["X-Proxy-Upstream"] = upstream_name

        body = await request.body()
        try:
            async with _new_client() as client:
                upstream_resp = await client.request(
                    method=request.method,
                    url=target_url,
                    headers=fwd_headers,
                    content=body if body else None,
                )
        except httpx.HTTPError as exc:
            return JSONResponse(
                status_code=502,
                content={
                    "error": "Bad Gateway",
                    "upstream": upstream_name,
                    "target_url": target_url,
                    "detail": f"Upstream '{upstream_name}' at {upstream_base} is unreachable: {exc}",
                },
            )

        resp_headers = _filter_headers(upstream_resp.headers)
        resp_headers["X-Proxy-By"] = "ayurvedic-local-reverse-proxy"
        resp_headers["X-Proxy-Upstream"] = upstream_name
        return Response(
            content=upstream_resp.content,
            status_code=upstream_resp.status_code,
            headers=resp_headers,
            media_type=upstream_resp.headers.get("content-type"),
        )

    return proxy_app


app = create_proxy_app()


if __name__ == "__main__":
    uvicorn.run(app, host=DEFAULT_PROXY_HOST, port=DEFAULT_PROXY_PORT)
