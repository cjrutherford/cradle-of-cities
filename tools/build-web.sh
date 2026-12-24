#!/usr/bin/env bash
# Build a browser version and report its download size:
#   build-web.sh          the game, into dist/web
#   build-web.sh studio   the Studio, into dist/web-studio. Not offered to anybody yet
# SMALL=1 trades compile time and a little speed for a smaller download.
set -euo pipefail
cd "$(dirname "$0")/.."
crate="${1:-app}"
case "$crate" in
  app) out=dist/web ;;
  studio) out=dist/web-studio ;;
  *) echo "unknown crate: $crate" >&2; exit 2 ;;
esac
export CARGO_TARGET_DIR="$PWD/target/web"
if [ "${SMALL:-0}" = 1 ]; then
  export CARGO_TARGET_DIR="$PWD/target/web-small"
  export CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_LTO=thin
  export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
fi
wasm-pack build "$crate" --target web --no-typescript --release --out-dir "$PWD/$out/pkg"
cp "$crate/web/index.html" "$out/"
wasm="$out/pkg/${crate}_bg.wasm"
printf 'wasm %s bytes, gzip %s bytes\n' "$(stat -c %s "$wasm")" "$(gzip -9c "$wasm" | wc -c)"
