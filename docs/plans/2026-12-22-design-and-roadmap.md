# Design and roadmap

**Date:** 2026-12-22
**Status:** Draft for review. Section 1 records decisions made by the owner. The rest is proposed.

## 1. Decisions

| Topic | Decision |
|---|---|
| Stack | All Rust, on Bevy |
| Visuals | 2D isometric at runtime, sprites baked from 3D models |
| Fidelity | Faithful Zeus/Poseidon core, modernised |
| Setting | Greek mythology first. All content is data, so other cultures can follow |
| Walkers | Each adventure chooses predictable patrols or classic random |
| Combat | Creators choose between three modes (section 5) |
| Studio | Desktop only, on the creator's own computer, for now. The web Studio works but is neither built nor offered until there is public access. Mobile Studio is deferred, with no milestone |
| Art source | AI-generated 3D models, baked to sprites. Try generating on the owner's NVIDIA server (Shangri-La) first |
| Art style | Each game's creator decides. Our first game is painterly |
| Name | Jank City Builder, as a throwaway working title |
| Repository | Private for now. Licence to be chosen before it goes public |
| Publishing | Hosted workshop and standalone export |
| Standalone targets | Web, Windows, macOS, Linux, Android, iOS |
| Workshop backend | Rust service in this repo. Optimistic Tanuki supplies login and profiles only |
| Money | Free for now. Packages carry author and licence fields so this can change |
| First playable | The city economy on one map |

## 2. What we take from QuickRTS

| QuickRTS experience | Rule here |
|---|---|
| The web build once ran a separate Dart simulation, which hid a broken engine | One simulation, compiled for every target. If it cannot load, say so |
| Unit stats and missions began as Rust `match` arms and had to be moved to data | No building, good, walker, god or event is defined in code |
| Rendering slices were marked complete while the screen showed a flat fill | Image tests check rendered output from the first milestone |
| Its roadmap flags that `f32` cannot promise identical results across platforms | The simulation uses integers and fixed-point only |
| `MAP_SIZE` was a compile-time constant threaded through everything | Map size is content |
| Its roadmap calls retrofitted undo "the classic editor-killer" | Every Studio edit can be undone from the start |
| Versioned content, stable IDs and migrations | Adopt from the first file format |
| Mobile was planned but never built | Phones are in the first milestone, not the last |

We reuse ideas and selected algorithms such as flow fields. We do not depend on
the QuickRTS crate: its simulation uses floats and its UI is Flutter.

## 3. The game

This inventory is from memory of the originals. Check it against them before
balancing.

**City loop:** place roads and housing, attract settlers, supply food, water,
fleece and oil through agoras, add culture and safety, watch housing evolve, and
collect taxes to fund the next expansion.

| System | Contents | Milestone |
|---|---|---|
| Roads, housing, labour, appeal | Common housing tiers, employment, desirability | M1 |
| Production and storage | Raw goods, workshops, granary, warehouse, agora | M1 |
| Services | Water, health, maintenance, security, taxes, culture | M1 |
| Elite housing | Wine, arms, horses; supplies the best troops | M3 |
| Myth | Sanctuaries, gods, heroes, quests, monsters | M3 |
| World map | Trade, requests, gifts, allies, rivals, colonies | M3 |
| Adventures | Chapters and goals in one city (done); colonies later | M2, M3 |
| Combat | Three modes | M4 and M7 |
| Poseidon additions | Atlantean culture buildings, pyramids | Later content pack |

**Modernised:** service coverage overlays, a "why won't this house evolve?"
answer on every house, build ghosts showing reach, undo for placement while
paused, and priorities for labour and storage.

### Walkers

Walkers physically carry services and goods in both modes. Only the choice made
at a junction differs:

- **Patrol (default):** each building works out a stable route, which the player can
  see. Players shape it only with road layout and roadblocks, not by drawing it.
- **Classic:** a seeded random choice at each junction, constrained by roadblocks.

