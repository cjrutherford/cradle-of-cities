"""Bake the Nile atlas from original models. Run from the repository root.
uv run --with numpy --with pillow --with moderngl tools/picturegen/nile.py
"""

import json
from math import cos, pi, sin
from pathlib import Path
from random import Random

from nile_render import PX, Renderer
from PIL import Image

SAND = "e4b87c"
BRICK = "cb864c"
LIME = "ffe4b3"
STONE = "ebbc7d"
RED = "bd4529"
BLUE = "145584"
JADE = "139b99"
GOLD = "ffc248"
WOOD = "89522e"
DARK = "412523"
REED = "cf9840"
CLAY = "b9502b"
RNG = Random(0)
mesh = []


def quad(c, a, b, d, e):
    mesh.extend([((a, b, d), c), ((a, d, e), c)])


def taper(x, y, w, d, z, h, c, ratio=1):
    def corners(r, t):
        return [
            (x + i * w * r / 2, y + j * d * r / 2, t)
            for i, j in [(-1, -1), (1, -1), (1, 1), (-1, 1)]
        ]

    lo, hi = corners(1, z), corners(ratio, z + h)
    quad(c, *hi)
    for i in range(4):
        quad(c, lo[i - 1], lo[i], hi[i], hi[i - 1])


def box(x, y, w, d, z, h, c):
    taper(x + w / 2, y + d / 2, w, d, z, h, c)


def pot(x, y, z=0, s=1, c=CLAY):
    for a, b, r, t, color in [
        (0, 0.13, 0.058, 0.102, c),
        (0.13, 0.21, 0.102, 0.055, c),
        (0.21, 0.24, 0.055, 0.068, SAND),
        (0.24, 0.242, 0.048, 0.048, DARK),
    ]:
        drum(x, y, z + a * s, (b - a) * s, r * s, t * s, color, 8)


def drum(x, y, z, h, r, t, c, n=12):
    def ring(radius, height):
        return [
            (x + radius * cos(i * 2 * pi / n), y + radius * sin(i * 2 * pi / n), height)
            for i in range(n)
        ]

    a, b = ring(r, z), ring(t, z + h)
    for i in range(n):
        quad(c, a[i - 1], a[i], b[i], b[i - 1])
        mesh.append((((x, y, z + h), b[i - 1], b[i]), c))


def pole(a, b, r, c):
    x, y, z = a
    u, v, t = b
    # Crossed strips keep slender timbers visible in each view.
    for dx, dy, dz in [(r, 0, 0), (0, r, 0), (0, 0, r)]:
        quad(
            c,
            (x - dx, y - dy, z - dz),
            (u - dx, v - dy, t - dz),
            (u + dx, v + dy, t + dz),
            (x + dx, y + dy, z + dz),
        )


def palm(x, y, h):
    for i in range(10):
        drum(
            x,
            y,
            i * h / 10,
            h / 10,
            0.055 * h,
            0.039 * h,
            "946038" if i % 2 else "b4793d",
            7,
        )
    for i in range(13):
        a = i * 2.4
        dx, dy = cos(a), sin(a)
        length = h * (0.35 + 0.12 * (i % 3))

        def point(t, w=0, *, length=length, dx=dx, dy=dy, i=i):
            z = h + length * (0.29 * sin(t * pi) + (0.14 * (i % 4) - 0.31) * t)
            return x + length * (t * dx - w * dy), y + length * (t * dy + w * dx), z

        for j in range(8):
            t = j / 8
            end = t + 0.12
            width = 0.146 * sin(pi * end) ** 0.6
            for side, c in [
                (1, "659134" if i % 2 else "9cb735"),
                (-1, "366338" if i % 2 else "517b2b"),
            ]:
                quad(
                    c,
                    point(t),
                    point(end),
                    point(end + 0.08, side * width),
                    point(t + 0.11, side * width),
                )
        pole(point(0), point(0.8), 0.007, "b2ad3e")


def cloth(x, y, w, d, z, c, base=0):
    for i in [x, x + w]:
        for j in [y, y + d]:
            drum(i, j, base, z - base, 0.023, 0.021, WOOD, 6)
    for i in range(8):
        left = x + i * w / 8
        right = left + w / 8
        color = c if i % 2 else "fff1c7"
        for j in range(5):
            a = y + d * j / 5
            b = y + d * (j + 1) / 5
            low = z - 0.1 * sin(j * pi / 5)
            high = z - 0.1 * sin((j + 1) * pi / 5)
            quad(
                color,
                (left, a, low),
                (right, a, low),
                (right, b, high),
                (left, b, high),
            )
        box(left, y + d, w / 8, 0.012, z - 0.085, 0.085, color)


def column(x, y, h):
    drum(x, y, 0, 0.08, 0.126, 0.126, STONE)
    drum(x, y, 0.08, h - 0.27, 0.088, 0.07, LIME)
    for z, r, t, c in [
        (h - 0.23, 0.076, 0.076, RED),
        (h - 0.19, 0.076, 0.128, JADE),
        (h - 0.10, 0.128, 0.13, BLUE),
        (h - 0.06, 0.13, 0.13, GOLD),
    ]:
        drum(x, y, z, 0.095 if c == JADE else 0.046, r, t, c)
    box(x - 0.13, y - 0.13, 0.26, 0.26, h - 0.03, 0.06, STONE)


