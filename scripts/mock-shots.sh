#!/usr/bin/env bash
# Every page and state of ewe Settings 0.27.1, as dev-mock.html shows it,
# screenshotted in both themes at the window's size (1020×700), plus narrow
# windows (the rail turns to icons at 720 px, the page loses its side padding
# at 480) and the size the shell's window rule gives it live (880×620). These
# are the reference shots: the libewe app's `--shot=<scene>` of the same
# scene is compared with them side by side (scripts/side.py).
#
#   scripts/mock-shots.sh <out-dir> [dark|light …]
#   scripts/mock-shots.sh --list            the scene list as Markdown (scripts/scenes.md)
#
# Files: <out-dir>/<scene>-<theme>.png and <out-dir>/shots.log (one JSON line
# per shot: settled = the page stopped changing in time). Every scene says
# what must be on the page (`expect`); a shot whose state did not come is
# taken once more in a fresh session, and the run fails if it still did not.
#
# MOCK_SCENES="appearance network-details" shoots only those scenes (and adds
# to shots.log instead of starting it again).
# MOCK_STILL_FOR (seconds, default 2) is how long a page must not change
# before its shot; MOCK_SHOT_DEBUG=1 logs each change it waited out
# (.cage-<theme>-<pass>.log). MOCK_PORT (default 5193) is the Vite dev
# server's port: one already listening there is used as it is, else one is
# started for the run (scripts/vite.mock.config.js: no file watching, no HMR)
# and stopped after it. The themes are shot side by side (one cage each);
# MOCK_SERIAL=1 shoots them one after the other.
#
# .dev-mock/ (git-ignored) is made the first time (MOCK_REFRESH=1 makes it
# again): the theme replies dev-mock.html serves (`ewe-theme show`, `scheme
# list|show` of Ewe Dark and Ewe Light, and the same two with every
# accessibility mode on, built from a throwaway XDG_CONFIG_HOME), Geist, the
# shipped wallpapers and SHORTCUTS.md — all from the ewe checkout next to this
# repo (EWE_DIR names another).
#
# Needs: `npm ci` (Vite), cage, grim, dbus-run-session, python3 with GTK 3 +
# WebKit2 4.1 (gi) and PIL. Nothing appears on the screen: every theme is one
# headless cage session with its own session bus, a private runtime dir and a
# throwaway HOME, the clock is pinned (2026-12-13 10:30, Asia/Tbilisi) and the
# page is the mock — no Tauri, nothing installed, read or changed anywhere.
# scripts/mock-shot.py is the shooter; its header says when a shot is taken.
set -euo pipefail
cd "$(dirname "$0")/.."
repo=$PWD

