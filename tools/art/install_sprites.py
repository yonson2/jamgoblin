#!/usr/bin/env python3
"""Copies approved loops from tools/art/out/render/<character>/<state>/ into crates/jg-app/assets/studio/, and
updates manifest.toml and the loop sidecars (design file 44, step 7). Blink frames (`blink-NN.png`, from
render.py --blink) are copied too and listed in the loop's `blink`. Loops that are not named keep their files.
`install_sprites.py room` copies the day and night backgrounds from tools/art/out/render/room/ (blender/room.py) with their
sidecars, and sets the shared layer in manifest.toml.

Usage: install_sprites.py CHARACTER [STATE...] [--fps 12]   (default: every state that render.py wrote)
       install_sprites.py room
       install_sprites.py CHARACTER --station
       install_sprites.py CHARACTER --walk
       install_sprites.py CHARACTER --visits

Needs Pillow. No network. Only this script writes the app's final sprites.
"""

import argparse
import hashlib
import json
import shutil
import tomllib

from PIL import Image

from common import OUT, ROOT, now, rel
from common import sidecar as art_sidecar

STUDIO = ROOT / "crates" / "jg-app" / "assets" / "studio"
SOURCES = ["key.png", "turnaround.png", "{c}.blend", "build.py"]


def sidecar(character: str, state: str, frames: list, station: bool) -> dict:
    digest = hashlib.sha256()
    for frame in frames:
        digest.update(frame.read_bytes())
    studio = ROOT / "art-src" / "studio" / character
    sources = [studio / name.format(c=character) for name in SOURCES]
    if state == "idle":
        sources.extend([ROOT / "tools/art/blender/render.py", ROOT / "tools/art/blender/states.py"])
    visit = state.startswith("visit-")
    if visit:
        sources.append(ROOT / "tools/art/blender/visits.py")
    if state == "walk" or visit:
        sources.append(ROOT / "tools/art/blender/walk.py")
    if station or state == "walk" or visit:
        sources.extend([studio.parent / "room/room.blend", ROOT / "tools/art/blender/stations.py",
                        ROOT / "tools/art/blender/states.py", ROOT / "tools/art/blender/room_parts.py",
                        ROOT / "tools/art/blender/render.py"])
    script = "walk" if state == "walk" else "stations" if station else "render"
    if visit:
        script = "visits"
    return {
        "provider": "jamgoblin",
        "model": f"tools/art/blender/{script}.py",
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
        f"width = {manifest['room']['width']}",
        f"height = {manifest['room']['height']}",
        "layers = [" + ", ".join(
            f'{{ file = "{layer["file"]}", '
            + (f'night = "{layer["night"]}", ' if "night" in layer else "")
            + f'width = {layer["width"]}, height = {layer["height"]} }}'
            for layer in manifest["room"]["layers"]) + "]",
    ]
    for character in manifest["character"]:
        x, y = character["anchor"]
        lines += ["", "[[character]]", f'id = "{character["id"]}"',
                  f"display_size = {character['display_size']}", f"anchor = [{x}, {y}]"]
        for loop in character["loop"]:
            lines += ["", "[[character.loop]]", f'state = "{loop["state"]}"']
            lines += [f"{key} = {loop[key]}" for key in ("frames", "fps", "width", "height")]
            if "anchor" in loop:
                lines.append(f"anchor = {loop['anchor']}")
            if "path" in loop:
                lines.append(f"path = {loop['path']}")
            if loop.get("blink"):
                lines.append(f"blink = {loop['blink']}")
    return "\n".join(lines) + "\n"


def install_room(manifest: dict) -> None:
    room = OUT / "render" / "room"
    width, height = Image.open(room / "background.png").size
    if Image.open(room / "night.png").size != (width, height):
        raise SystemExit("Day and night studio renders must have the same size")
    for name in ("background.png", "night.png"):
        for file in (name, name + ".json"):
            shutil.copyfile(room / file, STUDIO / "room" / file)
    manifest["room"]["layers"] = [{"file": "room/background.png", "night": "room/night.png",
                                   "width": width, "height": height}]
    print(f"room: background, {width} x {height} pixels for a {manifest['room']['width']} x "
          f"{manifest['room']['height']} room")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("character")
    ap.add_argument("states", nargs="*")
    ap.add_argument("--fps", type=int, default=12)
    mode = ap.add_mutually_exclusive_group()
    mode.add_argument("--station", action="store_true")
    mode.add_argument("--walk", action="store_true")
    mode.add_argument("--visits", action="store_true")
    opts = ap.parse_args()
    c = opts.character
    path = STUDIO / "manifest.toml"
    manifest = tomllib.loads(path.read_text())
    if c == "room":
        install_room(manifest)
        path.write_text(manifest_text(manifest))
        return
    folder = "stations" if opts.station else "walk" if opts.walk else "render"
    render = OUT / ("visits" if opts.visits else folder) / c
    states = ["working"] if opts.station else ["walk"] if opts.walk else opts.states
    if not states:
        states = sorted(path.name for path in render.iterdir() if path.is_dir())

    character = next(entry for entry in manifest["character"] if entry["id"] == c)
    for state in states:
        frames = sorted((render / state).glob("[0-9]*.png"), key=lambda f: int(f.stem))
        blinks = sorted((render / state).glob("blink-*.png"))
        if not frames:
            raise SystemExit(f"{render / state}: no frames")
        if opts.station and len(frames) != 12:
            raise SystemExit("Render the full station loop before installation")
        if opts.walk or opts.visits:
            route = json.loads((render / ("path.json" if opts.walk else state + ".json")).read_text())
            if [int(f.stem) for f in frames] != list(range(len(route))):
                raise SystemExit("Render the full walk before installation")
        if opts.walk:
            stool = render / "stool/00.png"
            if stool.exists():
                file = STUDIO / c / "stool.png"
                shutil.copyfile(stool, file)
                art_sidecar(file, "jamgoblin", "tools/art/blender/walk.py", f"{c} footstool",
                            sources=[ROOT / "tools/art/blender" / s for s in ("walk.py", "stations.py")])
        width, height = Image.open(frames[0]).size
        target = STUDIO / c / state
        shutil.rmtree(target, ignore_errors=True)
        target.mkdir(parents=True)
        for index, frame in enumerate(frames):
            shutil.copyfile(frame, target / f"{index:02}.png")
        for blink in blinks:
            shutil.copyfile(blink, target / blink.name)
        meta = sidecar(c, state, frames + blinks, opts.station)
        (STUDIO / c / f"{state}.json").write_text(json.dumps(meta, indent=2) + "\n")
        loop = next((entry for entry in character["loop"] if entry["state"] == state), None)
        if loop is None:
            loop = {"state": state}
            character["loop"].append(loop)
        if opts.walk or opts.visits:
            loop["path"] = route
        loop.pop("anchor", None)
        if opts.station:
            loop["anchor"] = json.loads((render / "anchor.json").read_text())
        loop.update(frames=len(frames), fps=opts.fps, width=width, height=height,
                    blink=[int(blink.stem.split("-")[1]) for blink in blinks])
        print(f"{c}/{state}: {len(frames)} frames, {len(blinks)} blink frames, {width} x {height}")
    path.write_text(manifest_text(manifest))


if __name__ == "__main__":
    main()
