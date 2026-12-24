"""Makes the game's music and sounds, and gives them to adventures.

    python make.py wiring.json SOUNDS_FOLDER adventure.json…

Everything is computed here, so nobody else has a right to it. `wiring.json`
tells what is heard when. An adventure gets the sounds that it has a use for.
Whatever sounds it had before are replaced, so leave out those with their own.
"""

import json
import subprocess
import sys
import tempfile
import zlib
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
import soundfile

import noises
import songs
from band import RATE, room

PEAK = 0.85


def fnv(data):
    h = 0xCBF29CE484222325
    for b in data:
        h = (h ^ b) * 0x100000001B3 & 0xFFFFFFFFFFFFFFFF
    return h


def level(sound, loud):
    """So that its loudest half second is as loud as that."""
    n = RATE // 2
    power = np.concatenate([[0.0], np.cumsum((sound**2).reshape(len(sound), -1).mean(axis=1))])
    most = (power[n:] - power[:-n]).max() / n if len(sound) > n else power[-1] / n
    sound = sound * loud / np.sqrt(most)
    # Rounds off what is still too loud, instead of making all of it quieter.
    over = np.abs(sound) > PEAK * 0.7
    top = PEAK * 0.7 + PEAK * 0.3 * np.tanh((np.abs(sound) - PEAK * 0.7) / (PEAK * 0.3))
    return np.where(over, np.sign(sound) * top, sound)


def joined(sound, over=1.0):
    """Its last second fades into its first, so that it can go on for ever."""
    n = int(over * RATE)
    part = np.linspace(0, np.pi / 2, n)
    out = sound[:-n].copy()
    out[:n] = out[:n] * np.sin(part) + sound[-n:] * np.cos(part)
    return out


def ogg(sound, quality):
    with tempfile.TemporaryDirectory() as folder:
        wav, out = Path(folder) / "a.wav", Path(folder) / "a.ogg"
        soundfile.write(wav, sound, RATE)
        subprocess.run(
            ["ffmpeg", "-v", "error", "-i", wav, "-c:a", "libvorbis", "-q:a", str(quality)]
            + ["-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", out],
            check=True,
        )
        return out.read_bytes()


def make(id):
    # The same every time, whatever else is made.
    rng = np.random.default_rng(zlib.crc32(id.encode()))
    if id in songs.ALL:
        name, song = songs.ALL[id]
        sound = level(room(rng, song(), 1.9, 0.22), 0.11)
        used = np.flatnonzero(np.abs(sound).max(axis=1) > 0.002)[-1]
        end = np.clip((used - np.arange(used)) / RATE, 0, 1)[:, None]
        return id, name, ogg(sound[:used] * end, 0)
    name, loud, loop, noise = noises.ALL[id]
    sound = noise(rng)
    if loop:
        sound = joined(sound)
    else:
        sound = room(rng, sound, 0.9, 0.12).mean(axis=1)
        used = np.flatnonzero(np.abs(sound) > np.abs(sound).max() * 0.004)[-1]
        sound = sound[:used] * np.clip((used - np.arange(used)) / RATE * 20, 0, 1)
    return id, name, ogg(level(sound, loud), 2)


def after(thing, field, value, *before):
    """The same with this field, behind those that come before it."""
    old = {k: v for k, v in thing.items() if k != field}
    place = max((i + 1 for i, k in enumerate(old) if k in before), default=len(old))
    items = list(old.items())
    thing.clear()
    thing.update(items[:place] + ([(field, value)] if value else []) + items[place:])


def named(name):
    """The id that the Studio gives to a sound with this name."""
    return "-".join("".join(c if c.isalnum() else " " for c in name.lower()).split())


def wire(adventure, wiring, files):
    used = {}

    def use(id):
        name, file = files[id]
        used[named(name)] = {"id": named(name), "name": name, "file": file}
        return named(name)

    chapters = {c["id"] for c in adventure.get("chapters", [])}
    # In the order that the game writes them.
    music = []
    for m in wiring["music"]:
        if m.get("chapter") is None or m["chapter"] in chapters:
            music.append({**m, "sound": use(m["sound"])})
    cues = [{"on": on, "sound": use(id)} for on, id in wiring["cues"].items()]
    for kind, sounds in wiring["things"].items():
        for thing in adventure.get(kind, []):
            id = sounds.get(thing["id"])
            after(thing, "sound", id and use(id))
    whole = list(adventure)
    first = [k for k in whole[: whole.index("map")] if k not in ("sounds", "music", "cues")]
    after(adventure, "sounds", [used[id] for id in sorted(used)], *first)
    after(adventure, "music", music, "sounds")
    after(adventure, "cues", cues, "music")


def main(wiring, folder, *adventures):
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    wiring = json.loads(Path(wiring).read_text("utf-8"))
    files = {}
    with ProcessPoolExecutor(8) as pool:
        for id, name, bytes in pool.map(make, [*songs.ALL, *noises.ALL]):
            files[id] = (name, f"{fnv(bytes):016x}.ogg")
            (folder / files[id][1]).write_bytes(bytes)
            print(id, len(bytes), files[id][1])
    given = set()
    for path in map(Path, adventures):
        before = path.read_text("utf-8")
        adventure = json.loads(before)
        wire(adventure, wiring, files)
        given |= {s["file"] for s in adventure["sounds"]}
        after = json.dumps(adventure, indent=2, ensure_ascii=False)
        path.write_text(after + "\n" * before.endswith("\n"), "utf-8")
    for old in folder.glob("*.ogg"):
        if old.name not in given:
            print("not used", old.name, [i for i, f in files.items() if f[1] == old.name])
            old.unlink()
    left = list(folder.glob("*.ogg"))
    print(len(left), "sounds,", sum(f.stat().st_size for f in left), "bytes")


if __name__ == "__main__":
    main(*sys.argv[1:])
