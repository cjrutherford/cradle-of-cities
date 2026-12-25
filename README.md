# Jank City Builder (working title)

A cross-platform city builder in the spirit of *Zeus: Master of Olympus* and
*Poseidon: Master of Atlantis*, with a built-in Studio for designing adventures
and a workshop for publishing them.

**Status:** M5 of 7. Cities, campaigns, gods, trade and war are playable by mouse or
touch. The Studio makes and playtests whole adventures:
terrain, goods, services, walkers, buildings, housing levels, rules, goals, hints,
events, chapters, map and pictures. It saves them as one `.city` file, an ordinary zip with the
adventure and its pictures.

```sh
cargo run --release -p app          # the game; add `-- --bench` for the benchmark,
                                    # or `-- --adventure FILE` for another adventure
                                    # or `-- --open FILE` to add one, as a phone does
                                    # or `-- --town FILE` for a saved town
cargo run --release -p studio       # the Studio, a desktop application; `-- --open FILE` opens an adventure
cargo test --release --workspace
tools/build-web.sh                  # dist/web; SMALL=1 for a smaller download
tools/build-android.sh arm64        # dist/jank-city-arm64-v8a.apk
tools/build-runtimes.sh web linux android   # dist/runtimes; the Studio makes games from them
                                # if JANK_RUNTIMES names that folder
# The benchmark on a phone; its results are in the log as BENCH lines:
adb shell am start -n dev.jankcity.m0/dev.jankcity.Game --ez bench true
```

- [Design and roadmap](docs/plans/2026-12-22-design-and-roadmap.md)
- [The workshop](crates/workshop/README.md), where adventures are published. It is not open:
  nothing offers to publish unless `JANK_WORKSHOP` is set

This is an original work. It recreates a style of play, and uses no names, art,
audio, text or data files from the Sierra/Impressions games.

## Finding city services

- Choose **Services → Watch post** for fire patrols in *First City: lean years*,
  *The Terraces*, *The Vine Road*, *The Lion of the Hills* and *The Black Sails*.
  Inspect a building under **Risks** to check its protection. The introductory
  city and *First City: at your leisure* have no fire hazard.
- Tap an occupied home and open **Now** to see what it needs for its next level.
  Culture appears as **plays** from **Services → Theatre**, or **festivals**
  from **Sacred → Temple of Demeter** in *The Lion of the Hills*. Look for
  this requirement at the Courtyard house upgrade, or the Great house upgrade
  for estates in *The Vine Road* and *The Black Sails*.
- Building inspections and infirmaries are absent from the shipped adventures.

## Baking art

The baker turns 3D models (`.glb`) into the sprite sheet that the game draws. A
pack file lists the models and sets the light, colours and brushwork.

```sh
cargo run --release -p baker -- --sample tools/baker/example
cargo run --release -p baker -- tools/baker/example/pack.json dist/example
cargo run --release -p app -- --art dist/example    # desktop only: try another sheet
```

The game's own sheet is in `pictures/`; [tools/picturegen](tools/picturegen/README.md)
tells how it was made. An adventure names the pictures it uses, and the Studio
offers them in a list, together with the PNG images that the creator brought in.

The campaign landscapes, scene paintings and speaker portraits live in
`pictures/story/`. These original ImageGen illustrations are listed in
`app/src/illustrations.rs` and loaded on demand. The Studio offers them on
story forms alongside a creator's imported pictures. The built-in names
travel with the adventure and require a game runtime that includes the art.
To inspect a particular scene page without touching a save, use
`cargo run -p app -- --demo 0 --at scene:arrival:2 --shot dist/nikias.png`
(page numbers start at one).

The voices are in `adventures/voices/`. They are synthetic speech, made with
Kokoro-82M (Apache-2.0); [tools/voicegen](tools/voicegen/README.md) tells how. In the
Studio a creator can bring in a recording (Ogg Vorbis) for every page, chapter and
line that is spoken.

The music and the other sounds are in `adventures/sounds/`. All of it is computed by
[tools/soundgen](tools/soundgen/README.md), with nobody else's recordings in it. Each
adventure lists the sounds it has, and tells what each building, terrain, event, hazard
and soldier sounds like, what is heard at which moment, and what music there is in the
town, in battles and in the story. All of that can be set in the Studio.

## Licence

Code is under the [MIT licence](LICENSE).
