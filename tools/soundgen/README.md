# Sounds

The music and the sounds of the game's own adventures, made from sine waves and noise.
No recording and no model is involved, so there is no licence to keep to but the game's.

- `band.py` has the instruments: lyre, aulos, syrinx, horn, drum, wood and metal.
- `songs.py` has the six pieces of music, written as steps on a scale and beats.
- `noises.py` has a function for each of the other sounds.
- `wiring.json` tells which adventure entries get which sound, by the ids of those entries.

It needs Python with `numpy` and `soundfile`, and `ffmpeg`:

```
python tools/soundgen/make.py tools/soundgen/wiring.json adventures/sounds \
  $(ls adventures/*.json | grep -v empty)
```

This makes all of them within a few seconds, writes them to the folder, and gives each
adventure those that it has a use for. **It replaces the sounds, music and moments of the
adventures it is given**, so change `wiring.json` rather than those of a shipped one.

Creators need none of this. The Studio takes any sound in the format Ogg Vorbis, and
offers these as well.
