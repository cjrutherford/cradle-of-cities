#!/usr/bin/env python3
"""Print the licences of everything that is compiled into the game for a target.

    licences.py TARGET-TRIPLE [--features app/compact-web]

They must go with every copy of the program, so each exported game has them too.
"""
import json
import pathlib
import subprocess
import sys

crate = "studio" if "--studio" in sys.argv else "app"
if crate == "studio":
    sys.argv.remove("--studio")
root = pathlib.Path(__file__).resolve().parent.parent
told = subprocess.run(
    ["cargo", "metadata", "--locked", "--format-version=1", "--filter-platform", *sys.argv[1:]],
    cwd=root, check=True, stdout=subprocess.PIPE,
)
told = json.loads(told.stdout)
packages = {p["id"]: p for p in told["packages"]}
nodes = {n["id"]: n for n in told["resolve"]["nodes"]}

# What the app is made of. What only builds or tests it is not in the program.
todo = [i for i, p in packages.items() if p["name"] == crate and p["source"] is None]
used = set(todo)
while todo:
    for need in nodes[todo.pop()]["deps"]:
        if need["pkg"] not in used and any(k["kind"] is None for k in need["dep_kinds"]):
            used.add(need["pkg"])
            todo.append(need["pkg"])

print("This program is made with Cradle of Cities.\n")
print((root / "LICENSE").read_text())
print("The letters are Noto Serif.\n")
print((root / "app/fonts/LICENSE.txt").read_text())
print("It contains the works below.\n")

# The same text comes with hundreds of them, so each is printed once.
texts = {}
for package in sorted((packages[i] for i in used), key=lambda p: p["name"]):
    if package["source"] is None:
        continue
    folder = pathlib.Path(package["manifest_path"]).parent
    names = ("LICEN", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT")
    files = [f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(names)]
    print(f"- {package['name']} {package['version']}: {package['license'] or 'see below'}")
    if not files:
        print(f"  (no text comes with it; see {package['repository']})")
    for file in sorted(files):
        text = file.read_bytes()
        try:
            text = text.decode().strip()
        except UnicodeDecodeError:  # From before everybody wrote UTF-8.
            text = text.decode("latin-1").strip()
        text = "\n".join(text.splitlines())
        texts.setdefault(text, []).append(package["name"])
for text, names in texts.items():
    print(f"\n{'=' * 72}\n{', '.join(sorted(set(names)))}\n{'-' * 72}\n{text}")