def room(x, y, w, d, h, c=STONE, trim=None, z=0):
    box(x, y, w, d, z, h, c)
    roof = z + h
    # Recessed doors, projecting lintels and high vents on each elevation.
    for swap in [False, True]:
        a, b = (d, w) if swap else (w, d)

        def detail(i, j, u, v, k, t, color, swap=swap):
            if swap:
                box(x + j, y + i, v, u, z + k, t, color)
            else:
                box(x + i, y + j, u, v, z + k, t, color)

        for side in [0, b]:
            if a > 0.49:
                detail(a * 0.5 - 0.117, side - 0.016, 0.234, 0.032, 0, h * 0.68, WOOD)
                detail(a * 0.5 - 0.082, side - 0.02, 0.164, 0.04, 0, h * 0.61, DARK)
                detail(
                    a * 0.5 - 0.14,
                    side - 0.035,
                    0.28,
                    0.07,
                    h * 0.66,
                    0.046,
                    trim or LIME,
                )
            for k in range(int(a / 0.18)):
                off = 0.066 + k * 0.18
                if abs(off - a * 0.5) > 0.16:
                    detail(off, side - 0.01, 0.065, 0.02, h * 0.52, 0.102, DARK)
                    detail(
                        off - 0.02,
                        side - 0.025,
                        0.105,
                        0.05,
                        h * 0.52 - 0.028,
                        0.028,
                        WOOD,
                    )
            for j in range(int(a * h * 14)):
                detail(
                    RNG.uniform(0.02, a - 0.11),
                    side - 0.005,
                    0.085,
                    0.01,
                    RNG.uniform(0.01, h * 0.83),
                    0.032,
                    RNG.choice([SAND, BRICK, "d69a5f"]),
                )
    if trim:
        box(x - 0.014, y - 0.014, w + 0.028, d + 0.028, roof - 0.13, 0.082, trim)
        box(x - 0.019, y - 0.019, w + 0.038, d + 0.038, roof - 0.054, 0.028, GOLD)
    box(x - 0.025, y - 0.025, w + 0.05, d + 0.05, roof - 0.025, 0.045, LIME)
    box(x, y, w, d, roof + 0.02, 0.015, "c88e57")
    for a in [x, x + w - 0.045]:
        box(a, y, 0.045, d, roof + 0.02, 0.105, c)
    for b in [y, y + d - 0.045]:
        box(x, b, w, 0.045, roof + 0.02, 0.105, c)
    for i in range(int(w / 0.19)):
        box(x + 0.065 + i * 0.19, y - 0.055, 0.042, d + 0.11, roof - 0.085, 0.05, WOOD)


def courtyard(n):
    box(0.015, 0.015, n - 0.03, n - 0.03, -0.025, 0.025, "d6a166")
    for _ in range(36 * n * n):
        x, y = RNG.uniform(0.02, n - 0.1), RNG.uniform(0.02, n - 0.1)
        box(x, y, 0.066, 0.041, 0, 0.004, RNG.choice([SAND, "bb8b55", "ecc78e"]))
    for x in [0.04, n - 0.09]:
        box(x, 0.04, 0.05, n - 0.08, 0, 0.1, BRICK)
    for y in [0.04, n - 0.09]:
        for x in [0.04, n / 2 + 0.22]:
            box(x, y, n / 2 - 0.26, 0.05, 0, 0.1, BRICK)


def home(level, style):
    if level == 1:
        for i in range(2):
            x = 0.16 + 0.85 * i
            room(x, 0.2, 0.69, 0.86, 0.41, BRICK)
            for j in range(12):
                box(
                    x - 0.04 + j * 0.064,
                    0.14,
                    0.063,
                    1,
                    0.51,
                    0.053,
                    RNG.choice([REED, "e4b95a", "aa783e"]),
                )
        cloth(0.24, 1.2, 0.62, 0.44, 0.41, REED)
    else:
        c = [BRICK, BRICK, "dc9959", SAND, STONE, "fae1b7", LIME, LIME, LIME][level]
        trim = [None, None, None, None, RED, JADE, JADE, BLUE, BLUE][level]
        if style:
            trim = JADE if style == "garden" else RED
            c = "ffe5b2" if style == "garden" else "edb979"
        height = 0.52 + 0.044 * level
        room(0.13, 0.13, 1.43, 0.82, height, c, trim)
        if 3 <= level < 8:
            room(0.12, 1, 0.6, 0.74, 0.54, c, trim)
        if level >= 4:
            room(0.18, 0.18, 0.68, 0.62, 0.44, c, trim, height + 0.04)
            pot(0.35, 0.35, height + 0.53, 0.74)
        if level >= 5:
            cloth(0.81, 1.05, 0.54, 0.46, 0.57, trim)
            palm(1.49, 1.49, 0.76 if level == 5 else 0.99)
        if level >= 6 and style != "garden":
            room(0.94, 0.19, 0.52, 0.61, 0.39, c, trim, height + 0.04)
            box(0.76, 1.62, 0.55, 0.23, 0.02, 0.035, JADE)
        if level >= 7:
            for i in range(3):
                column(0.88 + 0.26 * i, 1.04, 0.7)
            box(0.74, 0.91, 0.86, 0.22, 0.71, 0.085, RED)
        if level == 8:
            box(0.16, 1.05, 0.52, 0.72, 0.01, 0.06, LIME)
            box(0.2, 1.09, 0.44, 0.64, 0.07, 0.015, "2699b1")
            for i in range(4):
                drum(
                    0.29 + i * 0.077,
                    1.15 + i * 0.126,
                    0.087,
                    0.012,
                    0.065,
                    0.066,
                    "6a9631",
                )
            if style == "garden":
                for x in [1.05, 1.32]:
                    for y in [0.29, 0.57]:
                        pot(x, y, height + 0.04, 0.91)
                        drum(x, y, height + 0.25, 0.16, 0.109, 0.063, "669727")
                palm(0.53, 1.48, 0.9)
            elif style == "shrine":
                taper(0.51, 0.47, 0.55, 0.52, height + 0.5, 0.24, LIME, 0.62)
                box(0.31, 0.28, 0.4, 0.38, height + 0.74, 0.062, GOLD)
                box(0.425, 0.4, 0.17, 0.16, height + 0.8, 0.11, BLUE)
            else:
                cloth(0.19, 0.15, 0.65, 0.6, height + 0.8, RED, height + 0.5)
            for i in range(4):
                box(1.7, 0.25 + i * 0.3, 0.17, 0.25, 0, 0.13 + i * 0.14, STONE)
        if level < 6:
            pot(1.24, 0.49, height + 0.04, 1)
            pot(1.08, 0.53, height + 0.04, 0.76)
        if level < 5:
            for i in range(6):
                box(0.99, 1 + i * 0.12, 0.51, 0.1, 0, 0.47 - i * 0.071, c)
    for i in range(3):
        pot(1.72, 0.37 + i * 0.22, 0, 0.78 + i * 0.11)


