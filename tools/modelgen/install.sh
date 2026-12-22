#!/bin/sh
# Runs inside python:3.11-slim with /work mounted and halve.py in it. See README.md.
# Deliberately leaves out diso (CC BY-NC) and BRIA RMBG-1.4 (own licence).
set -eu
cd /work
python -m venv venv
. venv/bin/activate
pip install -q torch==2.7.1 torchvision==0.22.1 --index-url https://download.pytorch.org/whl/cu128
pip install -q "numpy<2" "diffusers<0.36" "transformers<5" accelerate einops huggingface_hub \
  opencv-python-headless trimesh omegaconf scikit-image scipy peft jaxtyping typeguard \
  fast-simplification "rembg[cpu]" safetensors
# Downloads resume, so a dropped connection only costs the retry.
cat > fetch.py <<'P'
import io, json, tarfile, urllib.request
from huggingface_hub import HfApi, snapshot_download
sha = json.load(urllib.request.urlopen("https://api.github.com/repos/VAST-AI-Research/TripoSG/commits/main"))["sha"]
data = urllib.request.urlopen(f"https://codeload.github.com/VAST-AI-Research/TripoSG/tar.gz/{sha}").read()
tarfile.open(fileobj=io.BytesIO(data)).extractall("src", filter="data")
rev = HfApi().model_info("VAST-AI/TripoSG").sha
snapshot_download("VAST-AI/TripoSG", revision=rev, local_dir="weights/TripoSG")
json.dump({"code": sha, "weights": rev, "dir": f"src/TripoSG-{sha}"}, open("versions.json", "w"))
print(open("versions.json").read())
P
tries=0
until python fetch.py; do
  tries=$((tries + 1))
  [ "$tries" -lt 6 ] || exit 1
  sleep 20
done
python halve.py
pip freeze > requirements.lock
echo INSTALL_DONE
