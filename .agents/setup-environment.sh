#!/usr/bin/env bash
# 云端开发环境初始化脚本（幂等、非交互）。
# 由 .agents/environment.json 调用，用于对齐工具链版本并预准备系统与项目依赖。
set -euo pipefail

PROJECT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$PROJECT_ROOT"

RUST_VERSION="1.94.1"
FLUTTER_VERSION="3.47.5"
FLUTTER_DIR="${FLUTTER_HOME:-/opt/flutter}"
SYSTEM_PACKAGES=(
  clang
  cmake
  ninja-build
  pkg-config
  libgtk-3-dev
  poppler-utils
)

# 1. 移除 ~/.bashrc 中的非交互提前返回保护，确保非交互 shell 正常加载环境配置
sed -i '/case \$- in/,/esac/d' ~/.bashrc 2>/dev/null || true

# 2. 按需安装 Linux 桌面构建库与 PDF 处理工具
if ! dpkg -s "${SYSTEM_PACKAGES[@]}" >/dev/null 2>&1; then
  sudo DEBIAN_FRONTEND=noninteractive apt-get update -qq
  sudo DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    "${SYSTEM_PACKAGES[@]}"
fi

# 3. 对齐 Rust 工具链版本并确保 rustfmt / clippy 可用
if [[ "$(rustc --version 2>/dev/null || true)" != "rustc ${RUST_VERSION} "* ]]; then
  rustup toolchain install "$RUST_VERSION" --component rustfmt,clippy
  rustup default "$RUST_VERSION"
else
  rustup component add rustfmt clippy >/dev/null 2>&1 || true
fi

# 4. 对齐 Flutter 版本并预缓存 Web / Linux 产物
if [[ -d "$FLUTTER_DIR/.git" ]]; then
  current_commit="$(git -C "$FLUTTER_DIR" rev-parse HEAD 2>/dev/null || true)"
  target_commit="$(git -C "$FLUTTER_DIR" rev-parse "${FLUTTER_VERSION}^{commit}" 2>/dev/null || echo none)"
  if [[ "$current_commit" != "$target_commit" ]]; then
    git -C "$FLUTTER_DIR" rev-parse --verify "$FLUTTER_VERSION" >/dev/null 2>&1 \
      || git -C "$FLUTTER_DIR" fetch --depth 1 origin tag "$FLUTTER_VERSION"
    git -C "$FLUTTER_DIR" checkout -q "$FLUTTER_VERSION"
  fi
fi
flutter precache --web --linux

# 5. 安装官网构建与 MCP 回归测试所需的 Python 依赖
python3 -m pip install --no-input -q -r website/requirements.txt 'mcp>=1.12,<2'

# 6. 预拉取项目依赖并编译文本整理 Worker
cargo fetch --locked
(cd app/updater && dart pub get)
python3 scripts/build-text-worker.py