# ── the scenes ──────────────────────────────────────────────────────────────
# scene <name> <query> <page> <description> [js snippet …]
#   query: dev-mock.html's parameters (`still` and the scheme are added);
#   page:  the nav label the shot is of (- for none): the shot expects that
#          page to be open and opens it again while it is not;
#   js:    run in order once the page is ready, 0.6 s apart; a snippet that
#          returns a Promise is awaited. The helpers on window.__shot
#          (mock-shot.py): clickText, find, type, key, press (bits-ui
#          triggers), text, on/nav (the rail), seg, scrollTo, scrollEnd,
#          sheet, dialog, mock/wrap (the back end's answers), remount,
#          freeze (timers of one length), lib (the page's own modules).
# expect <name> <js expression>: what must be true before the shot.
# narrow <name> <width> [height]: the same scene in a window that size,
#   named <name>-w<width> (height 700, or the one given).
names=() queries=() pages=() descs=() scripts=() widths=() heights=()
declare -A expects=() index=()
scene() {
  local n=$1 q=$2 p=$3 d=$4; shift 4
  index[$n]=${#names[@]}
  names+=("$n") queries+=("$q") pages+=("$p") descs+=("$d") widths+=(1020) heights+=(700)
  local js=""; for s in "$@"; do js+="$s"$'\x1f'; done
  scripts+=("$js")
}
expect() { expects[$1]=$2; }
narrow() {
  local n=$1 w=$2 h=${3:-700} i=${index[$1]}
  local name="$n-w$w"
  index[$name]=${#names[@]}
  names+=("$name") queries+=("${queries[$i]}") pages+=("${pages[$i]}") scripts+=("${scripts[$i]}")
  descs+=("\`$n\` in a ${w}×${h} window") widths+=("$w") heights+=("$h")
  [ -z "${expects[$n]:-}" ] || expects[$name]=${expects[$n]}
}
P=.ewe-appwin__pane
has() { echo "__shot.text('$1', /$2/)"; }
click() { echo "__shot.clickText('$1', /$2/)"; }          # click by text
btn() { echo "__shot.clickText('$P .ewe-btn, .ewe-sheet .ewe-btn', /$1/)"; }
st='__shot.lib("stores").then((m) => '                    # …m.prefs.update(…))
at() { echo "__shot.scrollTo('$P [data-section=\"$1\"]')"; }  # that group at the top
end='__shot.scrollEnd()'
seg() { echo "__shot.seg('$1')"; }
hang() { echo "__shot.mock('$1', () => __shot.HANG)"; }
# answers dev-mock.html does not give, shared by several scenes
walls='["ewe-blue.jpg", "ewe-dark.png", "ewe-dawn.jpg", "ewe-flock.jpg", "ewe-indigo.jpg", "ewe-meadow.jpg"].map((f) => "/usr/share/ewe/system/branding/wallpapers/" + f)'
assets='(window.__TAURI_INTERNALS__.convertFileSrc = (p) => "/.dev-mock/walls/" + String(p).split("/").pop().replace(/^\.face$/, "ewe-flock.jpg").replace(/^avatar\.png$/, "ewe-dawn.jpg"), true)'
wallconf() { echo "__shot.mock('read_config', (a) => a.rel === 'hypr/generated/wallpapers.conf' ? 'mode=fill\nmute=1\n*=$1\n' : undefined)"; }
userscheme='__shot.wrap("theme_scheme", (r, a) => a.args[0] !== "list" ? r : { ...r, current: "gruvbox-dark", schemes: [...r.schemes.map((s) => ({ ...s, current: false })), { slug: "gruvbox-dark", name: "Gruvbox Dark", variant: "dark", builtin: false, semantic: false, accent: "#d79921", current: true, source: "base16", overrides: [], swatch: ["#282828", "#3c3836", "#ebdbb2", "#d79921", "#fb4934"] }] })'
usershow='__shot.mock("theme_scheme", (a) => a.args[0] === "show" && a.args[1] === "gruvbox-dark" ? { ok: true, slug: "gruvbox-dark", roles: { "surface-base": "#282828", "surface-raised": "#32302f", "surface-overlay": "#3c3836", "border-subtle": "#504945", "text-primary": "#ebdbb2", "text-disabled": "#7c6f64", accent: "#d79921" }, adjusted: [{ role: "accent-text", from: "#d79921", to: "#e0a92f", why: "contrast" }, { role: "focus-ring", from: "#d79921", to: "#e0a92f", why: "contrast" }] } : undefined)'
a11y='__shot.mock("theme_tokens", () => fetch("/.dev-mock/theme-" + new URLSearchParams(location.search).get("scheme") + "-a11y.json").then((r) => r.json()))'
retheme='__shot.lib("theme").then((m) => m.refreshTheme())'
inputs='__shot.mock("hyprctl_query", (a) => a.args[0] === "--batch" && a.args[1].includes("input:") ? ["str: us,ge", "str: ,ergonomic", "str: grp:alt_shift_toggle", "int: 35", "int: 300", "int: 1", "float: 0.200000", "str: [[EMPTY]]", "int: 0", "int: 0", "float: 1.000000", "int: 1", "int: 1", "int: 1", "int: 0", "float: 1.000000", "int: 0", "int: 0", "int: 1"].map((b) => b + "\nset: true").join("\n\n") : undefined)'
conndetails='__shot.mock("net_conn_details", () => ({ uuid: "1", name: "office", type: "802-11-wireless", dev: "wlan0", settings: { "connection.autoconnect": "yes", "connection.metered": "unknown", "connection.dns-over-tls": "-1", "ipv4.method": "auto", "ipv4.addresses": "", "ipv4.gateway": "", "ipv4.dns": "", "ipv4.dns-search": "", "ipv4.ignore-auto-dns": "no", "ipv6.method": "auto", "ipv6.addresses": "", "ipv6.gateway": "", "ipv6.dns": "", "ipv6.ignore-auto-dns": "no", "802-11-wireless.cloned-mac-address": "", "802-11-wireless.mtu": "auto" }, live: { "IP4.ADDRESS": ["192.168.1.24/24"], "IP4.GATEWAY": ["192.168.1.1"], "IP4.DNS": ["192.168.1.1"], "IP4.DOMAIN": ["home.arpa"], "IP6.ADDRESS": ["fe80::1c2b:3aff:fe4d:5e6f/64"], HWADDR: "3C:22:FB:12:34:56" } }))'
opendetails="__shot.clickText('$P button.ewe-row.net-row', /office/)"
google_off='__shot.wrap("qs_ipc", (r, a) => a.target === "google" && a.func === "status" ? JSON.stringify({ signedIn: false, configured: false }) : r)'
mons() { echo "__shot.mock('hyprctl_query', (a) => a.args && a.args[0] === 'monitors' ? $1 : undefined)"; }
edp='mon("eDP-1", 2880, 1800, 0, 0, 2, "BOE NE160QDM")'
dp='mon("DP-1", 2560, 1440, 1440, 0, 1, "Dell U2724D")'

# ── the window: navigation, Find a setting, toasts, banners ──
scene appearance "" Appearance "The start page: Appearance, the rail with its four groups, ewe's version in the foot"
expect appearance "document.querySelectorAll('.ewe-scheme').length >= 2 && document.querySelector('.ewe-swatch')"
scene find-results "" - "Find a setting: \"bar\" typed, the results replace the groups (label + where; pages first)" "__shot.type('.nav-search input', 'bar')"
expect find-results "document.querySelectorAll('.nav-result').length >= 5"
scene find-empty "" - "Find a setting: a query that finds nothing" "__shot.type('.nav-search input', 'zzqx')"
expect find-empty "$(has .nav-empty 'Nothing matches')"
scene find-reveal "" - "Find a setting: \"glass\" + Enter opened Appearance, scrolled to the Glass row and marked it (the 2.4 s flash held)" "__shot.type('.nav-search input', 'glass')" "__shot.freeze(2400)" "__shot.key('.nav-search input', 'Enter')"
expect find-reveal "$(has "$P .ewe-headerbar__title" '^Appearance$') && document.querySelector('$P .is-found') && document.querySelector('.nav-result.is-selected')"
scene toast "" Appearance "A success toast at the bottom (\"Applied **Ewe Light**\"), its timer held" "$st m.toast('Applied **Ewe Light**', 'success'))"
expect toast "$(has .ewe-toast 'Applied')"
scene toast-action "" Appearance "A toast with an action (\"Duplicated as **Ewe Dark copy**\" · Apply)" "$st m.toast('Duplicated as **Ewe Dark copy**', 'success', 0, { label: 'Apply', run: () => {} }))"
expect toast-action "$(has .ewe-toast__action 'Apply')"
scene error-banner "" Appearance "The error banner (danger Inline alert) at the top of the pane, dismissable" "$st m.errorMsg.set('ewe-conf set desktop.theme.corner failed: ewe.conf is not writable'))"
expect error-banner "$(has "$P .error-text" 'ewe-conf set')"
scene shell-down "shell=down" Appearance "The shell does not answer: every page opens with \"The shell isn't running\" and Start the shell"
expect shell-down "$(has "$P" "The shell isn.t running")"

# ── Look ──
scene appearance-end "" Appearance "Appearance scrolled to its end: Glass, Windows, Sound" "$end"
expect appearance-end "$(has "$P" 'Event sounds')"
scene appearance-glass "glass=85" Appearance "Glass on at 85 %: the Opacity slider under it" "$(at Glass)"
expect appearance-glass "$(has "$P" 'Opacity') && $(has "$P .slider-value" '85')"
scene appearance-glass-low "glass=50" Appearance "Glass at 50 %: the warning that text can be hard to read" "$(at Glass)"
expect appearance-glass-low "$(has "$P" 'hard to read')"
scene appearance-solid "" Appearance "Reduce transparency on (every accessibility mode on, so the look is ewe-theme's for them too): the Glass alert, App blur and Window transparency off and dimmed" "$a11y" "$retheme" "$(at Glass)"
expect appearance-solid "$(has "$P" 'Reduce transparency is on')"
scene appearance-user-scheme "" Appearance "A user scheme (Gruvbox Dark) in use: its card with the Adjusted badge, \"Changing it changes Gruvbox Dark.\", the accent alert naming the adjusted roles" "$userscheme" "$usershow" "__shot.remount('Appearance')"
expect appearance-user-scheme "$(has "$P .ewe-scheme__name" 'Gruvbox') && $(has "$P" 'Adjusted to stay readable')"
scene appearance-scheme-menu "" Appearance "A user scheme card's overflow menu: Apply, Copy as YAML, Duplicate, Remove…" "$userscheme" "$usershow" "__shot.remount('Appearance')" "__shot.press('button[aria-label=\"More for Gruvbox Dark\"]')"
expect appearance-scheme-menu "$(has '[role=menu]' 'Remove')"
scene appearance-remove "" Appearance "Remove a user scheme: the danger dialog naming it" "$userscheme" "$usershow" "__shot.remount('Appearance')" "__shot.press('button[aria-label=\"More for Gruvbox Dark\"]')" "__shot.clickText('[role=menuitem]', /Remove/)"
expect appearance-remove "__shot.dialog(/Remove Gruvbox Dark/)"
scene appearance-custom-accent "" Appearance "A custom accent (#3a86ff, not a preset): one more selected swatch, its hex" "__shot.wrap('theme_tokens', (t) => ({ ...t, input: { ...t.input, accent: '#3a86ff' } }))" "$retheme"
expect appearance-custom-accent "$(has "$P .accent-hex" '3a86ff')"
scene appearance-import "" Appearance "The Import scheme sheet, empty" "$(btn 'Import scheme')"
expect appearance-import "__shot.sheet(/Import scheme/)"
scene appearance-import-json "" Appearance "Import scheme with a .json address: the Catppuccin flavor field appears" "$(btn 'Import scheme')" "__shot.type('.ewe-sheet input[type=url]', 'https://example.org/catppuccin/palette.json')"
expect appearance-import-json "__shot.sheet(/Import scheme/) && $(has .ewe-sheet 'Catppuccin flavor')"
scene appearance-import-error "" Appearance "Import scheme failed: the danger alert in the sheet" "__shot.mock('theme_scheme', (a) => a.args[0] === 'import' ? Promise.reject('ewe-theme: could not read https://example.org/nope.yaml (404 Not Found)') : undefined)" "$(btn 'Import scheme')" "__shot.type('.ewe-sheet input[type=url]', 'https://example.org/nope.yaml')" "__shot.clickText('.ewe-sheet__foot .ewe-btn', /Import scheme/)"
expect appearance-import-error "$(has .ewe-sheet "Couldn.t import")"
scene wallpaper "" Wallpaper "Wallpaper: the shipped pictures, ewe-flock in use (check), two displays so \"Set for\" shows" "$assets" "__shot.mock('list_wallpapers', () => $walls)" "$(wallconf /usr/share/ewe/system/branding/wallpapers/ewe-flock.jpg)" "__shot.nav('Wallpaper')"
expect wallpaper "document.querySelectorAll('$P .ewe-wallitem').length === 6 && document.querySelector('$P .ewe-wallitem.is-selected') && [...document.images].every((i) => i.naturalWidth > 0)"
scene wallpaper-empty "pane=Wallpaper" Wallpaper "Wallpaper: the folder has no pictures (the empty state with Choose file…)"
expect wallpaper-empty "$(has "$P .ewe-empty__title" 'No pictures')"
scene wallpaper-video "" Wallpaper "Wallpaper: a video in use: the battery warning, the Video badge, Mute video wallpapers on" "$assets" "__shot.mock('list_wallpapers', () => [...$walls, '/home/nino/Videos/waves.mp4'])" "$(wallconf /home/nino/Videos/waves.mp4)" "__shot.nav('Wallpaper')" "$end"
expect wallpaper-video "$(has "$P" 'Moving wallpapers') && $(has "$P .wall-kind" 'Video')"
scene animations "pane=Animations" Animations "Animations: Snappy (the default), everything on"
expect animations "$(has "$P .ewe-card.is-selected" 'Snappy')"
scene animations-expanded "pane=Animations" Animations "Animations: Window open's settings unfolded (Duration, Curve, Style, Pop-in scale)" "document.querySelector('$P button[aria-label=\"Show the settings for Window open\"]').click()" "$(at Fine-tune)"
expect animations-expanded "$(has "$P" 'Pop-in scale')"
scene animations-end "pane=Animations" Animations "Animations scrolled to its end (Fine-tune, every row folded)" "$end"
expect animations-end "$(has "$P" 'Border color')"
scene animations-off "pane=Animations" Animations "Animations off: Speed, Character and Fine-tune dimmed" "__shot.lib('animations').then((m) => m.anim.update((a) => ({ ...a, enabled: false })))"
expect animations-off "!document.querySelector('$P .ewe-card.is-selected') && $(has "$P" 'Slow')"
scene animations-custom "pane=Animations" Animations "Animations: your own mix (Window open at 340 ms): no preset chosen, \"Custom: your own mix…\"" "__shot.lib('animations').then((m) => m.anim.update((a) => ({ ...a, anims: { ...a.anims, windows: { ...a.anims.windows, ms: 340 } } })))"
expect animations-custom "$(has "$P" 'Custom: your own mix')"
scene animations-loading "" Animations "Animations before animations.json is read: \"Reading the animations…\"" "__shot.mock('read_config', (a) => a.rel === 'quickshell/animations.json' ? __shot.HANG : undefined)" "__shot.nav('Animations')"
expect animations-loading "$(has "$P" 'Reading the animations')"
scene accessibility "pane=Accessibility" Accessibility "Accessibility: every mode off"
expect accessibility "$(has "$P" 'Reduce motion')"
scene accessibility-on "" Accessibility "Accessibility with every mode on (Increase contrast, Reduce transparency, text 130 %, Reduce motion): the whole window in ewe-theme's tokens for them" "$a11y" "$retheme" "__shot.nav('Accessibility')"
expect accessibility-on "$(seg '130%')"

# ── Desktop ──
scene layout "pane=Layout" Layout "Layout: Dwindle, gaps and borders, the top bar"
expect layout "$(seg Dwindle)"
scene layout-end "pane=Layout" Layout "Layout scrolled to its end: Status row and Dock (no Dock plugin: Open Komble)" "$end"
expect layout-end "$(has "$P" 'Plugins in the bar') && $(has "$P" "It.s a plugin you add in Komble")"
scene layout-scrolling "pane=Layout" Layout "Layout: Scrolling style, the Column width slider under it" "__shot.lib('overrides').then((m) => m.layout.update((l) => ({ ...l, mode: 'scrolling', columnWidth: 0.6 })))"
expect layout-scrolling "$(seg Scrolling) && $(has "$P" 'Column width')"
scene layout-merged "pane=Layout" Layout "Layout: Bar and dock Merged (its own descriptions)" "$st m.prefs.update((p) => ({ ...p, barLayout: 'merged' })))" "$(at 'Top bar')"
expect layout-merged "$(seg Merged) && $(has "$P" 'One full-width bar')"
scene layout-bar-off "pane=Layout" Layout "Layout: the top bar off, its rows dimmed" "$st m.prefs.update((p) => ({ ...p, barEnabled: false })))" "$(at 'Top bar')"
expect layout-bar-off "document.querySelector('$P .ewe-row.is-dim')"
scene layout-dock "pane=Layout&addons=dock" Layout "Layout with the Dock plugin installed: Dock settings (scrolled to its end)" "$end"
expect layout-dock "$(has "$P .ewe-btn" 'Dock settings')"
scene windowrules "" "Window rules" "Window rules: three rules (workspace, floating, tiled), each class editable" "__shot.mock('read_config', (a) => a.rel === 'quickshell/window-rules.json' ? JSON.stringify({ rules: [{ name: 'Helium', class: 'helium', workspace: 2, mode: '' }, { name: 'kitty', class: 'kitty', workspace: 0, mode: 'float' }, { name: 'Files', class: 'org.gnome.Nautilus', workspace: 3, mode: 'tile' }] }) : undefined)" "__shot.nav('Window rules')"
expect windowrules "document.querySelectorAll('$P .rule-class').length === 3"
scene windowrules-empty "pane=Window rules" "Window rules" "Window rules: none yet (the empty state)"
expect windowrules-empty "$(has "$P .ewe-empty__title" 'No rules yet')"
scene windowrules-add "pane=Window rules" "Window rules" "Window rules: the Add a rule for… sheet with the apps" "$(btn 'Add rule')"
expect windowrules-add "__shot.sheet(/Add a rule for/) && document.querySelectorAll('.ewe-sheet .picklist__rows button').length === 3"
scene windowrules-select "" "Window rules" "Window rules: a rule's workspace list open" "__shot.mock('read_config', (a) => a.rel === 'quickshell/window-rules.json' ? JSON.stringify({ rules: [{ name: 'Helium', class: 'helium', workspace: 2, mode: '' }, { name: 'kitty', class: 'kitty', workspace: 0, mode: 'float' }] }) : undefined)" "__shot.nav('Window rules')" "__shot.press('$P .select-trigger')"
expect windowrules-select "document.querySelector('[role=listbox]') && $(has '[role=option]' 'Workspace 8')"
scene displays "pane=Displays" Displays "Displays: two displays (built-in + Dell), the arrangement, Workspaces, the first display's settings"
expect displays "document.querySelectorAll('$P .arrange__screen').length === 2"
scene displays-end "pane=Displays" Displays "Displays scrolled to its end (the Dell's group, Turn off)" "$end"
expect displays-end "$(has "$P" 'Dell U2724D')"
scene displays-revert "pane=Displays" Displays "Keep these display settings? — the confirm-or-revert dialog, its countdown held at 10 s" "__shot.freeze(1000)" "__shot.clickText('$P .ewe-btn', /^\\s*Turn off\\s*\$/)"
expect displays-revert "__shot.dialog(/Keep these display settings/) && $(has '.ewe-dialog__desc' '10')"
scene displays-one "" Displays "Displays with one display: no arrangement, no Mirror, no Turn off" "$(mons "JSON.stringify([$edp])")" "__shot.nav('Displays')"
expect displays-one "!document.querySelector('$P .arrange') && $(has "$P" 'Built-in display')"
scene displays-off "" Displays "Displays with the Dell turned off: \"Turned off\" + Turn on, no arrangement" "$(mons "JSON.stringify([$edp, { ...$dp, disabled: true }])")" "__shot.nav('Displays')" "$end"
expect displays-off "$(has "$P" 'Turned off')"
scene displays-loading "" Displays "Displays before Hyprland answers: \"Reading the displays…\"" "$(mons '__shot.HANG')" "__shot.nav('Displays')"
expect displays-loading "$(has "$P" 'Reading the displays')"
scene displays-empty "" Displays "Displays: Hyprland lists none (the empty state)" "$(mons '"[]"')" "__shot.nav('Displays')"
expect displays-empty "$(has "$P .ewe-empty__title" 'No displays')"
scene startup "" "Startup apps" "Startup apps: two apps, one switched off (\"Won't open at sign-in\")" "__shot.mock('read_config', (a) => a.rel === 'quickshell/startup-apps.json' ? JSON.stringify({ apps: [{ name: 'Helium', exec: 'helium', icon: 'helium', enabled: true }, { name: 'kitty', exec: 'kitty', icon: 'kitty', enabled: false }] }) : undefined)" "__shot.nav('Startup apps')"
expect startup "$(has "$P" "Won.t open at sign-in")"
scene startup-empty "pane=Startup apps" "Startup apps" "Startup apps: nothing (the empty state)"
expect startup-empty "$(has "$P .ewe-empty__title" 'Nothing starts')"
scene startup-add "pane=Startup apps" "Startup apps" "Startup apps: the Add an app sheet" "$(btn 'Add app')"
expect startup-add "__shot.sheet(/Add an app/) && document.querySelectorAll('.ewe-sheet .picklist__rows button').length === 3"
scene startup-add-nomatch "pane=Startup apps" "Startup apps" "Startup apps: the Add an app sheet, a search that finds nothing" "$(btn 'Add app')" "__shot.type('.ewe-sheet input[type=search]', 'zzqx')"
expect startup-add-nomatch "$(has .ewe-sheet 'Nothing matches')"
scene shortcuts "pane=Keyboard shortcuts" "Keyboard shortcuts" "Keyboard shortcuts: the mock's two groups (Windows, Workspaces), keys as Kbd"
expect shortcuts "document.querySelectorAll('$P .ewe-kbd').length > 4"
scene shortcuts-full "" "Keyboard shortcuts" "Keyboard shortcuts from ewe's real SHORTCUTS.md (plugins' rows hidden unless the plugin is on)" "__shot.mock('read_config', (a) => a.rel === 'hypr/SHORTCUTS.md' ? fetch('/.dev-mock/SHORTCUTS.md').then((r) => r.text()) : undefined)" "__shot.nav('Keyboard shortcuts')"
expect shortcuts-full "document.querySelectorAll('$P .group').length > 3"
scene shortcuts-full-end "" "Keyboard shortcuts" "The same, scrolled to its end" "__shot.mock('read_config', (a) => a.rel === 'hypr/SHORTCUTS.md' ? fetch('/.dev-mock/SHORTCUTS.md').then((r) => r.text()) : undefined)" "__shot.nav('Keyboard shortcuts')" "$end"
expect shortcuts-full-end "document.querySelectorAll('$P .group').length > 3"
scene shortcuts-empty "" "Keyboard shortcuts" "Keyboard shortcuts: SHORTCUTS.md missing (the empty state)" "__shot.mock('read_config', (a) => a.rel === 'hypr/SHORTCUTS.md' ? '' : undefined)" "__shot.nav('Keyboard shortcuts')"
expect shortcuts-empty "$(has "$P .ewe-empty__title" 'No shortcuts')"

# ── Devices ──
scene network "pane=Network" Network "Network: Wi-Fi on and connected (three networks), Wired (no cable), Active connections"
expect network "document.querySelectorAll('$P .ewe-net').length === 3"
scene network-end "pane=Network" Network "Network scrolled to its end: Saved networks, VPN, This computer, SSH hosts" "$end"
expect network-end "$(has "$P" 'build-box')"
scene network-loading "" Network "Network before NetworkManager answers: \"Checking the network…\"" "$(hang net_status)" "__shot.nav('Network')"
expect network-loading "$(has "$P" 'Checking the network')"
scene network-password "pane=Network" Network "Network: a secured network with no saved key clicked: its password row" "__shot.clickText('$P .ewe-net', /ნინოს/)"
expect network-password "document.querySelector('$P .net-join input[type=password]')"
scene network-connecting "pane=Network" Network "Network: joining an open network (spinner, \"Connecting…\")" "$(hang wifi_connect)" "__shot.clickText('$P .ewe-net', /Cafe Guest/)"
expect network-connecting "$(has "$P .ewe-net" 'Connecting')"
scene network-wifi-off "" Network "Network: Wi-Fi off" "__shot.wrap('net_status', (r) => ({ ...r, wifiOn: false, active: [], ips: [] }))" "__shot.nav('Network')"
expect network-wifi-off "!document.querySelector('$P .ewe-net') && $(has "$P" 'Nothing connected')"
scene network-many "" Network "Network: nine networks nearby, six shown, \"Show all 9 networks\"" "__shot.wrap('net_status', (r) => ({ ...r, wifi: [...r.wifi, { ssid: 'Pixel 9', signal: 64, sec: 'WPA2', active: false }, { ssid: 'TP-Link_5G', signal: 44, sec: 'WPA2', active: false }, { ssid: 'eduroam', signal: 38, sec: 'WPA2', active: false }, { ssid: 'Neighbours', signal: 20, sec: 'WPA2', active: false }, { ssid: 'DIRECT-printer', signal: 12, sec: '', active: false }, { ssid: 'Guest', signal: 9, sec: '', active: false }] }))" "__shot.nav('Network')"
expect network-many "$(has "$P .ewe-btn" 'Show all 9 networks')"
scene network-wired "" Network "Network: a cable plugged in and connected (Wired on), Wi-Fi off" "__shot.wrap('net_status', (r) => ({ ...r, wifiOn: false, wired: { dev: 'enp3s0', state: 'connected' }, active: [{ name: 'Wired connection 1', type: '802-3-ethernet', dev: 'enp3s0', state: 'activated' }], ips: ['192.168.1.31/24'] }))" "__shot.nav('Network')"
expect network-wired "$(has "$P" 'Wired connection 1')"
scene network-nodevices "" Network "Network on a computer with no Wi-Fi and no cable: nothing connected, no saved networks, no VPNs" "__shot.wrap('net_status', () => ({ hasWifi: false, wifiOn: false, wired: null, wifi: [], saved: {}, active: [], ips: [], vpn: [], sshHosts: [] }))" "__shot.mock('net_connections', () => [])" "__shot.nav('Network')"
expect network-nodevices "$(has "$P" 'No VPNs yet')"
scene network-vpn-credentials "pane=Network" Network "Network: a VPN that needs its user name and password once: the inline credentials form" "__shot.mock('connection_set', () => Promise.reject('Error: Connection activation failed: secrets were required, but not provided. Use --ask'))" "__shot.mock('vpn_info', () => ({ needsPsk: true, user: 'nino' }))" "document.querySelector('$P [role=switch][aria-label=\"Work\"]').click()" "$(at VPN)"
expect network-vpn-credentials "document.querySelector('$P .net-form') && $(has "$P .net-form" 'Pre-shared key')"
scene network-vpn-add "pane=Network" Network "Network: the Add a VPN sheet (L2TP/IPsec)" "$(btn 'Add VPN')"
expect network-vpn-add "__shot.sheet(/Add a VPN/) && $(has .ewe-sheet 'Server')"
scene network-vpn-import "pane=Network" Network "Network: the Add a VPN sheet, OpenVPN from a file" "$(btn 'Add VPN')" "__shot.press('.ewe-sheet .select-trigger')" "__shot.option(/OpenVPN/)"
expect network-vpn-import "__shot.sheet(/Add a VPN/) && $(has .ewe-sheet 'The file your VPN provider gave you')"
scene network-details "pane=Network" Network "Network: a saved network's details sheet (Now, General)" "$conndetails" "$opendetails"
expect network-details "__shot.sheet(/office/) && $(has .ewe-sheet 'Hardware address')"
scene network-details-end "pane=Network" Network "The details sheet scrolled to its end (DNS, IPv6, Advanced, Forget / Cancel / Save)" "$conndetails" "$opendetails" "$end"
expect network-details-end "__shot.sheet(/office/) && $(has .ewe-sheet 'MTU')"
scene network-details-manual "pane=Network" Network "The details sheet: IPv4 Manual (address and gateway fields), the IPv4 group at the top" "$conndetails" "$opendetails" "__shot.clickText('.ewe-sheet [aria-label=\"IPv4 configuration\"] .ewe-seg__item', /Manual/)" "__shot.scrollTo('.ewe-sheet [data-section=\"IPv4\"]')"
expect network-details-manual "document.querySelector('.ewe-sheet input[placeholder=\"192.168.1.20/24\"]')"
scene network-details-forget "pane=Network" Network "The details sheet: Forget pressed once (armed, \"Forget office\")" "$conndetails" "$opendetails" "__shot.freeze(4000)" "__shot.clickText('.ewe-sheet__foot .ewe-btn', /^\\s*Forget\\s*\$/)"
expect network-details-forget "$(has '.ewe-sheet__foot .ewe-btn--danger' 'Forget office')"
scene network-details-loading "pane=Network" Network "The details sheet before nmcli answers: \"Reading the connection…\"" "$(hang net_conn_details)" "$opendetails"
expect network-details-loading "$(has .ewe-sheet 'Reading the connection')"
scene network-details-error "pane=Network" Network "The details sheet when nmcli fails: \"Couldn't read this connection\"" "__shot.mock('net_conn_details', () => Promise.reject('Error: unknown connection 1.'))" "$opendetails"
expect network-details-error "$(has .ewe-sheet "Couldn.t read this connection")"
scene bluetooth "pane=Bluetooth" Bluetooth "Bluetooth on: two paired devices (one connected, battery), one nearby"
expect bluetooth "$(has "$P" 'WH-1000XM5') && $(has "$P" 'Pixel 9')"
scene bluetooth-loading "" Bluetooth "Bluetooth before ewe-bt answers: \"Checking Bluetooth…\"" "$(hang bt_status)" "__shot.nav('Bluetooth')"
expect bluetooth-loading "$(has "$P" 'Checking Bluetooth')"
scene bluetooth-noadapter "" Bluetooth "Bluetooth: no adapter (the compact empty state)" "__shot.mock('bt_status', () => ({ adapter: null, devices: [] }))" "__shot.nav('Bluetooth')"
expect bluetooth-noadapter "$(has "$P .ewe-empty__title" 'No Bluetooth found')"
scene bluetooth-error "" Bluetooth "Bluetooth: ewe-bt fails (\"Bluetooth isn't answering\" + the reason)" "__shot.mock('bt_status', () => Promise.reject('ewe-bt: org.bluez is not running'))" "__shot.nav('Bluetooth')"
expect bluetooth-error "$(has "$P .ewe-empty__title" "Bluetooth isn.t answering")"
scene bluetooth-off "" Bluetooth "Bluetooth off" "__shot.wrap('bt_status', (r) => ({ ...r, adapter: { ...r.adapter, powered: false } }))" "__shot.nav('Bluetooth')"
expect bluetooth-off "!$(has "$P" 'My devices')"
scene bluetooth-searching "pane=Bluetooth" Bluetooth "Bluetooth: Search pressed (\"Searching…\" with a spinner)" "$(btn '^\s*Search\s*$')"
expect bluetooth-searching "$(has "$P .ewe-btn" 'Searching')"
scene bluetooth-pairing "pane=Bluetooth" Bluetooth "Bluetooth: pairing a nearby device (\"Pairing… Answer the prompt…\")" "$(hang bt_pair)" "$(btn '^\s*Pair\s*$')"
expect bluetooth-pairing "$(has "$P" 'Answer the prompt')"
scene bluetooth-menu "pane=Bluetooth" Bluetooth "Bluetooth: a paired device's menu (Forget …)" "__shot.press('$P button[aria-label=\"More for WH-1000XM5\"]')"
expect bluetooth-menu "$(has '[role=menu]' 'Forget WH-1000XM5')"
scene bluetooth-empty "" Bluetooth "Bluetooth on with nothing paired or nearby" "__shot.wrap('bt_status', (r) => ({ ...r, devices: [] }))" "__shot.nav('Bluetooth')"
expect bluetooth-empty "$(has "$P" 'No paired devices yet')"
scene bluetooth-shell-down "pane=Bluetooth&shell=down" Bluetooth "Bluetooth while the shell is down: the pairing warning under the shell alert"
expect bluetooth-shell-down "$(has "$P" 'only devices that need no code')"
scene input "pane=Keyboard and mouse" "Keyboard and mouse" "Keyboard and mouse: one layout (US), Typing"
expect input "$(has "$P .layout-code" 'US')"
scene input-layouts "" "Keyboard and mouse" "Keyboard and mouse: two layouts (US, Georgian Ergonomic), Alt+Shift switches, Num Lock on" "$inputs" "__shot.nav('Keyboard and mouse')"
expect input-layouts "document.querySelectorAll('$P .layout-code').length === 2"
scene input-mouse "pane=Keyboard and mouse" "Keyboard and mouse" "Keyboard and mouse: the Mouse group at the top (Configure, Pointer speed, …)" "$(at Mouse)"
expect input-mouse "$(has "$P" 'Pointer speed')"
scene input-end "pane=Keyboard and mouse" "Keyboard and mouse" "Keyboard and mouse scrolled to its end: Cursor and Touchpad" "$end"
expect input-end "$(has "$P" 'Drag lock')"
scene input-add-layout "pane=Keyboard and mouse" "Keyboard and mouse" "Keyboard and mouse: the Add a keyboard layout sheet" "$(btn 'Add layout')"
expect input-add-layout "__shot.sheet(/Add a keyboard layout/)"
scene input-loading "" "Keyboard and mouse" "Keyboard and mouse before Hyprland answers: \"Reading the input settings…\"" "__shot.mock('hyprctl_query', (a) => a.args[0] === '--batch' && a.args[1].includes('input:') ? __shot.HANG : undefined)" "__shot.nav('Keyboard and mouse')"
expect input-loading "$(has "$P" 'Reading the input settings')"
scene input-ime-none "pane=Keyboard and mouse" "Keyboard and mouse" "Typing in other languages: none added" "$(at 'Typing in other languages')"
expect input-ime-none "$(has "$P" 'No languages added')"
scene input-ime "pane=Keyboard and mouse&ime=on" "Keyboard and mouse" "Typing in other languages: Chinese and Japanese, on, Language options" "$(at 'Typing in other languages')"
expect input-ime "$(has "$P" 'Language options')"
scene input-ime-missing "pane=Keyboard and mouse&ime=missing" "Keyboard and mouse" "Typing in other languages synced from the account but not installed here: the warning with Install" "$(at 'Typing in other languages')"
expect input-ime-missing "$(has "$P" 'Install the missing parts')"
scene input-ime-signout "pane=Keyboard and mouse&ime=signout" "Keyboard and mouse" "Typing in other languages just turned on: \"Sign out once for older apps\"" "$(at 'Typing in other languages')"
expect input-ime-signout "$(has "$P" 'Sign out once')"
scene input-ime-off "pane=Keyboard and mouse&ime=off" "Keyboard and mouse" "Typing in other languages switched off (the engines dimmed)" "$(at 'Typing in other languages')"
expect input-ime-off "$(has "$P" 'Type in these languages')"
scene input-ime-add "pane=Keyboard and mouse&ime=on" "Keyboard and mouse" "Typing in other languages: the Add a language sheet with download sizes" "$(btn 'Add a language')"
expect input-ime-add "__shot.sheet(/Add a language/) && $(has .ewe-sheet 'MB to download')"
scene power "pane=Power" Power "Power: the lid, a battery at 84 % with a charge limit, the keyboard light"
expect power "$(has "$P" '84%')"
scene power-end "pane=Power" Power "Power scrolled to its end: Performance, Gaming, On battery" "$end"
expect power-end "$(has "$P" 'Low power mode')"
scene power-game-on "pane=Power&game=on" Power "Power: game mode on (Ultra, while a game runs): its steps listed" "$(at Gaming)"
expect power-game-on "$(has "$P" 'Closed until game mode ends')"
scene power-desktop "" Power "Power on a desktop: no battery, no keyboard light, no power profiles, an ewe without ewe-game" "__shot.mock('power_info', () => ({ battery: null, kbdBacklight: { present: false }, profiles: [], profile: '' }))" "__shot.mock('game_status', () => Promise.reject('ewe-game not installed'))" "__shot.nav('Power')"
expect power-desktop "$(has "$P .ewe-empty__title" 'No battery') && $(has "$P" 'Comes with ewe 0.42')"
scene saver "pane=Screensaver" Screensaver "Screensaver off (Preview disabled), the idle timeline in words"
expect saver "$(has "$P" 'Right now')"
scene saver-on "" Screensaver "Screensaver on after 5 min, Clock, lock 5 min after it starts" "$st m.prefs.update((p) => ({ ...p, saver: { enabled: true, min: 5, style: 'clock', lock: false, lockAfterMin: 5 } })))" "__shot.nav('Screensaver')"
expect saver-on "$(has "$P" 'Screensaver at 5 min')"
scene saver-lock "" Screensaver "Screensaver: Require password (straight to the lock screen; Style and Lock after dimmed)" "$st m.prefs.update((p) => ({ ...p, saver: { enabled: true, min: 10, style: 'clock', lock: true, lockAfterMin: 5 } })))" "__shot.nav('Screensaver')"
expect saver-lock "$(has "$P" 'Lock at 10 min')"
scene saver-nohypridle "" Screensaver "Screensaver: hypridle missing (the warning)" "__shot.wrap('diagnostics', (d) => ({ ...d, hypridle: 'no' }))" "__shot.nav('Screensaver')"
expect saver-nohypridle "$(has "$P" "The idle service isn.t installed")"

# ── System ──
scene defaults "pane=Default apps" "Default apps" "Default apps: nine kinds, the apps' own names, None installed where there is none"
expect defaults "$(has "$P" 'None installed') && $(has "$P .select-trigger" 'Helium')"
scene defaults-loading "" "Default apps" "Default apps before xdg-mime answers (each row \"…\")" "$(hang mime_default)" "__shot.nav('Default apps')"
expect defaults-loading "!document.querySelector('$P .select-trigger') && $(has "$P" 'Browser')"
scene defaults-select "pane=Default apps" "Default apps" "Default apps: the Browser list open" "__shot.press('$P .select-trigger')"
expect defaults-select "$(has '[role=option]' 'Zen Browser')"
scene time "pane=Time and place" "Time and place" "Time and place: the clock (pinned), network time in sync, the zone set automatically, Formats from en_GB"
expect time "$(has "$P" 'Tbilisi') && $(has "$P" 'Example')"
scene time-manual "" "Time and place" "Time and place: the zone picked by hand (Region + Zone lists)" "__shot.wrap('time_info', (r) => ({ ...r, auto: false }))" "__shot.nav('Time and place')"
expect time-manual "$(has "$P .select-trigger" 'Tbilisi')"
scene time-formats "pane=Time and place" "Time and place" "Time and place: the Formats sheet (regions written their own way)" "$(btn 'Change')"
expect time-formats "__shot.sheet(/Formats/) && $(has .ewe-sheet 'Same as the display language')"
scene time-formats-search "pane=Time and place" "Time and place" "The Formats sheet searched for \"ger\"" "$(btn 'Change')" "__shot.type('.ewe-sheet input[type=search]', 'ger')"
expect time-formats-search "$(has .ewe-sheet 'German')"
scene language "pane=Language" Language "Language: English (United States), spelling in en_US (chosen from the display language)"
expect language "$(has "$P" 'Check spelling as you type')"
scene language-ka "pane=Language&lang=ka" Language "Language on a Georgian desktop: Firefox/LibreOffice packs, dictionaries missing (Open Komble / Download), \"Not in ewe Browser yet\"" "$end"
expect language-ka "$(has "$P" 'Not in ewe Browser yet')"
scene language-ka-top "pane=Language&lang=ka" Language "The same, at the top (Display language, Also for your apps)"
expect language-ka-top "$(has "$P" 'Also for your apps')"
scene language-sheet "pane=Language" Language "Language: the Display language sheet (Needs setup marks)" "$(btn 'Change')"
expect language-sheet "__shot.sheet(/Display language/) && $(has .ewe-sheet 'Needs setup')"
scene language-add "pane=Language" Language "Language: the Add a spelling language sheet" "$(btn 'Add a language')"
expect language-add "__shot.sheet(/Add a spelling language/)"
scene user "" User "User: you (initial avatar), the Nextcloud account with storage, Google not connected" "$google_off" "__shot.nav('User')"
expect user "$(has "$P" 'Nino Beridze') && $(has "$P" 'cloud.example.org') && $(has "$P" 'Not connected')"
scene user-end "" User "User scrolled to its end: Settings sync, Google" "$google_off" "__shot.nav('User')" "$end"
expect user-end "$(has "$P" 'Your Google client file')"
scene user-picture "" User "User with a picture (~/.face, Rounded) and the account's own picture (Use account picture)" "$assets" "$google_off" "__shot.wrap('user_info', (u) => ({ ...u, hasFace: true }))" "__shot.wrap('qs_ipc', (r, a) => a.target === 'cloud' && a.func === 'status' ? JSON.stringify({ ...JSON.parse(r), avatarPath: '/home/mock/.cache/ewe-cloud/avatar.png' }) : r)" "$st m.prefs.update((p) => ({ ...p, avatarShape: 'rounded' })))" "__shot.nav('User')"
expect user-picture "$(has "$P .ewe-btn" 'Use account picture') && $(seg Rounded)"
scene user-conflict "sync=conflict" User "User: the sync conflict (Resolve in ewe Sync), Settings sync at the top" "$google_off" "__shot.nav('User')" "$(at 'Settings sync')"
expect user-conflict "$(has "$P .ewe-btn" 'Resolve in ewe Sync')"
scene user-signedout "" User "User: not signed in to Nextcloud (Sign in…), sync off" "$google_off" "__shot.wrap('qs_ipc', (r, a) => a.target === 'cloud' && a.func === 'status' ? JSON.stringify({ probed: true, signedIn: false }) : r)" "__shot.nav('User')"
expect user-signedout "$(has "$P .ewe-btn" 'Sign in')"
scene user-shelldown "shell=down" User "User while the shell is down: the account can't be read" "__shot.nav('User')"
expect user-shelldown "$(has "$P" "Can.t be read while the shell")"
scene user-loading "" User "User before the shell answers (\"Reading…\")" "$(hang qs_ipc)" "__shot.nav('User')"
expect user-loading "$(has "$P" 'Reading…')"
scene user-edit-name "" User "User: the name being edited (the field in place of the name)" "$google_off" "__shot.nav('User')" "document.querySelector('$P .user-name').click()"
expect user-edit-name "document.querySelector('$P .user-head input')"
scene user-google "" User "User: Google connected (Gmail unread, Drive folder), scrolled to its end" "__shot.wrap('qs_ipc', (r, a) => a.target === 'google' && a.func === 'status' ? JSON.stringify({ signedIn: true, configured: true, profile: { name: 'Nino Beridze', email: 'nino.beridze@gmail.example' }, mailState: 'ok', mailUnread: 3 }) : r)" "__shot.mock('google_client_info', () => ({ path: '/home/mock/.config/ewe/oauth-client.json', exists: true, valid: true }))" "__shot.nav('User')" "$end"
expect user-google "$(has "$P" '3 unread')"
scene system "pane=About this computer" "About this computer" "About this computer: versions, Plugins (on right now), Session health, Shell"
expect system "$(has "$P" 'Session health')"
scene system-end "pane=About this computer" "About this computer" "About this computer scrolled to its end" "$end"
expect system-end "$(has "$P" 'Restart the shell')"
scene system-restart "pane=About this computer" "About this computer" "Restart the shell? — the dialog" "$(btn 'Restart')"
expect system-restart "__shot.dialog(/Restart the shell/)"
scene system-loading "" "About this computer" "About this computer before the checks answer (\"Checking…\")" "$(hang diagnostics)" "__shot.nav('About this computer')"
expect system-loading "$(has "$P" 'Checking…')"

# ── narrow windows and the live size ──
# every page as it opens at 700 and 560 (the rail is icons below 720) and at
# 880×620 (hyprland.lua's settings-window rule: float, centre, 880×620)
for s in appearance wallpaper animations accessibility layout windowrules displays startup shortcuts \
         network bluetooth input power saver defaults time language user system; do
  narrow "$s" 700; narrow "$s" 560; narrow "$s" 880 620
done
# below 480 the page gives back its side padding
for s in appearance network displays user; do narrow "$s" 460; done
# the rail opens back up while finding a setting; sheets and dialogs narrow
for s in find-results appearance-import network-vpn-add network-details displays-revert startup-add time-formats; do
  narrow "$s" 560
done
narrow find-results 700

# ── --list: the scene list as Markdown ──
if [ "${1:-}" = "--list" ]; then
  echo "| scene | page | what it shows |"
  echo "|---|---|---|"
  for i in "${!names[@]}"; do
    p=${pages[$i]}; [ "$p" != "-" ] || p="(the rail)"
    printf '| `%s` | %s | %s |\n' "${names[$i]}" "$p" "${descs[$i]//|/\\|}"
  done
  exit 0
fi

[ $# -ge 1 ] || { echo "usage: $0 <out-dir> [dark|light …] | --list" >&2; exit 1; }
out=$(realpath -m "$1"); shift
themes=("$@"); [ ${#themes[@]} -gt 0 ] || themes=(dark light)
port=${MOCK_PORT:-5193}
mkdir -p "$out"
[ -f node_modules/vite/bin/vite.js ] || { echo "run npm ci first" >&2; exit 1; }

# ── .dev-mock/: the theme replies, fonts, wallpapers, SHORTCUTS.md ──
ewe=${EWE_DIR:-}
if [ -z "$ewe" ]; then
  for d in "$repo/../ewe" "$repo/../../ewe"; do [ -x "$d/bin/ewe-theme" ] && { ewe=$(realpath "$d"); break; }; done
fi
if [ ! -f .dev-mock/theme-ewe-dark-a11y.json ] || [ -n "${MOCK_REFRESH:-}" ]; then
  [ -n "$ewe" ] && [ -x "$ewe/bin/ewe-theme" ] || { echo "no ewe checkout (EWE_DIR=…/ewe)" >&2; exit 1; }
  echo "making .dev-mock/ from $ewe…" >&2
  mkdir -p .dev-mock/fonts .dev-mock/walls
  cp "$ewe"/design/system/fonts/Geist-Variable.woff2 "$ewe"/design/system/fonts/GeistMono-Variable.woff2 .dev-mock/fonts/
  cp "$ewe"/system/branding/wallpapers/* .dev-mock/walls/
  cp "$ewe"/dotfiles/hypr/SHORTCUTS.md .dev-mock/SHORTCUTS.md
  gen=$(mktemp -d)
  for v in dark light; do
    for mode in plain a11y; do
      mkdir -p "$gen/$v-$mode/ewe"
      printf '[desktop.theme]\nscheme = "ewe-%s"\n' "$v" > "$gen/$v-$mode/ewe/ewe.conf"
      [ "$mode" = plain ] || printf '\n[desktop.accessibility]\nincrease_contrast = true\nreduce_transparency = true\nreduce_motion = true\ntext_scale = 130\n' >> "$gen/$v-$mode/ewe/ewe.conf"
      t() { env -i HOME="$gen" XDG_CONFIG_HOME="$gen/$v-$mode" PATH=/usr/bin:/bin LANG=C.UTF-8 python3 -I "$ewe/bin/ewe-theme" "$@"; }
      if [ "$mode" = plain ]; then
        t show ewe > ".dev-mock/theme-ewe-$v.json"
        t scheme list > ".dev-mock/list-ewe-$v.json"
        t scheme show "ewe-$v" > ".dev-mock/show-ewe-$v.json"
      else
        t show ewe > ".dev-mock/theme-ewe-$v-a11y.json"
      fi
    done
  done
  rm -rf "$gen"
fi

# ── the Vite dev server ──
vite_pid=""
rt_dirs=()
stop() {
  if [ -n "$vite_pid" ]; then kill "$vite_pid" 2>/dev/null || true; wait "$vite_pid" 2>/dev/null || true; fi
  for d in "${rt_dirs[@]}"; do rm -rf "$d"; done
}
trap stop EXIT
up() { curl -s -o /dev/null -f "http://127.0.0.1:$port/dev-mock.html"; }
if ! up; then
  node node_modules/vite/bin/vite.js --config scripts/vite.mock.config.js --port "$port" --strictPort \
    --host 127.0.0.1 > "$out/vite.log" 2>&1 &
  vite_pid=$!
  for _ in $(seq 100); do up && break; sleep 0.2; done
  up || { echo "Vite did not start (see $out/vite.log)" >&2; exit 1; }
  # the first request transforms every module; do it before the clock runs
  curl -s -o /dev/null "http://127.0.0.1:$port/src/main.js" || true
fi

# ── the jobs: one file per theme ──
want=" ${MOCK_SCENES:-} "
log="$out/shots.log"
[ -n "${MOCK_SCENES:-}" ] && touch "$log" || : > "$log"   # a partial run adds to the log
for theme in "${themes[@]}"; do
  jobs="$out/.jobs-$theme.jsonl"; : > "$jobs"
  for i in "${!names[@]}"; do
    [ -z "${MOCK_SCENES:-}" ] || [[ "$want" == *" ${names[$i]} "* ]] || continue
    url="http://127.0.0.1:$port/dev-mock.html?still&scheme=ewe-$theme${queries[$i]:+&${queries[$i]}}"
    python3 -I -c 'import json, sys
url, out, width, height, page, js, expect = sys.argv[1:8]
job = {"url": url, "out": out, "width": int(width), "height": int(height),
       "js": [s for s in js.split("\x1f") if s]}
checks = [expect] if expect else []
if page != "-":
    checks.insert(0, "__shot.on(%s)" % json.dumps(page))
    job["retry"] = ["__shot.nav(%s)" % json.dumps(page)]
if checks:
    job["expect"] = " && ".join("(%s)" % c for c in checks)
print(json.dumps(job, ensure_ascii=False))' \
      "$url" "$out/${names[$i]}-$theme.png" "${widths[$i]}" "${heights[$i]}" "${pages[$i]}" \
      "${scripts[$i]}" "${expects[${names[$i]}]:-}" >> "$jobs"
  done
done

# ── one cage session per theme (side by side unless MOCK_SERIAL) ──
shoot() {
  local theme=$1 jobs="$out/.jobs-$1.jsonl" pass rt
  rm -f "$out/.cage-$theme-1.log" "$out/.cage-$theme-2.log"   # an older run's passes
  [ -s "$jobs" ] || return 0
  # a shot whose state did not come (mock-shot.py says why) gets one more go
  # in a fresh session; the last word on each file is the one that counts
  for pass in 1 2; do
    rt=$(mktemp -d /tmp/ss.XXXXXX); chmod 700 "$rt"
    echo "shooting $(wc -l < "$jobs") scenes in $theme (pass $pass)…" >&2
    env -i HOME="$rt" PATH=/usr/bin:/bin XDG_RUNTIME_DIR="$rt" LANG=en_US.UTF-8 TZ=Asia/Tbilisi \
      NO_AT_BRIDGE=1 XDG_CONFIG_HOME="$rt/config" XDG_DATA_HOME="$rt/data" XDG_CACHE_HOME="$rt/cache" \
      WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
      MOCK_SHOT_DEBUG="${MOCK_SHOT_DEBUG:-}" \
      dbus-run-session -- cage -- python3 -I "$repo/scripts/mock-shot.py" --jobs "$jobs" \
      ${MOCK_STILL_FOR:+--still-for "$MOCK_STILL_FOR"} \
      > "$out/.cage-$theme-$pass.log" 2>&1 || true
    for m in "$rt/doc" "$rt/gvfs"; do fusermount3 -uz "$m" 2>/dev/null || true; done
    rm -rf "$rt"
    python3 -I -c 'import json, sys
failed = {json.loads(l)["out"] for l in open(sys.argv[2]) if l.startswith("{\"out\"") and not json.loads(l).get("ok")}
for l in open(sys.argv[1]):
    if json.loads(l)["out"] in failed: print(l, end="")' "$jobs" "$out/.cage-$theme-$pass.log" > "$jobs.again"
    mv "$jobs.again" "$jobs"
    [ -s "$jobs" ] || break
  done
  rm -f "$jobs"
}
pids=()
for theme in "${themes[@]}"; do
  if [ -n "${MOCK_SERIAL:-}" ]; then shoot "$theme"; else shoot "$theme" & pids+=($!); fi
done
for p in "${pids[@]}"; do wait "$p" || true; done
for theme in "${themes[@]}"; do
  for pass in 1 2; do
    [ ! -f "$out/.cage-$theme-$pass.log" ] || grep '^{"out"' "$out/.cage-$theme-$pass.log" >> "$log" || true
  done
done
python3 -I -c 'import json, sys
rows = list({r["out"]: r for r in (json.loads(l) for l in open(sys.argv[1]) if l.strip())}.values())
bad = [r for r in rows if not r.get("ok")]
loose = [r["out"] for r in rows if r.get("ok") and not r.get("settled")]
print(f"{len(rows) - len(bad)} shots in {sys.argv[2]}", file=sys.stderr)
for r in bad: print("FAILED", r["out"], r.get("error"), file=sys.stderr)
for o in loose: print("never still (last grab kept):", o, file=sys.stderr)
sys.exit(1 if bad else 0)' "$log" "$out"
