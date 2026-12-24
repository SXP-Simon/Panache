#!/usr/bin/env bash
# .agents/environment.json 的非交互入口。配置仅作用于当前进程和生成的 activate。
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
rust_version=1.94.1
flutter_version=3.47.5
dart_version=3.13.4
flutter_sha256=2132e990f236f8d22e7c6314b29a191a95b10d7cbcfec9b4e2e303d996652cbb
desktop=${PANACHE_DESKTOP:-auto}
website=${PANACHE_WEBSITE:-1}
mcp=${PANACHE_MCP:-1}
apt=${PANACHE_APT:-auto}
fail() { echo "Panache: $*" >&2; exit 1; }
has() { command -v "$1" >/dev/null 2>&1; }
case "$desktop" in auto|0|1) ;; *) fail 'PANACHE_DESKTOP 应为 auto、0 或 1' ;; esac
case "$apt" in auto|0) ;; *) fail 'PANACHE_APT 应为 auto 或 0' ;; esac
for flag in "$website" "$mcp"; do
  [[ $flag == 0 || $flag == 1 ]] || fail 'PANACHE_WEBSITE 和 PANACHE_MCP 应为 0 或 1'
done

mkdir -p "${PANACHE_ENV_DIR:-.agents/.local}"
state=$(cd "${PANACHE_ENV_DIR:-.agents/.local}" && pwd -P)
tmp=$(mktemp -d "$state/setup.XXXXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
platform=$(uname -s)

# 按实际可用的命令和开发库检测，兼容 pkgconf 和非 apt 安装。
desktop_ready() {
  has clang && has cmake && has ninja && has pkg-config &&
    pkg-config --exists gtk+-3.0 && has pdfinfo && has pdftoppm
}
base=(git curl tar xz unzip python3 cc c++ make)
packages=()
for cmd in "${base[@]}"; do
  if ! has "$cmd"; then
    case "$cmd" in
      cc|c++|make) packages+=(build-essential) ;;
      xz) packages+=(xz-utils) ;;
      *) packages+=("$cmd") ;;
    esac
  fi
done
if [[ $website == 1 || $mcp == 1 ]] && ! python3 -c 'import venv, ensurepip' 2>/dev/null; then
  packages+=(python3-venv)
fi
if [[ $platform == Linux && $desktop != 0 ]] && ! desktop_ready; then
  packages+=(clang cmake ninja-build pkg-config libgtk-3-dev poppler-utils)