Both use the same movement and service code. The built-in campaign is balanced
for Patrol only. Classic gets automated checks on reference layouts, which keeps
the second mode from doubling the balancing work.

### Touch

Every action must work with one finger and no hover. Drag to place roads, with
confirm and cancel; pinch to zoom; long-press to inspect. Mouse and keyboard
shortcuts are extras.

## 4. Architecture

```
crates/
  content/    schemas, stable IDs, versions, migrations, validation, packages
  sim/        city simulation. No Bevy, no floats, no I/O
  battle/     field battle simulation (M7). Same rules as sim
  render/     isometric drawing, depth sorting, overlays
  bake/       3D model -> sprite atlas
  studio/     editors, every edit can be undone
  workshop/   API service, uses content/ to validate uploads
app/          one Bevy app: play and Studio (desktop), or play only (web, phones, exports)
content/greek/   the base set, loaded the same way as creator content
```

**Simulation.** Fixed tick with interpolated drawing. Input is a list of
commands, so the same commands and seed give the same checksum on every platform.
CI asserts this natively and in WASM. It also makes replays and bug reports cheap,
and lets the workshop test an adventure without graphics.

**Drawing.** Terrain is one mesh, rebuilt when the view turns. Buildings and walkers
are sprites sorted by the centre of their footprint, which is exact only for square
footprints, so content must use squares. The web build targets WebGL2, which should be enough for 2D.

**UI.** The game HUD uses Bevy UI. The Studio uses `bevy_egui`, designed for
mouse and keyboard. Phone builds leave the Studio out.

**Versions.** Bevy 0.20.1 and `bevy_egui` 0.43.2 both target Bevy 0.20 (checked 2026-12-22). Bevy makes breaking releases often. Keeping
`sim`, `content` and `battle` free of Bevy limits each upgrade to the outer crates.

### Art baking

A Bevy-based baker renders glTF models under a fixed isometric camera to atlases,
in four rotations. One implementation serves our own art and creator imports, and
needs no Blender install. Packages contain the baked sprites. Only moving parts of
a building are animated, because full-building frames in four rotations would
quickly use up phone memory. Creators may also supply finished PNGs.

**Source models are AI-generated.** Baking suits this: messy geometry and high
polygon counts never reach the player's device. The harder problems are:

- **Consistency.** The engine fixes only what sprites need to fit together: camera
  angle, tile size and scale. Light, palette and materials are a bake profile that
  belongs to the content pack, so creators choose their own look. Our Greek pack's
  profile is painterly and warm. For it, a written style guide and reference images come first,
  and every model is approved by eye beside its neighbours in a test scene.
- **Animation.** Generated buildings are static. Moving parts and walker
  animations need separate models or rigs, so M0 also tries one animated walker.
- **Rights.** Before choosing a generator, check that its terms allow
  redistribution and commercial use. Record the tool, version, prompt and terms
  for each model in the repo. Prompts must not name or imitate the original games.
  The image model already on Shangri-La (Juggernaut XL v8) has unclear commercial
  terms, so its pictures are for M0 trials only and must not feed shipped art
  until that is settled or another model replaces it.
  TripoSG itself is MIT, but its stock setup pulls in `diso` (CC BY-NC) and BRIA
  RMBG-1.4 (its own licence). `tools/modelgen` replaces both.
- **How our Greek set is made.** FLUX.2 klein 4B (Apache 2.0) paints a front view
  from a description, TripoSG makes an untextured model of it, and the baker draws
  that as grey clay from four sides. The same image model then paints each side from
  the clay view and a description of the materials. The clay's outline cuts it out, so
  every side fits the grid. Giving the painter the front view as well made it repeat
  the front on every side. Until all sides are painted, `pictures/greek.png` holds
  the front views alone, so buildings do not change when the view turns. Everything needed to repeat this is in `tools/picturegen`.
