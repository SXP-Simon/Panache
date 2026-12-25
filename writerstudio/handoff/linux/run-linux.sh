#!/usr/bin/env bash
# Run from any directory. The project, GTK profile and sidecar database are disposable.
set -euo pipefail
umask 077
if (( $# != 3 )); then
  echo "Usage: bash run-linux.sh PANACHE_SOURCE HANDWRITING_SERVER NEW_RESULTS_DIR" >&2
  exit 2
fi
source_dir=$(realpath -e -- "$1")
server=$(realpath -e -- "$2")
kit=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)
[[ -x "$server" && -f "$source_dir/app/pubspec.lock" && -d "$source_dir/assets/font_assets" ]]
for command in flutter rustup clang++ cmake ninja pkg-config xvfb-run xauth dbus-run-session xdotool import; do
  command -v "$command" >/dev/null || { echo "Missing: $command" >&2; exit 2; }
done
pkg-config --exists gtk+-3.0 gio-2.0 glib-2.0
rustup run stable rustc --version >/dev/null
if [[ -e "$3" || -L "$3" ]]; then
  echo 'Use a new results directory.' >&2
  exit 2
fi
results=$(realpath -m -- "$3")
root=$(mktemp -d "${TMPDIR:-/tmp}/panache-gtk.XXXXXXXX")
trap 'rm -rf -- "$root"' EXIT
root=$(realpath -e -- "$root")
export PANACHE_GTK_CHECK="$root"
mkdir -p "$root"/{app/integration_test,backend,output,home,tmp,cache,config,data,runtime}
# Copy the current source, including any local UI changes. Exclude all previous builds.
(
  cd "$source_dir"
  tar --exclude=.dart_tool --exclude=ephemeral --exclude=build --exclude=target --exclude=.git --exclude=assets/font_assets \
    -cf - VERSION assets vendor app/.metadata app/analysis_options.yaml app/l10n.yaml \
    app/pubspec.yaml app/pubspec.lock app/assets app/lib app/linux app/updater
) | tar -xf - -C "$root"
# The bundled font files are read-only inputs shared by the renderer and the Flutter assets.
ln -s "$source_dir/assets/font_assets" "$root/assets/font_assets"
cp "$kit/writerstudio_linux_test.dart" "$root/app/integration_test/"
cp "$kit/gtk-window.sh" "$kit/read-clipboard.py" "$root/"
ln -s "$server" "$root/backend/handwriting-server"
ln -s "$root/assets/font_assets" "$root/backend/font_assets"
# Preserve the SDK and package caches while giving the app a fresh profile.
export PUB_CACHE="${PUB_CACHE:-$HOME/.pub-cache}" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export HOME="$root/home" TMPDIR="$root/tmp" XDG_RUNTIME_DIR="$root/runtime"
export XDG_CACHE_HOME="$root/cache" XDG_CONFIG_HOME="$root/config" XDG_DATA_HOME="$root/data"
export GSETTINGS_BACKEND=memory GDK_BACKEND=x11 GTK_USE_PORTAL=0 LIBGL_ALWAYS_SOFTWARE=1
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$root/target"
export FLUTTER_SUPPRESS_ANALYTICS=true DART_SUPPRESS_ANALYTICS=true
unset DISPLAY WAYLAND_DISPLAY XAUTHORITY DBUS_SESSION_BUS_ADDRESS
cd "$root/app"
flutter --no-version-check pub get --offline --enforce-lockfile
xvfb-run -a -s '-screen 0 1560x1050x24' dbus-run-session -- \
  flutter --no-version-check test --no-pub -d linux -r expanded integration_test/writerstudio_linux_test.dart
test -s "$root/output/Panache.wsproj"
mkdir -- "$results"
cp "$root/output/"{*.png,Panache.wsproj} "$results/"
(cd "$results" && sha256sum *.png Panache.wsproj > SHA256SUMS)
echo "Checked project and application screenshots: $results"
