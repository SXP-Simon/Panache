#!/bin/sh
# compat.sh PANACHE_ROOT HANDWRITING_CORE_RLIB OUT [EDITS_FROM_RELATIVE_TO_OUT]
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
rustc --edition=2024 -L "dependency=$dir" -L "dependency=$dir/deps" --extern "handwriting_core=$library" "$here/compat.rs" -o "$tmp/generate"
(cd "$out"; "$tmp/generate" "$repo" ${4:+"$4"} >result.txt)