- **Disclosure.** Check each store's current rules on AI-generated content at release.

## 5. Combat

The adventure sets a default mode, and any battle event can override it.

| Mode | Where | Play |
|---|---|---|
| **Abstract** | Off-screen | Outcome from strength, defences and seed |
| **City** | On the city map | Simple squads, walls and towers, as in Zeus |
| **Field** | Separate battle scene | Direct unit control and formations, drawing on QuickRTS |

Deep RTS combat never happens on the city map.

**Shared contract.** Every mode starts from the same description (forces,
defences, stakes) and ends in the same result (casualties, winner, consequences).
The city applies that result without knowing which mode produced it.

**City time during a field battle** is a creator setting:

- **Paused (default):** the city stops until the battle ends.
- **Running:** the city continues at a fixed ratio to battle time. The player
  gets alerts, and can switch scenes to look at the city.

A save made mid-battle stores both scenes in either setting. Field battles use
authored battlefields, with defaults for each terrain. If a defence fails, the
result's consequences (looting, damage, tribute) are applied to the city.

## 6. Studio

| Editor | Purpose |
|---|---|
| Map | Terrain, elevation, resources, start and invasion points |
| Adventure | Episodes, goals, colonies, walker and combat rules |
| World | Cities, trade, relationships |
| Events | Trigger, conditions, actions, built from lists |
| Definitions | Buildings, goods, walkers, housing, gods, monsters |
| Assets | Import, bake, preview |
| Playtest | Start instantly from the current state, then return to editing |

The Studio runs on desktop (on the web later), and assumes a mouse, a keyboard and a large
window. Phones play, browse and download adventures, but do not edit them. All
edits go through one document that keeps the adventure as it was before each of the
last 200 changes. An adventure is small, so that is simpler than a reversible command
per kind of edit, and no edit can be forgotten.

**No hidden behaviour.** Everything a creator sees in the first game is data in
`adventures/`, which the Studio opens, changes and saves like any other.
The engine knows what a building *can* do (house people, make, store, fetch, send
someone round), never what a particular building *is*.

**No scripting in the first release.** Events are data. This keeps downloaded
content from executing code, which simplifies security and app-store review.

## 7. Publishing

**Package:** one file with a manifest (ID, version, author, licence, required
content), definitions, maps, sprites and audio. The game treats packages as
untrusted, with limits on size, counts and nesting. It works offline, and can be
shared as a file without the workshop.

Now: a `.city` file is an ordinary zip with `adventure.json` and the PNG images it
names in `pictures/`. It is at most 32 MB, and its images must fit in 2048 by 4096
pixels together. An adventure without pictures of its own can also be a plain `.json`
file. It carries its author, licence and version. It has no audio, because the game has none.

**Workshop:** a Rust API with Postgres and object storage. It covers upload,
validation, versions, browse, search, ratings, share links, reporting, blocking
and takedown. The reporting tools are launch requirements, because both mobile
stores expect them of apps with user content. If Optimistic Tanuki is down,
players can still browse, download and play; only signing in and publishing stop.

Now: files are kept in a folder rather than object storage, because one server is enough
to begin with. [Its README](../../crates/workshop/README.md) tells how to run it.

**Standalone export:** prebuilt runtimes, with the creator's package, name and
icon added. Exporting does not compile Rust.

| Target | Output |
|---|---|
| Web | Static folder |
| Windows, macOS, Linux | App bundle. The creator signs it if they wish |
| Android | App signed with the creator's own key |
| iOS | Xcode project. The creator builds it on a Mac with their own Apple account |

We never hold creators' signing keys. Apple's guidelines restrict template-made
apps and require the content's owner to submit them, so we can promise the export
but not store approval. Recheck both stores' current rules at M6.

## 8. Milestones

Each milestone ends with something a person can use.

