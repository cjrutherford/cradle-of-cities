#!/usr/bin/env bash
# Usage: run.sh LIST.json OUT_DIR [name ...]
# With names, only those are painted. A picture made "from" another one needs
# that one in OUT_DIR or among the names.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
host="${MODELGEN_HOST:-shangrila}"
dir=/mnt/toshiba/jank-triposg
id="job-$(date +%s)-$$"
list="$1" out="$2"
shift 2
for name in "$@"; do
  [[ "$name" =~ ^[a-z0-9-]+$ ]] || { echo "not a picture name: $name" >&2; exit 1; }
done
mkdir -p "$out"

free="$(ssh "$host" nvidia-smi --query-gpu=memory.free --format=csv,noheader,nounits)"
need="${PICTUREGEN_NEEDS:-4500}" # MiB. 3100 is enough for pictures of 768 pixels.
if [ "$free" -lt "$need" ]; then
  echo "Only $free MiB of the graphics card is free; $need are needed." >&2
  exit 1
fi

ssh "$host" "mkdir -p $dir/pictures/out/$id"
scp -q "$here/generate.py" "$host:$dir/pictures/"
scp -q "$list" "$host:$dir/pictures/in/$id.json"
compgen -G "$out/*.png" >/dev/null && scp -q "$out"/*.png "$host:$dir/pictures/out/$id/"
ssh "$host" "docker run --rm --name jank-pictures-$id --gpus all \
  --memory 8g --memory-swap 8g --cpus 6 --cap-drop ALL \
  --security-opt no-new-privileges --user 1000:1000 --network none \
  -e HOME=/work/pictures/home -e USER=painter -e HF_HUB_OFFLINE=1 -e USE_HUB_KERNELS=NO \
  -e PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True \
  -v $dir:/work python:3.11-slim /work/pictures/venv/bin/python \
  /work/pictures/generate.py /work/pictures/in/$id.json /work/pictures/out/$id $*" || failed=1
# What was finished before a failure is still good.
scp -q "$host:$dir/pictures/out/$id/*.png" "$out/"
exit "${failed:-0}"
