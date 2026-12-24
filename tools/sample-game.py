#!/usr/bin/env python3
"""Make a folder that the `export` program takes, to try the runtimes with.

    sample-game.py FOLDER
"""
import json
import pathlib
import struct
import sys
import zipfile
import zlib

root = pathlib.Path(__file__).resolve().parent.parent
folder = pathlib.Path(sys.argv[1])
folder.mkdir(parents=True)
about = {"name": "Olive & Sail", "id": "org.example.olives", "version": 3}
(folder / "game.json").write_text(json.dumps(about))
for i, name in enumerate(["terraces", "black-sails"], 1):
    with zipfile.ZipFile(folder / f"{i}.city", "w") as city:
        city.write(root / f"adventures/{name}.json", "adventure.json")


def part(kind, data):
    check = zlib.crc32(kind + data)
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", check)


side = 512
rows = b"".join(
    b"\0" + b"".join(
        b"\x5a\x82\x3c" if (x - 256) ** 2 + (y - 256) ** 2 < 150**2 else b"\xbe\x6e\x3c"
        for x in range(side)
    )
    for y in range(side)
)
(folder / "icon.png").write_bytes(
    b"\x89PNG\r\n\x1a\n"
    + part(b"IHDR", struct.pack(">IIBBBBB", side, side, 8, 2, 0, 0, 0))
    + part(b"IDAT", zlib.compress(rows))
    + part(b"IEND", b"")
)
