#!/usr/bin/env python3
"""Measures one character of the step 6c pilot and writes its row in tools/art/out/pilot.csv. It generates nothing.

- IoU: the rest pose silhouette (blender/silhouettes.py) against each turnaround view. Both masks are cropped
  to their bounds and scaled to one height, so only the shape counts, not the framing.
- Seam: the motion from frame 11 to frame 0 over the mean motion between neighbouring frames, for each loop
  that render.py wrote. Near 1 is a clean loop; much more than 1 is a jump.
- Render seconds per frame (render.py's render.json), the 6c spend, and the agent minutes and human fixes,
  which the owner enters by hand.

Usage: pilot.py CHARACTER [--blend FILE] [--views DIR/NAME] [--hide TEXT...] [--agent-minutes N] [--fixes N]
"""

import argparse
import csv
import json
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageStat

from common import OUT, ROOT, SPEND
from views import NAMES, THRESHOLD

BLENDER = "blender"
HEIGHT = 512
CSV = OUT / "pilot.csv"
COLUMNS = ["character"] + [f"iou_{name}" for name in NAMES] + [
    "seam_idle", "seam_working", "render_s_per_frame", "spend_6c_usd", "agent_minutes", "human_fixes"]


def reference_mask(file: Path) -> Image.Image:
    """The views.py rule: a pixel is the character when its RGB sum is THRESHOLD away from the corner colour."""
    pixels = np.asarray(Image.open(file).convert("RGB"), dtype=np.int16)
    distance = np.abs(pixels - pixels[2, 2]).sum(axis=2)
    return Image.fromarray(np.where(distance > THRESHOLD, 255, 0).astype(np.uint8))


def render_mask(file: Path) -> Image.Image:
    return Image.eval(Image.open(file).getchannel("A"), lambda v: 255 if v > 127 else 0)


def normalised(mask: Image.Image) -> Image.Image:
    cropped = mask.crop(mask.getbbox())
    width = round(cropped.width * HEIGHT / cropped.height)
    return cropped.resize((width, HEIGHT), Image.NEAREST)


def iou(a: Image.Image, b: Image.Image) -> float:
    a, b = normalised(a), normalised(b)
    width = max(a.width, b.width)
    padded = []
    for mask in (a, b):
        canvas = Image.new("L", (width, HEIGHT))
        canvas.paste(mask, ((width - mask.width) // 2, 0))
        padded.append(canvas)
    both = ImageStat.Stat(ImageChops.multiply(*padded)).sum[0]
    either = ImageStat.Stat(ImageChops.lighter(*padded)).sum[0]
    return both / either


def motion(a: Image.Image, b: Image.Image) -> float:
    return sum(ImageStat.Stat(ImageChops.difference(a, b)).mean)


def seam(folder: Path) -> float | None:
    frames = [Image.open(file).convert("RGBA") for file in sorted(folder.glob("[0-9][0-9].png"))]
    if len(frames) < 3:
        return None
    steps = [motion(frames[i], frames[i + 1]) for i in range(len(frames) - 1)]
    return motion(frames[-1], frames[0]) / (sum(steps) / len(steps))


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("character")
    ap.add_argument("--blend", type=Path)
    ap.add_argument("--views", help="turnaround views as DIR/NAME, read as NAME-front.png and so on")
    ap.add_argument("--hide", nargs="*", default=["_Prop_"], help="objects left out of the silhouettes")
    ap.add_argument("--agent-minutes", type=float)
    ap.add_argument("--fixes", type=int)
    opts = ap.parse_args()
    c = opts.character
    studio = ROOT / "art-src" / "studio" / c
    blend = opts.blend or studio / f"{c}.blend"
    views = Path(opts.views) if opts.views else studio / "turnaround"
    out = OUT / "pilot" / c

    subprocess.run([BLENDER, "-b", str(blend), "--python-exit-code", "1",
                    "-P", str(ROOT / "tools/art/blender/silhouettes.py"), "--",
                    "--out", str(out), "--hide", *opts.hide],
                   check=True, stdout=subprocess.DEVNULL)
    row = {"character": c}
    for name in NAMES:
        reference = reference_mask(views.parent / f"{views.name}-{name}.png")
        row[f"iou_{name}"] = round(iou(render_mask(out / f"{name}.png"), reference), 3)

    render = OUT / "render" / c
    for state in ("idle", "working"):
        value = seam(render / state)
        row[f"seam_{state}"] = "" if value is None else round(value, 2)
    report = render / "render.json"
    row["render_s_per_frame"] = json.loads(report.read_text())["render_seconds_per_frame"] if report.exists() else ""
    row["spend_6c_usd"] = json.loads(SPEND.read_text()).get("6c", {}).get("total_usd", 0) if SPEND.exists() else 0

    rows = {}
    if CSV.exists():
        with CSV.open() as file:
            rows = {line["character"]: line for line in csv.DictReader(file)}
    old = rows.get(c, {})
    row["agent_minutes"] = opts.agent_minutes if opts.agent_minutes is not None else old.get("agent_minutes", "")
    row["human_fixes"] = opts.fixes if opts.fixes is not None else old.get("human_fixes", "")
    rows[c] = row
    with CSV.open("w", newline="") as file:
        writer = csv.DictWriter(file, fieldnames=COLUMNS)
        writer.writeheader()
        writer.writerows(rows.values())
    print(json.dumps(row))


if __name__ == "__main__":
    main()