fi
install_packages() {
  local args=(install -y --no-remove --no-install-recommends ca-certificates "${packages[@]}")
  if (( EUID == 0 )); then
    apt-get update && DEBIAN_FRONTEND=noninteractive apt-get "${args[@]}"
  else
    has sudo && sudo -n -l apt-get update >/dev/null 2>&1 &&
      sudo -n -l apt-get "${args[@]}" >/dev/null 2>&1 &&
      sudo -n apt-get update && sudo -n DEBIAN_FRONTEND=noninteractive apt-get "${args[@]}"
  fi
}
if (( ${#packages[@]} )) && [[ $apt == auto ]] && has apt-get && ! install_packages; then
  echo '无法自动安装系统包，将检查已有依赖。' >&2
fi
for cmd in "${base[@]}"; do
  has "$cmd" || fail "缺少 $cmd，请安装构建依赖后重试（见 .agents/README.md）"
done
if [[ $desktop != 0 ]] && { [[ $platform != Linux ]] || ! desktop_ready; }; then
  [[ $desktop == auto ]] || fail 'Linux 桌面环境缺少依赖，见 .agents/README.md'
  echo '未检测到完整的 Linux 桌面依赖，继续准备 Web 开发环境。' >&2
fi

# 在只读 HOME 的容器中也能使用 Dart 分析器和 Flutter。
export FLUTTER_SUPPRESS_ANALYTICS=true DART_SUPPRESS_ANALYTICS=true
if [[ ! -w $HOME ]]; then
  export DART_USER_HOME="$state/home" ANALYZER_STATE_LOCATION_OVERRIDE="$state/home/.dartServer"
  export XDG_CONFIG_HOME="$state/home/.config" XDG_CACHE_HOME="$state/home/.cache"
  mkdir -p "$DART_USER_HOME"
  export CARGO_HOME="${CARGO_HOME:-$state/cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$state/rustup}"
fi
export PUB_CACHE="${PUB_CACHE:-$HOME/.pub-cache}"
if [[ ! -w $HOME && ! -w $PUB_CACHE ]]; then export PUB_CACHE="$state/pub-cache"; fi

# 不覆盖用户的 rustup default。没有 rustup 时把工具链装进独立目录。
export RUSTUP_TOOLCHAIN="$rust_version" RUSTUP_AUTO_INSTALL=0
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
if [[ -x "$CARGO_HOME/bin/rustup" ]]; then export PATH="$CARGO_HOME/bin:$PATH"; fi
rust_ready() {
  [[ $(rustc --version 2>/dev/null) == "rustc $rust_version "* ]] &&
    [[ $(cargo --version 2>/dev/null) == "cargo $rust_version "* ]] &&
    cargo fmt --version >/dev/null 2>&1 && cargo clippy --version >/dev/null 2>&1
}
if ! has rustup && ! rust_ready; then
  [[ $platform == Linux ]] || fail "请预装 Rust $rust_version 或 rustup"
  export CARGO_HOME="$state/cargo" RUSTUP_HOME="$state/rustup"
  export PATH="$CARGO_HOME/bin:$PATH"
  if [[ ! -x "$CARGO_HOME/bin/rustup" ]]; then
    url="https://static.rust-lang.org/rustup/dist/$(uname -m)-unknown-linux-gnu/rustup-init"
    (
      cd "$tmp"
      curl -fsSL --retry 3 "$url" -o rustup-init
      curl -fsSL --retry 3 "$url.sha256" -o rustup-init.sha256
      sha256sum -c rustup-init.sha256
      chmod +x rustup-init
      ./rustup-init -y --no-modify-path --profile minimal --default-toolchain none
    )
  fi
fi
if has rustup && ! rust_ready; then
  rustup toolchain install "$rust_version" --profile minimal --component rustfmt,clippy --no-self-update
  if ! rust_ready; then
    # 防止系统的 cargo 在 PATH 中排在 rustup 代理之前。
    toolchain_cargo=$(rustup which cargo)
    export PATH="${toolchain_cargo%/*}:$PATH"
  fi
fi
rust_ready || fail "请检查 Rust $rust_version、rustfmt 和 Clippy 的安装"
rustc --version

# 不 checkout 共享 Flutter 安装。复用匹配的 SDK，否则校验后解压到私有目录。
flutter_matches() {
  [[ -x "$1/bin/flutter" ]] || return 1
  "$1/bin/flutter" --version --machine | python3 -c '
import json, sys
try:
    v = json.load(sys.stdin)
except ValueError:
    sys.exit(1)
sys.exit((v.get("frameworkVersion"), v.get("dartSdkVersion")) != tuple(sys.argv[1:]))
' "$flutter_version" "$dart_version"
}
managed="$state/flutter-$flutter_version"
path_sdk=$(python3 -c 'import pathlib,shutil; p=shutil.which("flutter"); print(pathlib.Path(p).resolve().parents[1] if p else "")')
sdk=
if [[ -z ${FLUTTER_HOME:-} && -z $path_sdk ]]; then path_sdk=/opt/flutter; fi
for candidate in "${FLUTTER_HOME:-}" "${FLUTTER_ROOT:-}" "$path_sdk" "$managed"; do
  if [[ -n $candidate ]] && flutter_matches "$candidate"; then
    sdk=$(cd "$candidate" && pwd -P)
    break
  fi
done
if [[ -z $sdk ]]; then
  [[ $(uname -sm) == 'Linux x86_64' ]] || fail "请通过 FLUTTER_HOME 提供 Flutter $flutter_version / Dart $dart_version"
  [[ ! -e $managed ]] || fail "$managed 版本或文件不完整，请检查后重试"
  archive=${PANACHE_FLUTTER_ARCHIVE:-}
  if [[ -z $archive ]]; then
    archive="$tmp/flutter.tar.xz"
    curl -fsSL --retry 3 "https://storage.googleapis.com/flutter_infra_release/releases/stable/linux/flutter_linux_${flutter_version}-stable.tar.xz" -o "$archive"
  fi
  [[ $(sha256sum < "$archive") == "$flutter_sha256  -" ]] || fail "Flutter $flutter_version SHA-256 校验失败"
  tar -xf "$archive" -C "$tmp"
  mv "$tmp/flutter" "$managed"
  sdk=$managed
  flutter_matches "$sdk" || fail 'Flutter 或 Dart 版本与项目不符'
fi
export FLUTTER_HOME="$sdk" FLUTTER_ROOT="$sdk" FLUTTER="$sdk/bin/flutter" PATH="$sdk/bin:$PATH"
echo "Flutter $flutter_version / Dart $dart_version ($sdk)"
precache=(--web)
if [[ $platform == Linux && $desktop != 0 ]]; then precache+=(--linux); fi
flutter precache "${precache[@]}"

# 仅把本项目的 Python 包装进独立 venv，不向系统 Python 安装依赖。
requirements=()
if [[ $website == 1 ]]; then requirements+=(-r website/requirements.txt); fi
if [[ $mcp == 1 ]]; then requirements+=('mcp>=1.12,<2' Pillow fonttools); fi
if (( ${#requirements[@]} )); then
  venv="$state/venv"
  if [[ ! -x $venv/bin/python ]]; then
    python3 -m venv "$venv" || fail '请安装与 python3 匹配的 venv 和 ensurepip'
  fi
  "$venv/bin/python" -m pip install --no-input --disable-pip-version-check -q "${requirements[@]}"
  "$venv/bin/python" -m pip check
fi

cargo fetch --locked
(cd app/updater && dart pub get --enforce-lockfile)
python3 scripts/build-text-worker.py --enforce-lockfile
test -s app/web/prepare-text-worker.js

# 只记录工具路径，不保存调用方的 PATH、代理或凭据。所有步骤成功后再替换。
{
  printf 'export RUSTUP_TOOLCHAIN=%q RUSTUP_HOME=%q CARGO_HOME=%q\n' "$RUSTUP_TOOLCHAIN" "$RUSTUP_HOME" "$CARGO_HOME"
  printf 'export FLUTTER_HOME=%q FLUTTER_ROOT=%q FLUTTER=%q PUB_CACHE=%q\n' "$sdk" "$sdk" "$FLUTTER" "$PUB_CACHE"
  if [[ ! -w $HOME ]]; then
    printf 'export DART_USER_HOME=%q ANALYZER_STATE_LOCATION_OVERRIDE=%q\n' "$DART_USER_HOME" "$ANALYZER_STATE_LOCATION_OVERRIDE"
    printf 'export XDG_CONFIG_HOME=%q XDG_CACHE_HOME=%q\n' "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
  fi
  printf "export PATH=%q:%q:\"\$PATH\"\n" "$sdk/bin" "$(dirname "$(command -v cargo)")"
  if (( ${#requirements[@]} )); then
    printf "export VIRTUAL_ENV=%q\nexport PATH=\"\$VIRTUAL_ENV/bin:\$PATH\"\n" "$venv"
  fi
} > "$tmp/activate"
mv "$tmp/activate" "$state/activate"
printf 'Panache 环境已准备好。新 Bash 终端运行 source %q\n' "$state/activate"
