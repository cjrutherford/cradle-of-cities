#!/bin/sh
# Runs inside python:3.11-slim with /work mounted. See README.md.
set -eu
cd /work
[ -d venv ] || python -m venv venv
. venv/bin/activate
pip install -q torch==2.11.0 torchvision --index-url https://download.pytorch.org/whl/cu128
pip install -q diffusers==0.43.0 "transformers[torch]==5.27.1" bitsandbytes==0.51.0 accelerate safetensors
cat > fetch.py <<'P'
from huggingface_hub import snapshot_download
# The single-file copy of the transformer and the sample pictures are not needed.
snapshot_download("black-forest-labs/FLUX.2-klein-4B",
                  revision="e7b7dc27f91deacad38e78976d1f2b499d76a294",
                  local_dir="weights", ignore_patterns=["flux-2-klein-4b.safetensors", "*.jpg"])
P
# Downloads resume, so a dropped connection only costs the retry.
tries=0
until python fetch.py; do
  tries=$((tries + 1))
  [ "$tries" -lt 6 ] || exit 1
  sleep 20
done
pip freeze > requirements.lock
echo INSTALL_DONE
