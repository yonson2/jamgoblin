#!/usr/bin/env python3
"""Writes the placeholder studio art: one flat silhouette per department, a 2-frame loop per state,
the room background, manifest.toml and one sidecar per loop (design file 44).

Usage: placeholder.py [output folder]   (default: crates/jg-app/assets/studio)

Needs Pillow. No network. The output is the same on every run with the same Pillow version.
The final art (step 7) replaces these files with the same layout.
"""

import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw

SIZE = 384
FRAMES = 2
FPS = 2
DISPLAY_SIZE = 192
ROOM = (1024, 768)
BUDGET_MIB = 64
CREATED = "2026-12-17T00:00:00Z"
STATES = ["idle", "working", "waiting", "done"]

# Brand palette (docs/brand/palette.json).
INK = "#251015"
CREAM = "#fef5ed"
CREAM_2 = "#f6ebe0"
CREAM_3 = "#efcfb2"
FLOOR = "#ddbea1"
TWINE = "#fbb36b"
JAM = "#d21560"
TEAL = "#006b53"

# id, body colour, anchor (centre of the feet, room pixels). The producer stands in the centre.
CHARACTERS = [
    ("producer", "#d21560", (512, 600)),
    ("art", "#f6447d", (190, 430)),
    ("audio", "#0aab86", (834, 430)),
    ("story", "#c58137", (190, 700)),
    ("code", "#006b53", (834, 700)),
    ("qa", "#6d5358", (512, 320)),
]


def prop(draw: ImageDraw.ImageDraw, character: str, x: int, y: int, colour: str) -> None:
    """A flat prop that names the department, held at (x, y)."""
    if character == "producer":  # clipboard
        draw.rounded_rectangle([x - 26, y - 34, x + 26, y + 34], 6, fill=CREAM_3, outline=INK, width=4)
        draw.rectangle([x - 12, y - 40, x + 12, y - 30], fill=INK)
    elif character == "art":  # brush
        draw.line([x - 30, y + 30, x + 24, y - 24], fill=INK, width=10)
        draw.ellipse([x + 14, y - 40, x + 40, y - 14], fill=colour, outline=INK, width=4)
    elif character == "audio":  # headphones
        draw.arc([x - 40, y - 46, x + 40, y + 34], 180, 360, fill=INK, width=8)
        draw.rounded_rectangle([x - 46, y - 10, x - 26, y + 22], 6, fill=INK)
        draw.rounded_rectangle([x + 26, y - 10, x + 46, y + 22], 6, fill=INK)
    elif character == "story":  # book
        draw.polygon([(x - 40, y - 26), (x, y - 16), (x, y + 30), (x - 40, y + 20)], fill=CREAM, outline=INK)
        draw.polygon([(x + 40, y - 26), (x, y - 16), (x, y + 30), (x + 40, y + 20)], fill=CREAM_3, outline=INK)
    elif character == "code":  # laptop
        draw.rounded_rectangle([x - 40, y - 34, x + 40, y + 14], 6, fill=INK)
        draw.rectangle([x - 32, y - 26, x + 32, y + 6], fill=TEAL)
        draw.rectangle([x - 48, y + 14, x + 48, y + 22], fill=INK)
    else:  # qa: magnifier
        draw.ellipse([x - 30, y - 30, x + 14, y + 14], outline=INK, width=9)
        draw.line([x + 8, y + 8, x + 36, y + 36], fill=INK, width=12)


