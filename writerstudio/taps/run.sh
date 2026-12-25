#!/bin/sh
# run.sh PANACHE_ROOT HANDWRITING_CORE_RLIB OUT
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo=$(CDPATH= cd -- "$1" && pwd)
library=$2
out=$3
test ! -e "$out"
mkdir "$out"
tmp=$(mktemp -d)
trap 'rm -f "$tmp/generate"; rmdir "$tmp"' EXIT
dir=$(dirname "$library")
rustc --edition=2024 -L "dependency=$dir" -L "dependency=$dir/deps" --extern "handwriting_core=$library" "$here/export.rs" -o "$tmp/generate"
(cd "$out"; "$tmp/generate" "$repo" >log)
# Keep old, known-bad projects as JSON fixtures, never as ready-to-open samples.
if [ "$(basename "$out")" = before ]; then
    for f in "$out"/*.wsproj; do mv "$f" "$f.json"; done
fi
