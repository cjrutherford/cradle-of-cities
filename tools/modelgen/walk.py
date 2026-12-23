"""Makes a still figure walk: colours it from pictures of its front and back, puts
bones in it and writes a file with a walk that the baker can use.

Usage: walk.py FIGURES.json NAME MODEL.glb FRONT.png BACK.png OUT.glb

The model is upright, faces +z and was made from the front picture. FIGURES.json has
an entry for each name; what it leaves out comes from HOW. Heights and widths are
parts of the figure's height, angles are in degrees.

An animal ("beast": true) is made from a picture of its side, with its head to the
right. BACK.png is then the same picture mirrored, and the file faces +z like the rest.
"""

import heapq
import json
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

HOW = {
    "hip": 0.47, "knee": 0.27, "leg": 0.055,     # where the legs turn, and how far apart
    "shoulder": 0.74, "arm": 0.12, "hand": 0.34,  # arms begin this far out, and end this low
    "splay": 0.12,                               # how much they hang outwards
    "stride": 27, "bend": 38,                    # of the legs and the knees
    "left": 24, "right": 24,                     # how far each arm swings; 0 if it holds something
    "elbow": 12,
    # Whatever is further out than this on the left or right, such as a staff, goes with the body.
    "still left": 9, "still right": 9,
    # The pictures have shadows of their own, and the baker adds more. This makes up for it.
    "light": 1.4,
    "lean": 2, "bob": 0.012,
    # Boxes of the pictures not to take colours from, as left, top, right, bottom in parts
    # of the figure. For where a picture shows something else in front than the model has.
    "skip front": [], "skip back": [],
    # An animal on four legs, with its fore legs before `middle` and its hind legs behind.
    # What hangs further back than `tail` is no leg.
    "beast": False, "fore": 0.4, "hind": -0.4, "middle": 0, "tail": -9,
}
KEYS = 25
CLAMP_TO_EDGE, FLOAT, BYTE, SHORT, INT = 33071, 5126, 5121, 5123, 5125


def read_glb(path):
    """Points and triangles of all meshes, which generated models keep in one."""
    data = Path(path).read_bytes()
    size = struct.unpack("<I", data[12:16])[0]
    head, body = json.loads(data[20:20 + size]), data[28 + size:]

    def values(i):
        a = head["accessors"][i]
        view = head["bufferViews"][a["bufferView"]]
        kind = {FLOAT: "<f4", BYTE: "u1", SHORT: "<u2", INT: "<u4"}[a["componentType"]]
        width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
        start = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        return np.frombuffer(body, kind, a["count"] * width, start).reshape(-1, width)

    part = head["meshes"][0]["primitives"][0]
    return values(part["attributes"]["POSITION"]).astype(float), values(part["indices"]).reshape(-1, 3).astype(int)


def cut_out(path):
    """The figure without the white page, filling the image, and its mask."""
    image = Image.open(path).convert("RGB")
    white = np.asarray(image).min(axis=2) > 236
    mask = Image.fromarray((white * 255).astype("uint8"))
    ImageDraw.Draw(mask).rectangle((0, 0, mask.width - 1, mask.height - 1), outline=255)
    ImageDraw.floodfill(mask, (0, 0), 128)
    figure = mask.point(lambda v: 0 if v == 128 else 255).filter(ImageFilter.MedianFilter(5))
    box = figure.getbbox()
    image, figure, white = image.crop(box), figure.crop(box), Image.fromarray((white * 255).astype("uint8")).crop(box)
    # White that the figure encloses is clothing near the middle, but page beside the arms.
    left = Image.fromarray(((np.asarray(white) > 0) & (np.asarray(figure) > 0)).astype("uint8") * 255)
    gaps = np.zeros((figure.height, figure.width), bool)
    while (spots := np.argwhere(np.asarray(left) == 255)).size:
        ImageDraw.floodfill(left, (int(spots[0][1]), int(spots[0][0])), 1)
        spot = np.asarray(left) == 1
        if spot.sum() > 150 and abs(np.nonzero(spot)[1].mean() / figure.width - 0.5) > 0.24:
            gaps |= spot
        left.paste(0, mask=Image.fromarray(spot.astype("uint8") * 255))
    figure.paste(0, mask=Image.fromarray(gaps.astype("uint8") * 255))
    return image, figure


