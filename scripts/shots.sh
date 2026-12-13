#!/usr/bin/env bash
# Every --shot scene of the app, in Ewe Dark and Ewe Light, into one folder —
# under the names of 0.27.1's reference shots (scripts/mock-shots.sh on the
# settings/ref branch, `--list` prints them), so the two sets go side by side
# (side.py: the references as ref/, these as new/).
#
#   scripts/shots.sh <binary> <folder> [scene…]
#
light>[-a11y]/|light>[-a11y]/ (XDG_CONFIG_HOMEs with a
# quickshell/theme-tokens.json from ewe-theme build — every accessibility mode
# on for the -a11y ones, the scenes that show them), new/ and a throwaway
# home/. A scene is laid out at 1020×700 (the window's size) inside cage's
# output, <scene>-w<W> at W×700 (W×620 for 880); side.py crops to it.
set -euo pipefail
bin=$(realpath "$1"); dir=$(realpath -m "$2"); shift 2
here=$(dirname "$(realpath "$0")")
repo=$(realpath "$here/..")
scenes=("$@")
if [ ${#scenes[@]} -eq 0 ]; then
  scenes=(appearance find-results find-empty find-reveal toast toast-action error-banner shell-down
    appearance-end appearance-glass appearance-glass-low appearance-solid appearance-user-scheme
    appearance-scheme-menu appearance-remove appearance-custom-accent appearance-import
    appearance-import-json appearance-import-error
    wallpaper wallpaper-empty wallpaper-video
    animations animations-expanded animations-end animations-off animations-custom animations-loading
    accessibility accessibility-on
    appearance-w700 appearance-w560 appearance-w880 appearance-w460
    wallpaper-w700 wallpaper-w560 wallpaper-w880
    animations-w700 animations-w560 animations-w880
    accessibility-w700 accessibility-w560 accessibility-w880
    find-results-w560 find-results-w700 appearance-import-w560)
fi
ewe=${EWE_DIR:-}
if [ -z "$ewe" ]; then
  for d in "$repo/../ewe" "$repo/../../ewe"; do [ -x "$d/bin/ewe-theme" ] && { ewe=$(realpath "$d"); break; }; done
fi
mkdir -p "$dir/new" "$dir/home"
for v in dark light; do
  for mode in "" -a11y; do
    t="$dir/app-theme-$v$mode"
    [ -f "$t/quickshell/theme-tokens.json" ] && continue
    [ -n "$ewe" ] || { echo "no ewe checkout for ewe-theme (EWE_DIR=…/ewe)" >&2; exit 1; }
    mkdir -p "$t/quickshell" "$t/ewe"
    printf '[desktop.theme]\nscheme = "ewe-%s"\n' "$v" > "$t/ewe/ewe.conf"
    [ -z "$mode" ] || printf '\n[desktop.accessibility]\nincrease_contrast = true\nreduce_transparency = true\nreduce_motion = true\ntext_scale = 130\n' >> "$t/ewe/ewe.conf"
    env -i HOME="$dir/home" XDG_CONFIG_HOME="$t" PATH=/usr/bin:/bin LANG=C.UTF-8 python3 -I "$ewe/bin/ewe-theme" \
      build --conf "$t/ewe/ewe.conf" --json "$t/quickshell/theme-tokens.json" --css /dev/null >/dev/null
  done
done
for scene in "${scenes[@]}"; do
  base=$scene; w=1020; h=700
  if [[ "$scene" =~ -w([0-9]+)$ ]]; then
    w=${BASH_REMATCH[1]}; base=${scene%-w*}
    [ "$w" = 880 ] && h=620
  fi
  for v in dark light; do
    mode=""
    case "$base" in appearance-solid|accessibility-on) mode=-a11y ;; esac
    HOME="$dir/home" "$here/shot.sh" "$bin" "$dir/app-theme-$v$mode" "$dir/new/$scene-$v.png" \
      --shot="$scene" --shot-width="$w" --shot-height="$h" >/dev/null
    echo "$scene-$v"
  done
done
