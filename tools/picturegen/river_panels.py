"""Original chapter woodcuts. Render from the repository root with ImageMagick."""

import random
import subprocess
from math import sin


def landscape(i, name):
    rng = random.Random(i)
    variant = i
    i = [0, 1, 2, 0, 2, 2][variant]
    ink = ["#153c42", "#312b41", "#322638"][i]
    sea = ["#479390", "#506581", "#377987"][i]
    mist = ["#95b8a6", "#c7795b", "#df9352"][i]
    paper = ["#ffdf9c", "#ffb466", "#ffcf72"][i]
    s = ['<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="576">']

    def shape(points, c):
        s.append(
            '<polygon points="'
            + " ".join(f"{x:.1f},{y:.1f}" for x, y in points)
            + f'" fill="{c}"/>'
        )

    def rect(x, y, w, h, c):
        shape([(x, y), (x + w, y), (x + w, y + h), (x, y + h)], c)

    rect(0, 0, 1024, 576, paper)
    sun = [740, 245, 690][i]
    s.append(f'<circle cx="{sun}" cy="147" r="98" fill="#fff5cf"/>')
    for _ in range(38):
        rect(
            rng.randrange(1024),
            rng.randrange(20, 220),
            rng.randrange(15, 150),
            rng.uniform(1, 4),
            "#fff0bc",
        )
    for j, col in enumerate([mist, sea, ink]):
        ridge = []
        for x in range(-10, 1050, 7):
            h = abs(sin(x / 143 + j * 1.7) * sin(x / 94 + j)) ** 0.6
            ridge.append((x, 280 + j * 43 - h * [175, 242, 48][i] + rng.uniform(-5, 5)))
        shape(ridge + [(1040, 420), (0, 420)], col)
    rect(0, 374, 1024, 210, sea)
    for k in range(300):
        x = rng.randrange(1024)
        y = rng.randrange(376, 576)
        rect(
            x,
            y,
            rng.randrange(3, 68),
            rng.uniform(0.7, 3),
            paper if abs(x - sun) < rng.randrange(120) else mist,
        )

    def hall(x, y, w, n):
        for k in range(n):
            r = w * (1 - k * 0.12)
            rect(x - r * 0.36, y - 46, r * 0.72, 47, ink)
            for a in range(-3, 4):
                rect(x + a * r * 0.09, y - 30, r * 0.05, 24, "#d75b39")
            shape(
                [
                    (x - r * 0.53, y - 47),
                    (x - r * 0.3, y - 51),
                    (x - r * 0.13, y - 81),
                    (x + r * 0.13, y - 81),
                    (x + r * 0.3, y - 51),
                    (x + r * 0.53, y - 47),
                    (x + r * 0.4, y - 34),
                    (x - r * 0.4, y - 34),
                ],
                ink,
            )
            rect(x - r * 0.39, y - 36, r * 0.78, 3, paper)
            y -= 61
        rect(x - 2, y - 48, 4, 49, ink)

    if variant == 3:
        for x in [135, 855]:
            hall(x, 374, 168, 3)
        for x in range(200, 830, 22):
            y = 249 + 68 * sin((x - 200) * 3.14 / 630)
            rect(x, y, 22, 3, ink)
            rect(x + 4, y + 3, 13, 20, "#e34822")
            rect(x + 9, y + 6, 3, 15, paper)
    elif variant == 4:
        for x in range(30, 970, 53):
            y = 300 + rng.randrange(60)
            rect(x, y, 56, 375 - y, ink)
            rect(x + 7, y + 5, 38, 6, paper)
            rect(x + 17, y + 22, 10, 52, "#bf682e")
        for x in [80, 132, 824, 935]:
            rect(x, 164, 10, 210, ink)
            for dx in range(-100, 111, 20):
                shape(
                    [(x, 166), (x + dx, 220), (x + dx * 0.68, 155), (x + 10, 146)], ink
                )
    elif variant == 5:
        for x in range(92, 937, 108):
            rect(x, 249, 52, 126, ink)
            rect(x - 9, 240, 70, 25, ink)
            rect(x + 6, 275, 10, 90, mist)
        rect(45, 204, 930, 42, ink)
        for x in range(48, 957, 24):
            rect(x, 185, 13, 21, ink)
        rect(436, 96, 154, 111, ink)
        rect(456, 129, 114, 62, paper)
    elif i == 2:
        for j in range(4):
            w = 530 - 108 * j
            rect(363 - w / 2, 320 - 54 * j, w, 57, ink)
            rect(363 - w / 2, 320 - 54 * j, w, 6, paper)
            for x in range(int(370 - w / 2), int(350 + w / 2), 18):
                rect(x, 331 - 54 * j, 11, 39, "#ad5932")
        shape([(300, 375), (354, 163), (377, 163), (442, 375)], ink)
        for k in range(20):
            rect(352 - k * 2.4, 172 + k * 10, 26 + k * 5, 3, mist)
    else:
        x = 325 if not i else 715
        hall(x, 374, 185, 4)
        for off in [-176, 173]:
            hall(x + off, 377, 140, 1)
    for x, y in [(603, 457), (819, 413), (180, 495)]:
        shape([(x - 54, y - 13), (x + 57, y - 13), (x + 36, y), (x - 28, y)], ink)
        rect(x, y - 81, 3, 80, ink)
        shape([(x + 5, y - 79), (x + 39, y - 24), (x + 5, y - 19)], paper)
    for x in range(0, 1024, 6):
        h = int(120 * (abs(x - 550) / 550) ** 3)
        rect(x, 575 - h, 7, h + 2, ink)
        shape(
            [(x, 576 - h), (x - 6, 576 - h - rng.randrange(35)), (x + 5, 576 - h)], ink
        )
    s.append("</svg>")
    subprocess.run(
        ["convert", "svg:-", "-strip", "PNG24:pictures/story/" + name + ".png"],
        input="".join(s).encode(),
        check=True,
    )


if __name__ == "__main__":
    for index, campaign in enumerate(
        ["canal", "pass", "reed", "fair", "furrow", "weights"]
    ):
        landscape(index, campaign)
