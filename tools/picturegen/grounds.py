"""Makes the game's sheet of ground from painted squares.

Usage: grounds.py LIST.json PICTURES_DIR OUT   (writes OUT.png and OUT.json)

A painted square never meets itself exactly. Its last strip is laid over its
first along the line where the two differ least, so that it can repeat. Large
light and dark areas are evened out, because the eye finds them when they repeat.

In the list, `repeat` shows a picture that many times along each side, for smaller
stones or grass, and `colour` moves its colours half of the way to that one.
"""

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

SIDE = 512
STRIP = 192
ACROSS = 4


def closed_line(cost):
    """The cheapest way that ends where it began, because its ends meet too."""
    ends = np.full_like(cost[0], np.inf)
    end = line(cost)[-1]
    ends[end] = 0
    cost = cost.copy()
    cost[0] += ends
    cost[-1] += ends
    return line(cost)


def line(cost):
    """For each row, the column of the cheapest way from the top to the bottom."""
    total = cost.copy()
    for y in range(1, len(total)):
        above = np.pad(total[y - 1], 1, constant_values=np.inf)
        total[y] += np.minimum(np.minimum(above[:-2], above[1:-1]), above[2:])
    at = [int(total[-1].argmin())]
    for y in range(len(total) - 2, -1, -1):
        left = max(at[-1] - 1, 0)
        at.append(left + int(total[y, left:at[-1] + 2].argmin()))
    return np.array(at[::-1])


def meet(image):
    """Makes the right edge go on into the left one."""
    start, end = image[:, :STRIP], image[:, -STRIP:]
    cut = closed_line(((start - end) ** 2).sum(axis=2))
    share = np.clip((np.arange(STRIP) - cut[:, None]) / 6 + 0.5, 0, 1)
    # At the outer edges it has to be one or the other.
    share[:, 0], share[:, -1] = 0, 1
    out = image[:, :-STRIP].copy()
    out[:, :STRIP] = end + (start - end) * share[..., None]
    return out


def even(image, keep=0.35):
    """Less of the large areas of light and dark."""
    page = Image.fromarray(image.clip(0, 255).astype("uint8"))
    tiled = Image.new("RGB", (page.width * 3, page.height * 3))
    for n in range(9):
        tiled.paste(page, (n % 3 * page.width, n // 3 * page.height))
    soft = tiled.resize((384, 384)).filter(ImageFilter.GaussianBlur(20)).resize(tiled.size, Image.BICUBIC)
    box = (page.width, page.height, 2 * page.width, 2 * page.height)
    soft = np.asarray(soft.crop(box)).astype(float)
    return image - (soft - soft.mean(axis=(0, 1))) * (1 - keep)


listing, pictures, out = sys.argv[1:]
chosen = json.loads(Path(listing).read_text())["pictures"]
sheet = Image.new("RGB", (ACROSS * SIDE, -(-len(chosen) // ACROSS) * SIDE))
grounds = []
for i, picture in enumerate(chosen):
    painted = Image.open(Path(pictures) / f"{picture['name']}.png").convert("RGB")
    image = meet(np.asarray(painted).astype(float))
    image = meet(image.swapaxes(0, 1)).swapaxes(0, 1)
    image = even(image)
    if colour := picture.get("colour"):
        image *= 1 + (np.array(colour) / image.mean(axis=(0, 1)) - 1) / 2
    square = Image.fromarray(image.clip(0, 255).astype("uint8"))
    # Shrunk with its surroundings, so that the edges still meet.
    ringed = Image.new("RGB", (square.width * 3, square.height * 3))
    for n in range(9):
        ringed.paste(square, (n % 3 * square.width, n // 3 * square.height))
    times = picture.get("repeat", 1)
    side = SIDE // times
    small = ringed.resize((side * 3, side * 3), Image.LANCZOS).crop((side, side, side * 2, side * 2))
    x, y = i % ACROSS * SIDE, i // ACROSS * SIDE
    for n in range(times * times):
        sheet.paste(small, (x + n % times * side, y + n // times * side))
    grounds.append({"name": picture["name"], "x": x, "y": y})
sheet.save(f"{out}.png", optimize=True)
Path(f"{out}.json").write_text(json.dumps({"side": SIDE, "grounds": grounds}, indent=2) + "\n")
