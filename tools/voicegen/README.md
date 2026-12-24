# Voices

Speech for the story and for people in the streets, made by
[Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) (Apache-2.0, revision
`f3ff3571791e39611d31c381e3a41a3af07b4987`). It runs on the processor alone.

`casting.json` lists each role, the voices that auditioned for it, a line to read, and
the voice that was `chosen`. `walkers` tells who speaks for a walker; the others in the
street all have the voice of `street`, and `silent` ones have none.
`sounds` in it gives a word its sounds, for names that are spoken wrongly.

```
uv venv --python 3.12 env
uv pip install --python env/bin/python --index https://download.pytorch.org/whl/cpu \
  --index-strategy unsafe-best-match torch==2.8.0+cpu kokoro==0.9.4 soundfile pip
```

Newer versions of torch lack something that Kokoro's packages need. Put `config.json`,
`kokoro-v1_0.pth` and `voices/*.pt` of that revision in a folder, then:

```
env/bin/python tools/voicegen/audition.py tools/voicegen/casting.json MODEL OUT [role…]
```

This records whatever is new or has changed in the game's own adventures, and writes the
names of the recordings into them:

```
env/bin/python tools/voicegen/speak.py tools/voicegen/casting.json MODEL \
  adventures/voices adventures/*.json
```

Creators need none of this. The Studio takes any voice in the format Ogg Vorbis.
