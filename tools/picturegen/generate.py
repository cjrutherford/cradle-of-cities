"""Paints the pictures in a list. Runs inside the container; see README.md.

Usage: generate.py LIST.json OUT_DIR [name ...]

The text encoder and the painter do not fit in 8 GB together, so every
description is encoded first, and only then is the painter loaded.
"""

import gc
import json
import sys
import time
from pathlib import Path

import torch
from diffusers import AutoencoderKLFlux2, BitsAndBytesConfig, Flux2KleinPipeline, Flux2Transformer2DModel
from PIL import Image
from transformers import BitsAndBytesConfig as TextConfig
from transformers import Qwen3ForCausalLM

WEIGHTS = "/work/pictures/weights"
HALF = torch.bfloat16
SMALL = dict(load_in_4bit=True, bnb_4bit_quant_type="nf4", bnb_4bit_compute_dtype=HALF)

started = time.time()


def say(text):
    peak = torch.cuda.max_memory_allocated() / 2**30
    print(f"{time.time() - started:6.0f} s  {peak:.1f} GiB  {text}", flush=True)


def sources(picture):
    """Names of the pictures this one starts from."""
    source = picture.get("from", [])
    return [source] if isinstance(source, str) else source


def in_order(pictures, wanted, out):
    """The wanted pictures. Those they start from come earlier or exist already."""
    known = {}
    for picture in pictures:
        missing = [s for s in sources(picture) if s not in known and not (out / f"{s}.png").exists()]
        if picture["name"] in known or missing:
            sys.exit(f"{picture['name']}: named twice, or drawn from a later picture")
        known[picture["name"]] = picture
    if missing := set(wanted) - set(known):
        sys.exit(f"not in the list: {', '.join(sorted(missing))}")
    return [p for p in pictures if not wanted or p["name"] in wanted]


def main():
    listing = json.loads(Path(sys.argv[1]).read_text())
    out = Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    pictures = in_order(listing["pictures"], sys.argv[3:], out)
    size = listing.get("size", 1024)

    encoder = Qwen3ForCausalLM.from_pretrained(
        WEIGHTS, subfolder="text_encoder", quantization_config=TextConfig(**SMALL),
        dtype=HALF, device_map={"": 0})
    pipe = Flux2KleinPipeline.from_pretrained(WEIGHTS, text_encoder=encoder, transformer=None, vae=None)
    say("text encoder loaded")
    described = {}
    with torch.no_grad():
        for picture in pictures:
            style = listing["restyle" if picture.get("from") else "style"]
            text = f"{picture['prompt']} {style}"
            described[picture["name"]] = pipe.encode_prompt(text, device="cuda")[0].cpu()
    del pipe, encoder
    gc.collect()
    torch.cuda.empty_cache()

    painter = Flux2Transformer2DModel.from_pretrained(
        WEIGHTS, subfolder="transformer", quantization_config=BitsAndBytesConfig(**SMALL),
        torch_dtype=HALF, device_map={"": 0})
    vae = AutoencoderKLFlux2.from_pretrained(WEIGHTS, subfolder="vae", torch_dtype=HALF).to("cuda")
    # In pieces, which takes far less memory than a whole picture at once.
    vae.enable_tiling()
    vae.tile_sample_min_size, vae.tile_latent_min_size = 384, 48
    vae.enable_slicing()
    pipe = Flux2KleinPipeline.from_pretrained(
        WEIGHTS, text_encoder=None, tokenizer=None, transformer=painter, vae=vae)
    pipe.set_progress_bar_config(disable=True)
    say("painter loaded")
    for picture in pictures:
        start = [Image.open(out / f"{s}.png").convert("RGB") for s in sources(picture)]
        image = pipe(
            image=start or None,
            prompt_embeds=described[picture["name"]].to("cuda"),
            height=size, width=size, num_inference_steps=4, guidance_scale=1.0,
            generator=torch.Generator("cuda").manual_seed(picture["seed"]),
        ).images[0]
        image.save(out / f"{picture['name']}.png")
        say(picture["name"])


main()
