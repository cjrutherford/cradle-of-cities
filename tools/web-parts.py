"""Package or verify the Pages release using the existing wasm-pack output."""

import argparse
import hashlib
import json
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--studio", action="store_true")
parser.add_argument("--check", action="store_true")
args = parser.parse_args()
crate = "studio" if args.studio else "app"
site = Path("dist/web/studio" if args.studio else "dist/web")
pkg = site / "pkg"
folder = pkg / "parts"
source = Path(crate) / "web"
check = args.check
loader = Path("app/web/download.js").read_bytes()
build = hashlib.sha256(loader + (pkg / f"{crate}.js").read_bytes())
parts = []
if not check:
    folder.mkdir(exist_ok=True)
with (pkg / f"{crate}_bg.wasm").open("rb") as wasm:
    while block := wasm.read(4 * 1024 * 1024):
        build.update(block)
        digest = hashlib.sha256(block).hexdigest()
        parts.append((digest, len(block)))
        path = folder / (digest + ".wasm")
        if check:
            if path.read_bytes() != block:
                raise SystemExit(f"Damaged {crate} file: {path}")
        else:
            path.write_bytes(block)
if not parts:
    raise SystemExit("Missing module bytes")
expected = {digest + ".wasm" for digest, _ in parts}
for path in folder.iterdir():
    if path.name not in expected:
        if check or path.suffix != ".wasm":
            raise SystemExit(f"Unexpected file: {path}")
        path.unlink()

page = (source / "index.html").read_text().replace("__PARTS__", json.dumps(parts))
page = page.replace("__BUILD__", build.hexdigest()[:16])
assets = {
    "index.html": page.encode(),
    "download.js": loader,
    "icon.png": Path("pictures/brand/icon.png").read_bytes(),
}
if not args.studio:
    assets["cover.png"] = Path("pictures/story/islands.png").read_bytes()
    assets["district.webp"] = (source / "district.webp").read_bytes()
    assets["steps.png"] = Path("pictures/story/steps.png").read_bytes()
for name, data in assets.items():
    path = site / name
    if check:
        if path.read_bytes() != data:
            raise SystemExit(f"Stale browser build: {path}")
    else:
        path.write_bytes(data)
print(f"{len(parts)} parts, {sum(n for _, n in parts)} bytes")
