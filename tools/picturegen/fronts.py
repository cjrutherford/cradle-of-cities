"""A quick sheet from the front views alone, to play with before the models are
made. Every side of a building shows its front.

Usage: fronts.py PACK.json PICTURES_DIR OUT   (the pack gives names and sizes)
"""

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

WIDTH = 2048
GAP = 4
# The painter looks down more steeply than the game does.
FLATTER = 0.8


def frame(size):
    """White along the edges, so that the page around the building is one area."""
    edges = Image.new("L", size, 0)
    ImageDraw.Draw(edges).rectangle((0, 0, size[0] - 1, size[1] - 1), outline=255)
    return edges


def cut_out(path):
    """Removes the white page, and the pale shadow on it, from the edges inwards."""
    image = Image.open(path).convert("RGB")
    rgb = np.asarray(image).astype(int)
    darkest, lightest = rgb.min(axis=2), rgb.max(axis=2)
    # The shadow is bluish; plaster and marble are warm.
    page = (darkest > 238) | ((lightest > 170) & (rgb[..., 2] - rgb[..., 0] > -3))
    mask = Image.fromarray((page * 255).astype("uint8"))
    mask = Image.composite(Image.new("L", mask.size, 255), mask, frame(mask.size))
    ImageDraw.floodfill(mask, (0, 0), 128)
    solid = mask.point(lambda v: 0 if v == 128 else 255)
    # Thin bridges and specks go, and then whatever is not joined to the middle.
    solid = solid.filter(ImageFilter.MinFilter(5)).filter(ImageFilter.MaxFilter(3))
    middle = (solid.width // 2, solid.height * 3 // 5)
    ImageDraw.floodfill(solid, middle, 128)
    alpha = solid.point(lambda v: 255 if v == 128 else 0).filter(ImageFilter.GaussianBlur(1))
    image.putalpha(alpha)
    return image.crop(alpha.getbbox())


pack_file, pictures, out = sys.argv[1:]
pack = json.loads(Path(pack_file).read_text())
sprites, buildings = [], []
x = y = tallest = 0
for model in pack["models"]:
    sprite = cut_out(Path(pictures) / f"{model['name']}.png")
    w = model["tiles"] * pack["px_per_tile"]
    h = round(sprite.height * w / sprite.width * FLATTER)
    if x + w > WIDTH:
        x, y, tallest = 0, y + tallest + GAP, 0
    sprites.append((sprite.resize((w, h), Image.LANCZOS), (x, y)))
    buildings.append({"name": model["name"], "tiles": model["tiles"],
                      "turns": [{"x": x, "y": y, "w": w, "h": h}] * 4})
    x, tallest = x + w + GAP, max(tallest, h)
sheet = Image.new("RGBA", (WIDTH, y + tallest))
for sprite, at in sprites:
    sheet.paste(sprite, at)
sheet.save(f"{out}.png", optimize=True)
listing = {"px_per_tile": pack["px_per_tile"], "size": sheet.size, "buildings": buildings, "walkers": []}
Path(f"{out}.json").write_text(json.dumps(listing, indent=2) + "\n")
