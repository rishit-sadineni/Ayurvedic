"""Unit and integration tests for the local HTTP reverse proxy."""

from __future__ import annotations

import httpx
from fastapi.testclient import TestClient

from proxy.reverse_proxy import create_proxy_app


def test_proxy_routes_fastapi_and_dsh_and_health():
    seen_urls: list[str] = []

    def mock_handler(request: httpx.Request) -> httpx.Response:
        seen_urls.append(str(request.url))
        if request.url.port == 8000:
            if request.url.path == "/api/v1/health":
                return httpx.Response(200, json={"status": "ok", "upstream": "fastapi"})
            if request.url.path == "/api/v1/analyze":
                return httpx.Response(200, json={"received_bytes": len(request.content)})
            return httpx.Response(200, text="fastapi-root")
        if request.url.port == 3080:
            return httpx.Response(
                200,
                json={"upstream": "dsh", "path": request.url.path, "query": request.url.query.decode()},
            )
        return httpx.Response(404)

    app = create_proxy_app(
        fastapi_upstream="http://127.0.0.1:8000",
        dsh_upstream="http://127.0.0.1:3080",
        transport=httpx.MockTransport(mock_handler),
    )
    client = TestClient(app)

    health = client.get("/proxy/health")
    assert health.status_code == 200
    assert health.json()["upstreams"]["fastapi"]["reachable"] is True
    assert health.json()["upstreams"]["deepseek_harness"]["reachable"] is True

    api_resp = client.get("/api/v1/health")
    assert api_resp.status_code == 200
    assert api_resp.json()["upstream"] == "fastapi"
    assert api_resp.headers["x-proxy-upstream"] == "fastapi"

    dsh_resp = client.get("/dsh/sessions?limit=5")
    assert dsh_resp.status_code == 200
    assert dsh_resp.json() == {"upstream": "dsh", "path": "/sessions", "query": "limit=5"}
    assert dsh_resp.headers["x-proxy-upstream"] == "deepseek-harness"

    upload_resp = client.post("/api/v1/analyze", files={"plant_image": ("leaf.png", b"1234", "image/png")})
    assert upload_resp.status_code == 200
    assert upload_resp.json()["received_bytes"] > 0


def test_proxy_returns_502_when_upstream_down():
    def failing_handler(request: httpx.Request) -> httpx.Response:
        raise httpx.ConnectError("Connection refused", request=request)

    app = create_proxy_app(transport=httpx.MockTransport(failing_handler))
    client = TestClient(app)

    resp = client.get("/dsh/")
    assert resp.status_code == 502
    body = resp.json()
    assert body["error"] == "Bad Gateway"
    assert body["upstream"] == "deepseek-harness"
