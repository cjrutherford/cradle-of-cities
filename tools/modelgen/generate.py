"""Image to untextured GLB with TripoSG. Runs in the container; see README.md."""
import glob, json, sys, time, types

W = "/work"
versions = json.load(open(f"{W}/versions.json"))
sys.path.insert(0, f"{W}/{versions['dir']}")
# TripoSG imports diso (non-commercial) at load time but only its flash decoder
# uses it. We use the other decoder, so an empty stand-in is enough.
stub = types.ModuleType("diso")
stub.DiffDMC = None
sys.modules["diso"] = stub

import numpy as np
import torch
import trimesh
from PIL import Image
from rembg import new_session, remove
from triposg.pipelines.pipeline_triposg import TripoSGPipeline

src, out, faces = sys.argv[1], sys.argv[2], int(sys.argv[3])
steps = int(sys.argv[4]) if len(sys.argv) > 4 else 50
seed = int(sys.argv[5]) if len(sys.argv) > 5 else 42

# Cut out the subject and centre it on white, as TripoSG expects.
cut = remove(Image.open(src).convert("RGB"), session=new_session("u2net"))
cut = cut.crop(cut.getchannel("A").point(lambda a: 255 * (a > 20)).getbbox())
side = int(max(cut.size) * 1.2)
img = Image.new("RGB", (side, side), "white")
img.paste(cut, ((side - cut.width) // 2, (side - cut.height) // 2), cut)
img.save(out.rsplit(".", 1)[0] + "-input.png")

t = time.time()


class OneAtATime(TripoSGPipeline):
    """Shares the GPU: the encoder and the decoder are there only while in use.
    See `stream` for the transformer."""

    _execution_device = property(lambda self: torch.device("cuda"))

    def use(self, name):
        if getattr(self, "in_use", None) == name:
            return
        for other in ("image_encoder_dinov2", "vae"):
            getattr(self, other).to("cuda" if other == name else "cpu")
        torch.cuda.empty_cache()
        self.in_use = name


def stream(block):
    """Puts a block's weights on the GPU only while it runs."""
    tensors = [*block.parameters(), *block.buffers()]
    kept = [t.data.pin_memory() for t in tensors]

    def place(on_gpu):
        for tensor, home in zip(tensors, kept):
            tensor.data = home.to("cuda", non_blocking=True) if on_gpu else home

    place(False)
    block.register_forward_pre_hook(lambda *_: place(True))
    block.register_forward_hook(lambda *_: place(False))


weights = f"{W}/weights/TripoSG-half"
# Reading front to back first is far quicker on a spinning disk than letting the
# loader jump around.
for file in glob.glob(f"{weights}/*/*.safetensors"):
    with open(file, "rb") as f:
        while f.read(1 << 24):
            pass
pipe = OneAtATime.from_pretrained(weights, torch_dtype=torch.float16)
# Loading halves the weights but not the tables the models compute for themselves.
pipe.to(torch.float16)
for name in ("image_encoder_dinov2", "transformer"):
    getattr(pipe, name).register_forward_pre_hook(lambda *_, name=name: pipe.use(name))
decode = pipe.vae.decode


def decode_on_gpu(*args, **kwargs):
    pipe.use("vae")
    return decode(*args, **kwargs)


pipe.vae.decode = decode_on_gpu
# The transformer needs 2.7 GB whole. Its blocks hold nearly all of that.
for name, part in pipe.transformer.named_children():
    if name == "blocks":
        for block in part:
            stream(block)
    else:
        part.to("cuda")
print(f"loaded in {time.time() - t:.0f}s", flush=True)
t = time.time()
v, f = pipe(
    image=img,
    generator=torch.Generator("cuda").manual_seed(seed),
    num_inference_steps=steps,
    use_flash_decoder=False,
).samples[0]
mesh = trimesh.Trimesh(v.astype(np.float32), np.ascontiguousarray(f))
full = len(mesh.faces)
if full > faces:
    mesh = mesh.simplify_quadric_decimation(face_count=faces)
mesh.export(out)
peak = torch.cuda.max_memory_reserved() / 2**30
print(f"DONE {out} faces={full}->{len(mesh.faces)} seconds={time.time() - t:.0f} vram_peak={peak:.2f}GiB")
