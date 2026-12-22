#!/usr/bin/env python3
"""Packs the frames of blender/stage.py (tools/art/out/motion/<character>/<act>/) into clips for the app:
crates/jg-app/assets/studio/<character>/<act>.ivf, one sidecar per clip, and manifest.toml.

A clip is AV1 at 4:4:4 with the colour in the top half of the picture and the transparency in the bottom half. It has
one key frame, the first. Acts that are not named keep their files. The act `stool` is a PNG.

Usage: install_sprites.py CHARACTER [ACT...]   (default: every act that stage.py finished)
       install_sprites.py room                 (the day and night backgrounds from blender/room.py)

Needs Pillow, NumPy and ffmpeg with libaom. No network. Only this script writes the app's final sprites.
"""

import argparse
import json
import shutil
import subprocess
import tomllib
from multiprocessing import Pool

import numpy as np
from PIL import Image

from common import OUT, ROOT, sidecar

STUDIO = ROOT / "crates/jg-app/assets/studio"
SPRITE = 384  # pixels: the side of a sprite square; a frame has 1/6 more below it for the shadow
FEET = SPRITE * 0.9
SHADOW = (178, 89)  # pixels: the floor that catches the shadow
SAME = 6.0  # of 255: a pose this near to the first one can go to another clip
# Without the filters that cost the most time to decode. The pictures look the same.
FAST = ("restoration", "cdef", "obmc", "warped-motion", "global-motion", "palette", "ref-frame-mvs")
CODEC = ["-c:v", "libaom-av1", "-crf", "30", "-b:v", "0", "-cpu-used", "3", "-lag-in-frames", "35", "-g", "9999",
         "-aom-params", ":".join(f"enable-{tool}=0" for tool in FAST)]
COLOUR = ["-vf", "scale=out_color_matrix=bt709:out_range=full,format=yuv444p", "-color_range", "pc", "-colorspace",
          "bt709", "-color_primaries", "bt709", "-color_trc", "iec61966-2-1"]


def load(file):
    """A frame whose shadow ends softly before the edge of the floor."""
    image = np.asarray(Image.open(file).convert("RGBA")).astype(np.float32)
    height, width = image.shape[:2]
    y, x = np.mgrid[0:height, 0:width]
    away = np.hypot((x + 0.5 - width / 2) / SHADOW[0], (y + 0.5 - FEET) / SHADOW[1])
    edge = np.clip((away - 0.45) / 0.5, 0, 1)
    soft = 1 - edge * edge * (3 - 2 * edge)
    figure = np.clip(image[..., :3].max(axis=2) / 24, 0, 1)  # a shadow is black, the figure never is
    image[..., 3] *= figure + (1 - figure) * soft
    image[..., 3][image[..., 3] < 1.5] = 0
    return image.round().astype(np.uint8)


def bleed(image):
    """The colour of the figure grows into the transparent part, so the codec makes no dark edge."""
    rgb, known = image[..., :3].astype(np.float32), (image[..., 3] > 0).astype(np.float32)[..., None]
    rgb = rgb * known
    for _ in range(4):
        near, weight = rgb.copy(), known.copy()
        for axis in (0, 1):
            near = sum(np.roll(near, step, axis) for step in range(-3, 4))
            weight = sum(np.roll(weight, step, axis) for step in range(-3, 4))
        grown = near / np.maximum(weight, 1e-3)
        rgb = np.where(known > 0, rgb, grown)
        known = np.maximum(known, (weight > 0).astype(np.float32))
    return rgb.clip(0, 255).astype(np.uint8)


def box(frames):
    """The part of the picture that any frame uses, with even sides."""
    used = np.any([frame[..., 3] > 0 for frame in frames], axis=0)
    rows, columns = np.flatnonzero(used.any(axis=1)), np.flatnonzero(used.any(axis=0))
    x, y = (int(line[0]) & ~1 for line in (columns, rows))
    return x, y, (int(columns[-1]) + 2 - x) & ~1, (int(rows[-1]) + 2 - y) & ~1


