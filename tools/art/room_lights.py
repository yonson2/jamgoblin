"""Build the soft masks for the light, the steam and the dust of the Studio."""
from pathlib import Path

from PIL import Image

from common import ROOT, rel, sidecar


def mask(name, rgb, width, height, strength):
    image = Image.new("RGBA", (width, height))
    for y in range(height):
        for x in range(width):
            radius = ((2*x+1)/width-1)**2 + ((2*y+1)/height-1)**2
            image.putpixel((x, y), (*rgb, round(strength*max(0, 1-radius)**3)))
    path = ROOT / f"crates/jg-app/assets/studio/room/{name}.png"
    image.save(path)
    script = Path(__file__)
    sidecar(path, "jamgoblin", rel(script), f"Soft {name} for the studio.", sources=[script])


mask("puff", (255, 248, 236), 64, 64, 255)
mask("candle", (255, 190, 86), 144, 144, 145)