def temple(n):
    # Flag masts, battered pylons with painted sun discs and a columned sanctuary.
    for i in range(5):
        box(
            0.22 + i * 0.046,
            0.22 + i * 0.046,
            n - 0.44 - i * 0.092,
            n - 0.44 - i * 0.092,
            i * 0.042,
            0.042,
            STONE if i % 2 else LIME,
        )
    room(0.86, 0.41, 2.28, 1.14, 1.24, LIME, BLUE)
    for x in [0.59, 3.41]:
        for j in range(6):
            column(x, 0.55 + 0.41 * j, 1.13)
        box(x - 0.14, 0.38, 0.28, 2.37, 1.13, 0.13, LIME)
        box(x - 0.15, 0.4, 0.3, 2.34, 1.16, 0.049, JADE)
    for x in [1.08, 2.92]:
        taper(x, 3.05, 1.32, 0.73, 0.21, 1.43, STONE, 0.82)
        for z, w, h, c in [
            (1.64, 1.13, 0.066, BLUE),
            (1.706, 1.19, 0.052, RED),
            (1.758, 1.28, 0.088, LIME),
        ]:
            box(x - w / 2, 3.05 - w * 0.28, w, w * 0.56, z, h, c)
        for j in range(7):
            box(
                x - 0.49 + j * 0.147,
                3.371,
                0.076,
                0.014,
                1.02,
                0.186,
                BLUE if j % 2 else JADE,
            )

        # Painted registers and a winged solar emblem on each sloped front.
        def paint(u, v, w, h, c, x=x):
            def pt(a, b):
                return (x + a, 3.05 + 0.365 * (1 - 0.18 * (b - 0.21) / 1.43) + 0.004, b)

            quad(c, pt(u, v), pt(u, v + h), pt(u + w, v + h), pt(u + w, v))

        paint(-0.55, 0.4, 1.1, 0.048, RED)
        for j in range(11):
            paint(
                -0.54 + 0.1 * j,
                0.49,
                0.06,
                0.12 if j % 2 else 0.19,
                BLUE if j % 2 else CLAY,
            )
        for j in range(8):
            for sign in [-1, 1]:
                paint(
                    sign * (0.088 + 0.048 * j) - 0.022,
                    0.73 + 0.022 * j,
                    0.043,
                    0.159 - 0.013 * j,
                    JADE if j % 2 else BLUE,
                )
        paint(-0.074, 0.765, 0.148, 0.145, RED)
        for sign in [-1, 1]:
            mast = x + sign * 0.38
            drum(mast, 3.5, 0, 2.13, 0.035, 0.021, WOOD)
            quad(
                RED if sign < 0 else JADE,
                (mast, 3.5, 2.13),
                (mast + 0.33, 3.56, 2.03),
                (mast + 0.33, 3.56, 1.77),
                (mast, 3.5, 1.84),
            )
        taper(x, 3.73, 0.18, 0.18, 0, 1.21, LIME, 0.56)
        taper(x, 3.73, 0.101, 0.101, 1.21, 0.18, GOLD, 0.01)
    for x in [1.49, 2.51]:
        box(x - 0.17, 3.43, 0.34, 0.45, 0, 0.14, STONE)
        box(x - 0.13, 3.48, 0.26, 0.23, 0.14, 0.28, "775040")
        taper(x, 3.59, 0.24, 0.21, 0.39, 0.29, "99623d", 1.17)
        drum(x, 3.61, 0.68, 0.19, 0.105, 0.095, "805337")
        drum(x, 3.59, 0.85, 0.065, 0.144, 0.129, BLUE)
        for sign in [-1, 1]:
            box(x + sign * 0.06 - 0.045, 3.68, 0.09, 0.14, 0.14, 0.29, "926548")
    box(1.62, 2.88, 0.76, 0.37, 1.06, 0.24, LIME)
    for x in [1.71, 2.29]:
        column(x, 3.22, 1.05)
    for i in range(14):
        a, b = i * pi / 7, (i + 1) * pi / 7
        mesh.append(
            (
                (
                    (2, 3.27, 1.2),
                    (2 + 0.126 * cos(b), 3.27, 1.2 + 0.126 * sin(b)),
                    (2 + 0.126 * cos(a), 3.27, 1.2 + 0.126 * sin(a)),
                ),
                GOLD,
            )
        )


