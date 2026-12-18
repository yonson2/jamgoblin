#!/usr/bin/env python3
"""Generates images through OpenRouter: key images and turnaround sheets for the studio characters.

Each image is written as OUT.png (OUT-<n>.png for several), each with its sidecar `<file>.json` in the
Sidecar format. The spend of the step is checked against its cap before the call and recorded after it,
in tools/art/out/spend.json.

Key: OPENROUTER_API_KEY (the environment, or .env).

Usage: image.py PROMPT_OR_@FILE --out DIR/NAME --step 6c [--preset key] [--n N] [--ref FILE ...]
       [--cap USD]
"""

import argparse
import base64
import json
import mimetypes
import time
import urllib.error
import urllib.request
from pathlib import Path

from common import key, models, sidecar, spend_add, spend_check

API = "https://openrouter.ai/api/v1/images"


def reference(path: Path) -> dict:
    mime = mimetypes.guess_type(path)[0] or "image/png"
    url = f"data:{mime};base64,{base64.b64encode(path.read_bytes()).decode()}"
    return {"type": "image_url", "image_url": {"url": url}}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("prompt", help="the prompt, or @FILE to read it from a file")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--step", required=True, choices=["6b", "6c", "6d"])
    ap.add_argument("--preset", default="key")
    ap.add_argument("--n", type=int, default=1)
    ap.add_argument("--ref", type=Path, action="append", default=[])
    ap.add_argument("--cap", type=float)
    args = ap.parse_args()

    prompt = Path(args.prompt[1:]).read_text().strip() if args.prompt.startswith("@") else args.prompt
    preset = dict(models()["openrouter"][args.preset])
    price = preset.pop("price_usd") * args.n
    spend_check(args.step, price, args.cap)

    body = {**preset, "prompt": prompt, "n": args.n}
    if args.ref:
        body["input_references"] = [reference(ref) for ref in args.ref]
    headers = {"Authorization": f"Bearer {key('OPENROUTER_API_KEY')}", "Content-Type": "application/json"}
    request = urllib.request.Request(API, data=json.dumps(body).encode(), headers=headers)
    started = time.time()
    try:
        with urllib.request.urlopen(request, timeout=900) as response:
            result = json.loads(response.read())
    except urllib.error.HTTPError as error:
        raise SystemExit(f"HTTP {error.code}: {error.read()[:500]!r}") from None

    usage = result.get("usage") or {}
    cost = float(usage.get("cost") or price)
    images = result["data"]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    files = []
    for index, image in enumerate(images, 1):
        stem = args.out.name if len(images) == 1 else f"{args.out.name}-{index}"
        file = args.out.with_name(stem + ".png")
        file.write_bytes(base64.b64decode(image["b64_json"]))
        sidecar(file, "openrouter", preset["model"], prompt, cost=round(cost / len(images), 4),
                sources=args.ref)
        files.append(file.name)
    total = spend_add(args.step, cost, f"{args.preset}: {args.out.name}")
    print(f"{', '.join(files)}: ${cost:.4f} in {time.time() - started:.0f} s, step {args.step} ${total:.2f}")


if __name__ == "__main__":
    main()
