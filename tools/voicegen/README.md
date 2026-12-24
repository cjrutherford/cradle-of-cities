# Voices

Speech for the story and for people in the streets, made by
[Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) (Apache-2.0, revision
`f3ff3571791e39611d31c381e3a41a3af07b4987`). It runs on the processor alone.

`casting.json` lists each role, the voices that audition for it, and a line to read.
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