def field(name):
    basin = name == "basin"
    box(0.08, 0.08, 2.84, 2.84, 0, 0.04, "814d29")
    for i in range(10):
        x = 0.14 + i * 0.272
        if basin and i in [2, 6]:
            box(x, 0.11, 0.26, 2.8, 0.04, 0.04, "198792")
            box(x + 0.015, 0.13, 0.035, 2.7, 0.08, 0.01, "88d6bb")
            continue
        for j in range(19):
            y = 0.15 + j * 0.143
            if i < 4 and j < 6:
                continue
            for k in range(4):
                u = x + 0.06 * k
                h = RNG.uniform(0.105, 0.24)
                c = RNG.choice(
                    {
                        "wheat-farm": ["f7c438", "ffd762", "d5851e"],
                        "basin": ["76a530", "9fc437", "499437"],
                        "sheep-pasture": ["7d9936", "b1c745", "5e962f"],
                        "olive-grove": ["8b9c42", "668431", "485c26"],
                    }[name]
                )
                taper(u, y, 0.093, 0.164, 0.045, h, c, 0.55)
                if name == "sheep-pasture" and RNG.random() < 0.3:
                    box(u, y, 0.05, 0.044, h + 0.045, 0.04, "83acdf")
    room(0.15, 0.14, 0.81, 0.64, 0.46, BRICK)
    cloth(0.18, 0.78, 0.74, 0.29, 0.39, REED)
    if basin:
        # Counterweighted water lift over the supply channel.
        box(0.1, 2.65, 2.8, 0.26, 0.05, 0.065, JADE)
        for x in [1.6, 1.91]:
            pole((x, 2.5, 0.1), (x, 2.5, 0.85), 0.04, WOOD)
        pole((1.52, 2.5, 0.85), (2, 2.5, 0.85), 0.042, WOOD)
        pole((1.75, 1.8, 0.52), (1.75, 2.86, 1.12), 0.035, WOOD)
        pole((1.75, 2.86, 1.12), (1.75, 2.86, 0.33), 0.014, DARK)
        pot(1.75, 2.86, 0.17, 0.83)
        drum(1.75, 1.84, 0.39, 0.22, 0.104, 0.14, BRICK)
    else:
        palm(1.1, 0.47, 1.1)


