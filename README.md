<img src="pictures/brand/icon.png" width="96" alt="">

# Cradle of Cities

[Play in your browser](https://cjrutherford.github.io/cradle-of-cities/) · [Open Studio](https://cjrutherford.github.io/cradle-of-cities/studio/) · [Browser release instructions](docs/github-pages.md)

A cross-platform city builder in the spirit of *Zeus: Master of Olympus* and
*Poseidon: Master of Atlantis*, with a built-in Studio for designing adventures
and a workshop for publishing them.

**Status:** M5 of 7. Cities, campaigns, gods, trade and war are playable by mouse or
touch. The Studio makes and playtests whole adventures:
terrain, goods, services, walkers, buildings, housing levels, rules, goals, hints,
events, chapters, map and pictures. It saves them as one `.city` file, an ordinary zip with the
adventure and its pictures.

Open **Games → Saved towns** during play or **Settings → Saved towns** from
the title screen. Harbor, Citadel and Gardens are three manual slots shared
across adventures. Autosaves continue separately. Loading a slot replaces
that adventure’s autosave after confirmation.

Export a slot as a `.town` file to move one town between devices. Install
the matching adventure first, then import into an empty slot and choose
**Load town**. The file includes the town’s rules and any active expedition.
Other campaign wins and custom art stay on the original device. On iOS use
the game’s folder in Files and name the incoming file `Import.town`.

To start fresh, open **Settings → Reset all progress** on the title screen.
Choose **Cancel** to keep playing or **Erase progress** to permanently clear
manual slots, autosaves and campaign wins in this installation or browser profile.
Exported files are unaffected.
Imported adventures, sound levels and motion preferences stay in place.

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
- [Campaign library and strategy notes](docs/campaign-library.md)
- [The Salt Kings campaign, sea trade and colony design](docs/salt-kings.md)
- [The River Quarter housing plan and economy](docs/river-quarter.md)
- [The workshop](crates/workshop/README.md), where adventures are published. It is not open:
  nothing offers to publish unless `JANK_WORKSHOP` is set

This is an original work. It recreates a style of play, and uses no names, art,
audio, text or data files from the Sierra/Impressions games.

## Following a supply chain

Tap a home and open **Now** to see a route for a missing good. For oil, plant an
olive grove, build a press nearby, let a storehouse collect the oil and give the
market a road past the homes. A new press needs 20 olives for each 10 oil. Its
cart delivers the finished oil. Open **Supply** to check actual delivery routes.

The town books compare monthly production capacity with demand from both homes
and workshops. A curing shed needs food and sea salt, so the fish catch has to
cover the families and the curing sheds together. The forecast assumes enough
inputs and room to unload. Imports and exports are separate.

## Finding city services

Start a new **First City: at your leisure** to try all the services. The guided
introduction stays simple. Saved towns keep the rules of their original adventure.

- Under **Services**, build a **Fire station**, **Architects' office** and
  **Infirmary** beside roads. Watchmen prevent fires, inspectors repair failing
  buildings and physicians treat outbreaks. Check **Risks** on a building to
  see its protection. A fire can spread and a collapse destroys the building.
  Untreated fever can spread to nearby homes and forces a quarter of the
  residents to leave, rounded up.
- Open **Coverage** and scroll across the services. Blue marks providers,
  green shows current coverage, amber shows a gap and red signals danger.
  Coverage depends on recent visits. Follow the roads to see where a patrol
  needs a shorter route.
- Tap a home and open **Now** for its next upgrade. Beyond the existing
  levels, homes need inspections and health care, then athletics and education,
  then stadium games. Open **Build → Culture** for the **Theatre**, **Gymnasium**,
  **Academy** and **Stadium** as they unlock.

In Studio, choose the hazard type, protective service, response time and spread.
Assign risks to buildings, restrict illness to homes, and add service requirements
to housing levels. Difficulty scales how quickly risk builds.

## Baking art

The baker turns 3D models (`.glb`) into the sprite sheet that the game draws. A
pack file lists the models and sets the light, colours and brushwork.

```sh
cargo run --release -p baker -- --sample tools/baker/example
cargo run --release -p baker -- tools/baker/example/pack.json dist/example
cargo run --release -p app -- --art dist/example    # desktop only: try another sheet
```

The game's own sheets are in `pictures/`; [tools/picturegen](tools/picturegen/README.md)
tells how they were made. An adventure names the pictures it uses, and the Studio
offers them in a list, together with the PNG images that the creator brought in.

The campaign landscapes, scene paintings and speaker portraits live in
`pictures/story/`. The paintings and procedural landscapes are listed in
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
