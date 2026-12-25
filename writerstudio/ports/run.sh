#!/bin/sh
# run.sh PANACHE_ROOT HANDWRITING_CORE_RLIB OUT [generate|stress]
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
rustc --edition=2024 -L "dependency=$dir" -L "dependency=$dir/deps" --extern "handwriting_core=$library" "$here/${4:-generate}.rs" -o "$tmp/generate"
(cd "$out"; "$tmp/generate" "$repo" >result.txt)
