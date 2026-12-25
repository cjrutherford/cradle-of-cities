#!/usr/bin/env bash
# Publish a previously tested dist/web build, leaving the source checkout alone.
set -euo pipefail
cd "$(dirname "$0")/.."
site="$PWD/dist/web"
for file in index.html icon.png cover.png LICENCES.txt pkg/app.js pkg/app_bg.wasm; do
  test -s "$site/$file" || { echo "Missing $file. Run tools/build-web.sh first." >&2; exit 1; }
done
test -d "$site/pkg/snippets"
test "$(stat -c %s "$site/pkg/app_bg.wasm")" -lt 104857600 || {
  echo 'Wasm exceeds the GitHub file limit. Try SMALL=1 tools/build-web.sh.' >&2
  exit 1
}
revision=$(git rev-parse --short HEAD)
parent=()
remote=$(git ls-remote origin refs/heads/gh-pages)
if [[ -n "$remote" ]]; then
  git fetch origin refs/heads/gh-pages
  parent=(-p "$(git rev-parse FETCH_HEAD)")
fi
# A separate index avoids publishing other files in dist or staging build output on main.
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export GIT_INDEX_FILE="$tmp/index"
git --work-tree="$site" add -f -- .nojekyll index.html icon.png cover.png LICENCES.txt pkg/app.js pkg/app_bg.wasm pkg/snippets
tree=$(git write-tree)
if [[ -n "$remote" && "$tree" == "$(git rev-parse 'FETCH_HEAD^{tree}')" ]]; then
  echo 'This build is already published.'
  exit 0
fi
commit=$(git commit-tree "$tree" "${parent[@]}" -m "Publish browser build from $revision")
git push origin "$commit:refs/heads/gh-pages"
