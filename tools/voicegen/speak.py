"""Records what is written in adventures, each line by the voice of its role.

    python speak.py casting.json MODEL_FOLDER VOICES_FOLDER adventure.json…

Lines that were recorded before from the same words by the same voice stay as
they are. `made.json` beside the recordings tells how each of them was made.
Give all adventures at once: recordings that none of them uses are removed.
"""

import json
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
import soundfile
import torch
from kokoro import KModel, KPipeline

RATE = 24000
LOUD = 0.09  # of the parts that are not silent
PEAK = 0.85


def fnv(data):
    h = 0xCBF29CE484222325
    for b in data:
        h = (h ^ b) * 0x100000001B3 & 0xFFFFFFFFFFFFFFFF
    return h


def lines(adventure, casting):
    """Whatever can have a voice, its words, and who says them."""
    for scene in adventure.get("scenes", []):
        for page in scene["pages"]:
            yield page, page.get("speaker", "narrator")
    for chapter in adventure.get("chapters", []):
        yield chapter, "narrator"
    for walker in adventure["walkers"]:
        role = casting["walkers"].get(walker["id"], "street")
        for saying in walker.get("sayings", []):
            yield saying, role


def level(sound):
    """As loud as the others, however short it is."""
    steps = sound[: len(sound) // 480 * 480].reshape(-1, 480)
    loud = np.sqrt((steps**2).mean(axis=1))
    spoken = loud[loud > loud.max() * 0.1]
    gain = LOUD / np.sqrt((spoken**2).mean())
    return sound * min(gain, PEAK / np.abs(sound).max())


def main(casting, model, voices, *adventures):
    casting, model, voices = json.loads(Path(casting).read_text("utf-8")), Path(model), Path(voices)
    voices.mkdir(parents=True, exist_ok=True)
    torch.set_num_threads(6)
    net = KModel("hexgrad/Kokoro-82M", str(model / "config.json"), str(model / "kokoro-v1_0.pth")).eval()
    pipes = {}

    def record(role, text):
        voice, speed = casting["roles"][role]["chosen"], casting["roles"][role].get("speed", 1.0)
        if voice[0] not in pipes:
            pipes[voice[0]] = KPipeline(lang_code=voice[0], repo_id="hexgrad/Kokoro-82M", model=net)
            pipes[voice[0]].g2p.lexicon.golds.update(casting["sounds"])
        pack = str(model / "voices" / f"{voice}.pt")
        said = list(pipes[voice[0]](text, voice=pack, speed=speed))
        print(role, "".join(s.phonemes for s in said), flush=True)
        sound = level(np.concatenate([s.audio.numpy() for s in said]))
        with tempfile.TemporaryDirectory() as folder:
            wav, ogg = Path(folder) / "a.wav", Path(folder) / "a.ogg"
            soundfile.write(wav, sound, RATE)
            subprocess.run(
                ["ffmpeg", "-v", "error", "-i", wav, "-c:a", "libvorbis", "-q:a", "2"]
                + ["-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", ogg],
                check=True,
            )
            return ogg.read_bytes()

    book = voices / "made.json"
    old = json.loads(book.read_text("utf-8")) if book.exists() else {}
    made = {}
    known = {(m["voice"], m["speed"], m["says"]): file for file, m in old.items() if (voices / file).exists()}
    for path in map(Path, adventures):
        before = path.read_text("utf-8")
        adventure = json.loads(before)
        for line, role in lines(adventure, casting):
            line.pop("voice", None)
            text = line["text"]
            if role in casting["silent"] or not text.strip():
                continue
            who = casting["roles"][role]
            key = (who["chosen"], who.get("speed", 1.0), text)
            if key not in known:
                ogg = record(role, text)
                known[key] = f"{fnv(ogg):016x}.ogg"
                (voices / known[key]).write_bytes(ogg)
            made[known[key]] = {"voice": key[0], "speed": key[1], "says": text}
            line["voice"] = {"file": known[key], "says": text}
        after = json.dumps(adventure, indent=2, ensure_ascii=False)
        path.write_text(after + "\n" * before.endswith("\n"), "utf-8")
    book.write_text(json.dumps(made, indent=1, ensure_ascii=False, sort_keys=True) + "\n", "utf-8")
    for file in voices.glob("*.ogg"):
        if file.name not in made:
            file.unlink()
    print(len(made), "recordings,", sum((voices / f).stat().st_size for f in made), "bytes")


main(*sys.argv[1:])
