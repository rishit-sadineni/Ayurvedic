import base64
import io
from typing import Any, Dict, List, Optional
from PIL import Image, ImageStat


def inspect_uploaded_image(raw_bytes: bytes, filename: str, content_type: Optional[str]) -> Dict[str, Any]:
    """Inspect basic image dimensions and color channels without modifying dataset artifacts."""
    info: Dict[str, Any] = {
        "filename": filename or "uploaded_image",
        "content_type": content_type,
        "width": None,
        "height": None,
        "format": None,
        "mean_rgb": None,
    }
    try:
        with Image.open(io.BytesIO(raw_bytes)) as img:
            rgb_img = img.convert("RGB")
            stat = ImageStat.Stat(rgb_img)
            info["width"], info["height"] = img.size
            info["format"] = img.format
            info["mean_rgb"] = [round(v, 2) for v in stat.mean[:3]]
    except Exception:
        pass
    return info


def build_mock_gradcam_svg(title: str, regions: List[Dict[str, Any]]) -> str:
    """Create a clearly labelled mock Grad-CAM SVG overlay preview for Phase 1 UI testing."""
    circles = []
    for reg in regions:
        cx = reg.get("x_percent", 50) * 3.2
        cy = reg.get("y_percent", 50) * 2.2
        r = max(24, int(reg.get("weight", 0.5) * 65))
        circles.append(
            f'<circle cx="{cx:.1f}" cy="{cy:.1f}" r="{r}" fill="url(#heatGrad)" opacity="0.75" />'
        )
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 220" width="320" height="220">
  <defs>
    <radialGradient id="heatGrad" cx="50%" cy="50%" r="50%">
      <stop offset="0%" stop-color="#ef4444" stop-opacity="0.9"/>
      <stop offset="50%" stop-color="#f59e0b" stop-opacity="0.55"/>
      <stop offset="100%" stop-color="#10b981" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="bgGrad" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#1b4332"/>
      <stop offset="100%" stop-color="#2d6a4f"/>
    </linearGradient>
  </defs>
  <rect width="320" height="220" rx="12" fill="url(#bgGrad)"/>
  <g stroke="#d8f3dc" stroke-opacity="0.18" stroke-width="1">
    <line x1="0" y1="55" x2="320" y2="55"/><line x1="0" y1="110" x2="320" y2="110"/><line x1="0" y1="165" x2="320" y2="165"/>
    <line x1="80" y1="0" x2="80" y2="220"/><line x1="160" y1="0" x2="160" y2="220"/><line x1="240" y1="0" x2="240" y2="220"/>
  </g>
  {''.join(circles)}
  <rect x="10" y="10" width="300" height="26" rx="6" fill="#081c15" fill-opacity="0.75"/>
  <text x="160" y="27" text-anchor="middle" fill="#f4efe6" font-family="sans-serif" font-size="11" font-weight="600">
    MOCK GRAD-CAM (PHASE 1) — {title}
  </text>
</svg>"""
    encoded = base64.b64encode(svg.encode("utf-8")).decode("ascii")
    return f"data:image/svg+xml;base64,{encoded}"
