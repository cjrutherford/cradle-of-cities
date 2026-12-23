# 3D model generation

Turns one picture of a building into an untextured GLB, using
[TripoSG](https://github.com/VAST-AI-Research/TripoSG) (MIT code and weights).

It is installed on Shangri-La in `/mnt/toshiba/jank-triposg` and runs in a
throwaway container capped at 8 GB of memory and 6 CPUs. Nothing stays running.

```sh
tools/modelgen/run.sh picture.png model.glb 20000   # last number: triangle limit
```

The first building took 161 s to load, 83 s to generate and 2.3 GiB of GPU memory.

`install.sh` is the script that set it up, and `halve.py` then stored the weights at
half precision, because the full ones did not load in 8 GB. Two parts of the stock TripoSG setup
are left out on purpose: `diso` (CC BY-NC, non-commercial) and BRIA's RMBG-1.4
(its own licence). The slower built-in decoder and `rembg` with U2Net replace them.

To remove it all, delete `/mnt/toshiba/jank-triposg` on the server.

# Figures that walk

`walk.py` colours a still figure from a picture of its front and one of its back, puts
bones in it and adds a walk. The colours are on the model, so they stay in place from
step to step. `tools/picturegen/walkers.json` lists the pictures of the first game's
walkers, and `figures.json` where their legs and arms begin and how they swing.

```sh
tools/picturegen/run.sh tools/picturegen/walkers.json dist/walkers
tools/modelgen/run.sh dist/walkers/settler.png dist/walkers/settler.glb 40000
python3 tools/modelgen/walk.py tools/modelgen/figures.json settler dist/walkers/settler.glb \
  dist/walkers/settler.png dist/walkers/settler-back.png dist/models/walk-settler.glb
```

The `walkers` in `tools/picturegen/greek-pack.json` then put them on the game's sheet.
