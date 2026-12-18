#!/usr/bin/env python3
"""Cuts a turnaround sheet (four views in one row on a plain background) into four square views.

The views keep one scale and one ground line, so a Blender render at the same camera can be compared view
by view. Output: DIR/NAME-front.png, -left.png, -back.png, -right.png, each with its sidecar. "left" is the
character's left side. The sheet order is front, left, back, right (docs/art/style.md, section 1).

Usage: views.py SHEET.png [--size 1024]
"""

import argparse
from pathlib import Path

from PIL import Image

from common import sidecar

NAMES = ["front", "left", "back", "right"]
# A pixel is the character when its RGB sum is this far from the background colour.
THRESHOLD = 40
MARGIN = 0.06


def mask_columns(image: Image.Image, background: tuple[int, int, int]) -> tuple[list[bool], list[list[int]]]:
    width, height = image.size
    pixels = image.load()
    rows_by_column = [[] for _ in range(width)]
    for y in range(height):
        for x in range(width):
            r, g, b = pixels[x, y][:3]
            if abs(r - background[0]) + abs(g - background[1]) + abs(b - background[2]) > THRESHOLD:
                rows_by_column[x].append(y)
    return [bool(rows) for rows in rows_by_column], rows_by_column


def segments(filled: list[bool]) -> list[tuple[int, int]]:
    runs, start = [], None
    for x, on in enumerate(filled + [False]):
        if on and start is None:
            start = x
        elif not on and start is not None:
            runs.append((start, x))
            start = None
    # Thin runs are noise; close gaps inside a view (an arm that touches nothing) by keeping the widest four.
    runs = [run for run in runs if run[1] - run[0] > 4]
    while len(runs) > 4:
        gaps = [runs[i + 1][0] - runs[i][1] for i in range(len(runs) - 1)]
        i = gaps.index(min(gaps))
        runs[i : i + 2] = [(runs[i][0], runs[i + 1][1])]
    if len(runs) != 4:
        raise SystemExit(f"found {len(runs)} views, not 4: the views must not touch")
    return runs


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("sheet", type=Path)
    ap.add_argument("--size", type=int, default=1024)
    args = ap.parse_args()

    image = Image.open(args.sheet).convert("RGB")
    background = image.getpixel((2, 2))
    filled, rows = mask_columns(image, background)
    views = segments(filled)
    top = min(min(rows[x]) for a, b in views for x in range(a, b) if rows[x])
    bottom = max(max(rows[x]) for a, b in views for x in range(a, b) if rows[x])
    # One scale for all four views: the tallest view fills the square less the margins.
    height = bottom - top + 1
    scale = args.size * (1 - 2 * MARGIN) / height
    for name, (a, b) in zip(NAMES, views):
        crop = image.crop((a, top, b, bottom + 1))
        crop = crop.resize((max(1, round(crop.width * scale)), round(crop.height * scale)), Image.LANCZOS)
        view = Image.new("RGB", (args.size, args.size), background)
        view.paste(crop, ((args.size - crop.width) // 2, round(args.size * MARGIN)))
        out = args.sheet.with_name(f"{args.sheet.stem}-{name}.png")
        view.save(out)
        sidecar(out, "jamgoblin", "tools/art/views.py", f"{name} view of the turnaround", sources=[args.sheet])
        print(out)


if __name__ == "__main__":
    main()
