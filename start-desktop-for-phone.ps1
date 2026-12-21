<#
.SYNOPSIS
Starts the unified AUSHIQ Rust backend (:8000) and a Cloudflare HTTPS Quick Tunnel
so the standalone Android APK on your phone can reach this laptop from anywhere (Wi-Fi or 4G/5G).
#>

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$BackendDir = Join-Path $RepoRoot "rust-backend"
$BackendExe = Join-Path $BackendDir "target\release\ayurvedic-rust-backend.exe"

if (-not (Test-Path $BackendExe)) {
    Write-Error "Backend executable not found at $BackendExe. Build it first with 'cargo build --release' in rust-backend."
    exit 1
}

# Reload PATH so winget-installed cloudflared is visible even in older terminals
$env:Path = [Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [Environment]::GetEnvironmentVariable("Path", "User")
$Cloudflared = (Get-Command cloudflared -ErrorAction SilentlyContinue).Source
if (-not $Cloudflared -and (Test-Path "C:\Program Files (x86)\cloudflared\cloudflared.exe")) {
    $Cloudflared = "C:\Program Files (x86)\cloudflared\cloudflared.exe"
}
if (-not $Cloudflared) {
    Write-Error "cloudflared.exe not found. Install it via: winget install Cloudflare.cloudflared"
    exit 1
}

$backendProc = $null
$alreadyUp = $false
try {
    $res = Invoke-WebRequest -UseBasicParsing -Uri "http://127.0.0.1:8000/api/health" -TimeoutSec 2
    if ($res.StatusCode -eq 200) { $alreadyUp = $true }
} catch {
    $alreadyUp = $false
}

if (-not $alreadyUp) {
    Write-Host "[1/2] Starting AUSHIQ Rust backend on http://0.0.0.0:8000 ..." -ForegroundColor Green
    $backendProc = Start-Process -FilePath $BackendExe -WorkingDirectory $BackendDir -PassThru
    Write-Host "      Waiting for BioCLIP 2.5 + PlantDomainNet + Skin DenseNet201 ONNX models to load..." -ForegroundColor DarkGray
    $deadline = (Get-Date).AddSeconds(120)
    while ((Get-Date) -lt $deadline) {
        Start-Sleep -Seconds 2
        try {
            $h = Invoke-WebRequest -UseBasicParsing -Uri "http://127.0.0.1:8000/api/health" -TimeoutSec 3
            if ($h.StatusCode -eq 200) { break }
        } catch {}
    }
} else {
    Write-Host "[1/2] AUSHIQ Rust backend is already running on http://127.0.0.1:8000" -ForegroundColor Green
}

Write-Host "[2/2] Starting Cloudflare HTTPS Tunnel for http://127.0.0.1:8000 ..." -ForegroundColor Cyan
Write-Host "      Copy the https://*.trycloudflare.com URL below and paste it into the app:" -ForegroundColor Yellow
Write-Host "      Phone App -> Profile -> Settings -> Backend URL -> Test Connection" -ForegroundColor Yellow
Write-Host "      (Keep this window open while using the app. Press Ctrl+C to stop.)`n" -ForegroundColor DarkGray

try {
    & $Cloudflared tunnel --protocol http2 --url http://127.0.0.1:8000
} finally {
    if ($backendProc -and -not $backendProc.HasExited) {
        Write-Host "`nStopping AUSHIQ Rust backend..." -ForegroundColor Yellow
        Stop-Process -Id $backendProc.Id -Force -ErrorAction SilentlyContinue
    }
}
