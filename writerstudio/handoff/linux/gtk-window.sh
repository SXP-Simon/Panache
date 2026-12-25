#!/usr/bin/env bash
# Only the test process's own window on the new Xvfb display can receive input.
set -euo pipefail
root=${PANACHE_GTK_CHECK:?}
action=$1
owner=$2
[[ "$owner" =~ ^[0-9]+$ && "$DISPLAY" =~ ^:[0-9]+$ ]]
[[ "$XAUTHORITY" == "$root"/tmp/xvfb-run.*/Xauthority && -f "$XAUTHORITY" ]]
[[ "$(readlink -f "/proc/$owner/exe")" == "$root/app/build/linux/x64/debug/bundle/handwriting_app" ]]
name='^Panache$'
if [[ "$action" == save-* ]]; then name='^Save File$'; fi
id=$(timeout 20 xdotool search --onlyvisible --sync --all --pid "$owner" --name "$name" | head -1)
[[ "$(xdotool getwindowpid "$id")" == "$owner" ]]
case "$action" in
  save-cancel)
    xdotool windowfocus --sync "$id" key Escape
    ;;
  save-default)
    # Insert only the destination directory. Keep the filename supplied by Panache.
    [[ ! -e "$root/output/Panache.wsproj" ]]
    xdotool windowfocus --sync "$id"
    xdotool key --clearmodifiers Home
    xdotool type --clearmodifiers --delay 3 "$root/output/"
    xdotool key Return
    ;;
  standard) xdotool windowsize --sync "$id" 1280 720 ;;
  compact)  xdotool windowsize --sync "$id" 760 900 ;;
  enlarge)  xdotool windowsize --sync "$id" 1440 960 ;;
  sentinel|saved)
    timeout 4 python3 -B "$root/read-clipboard.py" "$action"
    ;;
  ready|copied)
    # GTK native file chooser windows are excluded from this allowlist.
    import -silent -window "$id" -strip "$root/output/$action.png"
    ;;
  *) exit 2 ;;
esac
