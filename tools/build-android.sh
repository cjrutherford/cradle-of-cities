#!/usr/bin/env bash
# Build a debug-signed APK. Usage: build-android.sh [arm64|x86_64]
# arm64 is for real phones, x86_64 for the emulator.
set -euo pipefail
cd "$(dirname "$0")/.."
. tools/android-env.sh
case "${1:-arm64}" in
  arm64) target=aarch64-linux-android abi=arm64-v8a ;;
  x86_64) target=x86_64-linux-android abi=x86_64 ;;
  *) echo "usage: $0 [arm64|x86_64]" >&2; exit 2 ;;
esac
export CARGO_TARGET_DIR=target/android
cargo build --release --lib -p app --target "$target"

tools_dir=$(ls -d "$SDK"/build-tools/* | sort -V | tail -1)
platform="$SDK/platforms/android-36/android.jar"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/lib/$abi" dist
cp "target/android/$target/release/libapp.so" "$work/lib/$abi/"
javac -Xlint:all,-options -Werror --release 11 -cp "$platform" -d "$work/java" app/android/java/dev/jankcity/*.java
"$tools_dir/d8" --release --min-api 28 --lib "$platform" --output "$work" "$work"/java/dev/jankcity/*.class
mkdir -p "$work/res/drawable-nodpi"
cp -R app/android/res/. "$work/res/"
cp pictures/brand/icon.png "$work/res/drawable-nodpi/emblem.png"
"$tools_dir/aapt2" compile --dir "$work/res" -o "$work/icons.zip"
"$tools_dir/aapt2" link -o "$work/app.apk" -I "$platform" --manifest app/android/AndroidManifest.xml "$work/icons.zip"
(cd "$work" && zip -q -0 app.apk "lib/$abi/libapp.so" classes.dex)
"$tools_dir/zipalign" -P 16 -f 4 "$work/app.apk" "$work/aligned.apk"

# A throwaway key for local installs only; target/ is not committed.
key=target/android/debug.keystore
[ -f "$key" ] || keytool -genkeypair -keystore "$key" -storepass android -alias debug \
  -keyalg RSA -validity 10000 -dname "CN=Debug" 2>/dev/null
"$tools_dir/apksigner" sign --ks "$key" --ks-pass pass:android --out "dist/jank-city-$abi.apk" "$work/aligned.apk"
rm -f "dist/jank-city-$abi.apk.idsig"
ls -lh "dist/jank-city-$abi.apk"
