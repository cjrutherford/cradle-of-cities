"""Finds where each building stands in its picture, and writes it to the list.

Usage: stand.py SHEET [CHECK.png]   (SHEET without .json or .png)

A picture has some empty space around the building, more below some than others.
For each side this finds the two lower edges of the base, which run along the
tiles, and from them the diamond of ground that the base should cover. The game
draws the picture so that this diamond lies exactly on the building's tiles.
CHECK.png shows every side with its diamond in red. Run it after `turns.py join`.
"""

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

SOLID = 128
# How much of the footprint's width the base covers, so that neighbours do not
# quite touch.
FILL = 0.98
# Pixels that an edge may stray from a straight line, for each tile.
STRAY = 5


def base(solid, tiles):
    """Its front corner, and how far it reaches to the left and the right."""
    height, width = solid.shape
    there = solid.any(0)
    x = np.arange(width)
    low = np.where(there, height - solid[::-1].argmax(0), -10 * height).astype(float)
    left, right = low - x / 2, low + x / 2
    front = width / 2
    for _ in range(8):
        reach = width / 2
        on_left = there & (x > front - reach * 0.75) & (x < front - reach * 0.1)
        on_right = there & (x > front + reach * 0.1) & (x < front + reach * 0.75)
        a, b = np.median(left[on_left]), np.median(right[on_right])
        front = b - a
    near = STRAY * tiles
    from_left = x[(np.abs(left - a) < near) & (x < front)].min()
    to_right = x[(np.abs(right - b) < near) & (x > front)].max() + 1
    return front, (a + b) / 2, front - from_left, to_right - front


def main(sheet, check=None):
    path = Path(f"{sheet}.json")
    listing = json.loads(path.read_text())
    image = Image.open(f"{sheet}.png").convert("RGBA")
    solid = np.array(image)[..., 3] > SOLID
    shown = []
    for building in listing["buildings"]:
        found = []
        for r in building["turns"]:
            inside = solid[r["y"] : r["y"] + r["h"], r["x"] : r["x"] + r["w"]]
            found.append(base(inside, building["tiles"]))
        # One size for all four sides, so that it does not grow as the view turns.
        wide = np.median([2 * max(left, right) for *_, left, right in found]) / FILL
        building["stands"] = []
        for r, (x, y, left, right) in zip(building["turns"], found):
            # The middle of the base goes to the middle of the footprint.
            middle = (x + (right - left) / 2, y - (left + right) / 4)
            corner = (middle[0], r["h"] - middle[1] - wide / 4)
            stand = {"corner": [round(v) for v in corner], "wide": round(wide)}
            building["stands"].append(stand)
            shown.append((r, stand))
        told = [f"{s['corner'][0] - r['w'] // 2:+d},{s['corner'][1]:+d}" for r, s in shown[-4:]]
        print(f"{building['name']:14} {round(wide) / r['w']:.2f} wide, corners off by", *told)
    path.write_text(json.dumps(listing, indent=2) + "\n")
    if check:
        draw_check(image, shown, check)


def draw_check(image, shown, out):
    cell = 530
    across = 8
    page = Image.new("RGB", (across * cell, -(-len(shown) // across) * cell), (90, 130, 90))
    pen = ImageDraw.Draw(page)
    for i, (r, stand) in enumerate(shown):
        x, y = i % across * cell + 8, (i // across + 1) * cell - r["h"] - 12
        side = image.crop((r["x"], r["y"], r["x"] + r["w"], r["y"] + r["h"]))
        page.paste(side, (x, y), side)
        wide = stand["wide"]
        x, y = x + stand["corner"][0], y + r["h"] - stand["corner"][1]
        ring = [(0, 0), (wide / 2, -wide / 4), (0, -wide / 2), (-wide / 2, -wide / 4), (0, 0)]
        pen.line([(x + dx, y + dy) for dx, dy in ring], fill=(255, 0, 0), width=2)
    page.save(out)


if __name__ == "__main__":
    main(*sys.argv[1:])