**M0: Prove the risky parts.** A throwaway-quality isometric scene on all targets.
- 128x128 map with 1,500 moving walkers, at 30 fps or better on a mid-range
  Android phone and 60 fps on desktop. Runs on web too.
- The same test on an iPhone once the Mac is available. This does not block M1,
  but it must pass before M2 starts.
- Walkers sort correctly around large buildings in all four rotations.
- One AI-generated building and one animated walker go through the baker and look
  right together in the scene.
- An egui form works on desktop and in desktop browsers.
- The simulation checksum matches between native, WASM and Android.
- *If phones fail this, revisit the stack before building anything else.*

M0 results so far, all on the full 128x128 map with 1,500 walkers and the display's
frame limit off. "Near" is normal zoom; "far" is zoomed out.

| Target | Checksum | Near | Far |
|---|---|---|---|
| Linux desktop, RX 6600 XT | matches | 1,366 fps | 489 fps |
| Chrome, same machine, WebGL2 | matches | 462 fps | 103 fps |
| Chrome, size-optimised build | matches | 391 fps | 85 fps |
| Pixel 10 Pro, 120 Hz | matches | 110 fps | 58 fps |
| Galaxy Tab S7 5G (2020), 1600x2560, 120 Hz | matches | 119 fps | 36 fps |
| iPhone | waiting for the Mac | | |

The web download is 5.9 MB compressed (size-optimised) or 8.7 MB (speed-optimised).
Drag, pinch zoom and Turn work by touch. The simulation takes under 0.05 ms per tick,
so the cost is in drawing. A sprite for each building and walker cost about 3 ms per
1,000 on the tablet, whatever their size on screen, so M1 draws them all as one mesh:
the tablet's far view went from 38.5 to 67.9 fps (slowest 1% of frames: 24 ms or more,
was 39). The table is from before that. Neither device is a mid-range phone, so that
target is not formally met yet.

The baker works on stand-in models: buildings and an animated walker sort and face
correctly in all four rotations, and cost no measurable frame rate on desktop.

One AI-generated building has been through the whole pipeline, from picture to
TripoSG on Shangri-La to baker to game. TripoSG took 83 s after 161 s of loading and
used 2.3 GiB of GPU memory. The house is recognisable and square to the grid in all
four turns. Its flaws: grey speckles on the roof and plants in roof red (its
colours are chosen by shape), and one doorway you can see through. One building says nothing yet about consistency across a set.

The Studio form works in Chrome and Firefox on Linux: typing (Greek included),
menus, checks, copy, paste and undo. On desktop the window opens and draws, and
automated tests drive the same form without a window. Safari waits for the Mac.
The web build is 8.8 MB compressed. Two things to remember for M2:
- Paste only works in a browser if Bevy stops blocking browser key events
  (`prevent_default_event_handling: false`). The web page then blocks the others.
- `bevy_egui` reads Ctrl and Shift once per frame. If a whole shortcut fits inside
  one slow frame it types a letter instead. At 60 fps, 40 out of 40 were right.

`studio/` is its own program that contains the game for playtests, so phone builds
cannot pick up `egui`.

**M1: City economy.** One map, playable start to finish on desktop, web and phone:
roads, housing evolution, food and fleece, storage, services, taxes, both walker
modes, saves. It ships in three versions, set by adventure data alone: *guided*
(30-45 minutes, with hints), *sandbox* (no goal) and *challenge* (tight money, land
and time, no hints). Guided is built and tested first. *Gate: someone new to it plays
guided for 30 minutes on a phone without help, and wants to continue.*

M1 so far: the whole economy above, with tax collectors, a market, a
theatre, stores and an oil industry; five kinds of goal; and "why won't this
evolve?" on every building. All of it is read from the adventure file. A town built
in a known good order wins the starter in month 13. An earlier build was played by touch
on the tablet. The town is kept by itself every ten seconds and whenever the game loses
the screen, and play goes on from there; a saved town carries its adventure with it, so
later changes to the adventure cannot break it.