def civic(name, n):
    if name == "granary":
        for x in [0.74, 1.97, 3.2]:
            for y in [0.76, 1.94, 3.13]:
                h = RNG.uniform(0.83, 1.18)
                drum(x, y, 0, h, 0.54, 0.49, SAND, 20)
                drum(x, y, h, 0.34, 0.49, 0.214, LIME, 20)
                drum(x, y, h + 0.34, 0.071, 0.227, 0.227, BRICK)
                drum(x, y, h + 0.412, 0.012, 0.17, 0.17, DARK)
                box(x - 0.1, y + 0.487, 0.2, 0.046, 0.14, 0.29, WOOD)
                for i in [-0.104, 0.104]:
                    pole(
                        (x + i, y + 0.73, 0.03),
                        (x + i, y + 0.49, h + 0.34),
                        0.018,
                        WOOD,
                    )
                for j in range(10):
                    t = j / 9
                    pole(
                        (x - 0.12, y + 0.73 - 0.24 * t, 0.03 + t * (h + 0.31)),
                        (x + 0.12, y + 0.73 - 0.24 * t, 0.03 + t * (h + 0.31)),
                        0.014,
                        WOOD,
                    )
    elif name == "market":
        for i, c in enumerate([RED, JADE, REED, BLUE]):
            x, y = 0.14 + i % 2 * 0.94, 0.13 + i // 2 * 0.94
            cloth(x, y, 0.72, 0.51, 0.62, c)
            box(x, y + 0.49, 0.72, 0.24, 0, 0.17, WOOD)
            for j in range(3):
                drum(x + 0.13 + j * 0.23, y + 0.6, 0.17, 0.095, 0.079, 0.1, REED, 8)
                drum(
                    x + 0.13 + j * 0.23,
                    y + 0.6,
                    0.265,
                    0.064,
                    0.091,
                    0.03,
                    [RED, "84aa33", GOLD][(i + j) % 3],
                    8,
                )
    elif name == "fountain":
        drum(0.5, 0.5, 0, 0.12, 0.45, 0.43, STONE)
        drum(0.5, 0.5, 0.12, 0.09, 0.39, 0.39, LIME)
        drum(0.5, 0.5, 0.21, 0.01, 0.32, 0.32, JADE)
        for x in [0.17, 0.83]:
            pole((x, 0.5, 0.21), (x, 0.5, 0.76), 0.035, WOOD)
        pole((0.1, 0.5, 0.75), (0.9, 0.5, 0.75), 0.035, WOOD)
        pole((0.5, 0.5, 0.75), (0.5, 0.5, 0.3), 0.012, WOOD)
        pot(0.51, 0.5, 0.24, 0.6)
    elif name == "watch-post":
        taper(0.45, 0.46, 0.67, 0.67, 0, 0.94, BRICK, 0.73)
        box(0.1, 0.11, 0.72, 0.72, 0.94, 0.09, WOOD)
        for i in range(3):
            pot(0.24 + i * 0.19, 0.27, 1.03, 0.82)
        cloth(0.12, 0.15, 0.67, 0.61, 1.45, RED)
        for x in [0.29, 0.52]:
            pole((x, 0.94, 0), (x, 0.82, 1.06), 0.017, WOOD)
        for j in range(8):
            pole(
                (0.27, 0.94 - j * 0.015, j * 0.131),
                (0.54, 0.94 - j * 0.015, j * 0.131),
                0.014,
                WOOD,
            )
    elif name == "storehouse":
        for x in [0.15, 1.53]:
            room(x, 0.14, 1.28, 1.44, 0.95, SAND, RED)
        for j in range(8):
            for i in range(3):
                pot(0.31 + j * 0.31, 1.85 + i * 0.33, 0, 1.42, CLAY if j % 2 else REED)
        cloth(0.18, 1.66, 1.19, 0.76, 0.79, REED)
    elif name == "theatre":
        room(0.45, 0.27, 3.08, 0.85, 0.78, STONE, RED)
        for j in range(4):
            for x in [0.36 + j * 0.185, 3.45 - j * 0.185]:
                box(x, 1.26, 0.185, 2.27 - j * 0.2, 0, 0.52 - j * 0.115, STONE)
                box(x, 1.26, 0.185, 2.27 - j * 0.2, 0.52 - j * 0.115, 0.04, LIME)
            box(
                0.36 + j * 0.185,
                3.36 - j * 0.18,
                3.27 - j * 0.37,
                0.18,
                0,
                0.52 - j * 0.115,
                STONE,
            )
            box(
                0.36 + j * 0.185,
                3.36 - j * 0.18,
                3.27 - j * 0.37,
                0.18,
                0.52 - j * 0.115,
                0.04,
                LIME,
            )
        box(1.18, 1.15, 1.64, 0.83, 0.51, 0.21, WOOD)
        for i in range(5):
            column(0.59 + 0.706 * i, 1.15, 1.24)
        cloth(0.41, 0.69, 3.16, 0.89, 1.38, RED)
        for x in [0.57, 3.44]:
            palm(x, 3.31, 1.14)
    elif name in ("gymnasium", "academy"):
        school = name == "academy"
        room(0.15, 0.13, 2.66, 0.77, 0.91, LIME, BLUE if school else RED)
        if school:
            room(0.15, 1, 0.62, 1.71, 0.86, STONE, BLUE)
        for x in [0.28, 2.67]:
            for i in range(4):
                column(x, 1.14 + i * 0.45, 0.81)
            box(x - 0.13, 0.96, 0.26, 1.79, 0.81, 0.13, LIME)
        if school:
            for y in [1.44, 1.93, 2.42]:
                box(0.99, y, 1.18, 0.165, 0.01, 0.14, WOOD)
                for x in [1.1, 1.47, 1.84]:
                    box(x, y, 0.19, 0.15, 0.15, 0.02, LIME)
            palm(2.36, 2.39, 1.31)
        else:
            drum(1.48, 1.9, 0.01, 0.055, 0.82, 0.82, RED, 32)
            drum(1.48, 1.9, 0.066, 0.01, 0.746, 0.746, "f1c47b", 32)
            for i in range(3):
                box(0.65, 1.12 + i * 0.13, 1.61, 0.11, 0.02, 0.26 - 0.07 * i, BRICK)
    elif name == "olive-press":
        room(0.12, 0.13, 1.69, 0.66, 0.71, BRICK)
        drum(0.65, 1.35, 0, 0.29, 0.424, 0.42, STONE)
        drum(0.65, 1.35, 0.29, 0.07, 0.35, 0.35, "806638")
        drum(0.65, 1.35, 0.36, 0.24, 0.2, 0.2, "b29874")
        pole((0.16, 1.35, 0.62), (1.74, 1.35, 0.62), 0.046, WOOD)
        for i in range(3):
            pot(1.47, 1 + i * 0.31, 0, 1.34)
    else:
        color = {"tax-office": BLUE, "infirmary": JADE, "architects-office": RED}[name]
        room(0.12, 0.12, 1.69, 0.87, 0.73, LIME, color)
        if name == "infirmary":
            cloth(0.23, 1.07, 0.84, 0.55, 0.62, JADE)
            palm(1.46, 1.43, 1.0)
            for i in range(4):
                drum(0.38 + i * 0.21, 1.77, 0, 0.13, 0.09, 0.055, "628932")
        elif name == "tax-office":
            for i in range(4):
                column(0.38 + i * 0.398, 1.23, 0.85)
            box(0.17, 1.1, 1.61, 0.28, 0.87, 0.16, STONE)
            box(0.17, 1.1, 1.61, 0.29, 0.92, 0.053, BLUE)
            for i in range(3):
                box(0.42, 1.38 + i * 0.14, 1.16, 0.14, 0, 0.27 - i * 0.085, LIME)
        else:
            for i in range(4):
                box(0.17, 1.09 + i * 0.18, 0.73, 0.17, 0, 0.16, STONE)
            for i in range(5):
                box(1.04 + i * 0.15, 1.12, 0.13, 0.7, 0.01, 0.104, WOOD)
            for x in [0.29, 1.64]:
                for y in [0.19, 0.97]:
                    pole((x, y, 0), (x, y, 1.29), 0.027, WOOD)
                pole((x, 0.19, 1.25), (x, 0.97, 1.25), 0.03, WOOD)
            pole((0.29, 0.97, 0.08), (1.64, 0.97, 1.26), 0.027, WOOD)
            pole((0.29, 0.97, 1.26), (1.64, 0.97, 0.08), 0.027, WOOD)


