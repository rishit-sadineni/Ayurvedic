# Local HTTP Reverse Proxy (`proxy/reverse_proxy.py`)

Routes local HTTP traffic to both the Ayurvedic Plant ID FastAPI backend and DeepSeek Harness Web UI:

| Incoming Path | Upstream Target | Default URL |
|---|---|---|
| `/dsh/*` (prefix stripped) | DeepSeek Harness Web UI | `http://127.0.0.1:3080` |
| `/api/*`, `/docs`, `/openapi.json`, `/` | Ayurvedic FastAPI Backend | `http://127.0.0.1:8000` |
| `/proxy/health` | Built-in proxy & upstream status check | Handled locally |

## Configuration Environment Variables
- `PROXY_HOST` (default: `127.0.0.1`)
- `PROXY_PORT` (default: `9000`)
- `FASTAPI_UPSTREAM_URL` (default: `http://127.0.0.1:8000`)
- `DSH_UPSTREAM_URL` (default: `http://127.0.0.1:3080`)

## Run
```powershell
cd C:\Users\Home\.gemini\antigravity\scratch\ayurvedic-plant-id
python -m uvicorn proxy.reverse_proxy:app --host 127.0.0.1 --port 9000
```

> Note: This HTTP reverse proxy forwards HTTP requests/responses (including JSON and `multipart/form-data` uploads). If an upstream server is not running, it returns `502 Bad Gateway` with a clear JSON diagnostic.