def frame(character: str, colour: str, state: str, index: int) -> Image.Image:
    image = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    bob = {"idle": 4, "working": 10, "waiting": 2, "done": 14}[state] * index
    cx, floor = SIZE // 2, SIZE - 24
    # Shadow, body, head.
    draw.ellipse([cx - 90, floor - 18, cx + 90, floor + 10], fill=(37, 16, 21, 60))
    top = 150 - bob
    draw.rounded_rectangle([cx - 70, top, cx + 70, floor - 4], 52, fill=colour, outline=INK, width=6)
    draw.ellipse([cx - 62, top - 112, cx + 62, top + 12], fill=colour, outline=INK, width=6)
    # Eyes: open, closed on the second idle frame (a blink).
    eye_y = top - 58
    for ex in (cx - 24, cx + 24):
        if state == "idle" and index == 1:
            draw.line([ex - 10, eye_y, ex + 10, eye_y], fill=INK, width=6)
        else:
            draw.ellipse([ex - 9, eye_y - 11, ex + 9, eye_y + 11], fill=INK)
    if state == "working":
        prop(draw, character, cx + 70, top + 70 - 8 * index, colour)
    elif state == "waiting":
        bubble = [cx + 56, top - 130, cx + 156, top - 60]
        draw.rounded_rectangle(bubble, 24, fill=CREAM, outline=INK, width=5)
        for dot in range(3):
            if dot <= index + 1:
                x = cx + 78 + dot * 28
                draw.ellipse([x - 8, top - 103, x + 8, top - 87], fill=JAM)
    elif state == "done":
        draw.line([(cx + 60, top - 120), (cx + 88, top - 92), (cx + 140, top - 160)], fill=TEAL, width=16)
    else:
        prop(draw, character, cx + 92, top + 96, colour)
    return image


def room() -> Image.Image:
    image = Image.new("RGBA", ROOM, CREAM)
    draw = ImageDraw.Draw(image)
    width, height = ROOM
    horizon = 260
    draw.rectangle([0, horizon, width, height], fill=FLOOR)
    for x in range(0, width, 128):
        draw.line([x, horizon, x - 200 + x // 3, height], fill=CREAM_3, width=3)
    # A window, a shelf and a rug.
    draw.rounded_rectangle([400, 50, 624, 200], 16, fill="#cef8e8", outline=INK, width=6)
    draw.line([512, 50, 512, 200], fill=INK, width=6)
    draw.rectangle([90, 120, 300, 136], fill=TWINE)
    draw.rectangle([724, 120, 934, 136], fill=TWINE)
    draw.ellipse([300, 470, 724, 640], fill=CREAM_2, outline=CREAM_3, width=6)
    return image


def save(image: Image.Image, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    image.save(path, optimize=True)


def sidecar(character: str, state: str) -> str:
    data = {
        "provider": "jamgoblin-placeholder",
        "model": "tools/art/placeholder.py",
        "prompt": f"flat placeholder silhouette: {character}, {state}",
        "created": CREATED,
    }
    return json.dumps(data, indent=2) + "\n"


def manifest() -> str:
    width, height = ROOM
    lines = [
        "# Written by tools/art/placeholder.py. Schema: design file 44.",
        f"decoded_budget_mib = {BUDGET_MIB}",
        "",
        "[room]",
        f'layers = [{{ file = "room/background.png", width = {width}, height = {height} }}]',
    ]
    for character, _, (x, y) in CHARACTERS:
        lines += [
            "",
            "[[character]]",
            f'id = "{character}"',
            f"display_size = {DISPLAY_SIZE}",
            f"anchor = [{x}, {y}]",
        ]
        for state in STATES:
            lines += [
                "",
                "[[character.loop]]",
                f'state = "{state}"',
                f"frames = {FRAMES}",
                f"fps = {FPS}",
                f"width = {SIZE}",
                f"height = {SIZE}",
            ]
    return "\n".join(lines) + "\n"


def main() -> None:
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "crates/jg-app/assets/studio")
    save(room(), out / "room" / "background.png")
    for character, colour, _ in CHARACTERS:
        for state in STATES:
            for index in range(FRAMES):
                save(frame(character, colour, state, index), out / character / state / f"{index:02}.png")
            (out / character / f"{state}.json").write_text(sidecar(character, state))
    (out / "manifest.toml").write_text(manifest())
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
