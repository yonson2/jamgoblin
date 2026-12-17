#!/usr/bin/env python3
"""Writes a fixture's media files, sidecars and rights records from its script.toml.

Usage: make_media.py fixtures/<name>

Needs Pillow. No network. The output is the same on every run with the same Pillow version.
Images are flat shapes of at most 160 px. Audio is a 0.5 s WAV tone.
"""

import hashlib
import io
import json
import math
import struct
import sys
import tomllib
import wave
from pathlib import Path

from PIL import Image, ImageDraw

COLOURS = ["#3dd4a7", "#ffdab7", "#df0069", "#219776", "#2a2f3a", "#f4c542", "#6c8cff"]
SOURCE_DIRS = ("art-src/", "audio-src/")


def seed_of(path: str) -> int:
    return int.from_bytes(hashlib.sha256(path.encode()).digest()[:4], "big")


def image_bytes(path: str) -> bytes:
    seed = seed_of(path)
    size = 64 + (seed % 4) * 32
    back = COLOURS[seed % len(COLOURS)]
    front = COLOURS[(seed // 7 + 1) % len(COLOURS)]
    image = Image.new("RGB", (size, size), back)
    draw = ImageDraw.Draw(image)
    inset = size // 5
    if seed % 2:
        draw.ellipse([inset, inset, size - inset, size - inset], fill=front)
    else:
        draw.rectangle([inset, inset * 2, size - inset, size - inset], fill=front)
    out = io.BytesIO()
    image.save(out, "PNG")
    return out.getvalue()


def audio_bytes(path: str) -> bytes:
    rate = 22050
    freq = 220 + seed_of(path) % 440
    samples = (int(12000 * math.sin(2 * math.pi * freq * i / rate)) for i in range(rate // 2))
    out = io.BytesIO()
    with wave.open(out, "wb") as audio:
        audio.setnchannels(1)
        audio.setsampwidth(2)
        audio.setframerate(rate)
        audio.writeframes(b"".join(struct.pack("<h", s) for s in samples))
    return out.getvalue()


def quote(text: str) -> str:
    """A TOML basic string, as the Rust writer makes it (fixture text has no control characters)."""
    return json.dumps(text, ensure_ascii=False)


def rights_toml(media: dict, path: str, digest: str, stamped_at: str) -> str:
    lines = [f"path = {quote(path)}", f"content_hash = {quote(digest)}"]
    sources = media.get("sources", [])
    if sources:
        lines.append(f"sources = [{', '.join(quote(s) for s in sources)}]")
    lines += [
        f"plan = {quote(media.get('plan', 'Fixture media'))}",
        f"commercial = {quote(media.get('rights', 'yes'))}",
        f"evidence = {quote(media.get('evidence', 'Made by tools/fixtures/make_media.py'))}",
        'stamped_by = "service"',
        f"stamped_at = {stamped_at}",
    ]
    return "".join(f"{line}\n" for line in lines)


def write(path: Path, data: bytes | str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(data, bytes):
        path.write_bytes(data)
    else:
        path.write_text(data, encoding="utf-8", newline="\n")


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    fixture = Path(sys.argv[1])
    script_path = fixture / "script.toml"
    if not script_path.exists():
        return
    script = tomllib.loads(script_path.read_text(encoding="utf-8"))
    start = script["start"]
    rights_dir = fixture / ".jamgoblin" / "rights"
    for old in rights_dir.glob("*.toml"):
        old.unlink()

    for media in script.get("media", []):
        path = media["path"]
        data = image_bytes(path) if media["kind"] == "image" else audio_bytes(path)
        digest = hashlib.sha256(data).hexdigest()
        write(fixture / path, data)

        if media.get("sidecar", path.startswith(SOURCE_DIRS)):
            sidecar = {
                "provider": "fixture",
                "model": "make_media.py",
                "prompt": media.get("prompt", f"Flat {media['kind']} for {path}"),
                "created": start,
            }
            if media.get("sources"):
                sidecar["sources"] = media["sources"]
            sidecar["content_hash"] = digest
            write(fixture / f"{path}.json", json.dumps(sidecar, indent=2, ensure_ascii=False) + "\n")

        rights = media.get("rights", "yes")
        if rights == "none":
            continue
        if rights == "broken":
            write(rights_dir / f"{digest}.toml", f"path = {quote(path)}\ncommercial = maybe\n")
            continue
        stamped = hashlib.sha256(b"before:" + data).hexdigest() if media.get("stale") else digest
        write(rights_dir / f"{stamped}.toml", rights_toml(media, path, stamped, start))


if __name__ == "__main__":
    main()