The three versions are three files in `adventures/`, chosen in the game under Games;
each keeps its own town. Hints (a text and the goal that ends it) and a time limit are
adventure data with forms in the Studio. The test town wins the challenge in 18 of its
24 months by building in a known good order; whether 24 is fair to a person is a guess
until people play it. Its buildings are
painted, and so are its walkers. GitHub checks the rules, the game and the
Studio on every push.

The interface stands around the edges of the map in cards no larger than what they hold.
Money, people and stores are at the top, tools at the bottom. Goals have bars and can be
folded away, buildings are chosen by picture and price, and news has its own card. All of
it is read from the adventure. It was checked in screenshots at phone and tablet sizes.
`--size 390x800` and, with `--demo`, `--at menu` make such pictures.

The first person to play it found that the game works at a general level but that the
economy needs tightening (2026-12-22). Measured, a whole winning town cost less than the
money it began with, and income then grew for ever because nothing cost anything to run.
Now everyone at work is paid each month, prices are higher, and the top of the screen
shows what a month brings in. Wages may put the town in debt, and then nothing can be
bought; First City's event *Help from home* gets it out once. Markets no longer fetch
goods that no home wants. `cargo test -p app --lib -- --ignored --nocapture the_books`
prints each game month by month. Wages, prices and the event are adventure data.

Goods can be seen moving (2026-12-23). Whoever carries something has a ball over them in
the colour of the good, and a selected building shows balls running along the roads to it
and from it, with the same in words. A good's colour is adventure data. The Work page
lists every kind of workplace with its workers and jobs; a tap gives it workers first, in
turn, last, or not at all. Each store can take all, half, a quarter or none of what it has
room for. Whether a kind begins as first or last is set in the Studio, and the adventure's
default is that everyone gets the same share.

Too easy, says the same first person after winning First City and The Terraces. The books
agree: a town built in a good order has everything standing by month 6, wins in month 12,
never runs out of money, and afterwards gains about 230 a month with nothing to spend it
on. From month 5 more people can work than there are jobs, so the Work page seldom
matters. Nothing threatens the town and nothing can be lost.

Decided and built (2026-12-23): levels of difficulty, and real ways to lose. The player
picks a level as a town begins, and the town keeps it. What each level does to money,
prices, wages, tax, needs, harm and time is adventure data. So are hazards (fire: it
builds up where no watchman passes, strikes, spreads, and takes the building unless it is
put out), the mood of the people with its causes, and the ways to lose (bankruptcy, an
uprising), each with a warning and the days that are left. All of it is made in the
Studio; a test remakes three shipped adventures by hand there. Costs that grow with the
town were considered and not chosen.

Scripted towns in the five adventures with levels, over 30 months: all are won on Gentle
(months 6 to 15) and on Standard (months 12 to 22). On Hard one is won, in month 24, one
goes bankrupt, and three are still open. On Harsh none is won and two are lost. The script does not react to trouble,
which a person does. First City Free has no levels, being the place to try things.

Open in M1: the gate itself. The watch post and its watchman have no painting of their own.

**M2: Studio core.** Map, events and playtest on desktop and web, with undo and
package files. *Gate: M1's map can be rebuilt entirely in the Studio, then played on
a phone.*

