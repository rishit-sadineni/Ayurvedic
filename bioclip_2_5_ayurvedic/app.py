"""Flask web server and REST API for BioCLIP 2.5 Huge."""

from __future__ import annotations

import argparse
import io
import json
import os
import threading
from pathlib import Path

from flask import Flask, jsonify, render_template, request, send_from_directory
from PIL import Image

from bioclip_engine import BioCLIP25Engine, FewShotLibrary
from presets import PRESETS, PROMPT_TEMPLATES

BASE_DIR = Path(__file__).resolve().parent
LIBRARY_DIR = BASE_DIR / "reference_library"

app = Flask(__name__, template_folder=str(BASE_DIR / "templates"))
app.config["MAX_CONTENT_LENGTH"] = 50 * 1024 * 1024  # 50 MB upload cap

engine = BioCLIP25Engine()
library = FewShotLibrary(LIBRARY_DIR, engine)
_warmup_error: str | None = None


def _parse_labels(raw: str | list[str] | None) -> list[str]:
    if raw is None:
        return []
    if isinstance(raw, list):
        return [str(x).strip() for x in raw if str(x).strip()]
    text = raw.strip()
    if not text:
        return []
    if text.startswith("["):
        try:
            parsed = json.loads(text)
            if isinstance(parsed, list):
                return [str(x).strip() for x in parsed if str(x).strip()]
        except json.JSONDecodeError:
            pass
    # Split on newlines first; if single line with commas, split on commas.
    lines = [line.strip() for line in text.splitlines() if line.strip()]
    if len(lines) == 1 and "," in lines[0]:
        return [part.strip() for part in lines[0].split(",") if part.strip()]
    return lines


def _read_uploaded_image(file_storage) -> Image.Image:
    data = file_storage.read()
    if not data:
        raise ValueError("Uploaded image file is empty.")
    return Image.open(io.BytesIO(data))


@app.errorhandler(Exception)
def handle_exception(exc: Exception):
    status_code = getattr(exc, "code", 500)
    if not isinstance(status_code, int) or status_code < 400:
        status_code = 500
    return jsonify({"error": str(exc)}), status_code


@app.get("/")
def index():
    return render_template("index.html")


@app.get("/api/status")
def api_status():
    status = engine.get_status()
    status["library_count"] = len(library.list_items())
    status["warmup_error"] = _warmup_error
    return jsonify(
        {
            "status": status,
            "presets": PRESETS,
            "prompt_templates": PROMPT_TEMPLATES,
        }
    )


@app.post("/api/load")
def api_load():
    engine.ensure_loaded()
    status = engine.get_status()
    status["library_count"] = len(library.list_items())
    return jsonify({"status": status})


@app.post("/api/classify")
def api_classify():
    if "image" not in request.files:
        return jsonify({"error": "Missing 'image' file upload."}), 400
    labels = _parse_labels(request.form.get("labels"))
    if not labels:
        return jsonify({"error": "Please provide at least one candidate label."}), 400

    template = request.form.get("template") or "{label}"
    top_k_raw = request.form.get("top_k")
    top_k = int(top_k_raw) if top_k_raw and top_k_raw.isdigit() else None
    temp_raw = request.form.get("temperature_scale")
    temperature_scale = float(temp_raw) if temp_raw else None

    img = _read_uploaded_image(request.files["image"])
    result = engine.classify_zero_shot(
        image=img,
        labels=labels,
        template=template,
        top_k=top_k,
        temperature_scale=temperature_scale,
    )
    return jsonify(result)


@app.post("/api/batch_classify")
def api_batch_classify():
    files = request.files.getlist("images")
    if not files:
        return jsonify({"error": "Missing 'images' file uploads."}), 400
    labels = _parse_labels(request.form.get("labels"))
    if not labels:
        return jsonify({"error": "Please provide at least one candidate label."}), 400

    template = request.form.get("template") or "{label}"
    top_k_raw = request.form.get("top_k")
    top_k = int(top_k_raw) if top_k_raw and top_k_raw.isdigit() else 3

    rows = []
    for f in files:
        try:
            img = _read_uploaded_image(f)
            res = engine.classify_zero_shot(
                image=img,
                labels=labels,
                template=template,
                top_k=top_k,
            )
            rows.append(
                {
                    "filename": f.filename or "unknown",
                    "top_label": res["predictions"][0]["label"],
                    "top_probability": res["predictions"][0]["probability"],
                    "predictions": res["predictions"],
                    "inference_ms": res["inference_ms"],
                }
            )
        except Exception as exc:
            rows.append(
                {
                    "filename": f.filename or "unknown",
                    "error": str(exc),
                }
            )
    return jsonify({"results": rows, "count": len(rows)})


