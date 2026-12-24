"""Speaks a few lines by several voices each, so that one can be chosen by ear.

    python audition.py casting.json MODEL_FOLDER OUT_FOLDER [role…]

Each role becomes one file, in which each voice first says its number.
"""

import json
import subprocess
import sys
from pathlib import Path

import numpy as np
import soundfile
import torch
from kokoro import KModel, KPipeline

RATE = 24000


def main(casting, model, out, *only):
    casting, model, out = json.loads(Path(casting).read_text("utf-8")), Path(model), Path(out)
    out.mkdir(parents=True, exist_ok=True)
    torch.set_num_threads(3)
    net = KModel("hexgrad/Kokoro-82M", str(model / "config.json"), str(model / "kokoro-v1_0.pth")).eval()
    pipes = {
        lang: KPipeline(lang_code=lang, repo_id="hexgrad/Kokoro-82M", model=net)
        for lang in {v[0] for r in casting["roles"].values() for v in r["voices"]}
    }
    for lang, pipe in pipes.items():
        # A spelling for speaking goes in as sounds, beside the written name.
        pipe.g2p.lexicon.golds.update(casting.get("sounds", {}))
    for name, role in casting["roles"].items():
        if only and name not in only:
            continue
        parts = []
        for number, voice in zip(("One.", "Two.", "Three.", "Four."), role["voices"]):
            pack = str(model / "voices" / f"{voice}.pt")
            for text, rest in ((number, 0.5), (role["text"], 1.2)):
                for said in pipes[voice[0]](text, voice=pack, speed=role.get("speed", 1.0)):
                    if number == "One." and text != number:
                        print(name, said.phonemes, flush=True)
                    parts.append(said.audio.numpy())
                parts.append(np.zeros(int(RATE * rest), np.float32))
        wav = out / f"{name}.wav"
        soundfile.write(wav, np.concatenate(parts), RATE)
        level = "loudnorm=I=-18:TP=-2,aresample=24000"
        for end, how in (("mp3", ["-b:a", "96k"]),):
            subprocess.run(
                ["ffmpeg", "-v", "error", "-y", "-i", wav, "-af", level, *how, out / f"{name}.{end}"],
                check=True,
            )
        wav.unlink()


main(*sys.argv[1:])
