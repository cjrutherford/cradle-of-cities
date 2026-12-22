"""Store the weights at half precision, the form they are used in: half the disk
reads and half the memory while loading. Runs in the container; see README.md."""
import json, os, shutil

import torch
from safetensors.torch import save_file

src, out = "/work/weights/TripoSG", "/work/weights/TripoSG-half"
part = out + ".part"
shutil.rmtree(part, ignore_errors=True)
shutil.copytree(src, part, ignore=shutil.ignore_patterns("*.safetensors", ".cache"))
types = {"F32": torch.float32, "F16": torch.float16}
for folder, _, names in os.walk(src):
    for name in (n for n in names if n.endswith(".safetensors")):
        tensors = {}
        # Front to back, because the server's disk is slow at anything else.
        with open(os.path.join(folder, name), "rb") as f:
            header = json.loads(f.read(int.from_bytes(f.read(8), "little")))
            header.pop("__metadata__", None)
            for key, info in sorted(header.items(), key=lambda kv: kv[1]["data_offsets"][0]):
                start, end = info["data_offsets"]
                tensor = torch.frombuffer(bytearray(f.read(end - start)), dtype=types[info["dtype"]])
                tensors[key] = tensor.reshape(info["shape"]).half().clone()
        target = os.path.join(part, os.path.relpath(folder, src), name)
        save_file(tensors, target, metadata={"format": "pt"})
        print("halved", os.path.relpath(target, part), len(tensors), flush=True)
os.replace(part, out)
