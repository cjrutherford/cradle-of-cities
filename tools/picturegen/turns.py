"""Has every side of every baked building painted.

Usage: turns.py split SHEET LIST.json WORK_DIR   (SHEET without .json or .png)
       turns.py join  SHEET WORK_DIR OUT

`split` cuts a bake in plain clay into one page per side, and writes
WORK_DIR/turns.json for run.sh to paint. `join` puts the painted sides back in
the places of the same buildings in SHEET, which may be a smaller bake. The bake
decides the outline, so the painted sides fit the grid exactly. Pinholes that
the model maker left in roofs and walls are closed first.
"""

import json
import shutil
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

SIZE = 1024
MARGIN = 40
PAINT = (
    "Paint this model of a building as a hand-painted storybook illustration "
    "with visible brush strokes and warm sunlit colours."
)
KEEP = (
    "Keep the shape, outline, camera angle, position and size exactly, and add no new parts. "
    "Plain pure white background, no shadow on the background."
)


def closed(sprite):
    """Fills narrow holes with the colours around them. Notches in the outline stay."""
    reach = max(sprite.width // 60, 1)
    page = Image.new("RGBA", (sprite.width + 4 * reach, sprite.height + 4 * reach))
    page.paste(sprite, (2 * reach, 2 * reach))
    alpha = page.getchannel("A")
    wide = 2 * reach + 1
    whole = alpha.filter(ImageFilter.MaxFilter(wide)).filter(ImageFilter.MinFilter(wide))
    outside = alpha.point(lambda a: 255 * (a >= 128))
    ImageDraw.floodfill(outside, (0, 0), 128)
    whole = Image.composite(alpha, whole, outside.point(lambda o: 255 * (o == 128)))
    # Blurring the alpha along with the colours keeps the empty black out.
    around = page.convert("RGBa").filter(ImageFilter.BoxBlur(reach)).convert("RGBA")
    around.putalpha(255)
    around.alpha_composite(page)
    around.putalpha(ImageChops.lighter(alpha, whole))
    return around.crop((2 * reach, 2 * reach, 2 * reach + sprite.width, 2 * reach + sprite.height))


def turns(sheet):
    listing = json.loads(Path(f"{sheet}.json").read_text())
    image = Image.open(f"{sheet}.png").convert("RGBA")
    for building in listing["buildings"]:
        for turn, r in enumerate(building["turns"]):
            box = (r["x"], r["y"], r["x"] + r["w"], r["y"] + r["h"])
            scale = (SIZE - 2 * MARGIN) / max(r["w"], r["h"])
            size = (round(r["w"] * scale), round(r["h"] * scale))
            at = ((SIZE - size[0]) // 2, (SIZE - size[1]) // 2)
            yield building["name"], turn, closed(image.crop(box)), box, size, at


def split(sheet, pictures, work):
    work = Path(work)
    work.mkdir(parents=True, exist_ok=True)
    listed = json.loads(Path(pictures).read_text())["pictures"]
    paint = {p["name"]: p["paint"] for p in listed if "paint" in p}
    jobs = []
    for name, turn, sprite, _, size, at in turns(sheet):
        page = Image.new("RGB", (SIZE, SIZE), "white")
        large = sprite.resize(size, Image.LANCZOS)
        page.paste(large, at, large)
        page.save(work / f"{name}-clay-{turn}.png")
        jobs.append({"name": f"{name}-turn-{turn}", "seed": 7, "from": f"{name}-clay-{turn}",
                     "prompt": f"{PAINT} {paint[name]}"})
    listing = {"size": SIZE, "style": "", "restyle": KEEP, "pictures": jobs}
    (work / "turns.json").write_text(json.dumps(listing, indent=2))


def join(sheet, work, out):
    result = Image.new("RGBA", Image.open(f"{sheet}.png").size)
    for name, turn, sprite, box, size, at in turns(sheet):
        page = Image.open(Path(work) / f"{name}-turn-{turn}.png").convert("RGB")
        painted = page.crop((*at, at[0] + size[0], at[1] + size[1]))
        painted = painted.resize(sprite.size, Image.LANCZOS)
        alpha = sprite.getchannel("A")
        # Paint that is never seen makes up a quarter of the file. Some has to
        # stay around the edge, where the game blends neighbouring pixels.
        near = alpha.point(lambda a: 255 * (a > 0)).filter(ImageFilter.MaxFilter(5))
        painted = Image.composite(painted, Image.new("RGB", sprite.size), near)
        painted.putalpha(alpha)
        result.paste(painted, box)
    # Walkers bring their colours with them, and are only copied.
    clay = Image.open(f"{sheet}.png").convert("RGBA")
    for walker in json.loads(Path(f"{sheet}.json").read_text())["walkers"]:
        for r in (r for heading in walker["headings"] for r in heading):
            box = (r["x"], r["y"], r["x"] + r["w"], r["y"] + r["h"])
            result.paste(clay.crop(box), box)
    result.save(f"{out}.png", optimize=True)
    shutil.copy(f"{sheet}.json", f"{out}.json")


{"split": split, "join": join}[sys.argv[1]](*sys.argv[2:])