M2 so far: started early, so that the game is made with its own tool. The Studio edits
every list in an adventure, its rules, goals and map, explains what is wrong, opens and
saves files, and starts a playtest in a second window or tab. Events are
adventure data with a form: a month, something reached or a chance leads to money, goods,
settlers, or a change of speed or price, and may first ask the player. The game always
shows what an event does. Creators can bring in their own pictures for
buildings, homes and walkers, with one image or one for each side. The Android game
opens a package from its Games list, or when another app opens or shares one with it.
It keeps a copy, and gives it a town apart from one of the game's own with the same
name. A newer file with the same name replaces the older, but a town already begun
stays as it was. Two creators may choose the same name: the game tells adventures apart
by name and author together. An opened adventure can be removed again, with its town and the
pictures nothing else needs. Maps can have hills: each tile has a height from 0 to 9,
which the Studio's map tools set, or raise as hills in random places. Buildings stand on
one level, and the adventure's rules say how many levels a road can climb from one tile
to the next. A road slopes by itself, and hills hide what is behind them. Terrain, roads
and steep hillsides have painted pictures too, chosen in the Studio from the game's own or
the creator's. An adventure can go on in chapters, which follow one city: when the goals
are met, the next chapter tells its story, and brings its own goals, hints, effects,
events and new buildings to the same town. *The Terraces* is the first such campaign, a
hillside town in four chapters. `studio/src/editor/terraces.rs` makes it by drawing,
clicking and typing in the Studio's own window, starting from a copy of First City, so
nothing in it is out of a creator's reach. A test plays it to the end. An adventure can also
name the one that comes next, and winning it then offers that one. The web
game opens files from its Games list too, and keeps adventures and pictures in the
browser's database. Browsers may clear that; some do so after days without a visit.
`studio/src/editor/remake.rs` rebuilds
all of First City from the empty adventure, by clicking and typing in the Studio's
window, and ends with the same adventure to the last tile. The game's file itself was not
replaced. That shows the first half of the gate is possible. Still missing: a person doing
it by hand, and playing the result on a phone. Walkers with their own pictures
can have steps, in one picture for each or all in a grid. The first game's seven walkers are
painted, modelled and walk in four directions; adventures name them like any other picture.

**M3: Myth and world.** Elite housing, first gods, heroes and monsters, world map,
trade, colonies, a short adventure.

*Built so far:* elite housing. Any building can raise or lower the appeal of the ground
around it, fading with distance, and a home's level can need appeal as it needs goods.
A kind of home can have its own share of people who work, so an estate can have none.
A building with nothing to do on the road, such as a garden, needs no road. The ground
shows green and red while something that minds appeal is in hand or tapped. *The Vine
Road* uses all of it: estates, wine, gardens and statues. A test plays it to the end, and
another makes the whole of it in the Studio's window from the empty adventure. Its new
buildings are painted like the rest. Arms and horses wait for troops (M4).

The rest is built too. A **god** has favour, a sanctuary, an offering and prayers; its
anger is an ordinary event, and what walks among the people is its sanctuary's ordinary
round. A **building site** is any building that needs goods brought to it before it works.
A **hero** comes to a hall once its needs are met, and then hunts by itself the monsters
it can beat. A **monster** comes by the road when an effect brings it, and wrecks
buildings. A **city** on the world map can be joined, given gifts and traded with through
any building marked as a trading post; a **colony** is a city that the town founds with
money and goods, and that then sends goods. All of these are entries in the adventure
file with forms in the Studio. *The Lion of the Hills* uses all of it in four chapters. A
test plays it to the end, and another makes the whole of it in the Studio's window.

*Kept simple on purpose:* a colony has no map of its own; monsters keep to the roads;
other cities ask for things only through events, and there are no rivals until there are
troops (M4). Its three buildings and four walkers are painted, the lion on four legs. The
first game's sheet is now 4096 by 3584 pixels of at most 4096, so M4's pictures need a second
sheet.

**M4: Abstract and City combat.** Troops, walls, invasions, campaigns, and the
shared battle contract.

*Built.* A **troop** comes from homes, at the level that says so, and needs goods there like
anything else. A **wall, gate or tower** is any building marked for defence. An **invasion**
is seen coming, may be paid to turn back, and lands where the map says. Each is fought out
of sight or on the map of the town, as the adventure or the invasion says. A city with an
army is a rival until soldiers sent there win; then it pays tribute. Every battle starts from
the same description and ends in the same result (`crates/battle/src/lib.rs`), so field
combat (M7) has a place to go. All of it has forms in the Studio. *The Black Sails* uses all
of it in four chapters, played to the end by one test and made in the Studio's window by
another.

