#!/usr/bin/env bash
# Build what creators' own games are made from (see crates/export), into dist/runtimes:
#   build-runtimes.sh TARGET...    web, linux, android, windows, mac or iphone
# Windows needs Windows, and mac and iphone need a Mac.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
out=$root/dist/runtimes
mkdir -p "$out"
python=$(command -v python3 || command -v python)
# Windows would write in an alphabet of its own, without many people's names.
export PYTHONUTF8=1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

pack() { # FOLDER FILE; keeps which files are programs
  rm -f "$out/$2"
  if command -v zip >/dev/null; then (cd "$1" && zip -q -r "$out/$2" .)
  else (cd "$1" && 7z a -tzip -bso0 "$out/$2" .)
  fi
  ls -lh "$out/$2"
}
# Programs tell where the code that stops them stood. Whose computer built it is nobody's
# business. More flags for the compiler can follow the triple.
flags() {
  local name; name=$(tr a-z- A-Z_ <<< "$1"); shift
  name=CARGO_TARGET_${name}_RUSTFLAGS
  local home=${CARGO_HOME:-$HOME/.cargo}
  export "$name=${!name:-} --remap-path-prefix=$home=cargo --remap-path-prefix=$root=game $*"
}
licences() { "$python" tools/licences.py "$1" > "$2/LICENCES.txt"; }

# Their folder is not the usual one, so that no other build's settings get in.
export CARGO_TARGET_DIR=$root/target/runtimes
for want in "$@"; do
  at=$work/$want
  mkdir -p "$at"
  case "$want" in
    web)
      flags wasm32-unknown-unknown
      wasm-pack build app --target web --no-typescript --release --out-dir "$at/pkg"
      rm -f "$at"/pkg/{.gitignore,package.json,README.md,LICENSE}
      cp app/alone/web.html "$at/index.html"
      touch "$at/game.data" "$at/icon.png"
      licences wasm32-unknown-unknown "$at"
      pack "$at" web.zip ;;
    linux)
      triple=x86_64-unknown-linux-gnu
      flags $triple
      cargo build --locked --release -p app --target $triple
      mkdir "$at/{{NAME}}"
      cp target/runtimes/$triple/release/app "$at/{{NAME}}/{{NAME}}"
      touch "$at/{{NAME}}/game.data" "$at/{{NAME}}/icon.png"
      licences $triple "$at/{{NAME}}"
      pack "$at" linux.zip ;;
    windows)
      triple=x86_64-pc-windows-msvc
      # So that nobody has to install Microsoft's libraries first.
      flags $triple -C target-feature=+crt-static
      cargo build --locked --release -p app --target $triple
      mkdir "$at/{{NAME}}"
      cp target/runtimes/$triple/release/app.exe "$at/{{NAME}}/{{NAME}}.exe"
      touch "$at/{{NAME}}/game.data"
      licences $triple "$at/{{NAME}}"
      pack "$at" windows.zip ;;
    mac)
      export MACOSX_DEPLOYMENT_TARGET=11.0
      app="$at/{{NAME}}.app/Contents"
      mkdir -p "$app/MacOS" "$app/Resources"
      for triple in aarch64-apple-darwin x86_64-apple-darwin; do
        flags $triple
        cargo build --locked --release -p app --target $triple
      done
      lipo -create -output "$app/MacOS/game" target/runtimes/*-apple-darwin/release/app
      cp app/alone/mac/Info.plist "$app/"
      touch "$app/Resources/game.data" "$app/Resources/icon.icns"
      licences aarch64-apple-darwin "$app/Resources"
      pack "$at" mac.zip ;;
    iphone)
      export IPHONEOS_DEPLOYMENT_TARGET=15.0
      project="$at/{{NAME}}"
      cp -R app/alone/iphone "$project"
      for kind in "iphoneos aarch64-apple-ios" "iphonesimulator aarch64-apple-ios-sim"; do
        read -r folder triple <<< "$kind"
        flags "$triple"
        cargo rustc --locked --release -p app --lib --crate-type staticlib --target "$triple"
        mkdir "$project/$folder"
        cp "target/runtimes/$triple/release/libapp.a" "$project/$folder/"
        strip -S "$project/$folder/libapp.a"
      done
      touch "$project/game.data" "$project/Icons.xcassets/AppIcon.appiconset/icon-1024.png"
      licences aarch64-apple-ios "$project"
      pack "$at" iphone.zip ;;
    android)
      . tools/android-env.sh
      flags aarch64-linux-android
      cargo build --locked --release --lib -p app --target aarch64-linux-android
      tools_dir=$(ls -d "$SDK"/build-tools/* | sort -V | tail -1)
      platform="$SDK/platforms/android-36/android.jar"
      mkdir -p "$at/lib/arm64-v8a" "$at/assets"
      cp target/runtimes/aarch64-linux-android/release/libapp.so "$at/lib/arm64-v8a/"
      touch "$at/assets/game.data"
      licences aarch64-linux-android "$at/assets"
      javac -Xlint:all,-options -Werror --release 11 -cp "$platform" -d "$work/java" \
        app/android/java/dev/jankcity/*.java
      "$tools_dir/d8" --release --min-api 28 --lib "$platform" --output "$at" \
        "$work"/java/dev/jankcity/*.class
      # The export replaces the front of the icon, so it must stay a plain picture.
      "$tools_dir/aapt2" compile --no-crunch --dir app/alone/android/res -o "$work/res.zip"
      "$tools_dir/aapt2" link -o "$at/app.apk" -I "$platform" \
        --manifest app/alone/android/AndroidManifest.xml "$work/res.zip"
      (cd "$at" && zip -q -0 app.apk lib/arm64-v8a/libapp.so classes.dex assets/game.data \
        && zip -q app.apk assets/LICENCES.txt)
      mv "$at/app.apk" "$out/android.apk"
      ls -lh "$out/android.apk" ;;
    *) echo "unknown target: $want" >&2; exit 2 ;;
  esac
done