@app.post("/api/compare")
def api_compare():
    if "image_a" not in request.files or "image_b" not in request.files:
        return jsonify({"error": "Both 'image_a' and 'image_b' files are required."}), 400
    img_a = _read_uploaded_image(request.files["image_a"])
    img_b = _read_uploaded_image(request.files["image_b"])
    return jsonify(engine.compare_images(img_a, img_b))


@app.post("/api/embed")
def api_embed():
    if "image" not in request.files:
        return jsonify({"error": "Missing 'image' file upload."}), 400
    img = _read_uploaded_image(request.files["image"])
    emb = engine.encode_image(img)
    return jsonify(
        {
            "dimensions": len(emb),
            "embedding": emb,
            "preview": emb[:16],
        }
    )


@app.get("/api/library")
def api_library_list():
    return jsonify({"items": library.list_items()})


@app.post("/api/library/add")
def api_library_add():
    label = (request.form.get("label") or "").strip()
    if not label:
        return jsonify({"error": "Please provide a species/class label."}), 400
    files = request.files.getlist("images")
    if not files and "image" in request.files:
        files = [request.files["image"]]
    if not files:
        return jsonify({"error": "Please upload at least one reference image."}), 400

    added = []
    for f in files:
        img = _read_uploaded_image(f)
        added.append(library.add_item(img, label, filename=f.filename or "sample.jpg"))
    return jsonify({"added": added, "total": len(library.list_items())})


@app.delete("/api/library/<item_id>")
def api_library_delete(item_id: str):
    if not library.delete_item(item_id):
        return jsonify({"error": "Reference item not found."}), 404
    return jsonify({"deleted": item_id, "total": len(library.list_items())})


@app.post("/api/library/classify")
def api_library_classify():
    if "image" not in request.files:
        return jsonify({"error": "Missing 'image' file upload."}), 400
    top_k_raw = request.form.get("top_k")
    top_k = int(top_k_raw) if top_k_raw and top_k_raw.isdigit() else 5
    img = _read_uploaded_image(request.files["image"])
    return jsonify(library.classify(img, top_k=top_k))


@app.get("/library/images/<path:filename>")
def serve_library_image(filename: str):
    return send_from_directory(str(library.images_dir), filename)


@app.get("/api/benchmarks")
def api_benchmarks():
    suite = request.args.get("suite", "plant100")
    filename = "plant100_results.json" if suite == "plant100" else "benchmark_results.json"
    bench_file = BASE_DIR / "benchmarks" / filename
    if not bench_file.exists():
        return jsonify({"available": False, "error": f"Benchmark file {filename} not found."}), 404
    data = json.loads(bench_file.read_text(encoding="utf-8"))
    return jsonify({"available": True, "suite": suite, "benchmarks": data})


@app.get("/benchmarks/chart")
def serve_benchmark_chart():
    suite = request.args.get("suite", "plant100")
    filename = "plant100_charts.png" if suite == "plant100" else "benchmark_charts.png"
    bench_dir = BASE_DIR / "benchmarks"
    return send_from_directory(str(bench_dir), filename)


@app.post("/api/ayurvedic/classify")
def api_ayurvedic_classify():
    if "image" not in request.files:
        return jsonify({"error": "Missing 'image' file upload."}), 400
    top_k_raw = request.form.get("top_k")
    top_k = int(top_k_raw) if top_k_raw and top_k_raw.isdigit() else 5
    img = _read_uploaded_image(request.files["image"])
    return jsonify(engine.classify_ayurvedic(img, top_k=top_k))


@app.get("/api/ayurvedic/report")
def api_ayurvedic_report():
    report = engine.get_ayurvedic_report()
    if report is None:
        return jsonify({"available": False, "error": "Ayurvedic model training report not found yet."}), 404
    return jsonify({"available": True, "report": report})


@app.get("/benchmarks/ayurvedic_chart")
def serve_ayurvedic_chart():
    bench_dir = BASE_DIR / "benchmarks"
    return send_from_directory(str(bench_dir), "ayurvedic_training_charts.png")


def _warmup_in_background() -> None:
    global _warmup_error
    try:
        engine.ensure_loaded()
        if engine.get_status().get("ayurvedic_model_available"):
            engine.ensure_ayurvedic_loaded()
    except Exception as exc:
        _warmup_error = str(exc)


def main() -> None:
    parser = argparse.ArgumentParser(description="BioCLIP 2.5 Huge Web Interface")
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=7860)
    parser.add_argument("--no-preload", action="store_true", help="Lazy-load model on first request")
    args = parser.parse_args()

    if not args.no_preload and os.environ.get("BIOCLIP_NO_PRELOAD") != "1":
        threading.Thread(target=_warmup_in_background, daemon=True).start()

    print(f"BioCLIP 2.5 Huge interface running at http://{args.host}:{args.port}")
    app.run(host=args.host, port=args.port, debug=False, threaded=True)


if __name__ == "__main__":
    main()
