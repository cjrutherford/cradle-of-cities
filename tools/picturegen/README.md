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

The sheet in the game now is a quick one, made from the front views alone, so every
side of a building shows its front:

```sh
python3 tools/picturegen/fronts.py tools/picturegen/greek-pack.json dist/pictures pictures/greek
```

The full way from pictures to sheet, with four real sides:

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
python3 tools/picturegen/turns.py join dist/models/greek dist/sides pictures/greek
```

A side that came out badly can be painted again by naming it (`granary-turn-2`) after
changing its `seed` in `dist/sides/turns.json`. Loading takes 5 to 7 minutes and a
picture about 11 seconds, so paint many in one run.

It is installed on Shangri-La in `/mnt/toshiba/jank-triposg/pictures` by
`install.sh` and runs in a throwaway container without network, capped at 8 GB of
memory and 6 CPUs. Nothing stays running. It needs 4.5 GB of the graphics card, and
says so if something else is using it.
