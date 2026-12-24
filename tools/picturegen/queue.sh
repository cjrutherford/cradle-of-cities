#!/usr/bin/env bash
# Paints whatever the lists still lack, when nobody else needs the graphics card.
# Usage: queue.sh [hours to wait for the card, 0 by default]
#
# It never stops anything to make room. Finished pictures stay, so it can be
# started again at any time and goes on with the rest. Delete a picture, or give
# it another seed and delete it, to have it painted again.
set -uo pipefail
cd "$(dirname "$0")/../.."
out=dist/pictures
host="${MODELGEN_HOST:-shangrila}"
until=$(($(date +%s) + ${1:-0} * 3600))
lists=(black-sails soldiers)

exec 9>"${TMPDIR:-/tmp}/jank-painting-queue"
flock -n 9 || { echo "The queue is running already."; exit 1; }

lacks() {
  python3 - "tools/picturegen/$1.json" "$out" <<'PY'
import json, pathlib, sys
for picture in json.load(open(sys.argv[1]))["pictures"]:
    if not pathlib.Path(sys.argv[2], picture["name"] + ".png").exists():
        print(picture["name"])
PY
}

# Nobody has worked on it lately, and there is room.
is_free() {
  local free busy
  IFS=', ' read -r free busy < <(ssh -o BatchMode=yes -o ConnectTimeout=10 "$host" \
    nvidia-smi --query-gpu=memory.free,utilization.gpu --format=csv,noheader,nounits)
  [ "${free:-0}" -ge "${PICTUREGEN_NEEDS:-4500}" ] && [ "${busy:-100}" -lt 20 ]
}

for list in "${lists[@]}"; do
  mapfile -t names < <(lacks "$list")
  echo "$list: ${#names[@]} to paint"
  [ "${#names[@]}" -eq 0 ] && continue
  until is_free; do
    if [ "$(date +%s)" -ge "$until" ]; then
      echo "The graphics card is in use. Nothing was stopped; try again later."
      exit 75
    fi
    sleep 300
  done
  tools/picturegen/run.sh "tools/picturegen/$list.json" "$out" "${names[@]}" || exit 1
done
echo "Everything is painted. Choose from $out, and go on with step 1 in the README."
