#!/usr/bin/env python3
"""Cuts the crew sheets (art-src/brand/crew) into one picture for each pose, for the app.

    python3 tools/art/crew.py

Writes crates/jg-app/assets/crew/<pose>.webp, and <pose>-edge.webp with the cream edge that says "this is
from the studio, not from the game". A goblin that works has two more pictures, <pose>-a and <pose>-b: the
app shows them in turn, like a hammer beat. Each picture keeps its sidecar.
"""

import math
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from PIL import Image, ImageFilter

from common import ROOT, sidecar

SHEETS = {
    "crew": ["art", "audio", "code", "check", "story"],
    "pec-a": ["pec-carry", "pec-ask", "pec-joy", "pec-stuck"],
    "pec-b": ["pec-sleep", "pec-peek", "pec-sit", "pec-point"],
}
WORKS = {"art", "audio", "code", "check", "story"}
BEAT = {"a": 2.5, "b": -3.0}
"""Degrees, around the feet."""
CREAM = (255, 246, 236)
EDGE = 13
"""Pixels of the sheet: 4 points when a goblin stands 150 points tall."""
SOURCE = ROOT / "art-src/brand/crew"
OUT = ROOT / "crates/jg-app/assets/crew"


def label(mask: np.ndarray) -> np.ndarray:
    """Numbers the connected areas, with row runs and union-find."""
    parent: list[int] = []
    runs: list[tuple[int, int, int, int]] = []
    before: list[tuple[int, int, int]] = []

    def find(area: int) -> int:
        while parent[area] != area:
            parent[area] = parent[parent[area]]
            area = parent[area]
        return area

    for y, row in enumerate(mask):
        steps = np.diff(np.concatenate([[0], row.astype(np.int8), [0]]))
        now = []
        first_near = 0
        for start, end in zip(np.where(steps == 1)[0], np.where(steps == -1)[0]):
            area = len(parent)
            parent.append(area)
            while first_near < len(before) and before[first_near][1] <= start:
                first_near += 1
            for first, _, above in before[first_near:]:
                if first >= end:
                    break
                parent[find(area)] = find(above)
            now.append((start, end, area))
            runs.append((y, start, end, area))
        before = now
    areas = np.zeros(mask.shape, np.int32)
    for y, start, end, area in runs:
        areas[y, start:end] = find(area) + 1
    return areas


def figures(sheet: str, count: int) -> list[Image.Image]:
    """The figures of a sheet, left to right, with no background. All have the scale of the sheet."""
    pixels = np.asarray(Image.open(SOURCE / f"{sheet}.png").convert("RGB")).astype(int)
    grey = np.median(pixels[:8].reshape(-1, 3), axis=0)
    areas = label(np.abs(pixels - grey).max(-1) < 16)
    names, sizes = np.unique(areas[areas > 0], return_counts=True)
    # Small grey areas are part of a figure, for example a hammer.
    back = np.isin(areas, names[sizes > 250])
    alpha = Image.fromarray(np.where(back, 0, 255).astype(np.uint8))
    alpha = np.asarray(alpha.filter(ImageFilter.MinFilter(3)).filter(ImageFilter.GaussianBlur(0.7)))

    areas = label(alpha > 40)
    names, sizes = np.unique(areas[areas > 0], return_counts=True)
    boxes = {}
    for name in names[sizes > 6000]:
        ys, xs = np.where(areas == name)
        boxes[name] = (xs.min(), ys.min(), xs.max(), ys.max())
    order = sorted(boxes, key=lambda name: boxes[name][0])
    if len(order) != count:
        raise SystemExit(f"{sheet}: {len(order)} figures, not {count}")
    owner = np.full(areas.max() + 1, -1)
    ys, xs = np.nonzero(areas)
    total = np.bincount(areas[ys, xs])
    middle_x = np.bincount(areas[ys, xs], xs) / np.maximum(total, 1)
    middle_y = np.bincount(areas[ys, xs], ys) / np.maximum(total, 1)
    for name, size in zip(names, sizes):
        if name in boxes:
            owner[name] = order.index(name)
        elif size >= 40:
            # A loose drop goes to the nearest figure.
            x, y = middle_x[name], middle_y[name]
            owner[name] = min(
                range(count),
                key=lambda at: max(boxes[order[at]][0] - x, x - boxes[order[at]][2], 0)
                + max(boxes[order[at]][1] - y, y - boxes[order[at]][3], 0),
            )
    owners = owner[areas]
    cut = []
    for at in range(count):
        mine = owners == at
        # The soft pixels at the edge of a figure are under the limit of `label`.
        near = np.asarray(Image.fromarray(mine.astype(np.uint8) * 255).filter(ImageFilter.MaxFilter(5))) > 0
        own_alpha = np.where(near & (mine | (owners < 0)), alpha, 0)
        ys, xs = np.where(own_alpha > 0)
        box = slice(ys.min(), ys.max() + 1), slice(xs.min(), xs.max() + 1)
        cut.append(Image.fromarray(np.dstack([pixels[box], own_alpha[box]]).astype(np.uint8)))
    return cut