def spread(image, mask):
    """Carries the colours inside the outline outwards, so that no white is picked up."""
    inside = np.asarray(mask.filter(ImageFilter.MinFilter(9))) > 0
    colours = np.asarray(image).astype(float) * inside[..., None]
    known = inside.astype(float)
    result, done = colours.copy(), inside.copy()
    for radius in (4, 8, 16, 32, 64, 128):
        blur = ImageFilter.GaussianBlur(radius)
        weight = np.asarray(Image.fromarray((known * 255).astype("uint8")).filter(blur)).astype(float)
        near = np.stack([np.asarray(Image.fromarray(colours[..., c].astype("uint8")).filter(blur))
                         for c in range(3)], -1).astype(float)
        fill = ~done & (weight > 8)
        result[fill] = np.clip(near[fill] * 255 / weight[fill][:, None], 0, 255)
        done |= fill
    return result


def rows(solid):
    """The left and right edge of the figure at each height."""
    seen = solid.any(axis=1)
    left = np.where(seen, solid.argmax(axis=1), solid.shape[1] / 2)
    right = np.where(seen, solid.shape[1] - solid[:, ::-1].argmax(axis=1), solid.shape[1] / 2)
    return left, right


def outline(points, faces, across, size=512):
    """The model's shape as it is seen along z."""
    shape = Image.new("1", (round(size * across) + 1, size))
    draw = ImageDraw.Draw(shape)
    flat = np.stack([points[:, 0] * (shape.width - 1), (1 - points[:, 1]) * (size - 1)], -1)
    for a, b, c in flat[faces]:
        draw.polygon([tuple(a), tuple(b), tuple(c)], fill=1)
    return np.asarray(shape)


def in_view(points, faces, side, size=384):
    """Which points nothing covers when the model is seen from the front (side 1) or
    the back (-1). What is close behind an edge does not count as seen, because the
    picture's edges are never quite where the model's are."""
    n = 10
    parts = np.array([(i, j, n - i - j) for i in range(n + 1) for j in range(n + 1 - i)]) / n
    low = points.min(axis=0)
    tall = np.ptp(points[:, 1])
    place = lambda p: ((p[..., :2] - low[:2]) / tall * (size - 1)).round().astype(int)
    filled = np.einsum("kc,fcd->fkd", parts, points[faces]).reshape(-1, 3)
    at, own = place(filled), place(points)
    near = np.full((size, at[:, 0].max() + 1), -1e9)
    np.maximum.at(near, (at[:, 1], at[:, 0]), filled[:, 2] * side)
    image = Image.fromarray(near.astype("f4"))
    near = np.asarray(image.filter(ImageFilter.MaxFilter(7)))
    return points[:, 2] * side > near[own[:, 1], own[:, 0]] - 0.04 * tall


def fill_hidden(points, faces, colour, known):
    """Gives each point that no picture shows the colour of the nearest one that is
    shown, going along the surface."""
    edges = np.unique(np.sort(np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), axis=1), axis=0)
    length = np.linalg.norm(points[edges[:, 0]] - points[edges[:, 1]], axis=1)
    beside = [[] for _ in points]
    for (a, b), far in zip(edges.tolist(), length.tolist()):
        beside[a].append((b, far))
        beside[b].append((a, far))
    best = np.where(known, 0.0, np.inf)
    source = np.arange(len(points))
    queue = [(0.0, i) for i in np.flatnonzero(known).tolist()]
    while queue:
        far, i = heapq.heappop(queue)
        if far > best[i]:
            continue
        for j, more in beside[i]:
            if far + more < best[j]:
                best[j], source[j] = far + more, source[i]
                heapq.heappush(queue, (far + more, j))
    result = colour[source]
    # Without this the filled parts are streaky.
    a, b = np.concatenate([edges, edges[:, ::-1]]).T
    count = np.maximum(np.bincount(a, minlength=len(points)), 1)
    for _ in range(6):
        mean = np.stack([np.bincount(a, result[b, c], len(points)) / count for c in range(3)], -1)
        result = np.where(known[:, None], result, (result + mean) / 2)
    return result


