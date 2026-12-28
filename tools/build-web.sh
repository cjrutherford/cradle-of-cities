#!/usr/bin/env bash
# Build a browser version and report its download size:
#   build-web.sh          the game, into dist/web
#   build-web.sh studio   the Studio, into dist/web/studio
# SMALL=1 trades compile time and a little speed for a smaller download.
set -euo pipefail
cd "$(dirname "$0")/.."
crate="${1:-app}"
case "$crate" in
  app) out=dist/web ;;
  studio) out=dist/web/studio ;;
  *) echo "unknown crate: $crate" >&2; exit 2 ;;
esac
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target/web}"
if [ "${SMALL:-0}" = 1 ]; then
  export CARGO_TARGET_DIR="$PWD/target/web-small"
  export CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_LTO=thin
  export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
fi
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="${CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS:-} --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$PWD=game "
features=()
if [ "$crate" = app ]; then
  features=(--features compact-web)
fi
wasm-pack build "$crate" --target web --no-typescript --release --out-dir "$PWD/$out/pkg" "${features[@]}"
wasm="$out/pkg/${crate}_bg.wasm"
if [ "$crate" = app ]; then
  python3 tools/web-parts.py
  python3 tools/licences.py wasm32-unknown-unknown --features app/compact-web > "$out/LICENCES.txt"
  touch "$out/.nojekyll"
else
  python3 tools/web-parts.py --studio
  python3 tools/licences.py wasm32-unknown-unknown --studio > "$out/LICENCES.txt"
fi
printf 'wasm %s bytes, gzip %s bytes\n' "$(stat -c %s "$wasm")" "$(gzip -9c "$wasm" | wc -c)"