def with_edge(figure: Image.Image) -> Image.Image:
    """The figure on a cream shape that is EDGE pixels larger on every side."""
    pad = EDGE + 3
    wide = Image.new("RGBA", (figure.width + 2 * pad, figure.height + 2 * pad))
    wide.paste(figure, (pad, pad))
    solid = np.asarray(wide.getchannel("A")).astype(np.uint8)
    # Closes the small gaps first, so no slit of the game shows between an arm and the body.
    grown = solid.copy()
    for step in range(48):
        angle = math.tau * step / 48
        for radius in (EDGE, EDGE / 2):
            shift = round(math.sin(angle) * radius), round(math.cos(angle) * radius)
            grown = np.maximum(grown, np.roll(solid, shift, (0, 1)))
    shape = Image.fromarray(grown).filter(ImageFilter.GaussianBlur(1))
    cream = Image.new("RGBA", wide.size, (*CREAM, 0))
    cream.putalpha(shape)
    return Image.alpha_composite(cream, wide)


def turned(figure: Image.Image, degrees: float) -> Image.Image:
    """The same size and the same feet, so the app can change one picture for the other."""
    side = round(figure.height * 0.06)
    wide = Image.new("RGBA", (figure.width + 2 * side, figure.height + side))
    wide.paste(figure, (side, side))
    feet = wide.width / 2, wide.height
    return wide.rotate(degrees, Image.Resampling.BICUBIC, center=feet)


def save(picture: Image.Image, name: str, sheet: str) -> None:
    file = OUT / f"{name}.webp"
    picture.save(file, quality=90, method=4)
    sidecar(file, "local", "tools/art/crew.py", f"Cut from {sheet}.png", sources=[SOURCE / f"{sheet}.png"])


def face(pec: Image.Image) -> Image.Image:
    """Pec from the front, for the round picture beside what Pec says."""
    left, top, size = 86, 46, 176
    return pec.crop((left, top, left + size, top + size))


def cut_sheet(sheet: str) -> None:
    poses = SHEETS[sheet]
    for pose, figure in zip(poses, figures(sheet, len(poses))):
        edge = with_edge(figure)
        if pose in WORKS:
            for beat, degrees in BEAT.items():
                save(turned(figure, degrees), f"{pose}-{beat}", sheet)
                save(turned(edge, degrees), f"{pose}-edge-{beat}", sheet)
        save(figure, pose, sheet)
        save(edge, f"{pose}-edge", sheet)
        if pose == "pec-point":
            save(face(figure), "face", sheet)
        print(pose, figure.size)


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    with ProcessPoolExecutor() as pool:
        list(pool.map(cut_sheet, SHEETS))


if __name__ == "__main__":
    main()