def monument(name, n):
    if name == "quarry":
        for j in range(5):
            for i in range(5):
                z = 0.08 + 0.17 * max(0, 4 - i - j) + RNG.random() * 0.061
                box(
                    0.12 + i * 0.55,
                    0.13 + j * 0.54,
                    0.52,
                    0.51,
                    0.01,
                    z,
                    RNG.choice([LIME, SAND, STONE]),
                )
        for x in [1.1, 2.6]:
            for y in [1.66, 2.46]:
                pole((x, y, 0.1), (x, 2.06, 1.14), 0.046, WOOD)
        pole((0.87, 2.06, 1.14), (2.8, 2.06, 1.14), 0.065, WOOD)
        for x in [1.6, 2.03]:
            pole((x, 2.06, 0.47), (x, 2.06, 1.16), 0.018, DARK)
        box(1.52, 1.86, 0.6, 0.4, 0.32, 0.25, LIME)
        cloth(0.23, 0.25, 1.1, 0.7, 1.23, REED)
    elif name == "pyramid":
        for step in range(6):
            w = 4.74 - step * 0.66
            for layer in range(4):
                z = 0.015 + step * 0.48 + layer * 0.12
                width = w - layer * 0.044
                taper(
                    2.5,
                    2.5,
                    width,
                    width,
                    z,
                    0.12,
                    [STONE, "f4cd93", "f6d5a3", LIME][layer],
                    1 - 0.045 / width,
                )
                for k in range(int(width / 0.4)):
                    a = 2.5 - width / 2 + 0.22 + k * 0.4 + 0.08 * (layer % 2)
                    for side in (-1, 1):
                        b = 2.5 + side * (width / 2 - 0.007)
                        box(a, b - 0.01, 0.014, 0.022, z, 0.093, BRICK)
                        box(b - 0.01, a, 0.022, 0.014, z, 0.093, BRICK)
        box(2.07, 4.43, 0.86, 0.49, 0, 0.62, LIME)
        box(2.28, 4.9, 0.44, 0.03, 0.01, 0.46, DARK)
        box(2.05, 4.42, 0.9, 0.53, 0.54, 0.058, BLUE)
        for x in [1.94, 3.06]:
            column(x, 4.77, 0.67)
    elif name == "obelisk":
        for i in range(4):
            taper(
                1,
                1,
                1.74 - 0.23 * i,
                1.74 - 0.23 * i,
                i * 0.092,
                0.092,
                STONE if i % 2 else LIME,
            )
        taper(1, 1, 0.83, 0.83, 0.368, 0.31, RED)
        taper(1, 1, 0.88, 0.88, 0.678, 0.066, GOLD)
        taper(1, 1, 0.56, 0.56, 0.744, 1.58, "df9270", 0.58)
        taper(1, 1, 0.325, 0.325, 2.324, 0.27, GOLD, 0.01)
        for j in range(10):
            z = 0.84 + j * 0.14
            for sign in [-1, 1]:
                u = 1 + sign * (0.28 - (z - 0.744) * 0.074)
                w = 0.07 if j % 2 else 0.15
                box(1 - w / 2, u - 0.008, w, 0.016, z, 0.075, DARK)
                box(u - 0.008, 1 - w / 2, 0.016, w, z, 0.075, DARK)
        for x in [0.48, 1.52]:
            for y in [0.48, 1.52]:
                pot(x, y, 0.34, 1.04, JADE)
    else:
        for i in range(5):
            taper(
                2,
                2,
                3.9 - i * 0.17,
                3.9 - i * 0.17,
                i * 0.079,
                0.08,
                LIME if i % 2 else STONE,
            )
        room(1.1, 0.7, 1.8, 1.41, 1.47, LIME, JADE)
        for x in [0.65, 1.32, 2.68, 3.35]:
            for y in [2.33, 3.07]:
                column(x, y, 1.61)
        for z, c in [(1.61, LIME), (1.71, BLUE), (1.77, GOLD), (1.82, JADE)]:
            box(0.43, 2.09, 3.14, 1.22, z, 0.1, c)
        for x in [0.67, 3.33]:
            palm(x, 0.71, 1.54)
            for y in [3.55, 2.72, 1.74]:
                drum(x, y, 0.39, 0.49, 0.115, 0.068, RED)
                drum(x, y, 0.88, 0.12, 0.09, 0.196, GOLD)
                drum(x, y, 1, 0.17, 0.113, 0.004, "ff7820")


