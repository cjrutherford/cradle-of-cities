#!/usr/bin/env bash
# Usage: run.sh picture.png model.glb [max triangles] [steps] [seed]
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
host="${MODELGEN_HOST:-shangrila}"
dir=/mnt/toshiba/jank-triposg
id="job-$(date +%s)-$$"
scp -q "$here/generate.py" "$host:$dir/"
scp -q "$1" "$host:$dir/in/$id.png"
ssh "$host" "docker run --rm --name jank-triposg-$id --gpus all \
  --memory 8g --memory-swap 8g --cpus 6 --cap-drop ALL \
  --security-opt no-new-privileges --user 1000:1000 --network ${MODELGEN_NET:-none} \
  -e HOME=/work/home -e U2NET_HOME=/work/weights/u2net -e NUMBA_CACHE_DIR=/tmp \
  -e PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True \
  -v $dir:/work python:3.11-slim /work/venv/bin/python /work/generate.py \
  /work/in/$id.png /work/out/$id.glb ${3:-20000} ${4:-50} ${5:-42}"
scp -q "$host:$dir/out/$id.glb" "$2"
scp -q "$host:$dir/out/$id-input.png" "${2%.*}-input.png"
