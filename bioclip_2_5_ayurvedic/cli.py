"""Command-line interface for BioCLIP 2.5 Huge."""

from __future__ import annotations

import argparse
import json
from pathlib import Path

from bioclip_engine import BioCLIP25Engine
from presets import PRESETS


def main() -> None:
    parser = argparse.ArgumentParser(description="BioCLIP 2.5 Huge CLI")
    sub = parser.add_subparsers(dest="command", required=True)

    p_cls = sub.add_parser("classify", help="Classify an image against labels or a preset")
    p_cls.add_argument("image", type=Path, help="Path to image file")
    p_cls.add_argument(
        "--preset",
        choices=sorted(PRESETS.keys()),
        help="Use a built-in label preset",
    )
    p_cls.add_argument(
        "--labels",
        nargs="+",
        help="Custom candidate labels",
    )
    p_cls.add_argument("--template", default=None, help="Prompt template (e.g. 'a photo of {label}')")
    p_cls.add_argument("--top-k", type=int, default=5)
    p_cls.add_argument("--json", action="store_true", help="Output raw JSON")

    p_cmp = sub.add_parser("compare", help="Compare visual similarity of two images")
    p_cmp.add_argument("image_a", type=Path)
    p_cmp.add_argument("image_b", type=Path)

    sub.add_parser("status", help="Show BioCLIP 2.5 Huge cache and GPU status")

    args = parser.parse_args()
    engine = BioCLIP25Engine()

    if args.command == "status":
        print(json.dumps(engine.get_status(), indent=2))
        return

    if args.command == "compare":
        res = engine.compare_images(args.image_a, args.image_b)
        print(json.dumps(res, indent=2))
        return

    if args.command == "classify":
        if args.labels:
            labels = args.labels
            template = args.template or "{label}"
        elif args.preset:
            preset = PRESETS[args.preset]
            labels = preset["labels"]
            template = args.template or preset.get("template", "{label}")
        else:
            preset = PRESETS["ayurvedic_plants"]
            labels = preset["labels"]
            template = args.template or preset.get("template", "{label}")

        res = engine.classify_zero_shot(
            image=args.image,
            labels=labels,
            template=template,
            top_k=args.top_k,
        )
        if args.json:
            print(json.dumps(res, indent=2))
        else:
            print(f"BioCLIP 2.5 Huge ({res['inference_ms']} ms, logit_scale={res['logit_scale']})")
            for idx, pred in enumerate(res["predictions"], 1):
                print(
                    f"  {idx}. {pred['label']:<42} "
                    f"{pred['probability'] * 100:6.2f}%  (cos={pred['cosine_similarity']:.4f})"
                )


if __name__ == "__main__":
    main()