def colours(points, normals, faces, front, back, how):
    """From the picture that each point faces, if it can be seen there. Rows are matched
    edge to edge, because the back picture never has quite the same outline."""
    low, high = points.min(axis=0), points.max(axis=0)
    share = (points - low) / (high - low)
    across = (high[0] - low[0]) / (high[1] - low[1])
    own = rows(outline(share, faces, across))
    seen, usable = [], []
    for path, mirrored in ((front, False), (back, True)):
        image, mask = cut_out(path)
        paint = spread(image, mask)
        solid = np.asarray(mask) > 0
        if mirrored:
            paint, solid = paint[:, ::-1], solid[:, ::-1]
        h, w = solid.shape
        y = np.clip((1 - share[:, 1]) * (h - 1), 0, h - 1)
        row = np.clip((1 - share[:, 1]) * (len(own[0]) - 1), 0, len(own[0]) - 1).astype(int)
        there = rows(solid)
        # Smooth the edges a little, or single rows are pulled about.
        smooth = np.ones(9) / 9
        a, b = (np.convolve(np.pad(e, 4, "edge"), smooth, "valid") for e in there)
        c, d = (np.convolve(np.pad(e, 4, "edge"), smooth, "valid") for e in own)
        x = share[:, 0] * (outline_width(own, across) - 1)
        part = np.clip((x - c[row]) / np.maximum(d[row] - c[row], 1), 0.02, 0.98)
        iy = y.astype(int)
        ix = np.clip(a[iy] + part * (b[iy] - a[iy]), 0, w - 1).astype(int)
        seen.append(paint[iy, ix])
        # Where the widths differ much, the model has something there that the picture
        # does not, and colours would be stretched over it.
        use = np.abs((d - c)[row] / len(own[0]) - (b - a)[iy] / h) < 0.12
        for left, top, right, bottom in how["skip back" if mirrored else "skip front"]:
            u, v = ix / w, iy / h
            u = 1 - u if mirrored else u
            use &= ~((left < u) & (u < right) & (top < v) & (v < bottom))
        usable.append(use)
    # Seams belong on the sides.
    toward = np.clip(normals[:, 2] / 0.3 * 0.5 + 0.5, 0, 1)
    toward = np.stack([toward * in_view(points, faces, 1), (1 - toward) * in_view(points, faces, -1)])
    toward *= usable
    shown = toward.sum(axis=0)
    mixed = sum(s * t[:, None] for s, t in zip(seen, toward)) / np.maximum(shown, 1e-9)[:, None]
    mixed = fill_hidden(points, faces, mixed, shown > 0.2)
    mixed = np.clip(mixed / 255, 0, 1)
    light = np.where(mixed <= 0.04045, mixed / 12.92, ((mixed + 0.055) / 1.055) ** 2.4)
    return np.minimum(light * how["light"], 1)


def outline_width(own, across):
    return round(len(own[0]) * across) + 1


