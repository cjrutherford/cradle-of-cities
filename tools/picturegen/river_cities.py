"""Bake the two river city sets using the same scales and walk cycles as the Nile."""

import nile as art
from nile import box, drum, pole, pot, taper

RED, GOLD, INK = "b43823", "f6b743", "253742"


def pavilion(x, y, width, depth, z, h, roof):
    box(x, y, width, depth, z, 0.12, "8c8279")
    box(x + 0.04, y + 0.04, width - 0.08, depth - 0.08, z + 0.12, h - 0.12, "f8e2bb")
    for i in range(5):
        u = x + 0.05 + (width - 0.1) * i / 4
        box(u - 0.035, y, 0.07, depth, z + 0.1, h - 0.1, RED)
        if i < 4:
            box(
                u + 0.035,
                y - 0.01,
                (width - 0.1) / 4 - 0.07,
                depth + 0.02,
                z + h * 0.44,
                h * 0.38,
                INK,
            )
    box(x - 0.04, y - 0.04, width + 0.08, depth + 0.08, z + h - 0.09, 0.09, GOLD)
    cx, cy = x + width / 2, y + depth / 2
    for j in range(6):
        t = j / 6
        taper(
            cx,
            cy,
            (width + 0.27) * (1 - 0.65 * t),
            (depth + 0.27) * (1 - 0.92 * t),
            z + h + 0.47 * t * t,
            0.046 + 0.16 * t,
            roof,
            0.88,
        )
    box(cx - width * 0.24, cy - 0.04, width * 0.48, 0.08, z + h + 0.47, 0.065, GOLD)
    for sx in (-1, 1):
        for sy in (-1, 1):
            pole(
                (cx, cy, z + h + 0.45),
                (cx + sx * width * 0.36, cy + sy * depth * 0.36, z + h + 0.12),
                0.026,
                INK,
            )
            pole(
                (cx + sx * width * 0.36, cy + sy * depth * 0.36, z + h + 0.12),
                (
                    cx + sx * (width / 2 + 0.16),
                    cy + sy * (depth / 2 + 0.16),
                    z + h + 0.19,
                ),
                0.033,
                roof,
            )


def model(name, n):
    if name in ("wheat-farm", "basin", "olive-grove", "sheep-pasture"):
        art.field(name)
        if china:
            pavilion(0.19, 0.15, 0.76, 0.65, 0.37, 0.28, INK)
        return
    if name == "quarry":
        art.monument(name, n)
        return
    level = int(name[-1]) if name.startswith("house-") else 5
    cx = n / 2
    if name == "pyramid" and not china:
        for i in range(4):
            w = 4.6 - i * 0.78
            taper(
                cx,
                cx,
                w,
                w,
                i * 0.49,
                0.5,
                ["ba7039", "e4ad61", "a94e32", "226b85"][i],
                0.93,
            )
        art.room(1.98, 1.98, 1.04, 1.04, 0.6, "26698b", GOLD, z=2)
        for i in range(12):
            box(2.17, 0.06 + i * 0.16, 0.66, 0.18, 0, 0.12 + i * 0.156, "f3cb85")
        return
    w = n * (0.51 + level * 0.036)
    d = w * 0.7
    h = 0.36 + level * 0.066
    tiers = 1
    if name in ("pyramid", "stadium", "shrine", "obelisk", "watch-post"):
        tiers = {
            "pyramid": 3,
            "stadium": 2,
            "shrine": 2,
            "obelisk": 2,
            "watch-post": 1,
        }[name]
        h = 0.86 if n >= 2 else 0.72
        if name == "obelisk":
            w = d = 1
    if name == "fountain":
        drum(0.5, 0.5, 0.02, 0.28, 0.38, 0.39, "928274")
        drum(0.5, 0.5, 0.30, 0.01, 0.30, 0.30, "38a6bd")
        return
    if name == "market":
        for i, c in enumerate([RED, "197f84", GOLD]):
            art.cloth(0.15 + i * 0.56, 0.42, 0.54, 1.06, 0.64, c)
            for j in range(3):
                pot(0.38 + i * 0.56, 1.52 - j * 0.26, 0, 0.64, c)
        return
    if name == "granary":
        for x in [1.12, 2.86]:
            for y in [1.12, 2.86]:
                drum(x, y, 0.04, 1, 0.69, 0.69, "da9251")
                drum(x, y, 0.82, 0.1, 0.73, 0.73, INK)
                drum(x, y, 1, 0.74, 0.84, 0.08, "d7a036" if china else "aa5732")
        return
    roof = ["596375", "2e6970", "297c68", "994534"][sum(map(ord, name)) % 4]
    if level <= 2:
        roof = "b98c43"
    z = 0.03
    for i in range(tiers):
        if china:
            pavilion(cx - w / 2, cx - d / 2, w, d, z, h, roof)
        else:
            art.room(cx - w / 2, cx - d / 2, w, d, h, "d59658", "165785", z=z)
            for k in range(1, 6):
                box(
                    cx - w / 2 + k * w / 6 - 0.04,
                    cx - d / 2 - 0.06,
                    0.08,
                    d + 0.12,
                    z,
                    h * 0.84,
                    "e9b874",
                )
            box(cx - 0.16, cx + d / 2 - 0.02, 0.32, 0.07, z, h * 0.65, INK)
        z += h + (0.27 if china else 0.04)
        w *= 0.76
        d *= 0.76
    if name == "infirmary":
        for x in [0.34, n - 0.34]:
            box(x - 0.12, 0.21, 0.24, 0.07, 0.04, 0.57, "faf5db")
            box(x - 0.075, 0.2, 0.15, 0.1, 0.31, 0.15, RED)
    if n >= 2:
        for k in range(1 + level // 2):
            pot(0.28 + k * 0.25, n - 0.22, 0, 0.56, RED if china else "206392")
    if n >= 3 or level >= 6:
        if china:
            pine(n - 0.32, n - 0.32, 0.86 if n == 2 else 1.36)
        else:
            art.palm(n - 0.38, n - 0.39, 1.2)
    if name in ("theatre", "academy", "stadium", "gymnasium", "tax-office", "shrine"):
        for x in [0.25, n - 0.25]:
            pole((x, 0.25, 0), (x, 0.25, 1.23), 0.029, "773b24")
            box(x - 0.105, 0.22, 0.21, 0.06, 0.58, 0.65, RED if china else "156298")
            box(x - 0.105, 0.21, 0.21, 0.08, 0.69, 0.055, GOLD)


def pine(x, y, h):
    pole((x, y, 0), (x, y, h), 0.043, "69432b")
    for i, c in enumerate(("225245", "306740", "548941")):
        drum(x, y, h * (0.4 + i * 0.21), h * 0.43, 0.32 - 0.05 * i, 0.02, c)


def figure(role, frame):
    art.walker(role, frame)
    if role not in ("water-carrier", "porter", "seller"):
        drum(
            0.5,
            0.5,
            0.725,
            0.115,
            0.168 if china else 0.098,
            0.025 if china else 0.084,
            "d99c42" if china else "1e6582",
        )


if __name__ == "__main__":
    palm = art.palm
    for china in (True, False):
        art.palm = pine if china else palm
        art.LIME = "8e3530" if china else "f6d89c"
        art.bake("han" if china else "sumer", model, figure)
