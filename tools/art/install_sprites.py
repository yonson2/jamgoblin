#!/usr/bin/env python3
"""Copies approved loops from tools/art/out/render/<character>/<state>/ into crates/jg-app/assets/studio/, and
updates manifest.toml and the loop sidecars (design file 44, step 7). Blink frames (`blink-NN.png`, from
render.py --blink) are copied too and listed in the loop's `blink`. Loops that are not named keep their files.

Usage: install_sprites.py CHARACTER [STATE...] [--fps 12]   (default: every state that render.py wrote)

Needs Pillow. No network. Only this script writes the app's final sprites.
"""

import argparse
import hashlib
import json
import shutil
import tomllib

from PIL import Image

from common import OUT, ROOT, now, rel

STUDIO = ROOT / "crates" / "jg-app" / "assets" / "studio"
SOURCES = ["key.png", "turnaround.png", "{c}.blend", "build.py"]


def sidecar(character: str, state: str, frames: list) -> dict:
    digest = hashlib.sha256()
    for frame in frames:
        digest.update(frame.read_bytes())
    studio = ROOT / "art-src" / "studio" / character
    sources = [studio / name.format(c=character) for name in SOURCES]
    return {
        "provider": "jamgoblin",
        "model": "tools/art/blender/render.py",
        "prompt": f"{character}, {state} loop, {len(frames)} frames, sprite camera",
        "created": now(),
        "sources": [rel(source) for source in sources if source.exists()],
        "content_hash": digest.hexdigest(),
    }


def manifest_text(manifest: dict) -> str:
    lines = [
        "# Written by tools/art/placeholder.py and tools/art/install_sprites.py. Schema: design file 44.",
        f"decoded_budget_mib = {manifest['decoded_budget_mib']}",
        "",
        "[room]",
        "layers = [" + ", ".join(
            f'{{ file = "{layer["file"]}", width = {layer["width"]}, height = {layer["height"]} }}'
            for layer in manifest["room"]["layers"]) + "]",
    ]
    for character in manifest["character"]:
        x, y = character["anchor"]
        lines += ["", "[[character]]", f'id = "{character["id"]}"',
                  f"display_size = {character['display_size']}", f"anchor = [{x}, {y}]"]
        for loop in character["loop"]:
            lines += ["", "[[character.loop]]", f'state = "{loop["state"]}"']
            lines += [f"{key} = {loop[key]}" for key in ("frames", "fps", "width", "height")]
            if loop.get("blink"):
                lines.append(f"blink = {loop['blink']}")
    return "\n".join(lines) + "\n"


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("character")
    ap.add_argument("states", nargs="*")
    ap.add_argument("--fps", type=int, default=12)
    opts = ap.parse_args()
    c = opts.character
    render = OUT / "render" / c
    states = opts.states or sorted(path.name for path in render.iterdir() if path.is_dir())

    path = STUDIO / "manifest.toml"
    manifest = tomllib.loads(path.read_text())
    character = next(entry for entry in manifest["character"] if entry["id"] == c)
    for state in states:
        frames = sorted((render / state).glob("[0-9][0-9].png"))
        blinks = sorted((render / state).glob("blink-*.png"))
        if not frames:
            raise SystemExit(f"{render / state}: no frames")
        width, height = Image.open(frames[0]).size
        target = STUDIO / c / state
        shutil.rmtree(target, ignore_errors=True)
        target.mkdir(parents=True)
        for index, frame in enumerate(frames):
            shutil.copyfile(frame, target / f"{index:02}.png")
        for blink in blinks:
            shutil.copyfile(blink, target / blink.name)
        (STUDIO / c / f"{state}.json").write_text(json.dumps(sidecar(c, state, frames + blinks), indent=2) + "\n")
        loop = next(entry for entry in character["loop"] if entry["state"] == state)
        loop.update(frames=len(frames), fps=opts.fps, width=width, height=height,
                    blink=[int(blink.stem.split("-")[1]) for blink in blinks])
        print(f"{c}/{state}: {len(frames)} frames, {len(blinks)} blink frames, {width} x {height}")
    path.write_text(manifest_text(manifest))


if __name__ == "__main__":
    main()
