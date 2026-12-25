#!/usr/bin/env bash
# 从已编译的 Panache handwriting-core 库重建同一份试笔材料。
# 先将 WriterStudio 0.4.5 目录加入 PYTHONPATH，安装 Pillow、fontTools 和 Noto Sans CJK。
set -euo pipefail
if [[ $# != 3 ]]; then
    echo "用法：bash reproduce.sh PANACHE_ROOT LIBHANDWRITING_CORE_RLIB NEW_DIR" >&2
    exit 1
fi
repo=$1
lib=$2
out=$3
src=$(dirname "$0")
export PYTHONDONTWRITEBYTECODE=1
rustc --edition=2024 -L "dependency=$(dirname "$lib")" -L "dependency=$(dirname "$lib")/deps" --extern "handwriting_core=$lib" \
    "$src/sample.rs" -o "$out.generator"
"$(realpath "$out.generator")" "$repo" "$out"
python3 -B "$src/replay.py" "$repo" "$out"
cp "$src/input.txt" "$src/preset.json" "$out/"
