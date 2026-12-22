#!/usr/bin/env bash
# Build the browser version into dist/web and report its download size.
# SMALL=1 trades compile time and a little speed for a smaller download.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/target/web"
if [ "${SMALL:-0}" = 1 ]; then
  export CARGO_TARGET_DIR="$PWD/target/web-small"
  export CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_LTO=thin
  export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
fi
wasm-pack build app --target web --no-typescript --release --out-dir "$PWD/dist/web/pkg"
cp app/web/index.html dist/web/
wasm=dist/web/pkg/app_bg.wasm
printf 'wasm %s bytes, gzip %s bytes\n' "$(stat -c %s "$wasm")" "$(gzip -9c "$wasm" | wc -c)"