def exits(frames):
    """The frames inside a loop where the pose is the first pose again: the app can go to another clip there."""
    small = [np.asarray(Image.fromarray(f).resize((f.shape[1] // 4, f.shape[0] // 4))).astype(np.float32) for f in frames]
    flat = [f[..., :3] * f[..., 3:] / 255 for f in small]
    away = [np.percentile(np.abs(frame - flat[0]).max(axis=2), 98) for frame in flat]
    best, group = [], []
    for index, value in enumerate(away):
        if value < SAME:
            group.append(index)
        else:
            if group and group[0] > 0:
                best.append(min(group, key=lambda i: away[i]))
            group = []
    return best  # the last group ends with the loop


def encode(frames, size, file):
    x, y, width, height = size
    command = ["ffmpeg", "-y", "-hide_banner", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", f"{width}x{height * 2}", "-r", "60", "-i", "-", *COLOUR, *CODEC, "-f", "ivf", str(file)]
    with subprocess.Popen(command, stdin=subprocess.PIPE) as ffmpeg:
        for frame in frames:
            part = frame[y : y + height, x : x + width]
            ffmpeg.stdin.write(bleed(part).tobytes() + part[..., 3:].repeat(3, axis=2).tobytes())
        ffmpeg.stdin.close()
    if ffmpeg.returncode:
        raise SystemExit(f"ffmpeg failed for {file}")


def manifest_text(manifest: dict) -> str:
    room = manifest["room"]
    lines = [
        "# Written by tools/art/install_sprites.py. Schema: design file 44.",
        "[room]",
        f"width = {room['width']}",
        f"height = {room['height']}",
        "layers = [" + ", ".join(
            f'{{ file = "{layer["file"]}", '
            + (f'night = "{layer["night"]}", ' if "night" in layer else "")
            + f'width = {layer["width"]}, height = {layer["height"]} }}'
            for layer in room["layers"]) + "]",
    ]
    for character in manifest["character"]:
        lines += ["", "[[character]]", f'id = "{character["id"]}"', f"display_size = {character['display_size']}",
                  f"anchor = {character['anchor']}"]
        for loop in character["loop"]:
            lines += ["", "[[character.loop]]", f'state = "{loop["state"]}"']
            lines += [f"{key} = {value}" for key, value in loop.items() if key != "state"]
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


def install(name: str, act: str) -> dict | None:
    """Writes one clip and returns its entry in the manifest."""
    source = OUT / "motion" / name
    data = json.loads((source / f"{act}.json").read_text())
    files = [source / act / f"{index:03}.png" for index in range(data["frames"])]
    frames = [load(file) for file in files]
    target = STUDIO / name / (f"{act}.png" if act == "stool" else f"{act}.ivf")
    loop = None
    if act == "stool":
        Image.fromarray(frames[0]).save(target)
    else:
        size = box(frames)
        encode(frames, size, target)
        loop = {"state": act, "frames": len(frames), "fps": data["fps"]}
        loop |= dict(zip(("x", "y", "width", "height"), size))
        loop |= {key: data[key] for key in ("anchor", "path") if data.get(key)}
        if "path" in loop:
            loop["path"] = [[round(x, 1), round(y, 1)] for x, y in loop["path"]]
        else:
            loop["exits"] = exits(frames)
        print(f"{name}/{act}: {size[2]} x {size[3]}, {len(frames)} frames, {target.stat().st_size / len(frames):.0f} B "
              f"each, exits {loop.get('exits')}", flush=True)
    sidecar(target, "jamgoblin", "tools/art/blender/stage.py", f"{name}, {act}, sprite camera",
            sources=[ROOT / f"art-src/studio/{name}/{name}.blend", ROOT / "tools/art/blender/stage.py",
                     ROOT / "tools/art/install_sprites.py"])
    return loop


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("character")
    ap.add_argument("acts", nargs="*")
    opts = ap.parse_args()
    loops = []
    if opts.character != "room":
        acts = opts.acts or [file.stem for file in (OUT / "motion" / opts.character).glob("*.json")
                             if not file.name.endswith(".blend.json")]
        with Pool(3) as pool:
            loops = [loop for loop in pool.starmap(install, [(opts.character, act) for act in acts], 1) if loop]
    path = STUDIO / "manifest.toml"
    manifest = tomllib.loads(path.read_text())
    if opts.character == "room":
        install_room(manifest)
    for character in manifest["character"]:
        if character["id"] == opts.character:
            new = {loop["state"] for loop in loops}
            character["loop"] = [loop for loop in character["loop"] if loop["state"] not in new] + loops
            character["loop"].sort(key=lambda loop: loop["state"])
    path.write_text(manifest_text(manifest))


if __name__ == "__main__":
    main()
