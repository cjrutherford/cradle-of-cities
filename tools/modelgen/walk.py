"""Makes a still figure walk: colours it from pictures of its front and back, puts
bones in it and writes a file with a walk that the baker can use.

Usage: walk.py FIGURES.json NAME MODEL.glb FRONT.png BACK.png OUT.glb

The model is upright, faces +z and was made from the front picture. FIGURES.json has
an entry for each name; what it leaves out comes from HOW. Heights and widths are
parts of the figure's height, angles are in degrees.
"""

import json
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

HOW = {
    "hip": 0.47, "knee": 0.27, "leg": 0.055,     # where the legs turn, and how far apart
    "shoulder": 0.74, "arm": 0.12, "hand": 0.40,  # arms begin this far out, and end this low
    "stride": 27, "bend": 38,                    # of the legs and the knees
    "left": 24, "right": 24,                     # how far each arm swings; 0 if it holds something
    "elbow": 12,
    "lean": 2, "bob": 0.012,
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
    return image.crop(box), figure.crop(box)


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


def colours(points, normals, faces, front, back):
    """From the picture that each point faces. Rows are matched edge to edge, because
    the back picture never has quite the same outline."""
    low, high = points.min(axis=0), points.max(axis=0)
    share = (points - low) / (high - low)
    across = (high[0] - low[0]) / (high[1] - low[1])
    own = rows(outline(share, faces, across))
    seen = []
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
    # Seams belong on the sides.
    toward = np.clip(normals[:, 2] / 0.3 * 0.5 + 0.5, 0, 1)[:, None]
    mixed = seen[0] * toward + seen[1] * (1 - toward)
    mixed = np.clip(mixed / 255, 0, 1)
    return np.where(mixed <= 0.04045, mixed / 12.92, ((mixed + 0.055) / 1.055) ** 2.4)


def outline_width(own, across):
    return round(len(own[0]) * across) + 1


def step(low, high, value):
    t = np.clip((value - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


BONES = ["body", "left leg", "left shin", "right leg", "right shin",
         "left arm", "left hand", "right arm", "right hand"]
PARENT = [None, 0, 1, 0, 3, 0, 5, 0, 7]


def bones(p, how):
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
        # The arm hangs outwards, so the line it starts at does as well.
        start = arm + (shoulder - y) * how.get("splay", 0.12)
        out = step(start - 0.012, start + 0.012, side * x)
        out *= step(hand - 0.05, hand - 0.03, y) * (1 - step(shoulder, shoulder + 0.05, y))
        fore = 1 - step(elbow - 0.03, elbow + 0.03, y)
        w *= (1 - out)[:, None]
        w[:, bone] = out * (1 - fore)
        w[:, bone + 1] = out * fore
    w[:, 0] = np.maximum(1 - w[:, 1:].sum(axis=1), 0)
    return at, w / w.sum(axis=1, keepdims=True)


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
    for leg, shift in ((1, 0), (3, 0.5)):
        turns[leg] = turn(how["stride"] * wave(shift) - 4)
        # A knee bends while its leg comes forward, and is straight on the ground.
        turns[leg + 1] = turn(6 + how["bend"] * np.maximum(wave(shift - 0.25), 0) ** 1.5)
    for arm, shift, swing in ((5, 0.5, how["left"]), (7, 0, how["right"])):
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
    colour = colours(points, normals, faces, front, back)

    # One unit tall, standing at the origin. The feet are what has to be in the middle.
    points = points - [0, points[:, 1].min(), 0]
    points /= points[:, 1].max()
    feet = points[points[:, 1] < 0.08]
    middle = (feet.min(axis=0) + feet.max(axis=0)) / 2
    points -= [middle[0], 0, middle[2]]
    at, weights = bones(points, how)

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
