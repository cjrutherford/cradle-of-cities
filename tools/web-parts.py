"""Package or verify the Pages release using the existing wasm-pack output."""
import hashlib
import json
from pathlib import Path
import sys

site = Path("dist/web")
pkg = site / "pkg"
folder = pkg / "parts"
source = Path("app/web")
check = sys.argv[1:] == ["--check"]
loader = (source / "download.js").read_bytes()
build = hashlib.sha256(loader + (pkg / "app.js").read_bytes())
parts = []
if not check:
    folder.mkdir(exist_ok=True)
with (pkg / "app_bg.wasm").open("rb") as wasm:
    while block := wasm.read(4 * 1024 * 1024):
        build.update(block)
        digest = hashlib.sha256(block).hexdigest()
        parts.append((digest, len(block)))
        path = folder / (digest + ".wasm")
        if check:
            if path.read_bytes() != block:
                sys.exit(f"Damaged game file: {path}")
        else:
            path.write_bytes(block)
if not parts:
    sys.exit("Missing game bytes")
expected = {digest + ".wasm" for digest, _ in parts}
for path in folder.iterdir():
    if path.name not in expected:
        if check or path.suffix != ".wasm":
            sys.exit(f"Unexpected file: {path}")
        path.unlink()

page = (source / "index.html").read_text().replace("__PARTS__", json.dumps(parts))
page = page.replace("__BUILD__", build.hexdigest()[:16])
for path, data in [(site / "index.html", page.encode()), (site / "download.js", loader)]:
    if check:
        if path.read_bytes() != data:
            sys.exit(f"Stale browser build: {path}")
    else:
        path.write_bytes(data)
print(f"{len(parts)} parts, {sum(n for _, n in parts)} bytes")