*Kept simple on purpose:* a rival's army is whole again for each battle; battles at another
city are out of sight; friends are not asked for soldiers. *Still to do:* the wall, gate,
tower, mine, smithy, ranch and soldiers have no paintings, and need a second sheet.

**M5: Workshop.** Service, login, moderation, definition and asset editors.
*Gate: three outside creators publish an adventure without developer help.*

*Built, not open yet.* `crates/workshop` takes a `.city` file, checks it as the game would,
and gives it a page with a picture of its map, versions, stars and a way to report it. Newcomers' first
adventures wait for a moderator. The Studio publishes from a window of its own; the game
lists, fetches and reports adventures, and can hide a creator. Text search and
giving stars are on the web pages only. *Still to decide:* where it runs, who moderates, and
the final name. Optimistic Tanuki must also be told about it before anyone can sign in.

**M6: Standalone export.** In order: web, desktop, Android, iOS.

*Built.* The Studio's "Make a game" window takes a name, an id, a version, an icon and up to
12 adventures, and fills a prebuilt runtime with them (`crates/export`). `tools/build-runtimes.sh`
makes the runtimes, and the workflow "Runtimes" makes those that need Windows or a Mac and
tries each. Android apps are signed with a key that only the creator has. An exported game
plays its own adventures and nothing else, never asks the internet for anything, and
carries the licences of what it is made of.

Rules on 23 December 2026: Apple rejects apps made from a template unless whoever provides
their content submits them (guideline 4.2.6). Google asks for the id and the key of
every Android app to be registered by a verified developer, in four countries since September 2026
and everywhere in 2027, also outside its store. Google Play takes only `.aab` files, which the
export does not make.

**M7: Field combat.** Separate scene, both city-time settings, battlefield editor.

*Built.* A battle can be led on a **battlefield**: a map of its own, painted in the Studio
with the same tools as the town's, with an entrance for the defenders, landings for the
attackers, and numbered places where the town's walls and towers stand. The adventure says
how battles are fought, and any invasion or march can say otherwise. One that names no
battlefield gets the one meant for the ground its attackers land on. The player selects
squads, sends them, and gives them a **formation**, which is a set of numbers the creator
chose: width, harm done, harm borne ahead and from the sides, and speed. High ground helps by
as much as the creator says. The town waits, or goes on at the share of its speed that the
creator sets, and the player can go back and forth between the two. Captains can lead
instead. A save holds both. *The Black Sails* leads its fleet's landing and its march on
Melaina this way, and a test makes both battlefields in the Studio's window.

*Kept simple on purpose:* the squad is what is commanded, one to a tile; there is no
building, healing or reinforcement during a battle, and no fog.

**M8: A full game.** Info panels, story scenes, sound and voices. Agreed, with a
[plan of its own](2026-12-24-full-game.md).

## 9. Main risks

| Risk | Response |
|---|---|
| Scope: a game, an editor, a service and an exporter | Ship in order. M1 must be fun before M2 starts |
| Field combat is close to a second game | Last milestone. The shared contract means nothing waits for it |
| Bevy on phones and mobile web | M0 tests it before we commit |
| iOS problems found late, while the Mac is on its way | Run the iPhone test before M2. Build for iOS in CI until then |
| AI-generated art looks inconsistent or has unclear rights | Style guide, uniform baking, approval by eye, a source record per model. M1 can use placeholders |
| Resemblance to the original games | Original art, text, audio, names and interface |

## 10. Open questions

1. **Art and content licence:** the code is MIT. Decide whether that also covers
   our art and adventures. Needed before the repo goes public.
2. **Model generator:** TripoSG fits the RTX 5060 and its terms are clear. Still to
   settle: walkers, which need movement.
3. **Final name:** needed before a store listing or workshop launch.