def limb(a, b, r, c):
    # Two rings perpendicular to the long axis form a tapered limb.
    import numpy as np

    axis = np.subtract(b, a)
    axis /= np.linalg.norm(axis)
    u = np.cross(axis, [0.0, 1.0, 0.0])
    u /= np.linalg.norm(u)
    v = np.cross(axis, u)
    ring = [r * (u * cos(i * pi / 3) + v * sin(i * pi / 3)) for i in range(6)]
    for i in range(6):
        quad(
            c, a + ring[i - 1], a + ring[i], b + ring[i] * 0.81, b + ring[i - 1] * 0.81
        )


def walker(role, frame):
    # Facing +x, complete one stride every eight frames. Each planted foot
    # travels backwards at road speed during its four frames on the ground.
    phase = frame / 8
    z = 0.014 * (1 - cos(4 * pi * phase))
    skin = "a65730" if role in ("mason", "watchman", "trainer", "carter") else "bd6a40"
    sash = {
        "settler": REED,
        "carter": RED,
        "porter": WOOD,
        "seller": JADE,
        "water-carrier": BLUE,
        "tax-collector": GOLD,
        "actor": RED,
        "watchman": RED,
        "inspector": BLUE,
        "physician": JADE,
        "trainer": DARK,
        "teacher": SAND,
        "athlete": GOLD,
        "mason": SAND,
    }[role]
    for side in [-1, 1]:
        u = (phase + (0.5 if side == 1 else 0)) % 1
        swing = max(0, -sin(2 * pi * u))
        dx = 0.15 - 0.6 * u if u <= 0.5 else -0.15 * cos((u - 0.5) * 2 * pi)
        y = 0.5 + 0.049 * side
        ankle = (0.5 + dx, y, 0.036 + 0.09 * swing)
        knee = (0.52 + dx * 0.48 + 0.069 * swing, y, 0.191 + z + 0.039 * swing)
        limb((0.5, y, 0.354 + z), knee, 0.044, skin)
        limb(knee, ankle, 0.035, skin)
        box(0.469 + dx, y - 0.032, 0.115, 0.064, 0.008 + 0.09 * swing, 0.034, WOOD)
        hand = (0.5 - dx * 0.77, 0.5 + side * 0.128, 0.306 + z + 0.028 * abs(dx))
        if role in ("water-carrier", "seller", "porter"):
            hand = (0.5, 0.5 + side * 0.138, 0.754 + z)
        if role in ("teacher", "tax-collector", "actor", "mason", "carter"):
            hand = (0.685, 0.5 + side * 0.074, 0.456 + z)
        if role == "athlete":
            hand = (0.57 + dx, 0.5 + side * 0.222, 0.67 + z + side * dx * 0.4)
        elbow = (
            0.46 - dx * 0.38,
            0.5 + side * 0.157,
            (hand[2] + 0.512 + z) / 2 - 0.032,
        )
        limb((0.5, 0.5 + side * 0.086, 0.531 + z), elbow, 0.035, skin)
        limb(elbow, hand, 0.03, skin)
    drum(0.5, 0.5, 0.239 + z, 0.143, 0.117, 0.074, "fff4dd")
    drum(
        0.5,
        0.5,
        0.375 + z,
        0.173,
        0.073,
        0.108,
        skin if role in ("mason", "trainer", "carter") else LIME,
    )
    drum(0.5, 0.5, 0.36 + z, 0.043, 0.094, 0.093, sash)
    drum(0.5, 0.5, 0.53 + z, 0.041, 0.113, 0.062, sash)
    drum(0.5, 0.5, 0.567 + z, 0.042, 0.041, 0.045, skin)
    drum(0.51, 0.5, 0.591 + z, 0.115, 0.061, 0.084, skin)
    box(0.569, 0.48, 0.035, 0.04, 0.636 + z, 0.035, skin)
    drum(0.477, 0.5, 0.601 + z, 0.101, 0.078, 0.077, DARK)
    drum(0.5, 0.5, 0.686 + z, 0.058, 0.094, 0.062, DARK)
    drum(0.5, 0.5, 0.694 + z, 0.025, 0.095, 0.094, sash)
    if role in ("water-carrier", "porter", "seller"):
        drum(0.5, 0.5, 0.749 + z, 0.045, 0.092, 0.133, REED)
        if role == "water-carrier":
            pot(0.5, 0.5, 0.792 + z, 1.06, CLAY)
        else:
            drum(0.5, 0.5, 0.79 + z, 0.084, 0.14, 0.18, REED)
            for i in range(5):
                drum(
                    0.5 + 0.088 * cos(i * 1.257),
                    0.5 + 0.088 * sin(i * 1.257),
                    0.866 + z,
                    0.052,
                    0.056,
                    0.029,
                    GOLD if role == "porter" else RED,
                )
    elif role == "mason":
        box(0.61, 0.372, 0.254, 0.256, 0.463 + z, 0.161, STONE)
    elif role == "carter":
        box(0.635, 0.302, 0.372, 0.396, 0.179, 0.08, WOOD)
        for y in [0.348, 0.491, 0.628]:
            pot(0.81, y, 0.25, 0.72)
        for y in [0.301, 0.695]:
            for i in range(12):
                a, b = i * pi / 6, (i + 1) * pi / 6
                limb(
                    (0.83, y, 0.151),
                    (0.83 + 0.135 * cos(a), y, 0.151 + 0.135 * sin(a)),
                    0.012,
                    REED,
                )
                limb(
                    (0.83 + 0.135 * cos(a), y, 0.151 + 0.135 * sin(a)),
                    (0.83 + 0.135 * cos(b), y, 0.151 + 0.135 * sin(b)),
                    0.02,
                    DARK,
                )
            pole((0.63, y, 0.44), (0.735, y, 0.199), 0.019, WOOD)
    elif role in ("tax-collector", "teacher"):
        box(0.642, 0.39, 0.061, 0.22, 0.431 + z, 0.124, LIME)
    elif role == "actor":
        for y in [0.41, 0.59]:
            pole((0.647, y, 0.436 + z), (0.7, y, 0.747 + z), 0.021, GOLD)
        box(0.68, 0.4, 0.042, 0.2, 0.71 + z, 0.031, WOOD)
        for y in [0.45, 0.5, 0.55]:
            pole((0.65, y, 0.451 + z), (0.7, y, 0.723 + z), 0.007, REED)
    elif role == "physician":
        drum(0.5, 0.5, 0.69 + z, 0.08, 0.101, 0.086, LIME)
        box(0.394, 0.59, 0.173, 0.096, 0.303 + z, 0.124, JADE)
    elif role in ("watchman", "inspector", "settler"):
        drum(
            0.431,
            0.5,
            0.422 + z,
            0.17,
            0.119,
            0.119,
            WOOD if role == "inspector" else sash,
        )
        if role == "watchman":
            drum(0.5, 0.5, 0.704 + z, 0.088, 0.105, 0.05, RED)
        if role == "inspector":
            pole((0.38, 0.562, 0.19 + z), (0.38, 0.562, 0.87 + z), 0.014, GOLD)
    elif role == "athlete":
        drum(0.5, 0.5, 0.733 + z, 0.137, 0.057, 0.022, JADE)


