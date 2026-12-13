#!/usr/bin/env bash
# The theme answers the libewe app's demo back end gives (app/demo/*.json):
# real `ewe-theme show` / `scheme list` / `scheme show` output, from an
# isolated XDG_CONFIG_HOME — the same replies dev-mock.html serves the Tauri
# page from .dev-mock/ (scripts/mock-shots.sh on the settings/ref branch makes
# those the same way). Run it again when ewe's theme generator changes.
#
#   scripts/demo-data.sh [<ewe checkout>]     (default: ../ewe beside this repo, or beside its worktree folder)
set -euo pipefail
repo=$(dirname "$(realpath "$0")")/..
ewe="${1:-}"
if [ -z "$ewe" ]; then
  for d in "$repo/../ewe" "$repo/../../ewe"; do [ -x "$d/bin/ewe-theme" ] && { ewe=$d; break; }; done
fi
ewe=$(realpath "${ewe:-$repo/../ewe}")
[ -x "$ewe/bin/ewe-theme" ] || { echo "no ewe checkout at $ewe" >&2; exit 1; }
out="$repo/app/demo"
mkdir -p "$out"
gen=$(mktemp -d)
trap 'rm -rf "$gen"' EXIT
for v in dark light; do
  for mode in plain a11y; do
    mkdir -p "$gen/$v-$mode/ewe"
    printf '[desktop.theme]\nscheme = "ewe-%s"\n' "$v" > "$gen/$v-$mode/ewe/ewe.conf"
    [ "$mode" = plain ] || printf '\n[desktop.accessibility]\nincrease_contrast = true\nreduce_transparency = true\nreduce_motion = true\ntext_scale = 130\n' >> "$gen/$v-$mode/ewe/ewe.conf"
    t() { env -i HOME="$gen" XDG_CONFIG_HOME="$gen/$v-$mode" PATH=/usr/bin:/bin LANG=C.UTF-8 python3 -I "$ewe/bin/ewe-theme" "$@"; }
    if [ "$mode" = plain ]; then
      t show ewe > "$out/theme-ewe-$v.json"
      t scheme list > "$out/list-ewe-$v.json"
      t scheme show "ewe-$v" > "$out/show-ewe-$v.json"
    else
      t show ewe > "$out/theme-ewe-$v-a11y.json"
    fi
  done
done
echo "{\"ok\":true,\"out\":\"$out\"}"
