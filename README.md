# Jank City Builder (working title)

A cross-platform city builder in the spirit of *Zeus: Master of Olympus* and
*Poseidon: Master of Atlantis*, with a built-in Studio for designing adventures
and a workshop for publishing them.

**Status:** M0, a technical spike: an isometric town with 1,500 walkers and a
built-in benchmark. It is not a game yet.

```sh
cargo run --release -p app          # desktop
cargo run --release -p studio       # the Studio's first form
cargo test --release --workspace
tools/build-web.sh                  # dist/web; SMALL=1 for a smaller download
tools/build-web.sh studio           # dist/web-studio
tools/build-android.sh arm64        # dist/jank-city-arm64-v8a.apk
```

- [Design and roadmap](docs/plans/2026-12-22-design-and-roadmap.md)

This is an original work. It recreates a style of play, and uses no names, art,
audio, text or data files from the Sierra/Impressions games.

## Baking art

The baker turns 3D models (`.glb`) into the sprite sheet that the game draws. A
pack file lists the models and sets the light, colours and brushwork.

```sh
cargo run --release -p baker -- --sample tools/baker/example
cargo run --release -p baker -- tools/baker/example/pack.json dist/example
cargo run --release -p app -- --art dist/example    # desktop only for now
```

## Licence

Code is under the [MIT licence](LICENSE).
