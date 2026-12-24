"""Levels a building whose plot was painted tilted, so that it lies on its tiles.

Usage: level.py SHEET NAME...   (SHEET without .json or .png)

The lower edges of a plot run along the tiles: down one pixel for every two
across. A model that came out tilted has steeper or flatter ones. This finds
both edges on each side and slides and stretches the picture up and down until
they are right. What was upright stays upright. Run it after `turns.py join`
and before `stand.py`.
"""

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

SOLID = 128


def slope(x, y):
    """Of the line through most of the points, whatever the others do."""
    i, j = np.triu_indices(len(x), len(x) // 4)
    m = np.median((y[j] - y[i]) / (x[j] - x[i]))
    return m, np.median(y - m * x)


def edges(side):
    solid = np.array(side)[..., 3] > SOLID
    there = np.flatnonzero(solid.any(0))
    low = solid.shape[0] - solid[::-1].argmax(0)[there].astype(float)
    left, right = there[0], there[-1]
    front = there[low.argmax()]
    for _ in range(8):
        a = (there > left + (front - left) * 0.1) & (there < left + (front - left) * 0.9)
        b = (there > front + (right - front) * 0.1) & (there < front + (right - front) * 0.9)
        (m, c), (n, d) = slope(there[a], low[a]), slope(there[b], low[b])
        front = (d - c) / (m - n)
    return m, n, front, m * front + c


def main(sheet, *names):
    listing = json.loads(Path(f"{sheet}.json").read_text())
    image = Image.open(f"{sheet}.png").convert("RGBA")
    for building in listing["buildings"]:
        if building["name"] not in names:
            continue
        for r in building["turns"]:
            box = (r["x"], r["y"], r["x"] + r["w"], r["y"] + r["h"])
            side = image.crop(box)
            m, n, x, y = edges(side)
            tall = 1 / (m - n)
            slide = 0.5 - tall * m
            # The front corner goes to the middle, a little above the bottom.
            to_x, to_y = r["w"] / 2, r["h"] - 4
            # Pillow asks where each new pixel comes from. Colours are weighted
            # by how solid they are, or the edges would turn dark.
            back = (1, 0, x - to_x, -slide / tall, 1 / tall, y - to_y / tall + slide / tall * to_x)
            new = side.convert("RGBa").transform(side.size, Image.AFFINE, back, Image.BICUBIC)
            image.paste(new.convert("RGBA"), box)
            print(f"{building['name']}: edges {m:.2f} {n:.2f}, {tall:.2f} as tall, slid {slide:+.2f}")
    image.save(f"{sheet}.png", optimize=True)


if __name__ == "__main__":
    main(*sys.argv[1:])