def step(low, high, value):
    t = np.clip((value - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


BONES = ["body", "left leg", "left shin", "right leg", "right shin",
         "left arm", "left hand", "right arm", "right hand"]
PARENT = [None, 0, 1, 0, 3, 0, 5, 0, 7]


def arm_lines(points, faces, how):
    """Where each arm begins, as the distance from the middle at the ground and how
    much that changes with height. Looks for the gap between arm and body."""
    lines = {}
    parts = np.array([(i, j, 8 - i - j) for i in range(9) for j in range(9 - i)]) / 8
    filled = np.einsum("kc,fcd->fkd", parts, points[faces]).reshape(-1, 3)
    for side in (1, -1):
        slope = how["splay"]
        guess = lambda y: how["arm"] + (how["shoulder"] - y) * slope
        found = []
        for y in np.arange(how["hand"], how["shoulder"] - 0.1, 0.01):
            x = np.sort(filled[np.abs(filled[:, 1] - y) < 0.005, 0] * side)
            x = x[np.abs(x - guess(y)) < 0.07]
            if len(x) > 1 and np.diff(x).max() > 0.006:
                i = np.diff(x).argmax()
                found.append((y, (x[i] + x[i + 1]) / 2))
        if len(found) >= 4:
            y, x = np.array(found).T
            slope = float(np.clip(-np.polyfit(y, x, 1)[0], 0, 0.3))
            lines[side] = (float(np.median(x + slope * y)), slope)
        else:
            lines[side] = (guess(0), slope)
    return lines


def let_go(points, faces, weights, how):
    """Without the triangles that hold a swinging hand to the clothes beside it."""
    arms = weights[:, 5:].sum(axis=1)[faces]
    held = (np.ptp(arms, axis=1) > 0.5) & (points[faces][:, :, 1].max(axis=1) < how["shoulder"] - 0.1)
    x, y = points[:, 0], points[:, 1]
    still = (x > how["still left"]) | (-x > how["still right"])
    # Where something that keeps still touches a leg.
    held |= (np.ptp(still[faces].astype(int), axis=1) > 0) & (y[faces].max(axis=1) < how["hand"])
    return faces[~held]


def bones(p, how, lines):
    """Where each bone turns, and how much of each point it moves. The figure is one
    unit tall and stands at the origin; its left is towards +x."""
    x, y = p[:, 0], p[:, 1]
    hip, knee, leg = how["hip"], how["knee"], how["leg"]
    shoulder, arm, hand = how["shoulder"], how["arm"], how["hand"]
    elbow = (shoulder + hand) / 2
    at = np.array([[0, hip, 0], [leg, hip, 0], [leg, knee, 0], [-leg, hip, 0], [-leg, knee, 0],
                   [arm, shoulder, 0], [arm + 0.05, elbow, 0], [-arm, shoulder, 0], [-arm - 0.05, elbow, 0]])
    w = np.zeros((len(p), 9))
    # The side matters more the lower it is, so a hem sways between the legs.
    legs = 1 - step(hip - 0.12, hip + 0.02, y)
    width = 0.02 + 0.05 * step(knee, hip, y)
    left = step(-width, width, x)
    shin = 1 - step(knee - 0.03, knee + 0.03, y)
    for side, share in ((1, left), (3, 1 - left)):
        w[:, side] = legs * share * (1 - shin)
        w[:, side + 1] = legs * share * shin
    for bone, side, swing in ((5, 1, how["left"]), (7, -1, how["right"])):
        if not swing:
            continue
        base, slope = lines[side]
        start = base - slope * y
        # Sharp from the sleeve down, where `let_go` cuts, and soft at the shoulder.
        soft = 0.0001 + 0.012 * step(shoulder - 0.14, shoulder - 0.06, y)
        out = step(start - soft, start + soft, side * x)
        out *= (y > hand - 0.04) * (1 - step(shoulder, shoulder + 0.05, y))
        fore = 1 - step(elbow - 0.03, elbow + 0.03, y)
        w *= (1 - out)[:, None]
        w[:, bone] = out * (1 - fore)
        w[:, bone + 1] = out * fore
    w[(x > how["still left"]) | (-x > how["still right"])] = 0
    w[:, 0] = np.maximum(1 - w[:, 1:].sum(axis=1), 0)
    return at, w / w.sum(axis=1, keepdims=True)


def beast_bones(p, how):
    """The same for an animal. Its hind legs take the places of the arms."""
    x, y, z = p.T
    hip, knee, leg = how["hip"], how["knee"], how["leg"]
    at = [[0, hip, 0]]
    w = np.zeros((len(p), 9))
    legs = (1 - step(hip - 0.08, hip + 0.08, y)) * step(how["tail"] - 0.02, how["tail"] + 0.02, z)
    left = step(-0.03, 0.03, x)
    fore = step(how["middle"] - 0.05, how["middle"] + 0.05, z)
    shin = 1 - step(knee - 0.04, knee + 0.04, y)
    for bone, side, end, place in ((1, left, fore, how["fore"]), (3, 1 - left, fore, how["fore"]),
                                   (5, left, 1 - fore, how["hind"]), (7, 1 - left, 1 - fore, how["hind"])):
        across = leg if bone in (1, 5) else -leg
        at += [[across, hip, place], [across, knee, place]]
        w[:, bone] = legs * side * end * (1 - shin)
        w[:, bone + 1] = legs * side * end * shin
    w[:, 0] = 1 - w[:, 1:].sum(axis=1)
    return np.array(at), w


def turn(degrees):
    """About x. A positive angle moves what hangs down backwards."""
    half = np.radians(degrees) / 2
    zero = np.zeros_like(half)
    return np.stack([np.sin(half), zero, zero, np.cos(half)], -1)


def walk(how):
    """Turns of each bone over one round, and how high the body is."""
    t = np.linspace(0, 1, KEYS)
    wave = lambda shift: np.sin(2 * np.pi * (t + shift))
    turns = {0: turn(np.full(KEYS, float(how["lean"])))}
    # An animal puts its feet down one after another: hind left, fore left, and the same right.
    beast = how["beast"]
    for leg, shift in ((1, 0), (3, 0.5), (5, 0.25), (7, 0.75)) if beast else ((1, 0), (3, 0.5)):
        turns[leg] = turn(how["stride"] * wave(shift) - 4)
        # A knee bends while its leg comes forward, and is straight on the ground.
        turns[leg + 1] = turn(6 + how["bend"] * np.maximum(wave(shift - 0.25), 0) ** 1.5)
    for arm, shift, swing in () if beast else ((5, 0.5, how["left"]), (7, 0, how["right"])):
        turns[arm] = turn(swing * wave(shift))
        turns[arm + 1] = turn(-how["elbow"] * (1 + 0.5 * -wave(shift)) * (swing > 0))
    return t, turns, how["bob"] * np.cos(4 * np.pi * t)


class Glb:
    def __init__(self):
        self.data, self.views, self.accessors = b"", [], []

    def add(self, values, kind, component, code, edges=False):
        values = np.asarray(values)
        raw = values.astype(code).tobytes()
        self.views.append({"buffer": 0, "byteOffset": len(self.data), "byteLength": len(raw)})
        entry = {"bufferView": len(self.views) - 1, "componentType": component,
                 "count": len(values), "type": kind}
        if edges:
            flat = values.reshape(len(values), -1).astype("f4")
            entry |= {"min": flat.min(axis=0).tolist(), "max": flat.max(axis=0).tolist()}
        self.accessors.append(entry)
        self.data += raw + b"\0" * (-len(raw) % 4)
        return len(self.accessors) - 1

    def floats(self, values, kind, edges=False):
        return self.add(values, kind, FLOAT, "<f4", edges)

    def write(self, path, root):
        root |= {"asset": {"version": "2.0"}, "scene": 0, "bufferViews": self.views,
                 "accessors": self.accessors, "buffers": [{"byteLength": len(self.data)}]}
        head = json.dumps(root).encode()
        head += b" " * (-len(head) % 4)
        size = 28 + len(head) + len(self.data)
        Path(path).write_bytes(
            b"glTF" + struct.pack("<II", 2, size) + struct.pack("<I", len(head)) + b"JSON" + head
            + struct.pack("<I", len(self.data)) + b"BIN\0" + self.data)


def main(figures, name, model, front, back, out):
    how = HOW | json.loads(Path(figures).read_text())[name]
    points, faces = read_glb(model)
    corners = points[faces]
    flat = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    normals = np.zeros_like(points)
    for i in range(3):
        np.add.at(normals, faces[:, i], flat)
    normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-9)
    colour = colours(points, normals, faces, front, back, how)

    # One unit tall, standing at the origin. The feet are what has to be in the middle.
    points = points - [0, points[:, 1].min(), 0]
    points /= points[:, 1].max()
    if how["beast"]:
        points, normals = (v[:, [2, 1, 0]] * [-1, 1, 1] for v in (points, normals))
    feet = points[points[:, 1] < 0.08]
    middle = (feet.min(axis=0) + feet.max(axis=0)) / 2
    points -= [middle[0], 0, middle[2]]
    if how["beast"]:
        at, weights = beast_bones(points, how)
    else:
        at, weights = bones(points, how, arm_lines(points, faces, how))
        faces = let_go(points, faces, weights, how)

    file = Glb()
    order = np.argsort(-weights, axis=1)[:, :4]
    pull = np.take_along_axis(weights, order, axis=1)
    pull /= pull.sum(axis=1, keepdims=True)
    binds = np.tile(np.eye(4), (9, 1, 1))
    binds[:, 3, :3] = -at
    part = {"indices": file.add(faces.reshape(-1), "SCALAR", INT, "<u4"), "attributes": {
        "POSITION": file.floats(points, "VEC3", True), "NORMAL": file.floats(normals, "VEC3"),
        "COLOR_0": file.floats(colour, "VEC3"),
        "JOINTS_0": file.add(order, "VEC4", BYTE, "u1"), "WEIGHTS_0": file.floats(pull, "VEC4")}}
    skin = {"joints": list(range(1, 10)), "inverseBindMatrices": file.floats(binds, "MAT4")}

    nodes = [{"mesh": 0, "skin": 0}]
    for i, parent in enumerate(PARENT):
        start = at[i] - (at[parent] if parent is not None else 0)
        nodes.append({"name": BONES[i], "translation": start.tolist()})
        if parent is not None:
            nodes[parent + 1].setdefault("children", []).append(i + 1)
    times, turns, height = walk(how)
    clock = file.floats(times[:, None], "SCALAR", True)
    samplers, channels = [], []
    moves = [(b, "rotation", file.floats(q, "VEC4")) for b, q in turns.items()]
    moves.append((0, "translation", file.floats(at[0] + height[:, None] * [0, 1, 0], "VEC3")))
    for bone, path, output in moves:
        channels.append({"sampler": len(samplers), "target": {"node": bone + 1, "path": path}})
        samplers.append({"input": clock, "output": output})
    file.write(out, {
        "scenes": [{"nodes": [0, 1]}], "nodes": nodes, "meshes": [{"primitives": [part]}], "skins": [skin],
        "animations": [{"name": "walk", "samplers": samplers, "channels": channels}]})


main(*sys.argv[1:])
