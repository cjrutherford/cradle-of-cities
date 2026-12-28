# Pictures of buildings

Makes the game's sheet, `pictures/greek.png`. The painter is
[FLUX.2 klein 4B](https://huggingface.co/black-forest-labs/FLUX.2-klein-4B)
(Apache 2.0) and the models come from TripoSG (MIT) through `tools/modelgen`.
`first-city.json` lists what the first game uses: what each
building looks like, and one style for all of them. A picture can be made `from`
an earlier one, so that a house stays the same house as it grows.

```sh
tools/picturegen/run.sh tools/picturegen/first-city.json pictures/            # all
tools/picturegen/run.sh tools/picturegen/first-city.json pictures/ granary    # one
```

The shipped military and watch artwork uses ImageGen sheets made from the local
reference paintings. It occupies rows 3428 onward in `pictures/greek.png`.
The four painted turns per building and the four steps per heading for each
figure are indexed in `pictures/greek.json`. The two left/right pairs of
headings share mirrored poses. The older clay recipe below does not include
these additions. Bake into `dist/` and transfer only the sprites you want to
replace, keeping the atlas rectangles, stands and feet together.

The reference manifests are `black-sails.json` and `soldiers.json`, with two
variants per subject (`-b`). The queue paints whatever is missing from
`dist/pictures` when nobody else is using the graphics card. It never stops anything
to make room, and can be started again at any time:

```sh
tools/picturegen/queue.sh        # now, if the card is free
tools/picturegen/queue.sh 8      # or wait for it for up to 8 hours
```

From pictures to the sheet in the game, with four real sides:

```sh
# 1. A front view of each building, and a model of each view.
tools/picturegen/run.sh tools/picturegen/first-city.json dist/pictures/
tools/modelgen/run.sh dist/pictures/granary.png dist/models/granary.glb 20000    # and so on
# 2. Grey clay from four sides: large to paint on, and at the game's size.
cp tools/picturegen/*-pack.json dist/models/
cargo run --release -p baker -- dist/models/large-pack.json dist/models/large
cargo run --release -p baker -- dist/models/greek-pack.json dist/models/greek
# 3. Every side painted, then put in the places of the clay.
python3 tools/picturegen/turns.py split dist/models/large tools/picturegen/first-city.json dist/sides
tools/picturegen/run.sh dist/sides/turns.json dist/sides
python3 tools/picturegen/turns.py join dist/models/greek dist/sides dist/greek
# If a plot came out leaning, so that its lower edges do not follow the tile lines:
python3 tools/picturegen/level.py dist/greek olive-grove
# 4. Where each one meets the ground, so that the game stands it on its tiles.
python3 tools/picturegen/stand.py dist/greek dist/stands.png
```

A generated model that leans gets `"level": true` in both packs, and `join` closes holes
in roofs and walls. `"cut": 0.4` throws away the lowest 40% of a model's height, for one
that has scraps of the picture's shadow hanging under the ground. `"tilt": [x, z]` in degrees sets one upright that has no flat
underside to rest on. If a model has a lump under it, another seed (the last argument of
`tools/modelgen/run.sh`) often makes a clean one: the theatre and the pasture use 43.

A side that came out badly can be painted again by naming it (`granary-turn-2`) after
changing its `seed` in `dist/sides/turns.json`. Loading takes 5 to 7 minutes and a
picture about 11 seconds, so paint many in one run.

It is installed on Shangri-La in `/mnt/toshiba/jank-triposg/pictures` by
`install.sh` and runs in a throwaway container without network, capped at 8 GB of
memory and 6 CPUs. Nothing stays running. It needs 4.5 GB of the graphics card, and
says so if something else is using it.

# Pictures of ground

The shipped `pictures/ground.png` includes a later painted pass for grass,
meadow, stony ground, road, forest, water and wildflowers. These 512 px
squares came from ImageGen texture atlases with opposite edges crossfaded
for tiling. Wildflowers share the grass margins so the two can meet at any
eight-tile patch boundary. Keep those margins identical when repainting.
The original recipe below will replace them. Build into `dist/` first and copy only the
cells you intend to change, using the coordinates in `pictures/ground.json`.
The game shades these built-in surfaces at map corners in `app/src/draw.rs`.
Custom terrain pictures keep their own colours.

`grounds.json` lists the ground, road and hillside pictures of the first game. They
are square and seen from straight above. `grounds.py` evens out their light and cuts
them so that they repeat without a seam:

```sh
tools/picturegen/run.sh tools/picturegen/grounds.json dist/ground-chosen
python3 tools/picturegen/grounds.py tools/picturegen/grounds.json dist/ground-chosen dist/ground
```

A picture covers 8 by 8 tiles and then repeats. `repeat` puts it in that space more
than once, for smaller stones or finer grass, and `colour` moves it towards a colour.
Which terrain, road and hillside uses which picture is written in the adventure and
chosen in the Studio, as are pictures a creator brings.

## Civic buildings

The shipped Greek atlas includes a manually appended strip starting at y = 3992.
It holds the fire station, architects' office, infirmary, gymnasium, academy and
stadium. Each uses an original illustration and its horizontal mirror, repeated
for the opposite rotations. Preserve the strip and its six building entries in
`pictures/greek.json` when rebuilding the atlas. The model baker does not
recreate them.

## Egyptian buildings

Run this from the repository root on a machine with OpenGL 3.3 and EGL.

```sh
uv run --python 3.12 --with numpy --with pillow --with moderngl tools/picturegen/nile.py
```

The script reads the building footprints and housing levels from
`adventures/nile.json`. It builds the models in tile units and renders four
orthographic views into `pictures/nile.png` with rectangles in
`pictures/nile.json`. The game loads those files directly. The OpenGL tools
are only needed when rebuilding the artwork.

The near corner of each lot is at bottom center. Leave room above the roofs
for flags and palms. The three festival villa styles share one housing level.
The renderer chooses a style and direction from the lot coordinates so
turning the camera or reopening a town preserves each building's appearance.

The same bake reads the walker roles from the Nile adventure. Each figure
has eight frames in each of four directions. The renderer advances one
stride per 0.6 tiles and anchors the pose between the feet. Add a new
role to the model script and the adventure together. The bake checks that
the entire figure and its equipment fit inside each frame.

## China and Mesopotamia

From the repository root, regenerate the Han and Sumer building turns and
walker cycles, then the six story landscapes. The landscapes use ImageMagick.

```sh
uv run --with numpy --with pillow --with moderngl tools/picturegen/river_cities.py
python3 tools/picturegen/river_panels.py
```