def bake(prefix="nile", model=None, figure=walker):
    buildings = json.loads(Path("adventures/nile.json").read_text())["buildings"]
    renderer = Renderer()
    sprites = {}
    for b in buildings:
        for look in [b["look"]] + [
            level["look"] for level in b.get("home", {}).get("levels", [])
        ]:
            sprites[look["sprite"].replace("nile-", prefix + "-")] = b["size"]
    for style in (["garden", "shrine"] if prefix == "nile" else []):
        sprites["nile-house-8-" + style] = 2
    atlas = Image.new("RGBA", (4096, 4096))
    x = y = row = 0
    items = []
    for sprite, n in sorted(sprites.items(), key=lambda pair: -pair[1]):
        name = sprite[len(prefix) + 1:]
        RNG.seed(name)
        mesh.clear()
        courtyard(n)
        if model:
            model(name, n)
        elif name.startswith("house-"):
            home(int(name[6]), name[8:])
        elif name in ("quarry", "pyramid", "obelisk", "shrine"):
            monument(name, n)
        elif name == "stadium":
            temple(n)
        elif name in ("basin", "wheat-farm", "sheep-pasture", "olive-grove"):
            field(name)
        else:
            civic(name, n)
        rects = []
        for icon in renderer.draw(mesh, n, headroom=240 if model else 124):
            # Leave the near corner fixed while trimming unused sky.
            icon = icon.crop(
                (0, max(0, icon.getbbox()[1] - 3), icon.width, icon.height)
            )
            w, h = icon.size
            if x + w > 4096:
                x, y, row = 0, y + row + 4, 0
            atlas.paste(icon, (x, y))
            rects.append({"x": x, "y": y, "w": w, "h": h})
            row = max(row, h)
            x += w + 4
        items.append({"name": sprite, "tiles": n, "turns": rects})
    walkers = []
    roles = json.loads(Path("adventures/nile.json").read_text())["walkers"]
    for role in roles:
        headings = [[] for _ in range(4)]
        for frame in range(8):
            mesh.clear()
            figure(role["id"], frame)
            for side, icon in enumerate(renderer.draw(mesh, 1, headroom=240 if model else 124)):
                # The renderer anchors a one-tile diamond at (48, height-24).
                rect = (6, icon.height - 94, 90, icon.height - 4)
                l, t, r, b = icon.getbbox()
                assert (
                    l >= rect[0] and r <= rect[2] and t >= rect[1] and b <= rect[3]
                ), (role["id"], side, frame, icon.getbbox())
                icon = icon.crop(rect)
                w, h = icon.size
                if x + w > 4096:
                    x, y, row = 0, y + row + 4, 0
                atlas.paste(icon, (x, y))
                headings[side].append({"x": x, "y": y, "w": w, "h": h})
                row = max(row, h)
                x += w + 4
        walkers.append(
            {
                "name": role["sprite"].replace("nile-", prefix + "-"),
                "stride": 0.6,
                "feet": [42, 20],
                "headings": headings,
            }
        )
    assert y + row <= 4096
    atlas = atlas.crop((0, 0, 4096, y + row))
    # Six bits per pigment channel retain the painted gradients while
    # reducing download size. Keep full alpha for the antialiased edges.
    pigments = [round(round(v * 63 / 255) * 255 / 63) for v in range(256)]
    atlas = atlas.point(pigments * 3 + list(range(256)))
    atlas.save(f"pictures/{prefix}.png", compress_level=9)
    Path(f"pictures/{prefix}.json").write_text(
        json.dumps(
            {
                "px_per_tile": PX,
                "size": atlas.size,
                "buildings": items,
                "walkers": walkers,
            },
            indent=2,
        )
        + "\n"
    )


if __name__ == "__main__":
    bake()
