# ewe Settings — the parity scenes

The reference shots of ewe Settings 0.27.1 (the Tauri + Svelte app) and the parity checklist for
the libewe port (`docs/SETTINGS-LIBEWE.md`). Every scene below is one state of the window. The
reference is `scripts/mock-shots.sh <dir>` (dev-mock.html in WebKitGTK, headless), which writes
`<dir>/<scene>-dark.png` and `<dir>/<scene>-light.png` (Ewe Dark, Ewe Light). The libewe app
shoots the same scene with `--shot=<scene>`; `scripts/side.py` puts the two side by side and lists
the scenes still without a native shot.

- **Names**: `<page-id>` is a page as it opens (the 19 ids of `src/lib/pages.js`, the same ids
  `--page` takes); `<page-id>-<state>` a state of it; `find-*`, `toast*`, `error-banner`,
  `shell-down` are the window's own. `<scene>-w<width>` is the same scene in a narrower window:
  700 and 560 (below 720 px the rail is icons), 460 (below 480 px the page's side padding shrinks),
  and `-w880` = 880×620, the size `hyprland.lua`'s `settings-window` rule gives the window live.
  Every other scene is 1020×700 (the Tauri window).
- **Data**: dev-mock.html's answers, plus what the scene changes (each scene in `mock-shots.sh`
  says it: `__shot.mock(cmd, …)` answers a command, `__shot.wrap(cmd, …)` changes the mock's
  answer, `__shot.lib('stores')…` sets the page's own store, then the clicks). The app's `--shot`
  scene must set up the same data and the same state.
- **Fixed for every shot**: the clock (2026-12-13 10:30, Asia/Tbilisi), `LANG=en_US.UTF-8`, CSS
  transitions and animations off (a toast stays up), timers that would end the state frozen
  (`__shot.freeze`: the display countdown at 10 s, the find flash, the armed Forget), the fonts
  (Geist, Geist Mono, Lucide), the theme from `ewe-theme show` of the ewe checkout beside the repo
  (`.dev-mock/`, made by the script).
- **"at the top"** in a description means the named group's top edge at the top of the page's
  scroll area (`scrollIntoView({block: "start"})`, as far as the page can scroll); **"scrolled to
  its end"** means every scroll area of the page (and an open sheet) at its end; the rail never
  scrolls.

`scripts/mock-shots.sh --list` prints the table below; regenerate this file with it when a scene
changes.

| scene | page | what it shows |
|---|---|---|
| `appearance` | Appearance | The start page: Appearance, the rail with its four groups, ewe's version in the foot |
| `find-results` | (the rail) | Find a setting: "bar" typed, the results replace the groups (label + where; pages first) |
| `find-empty` | (the rail) | Find a setting: a query that finds nothing |
| `find-reveal` | (the rail) | Find a setting: "glass" + Enter opened Appearance, scrolled to the Glass row and marked it (the 2.4 s flash held) |
| `toast` | Appearance | A success toast at the bottom ("Applied **Ewe Light**"), its timer held |
| `toast-action` | Appearance | A toast with an action ("Duplicated as **Ewe Dark copy**" · Apply) |
| `error-banner` | Appearance | The error banner (danger Inline alert) at the top of the pane, dismissable |
| `shell-down` | Appearance | The shell does not answer: every page opens with "The shell isn't running" and Start the shell |
| `appearance-end` | Appearance | Appearance scrolled to its end: Glass, Windows, Sound |
| `appearance-glass` | Appearance | Glass on at 85 %: the Opacity slider under it |
| `appearance-glass-low` | Appearance | Glass at 50 %: the warning that text can be hard to read |
| `appearance-solid` | Appearance | Reduce transparency on (every accessibility mode on, so the look is ewe-theme's for them too): the Glass alert, App blur and Window transparency off and dimmed |
| `appearance-user-scheme` | Appearance | A user scheme (Gruvbox Dark) in use: its card with the Adjusted badge, "Changing it changes Gruvbox Dark.", the accent alert naming the adjusted roles |
| `appearance-scheme-menu` | Appearance | A user scheme card's overflow menu: Apply, Copy as YAML, Duplicate, Remove… |
| `appearance-remove` | Appearance | Remove a user scheme: the danger dialog naming it |
| `appearance-custom-accent` | Appearance | A custom accent (#3a86ff, not a preset): one more selected swatch, its hex |
| `appearance-import` | Appearance | The Import scheme sheet, empty |
| `appearance-import-json` | Appearance | Import scheme with a .json address: the Catppuccin flavor field appears |
| `appearance-import-error` | Appearance | Import scheme failed: the danger alert in the sheet |
| `wallpaper` | Wallpaper | Wallpaper: the shipped pictures, ewe-flock in use (check), two displays so "Set for" shows |
| `wallpaper-empty` | Wallpaper | Wallpaper: the folder has no pictures (the empty state with Choose file…) |
| `wallpaper-video` | Wallpaper | Wallpaper: a video in use: the battery warning, the Video badge, Mute video wallpapers on |
| `animations` | Animations | Animations: Snappy (the default), everything on |
| `animations-expanded` | Animations | Animations: Window open's settings unfolded (Duration, Curve, Style, Pop-in scale) |
| `animations-end` | Animations | Animations scrolled to its end (Fine-tune, every row folded) |
| `animations-off` | Animations | Animations off: Speed, Character and Fine-tune dimmed |
| `animations-custom` | Animations | Animations: your own mix (Window open at 340 ms): no preset chosen, "Custom: your own mix…" |
| `animations-loading` | Animations | Animations before animations.json is read: "Reading the animations…" |
| `accessibility` | Accessibility | Accessibility: every mode off |
| `accessibility-on` | Accessibility | Accessibility with every mode on (Increase contrast, Reduce transparency, text 130 %, Reduce motion): the whole window in ewe-theme's tokens for them |
| `layout` | Layout | Layout: Dwindle, gaps and borders, the top bar |
| `layout-end` | Layout | Layout scrolled to its end: Status row and Dock (no Dock plugin: Open Komble) |
| `layout-scrolling` | Layout | Layout: Scrolling style, the Column width slider under it |
| `layout-merged` | Layout | Layout: Bar and dock Merged (its own descriptions) |
| `layout-bar-off` | Layout | Layout: the top bar off, its rows dimmed |
| `layout-dock` | Layout | Layout with the Dock plugin installed: Dock settings (scrolled to its end) |
| `windowrules` | Window rules | Window rules: three rules (workspace, floating, tiled), each class editable |
| `windowrules-empty` | Window rules | Window rules: none yet (the empty state) |
| `windowrules-add` | Window rules | Window rules: the Add a rule for… sheet with the apps |
| `windowrules-select` | Window rules | Window rules: a rule's workspace list open |
| `displays` | Displays | Displays: two displays (built-in + Dell), the arrangement, Workspaces, the first display's settings |
| `displays-end` | Displays | Displays scrolled to its end (the Dell's group, Turn off) |
| `displays-revert` | Displays | Keep these display settings? — the confirm-or-revert dialog, its countdown held at 10 s |
| `displays-one` | Displays | Displays with one display: no arrangement, no Mirror, no Turn off |
| `displays-off` | Displays | Displays with the Dell turned off: "Turned off" + Turn on, no arrangement |
| `displays-loading` | Displays | Displays before Hyprland answers: "Reading the displays…" |
| `displays-empty` | Displays | Displays: Hyprland lists none (the empty state) |
| `startup` | Startup apps | Startup apps: two apps, one switched off ("Won't open at sign-in") |
| `startup-empty` | Startup apps | Startup apps: nothing (the empty state) |
| `startup-add` | Startup apps | Startup apps: the Add an app sheet |
| `startup-add-nomatch` | Startup apps | Startup apps: the Add an app sheet, a search that finds nothing |
| `shortcuts` | Keyboard shortcuts | Keyboard shortcuts: the mock's two groups (Windows, Workspaces), keys as Kbd |
| `shortcuts-full` | Keyboard shortcuts | Keyboard shortcuts from ewe's real SHORTCUTS.md (plugins' rows hidden unless the plugin is on) |
| `shortcuts-full-end` | Keyboard shortcuts | The same, scrolled to its end |
| `shortcuts-empty` | Keyboard shortcuts | Keyboard shortcuts: SHORTCUTS.md missing (the empty state) |
| `network` | Network | Network: Wi-Fi on and connected (three networks), Wired (no cable), Active connections |
| `network-end` | Network | Network scrolled to its end: Saved networks, VPN, This computer, SSH hosts |
| `network-loading` | Network | Network before NetworkManager answers: "Checking the network…" |
| `network-password` | Network | Network: a secured network with no saved key clicked: its password row |
| `network-connecting` | Network | Network: joining an open network (spinner, "Connecting…") |
| `network-wifi-off` | Network | Network: Wi-Fi off |
| `network-many` | Network | Network: nine networks nearby, six shown, "Show all 9 networks" |
| `network-wired` | Network | Network: a cable plugged in and connected (Wired on), Wi-Fi off |
| `network-nodevices` | Network | Network on a computer with no Wi-Fi and no cable: nothing connected, no saved networks, no VPNs |
| `network-vpn-credentials` | Network | Network: a VPN that needs its user name and password once: the inline credentials form |
| `network-vpn-add` | Network | Network: the Add a VPN sheet (L2TP/IPsec) |
| `network-vpn-import` | Network | Network: the Add a VPN sheet, OpenVPN from a file |
| `network-details` | Network | Network: a saved network's details sheet (Now, General) |
| `network-details-end` | Network | The details sheet scrolled to its end (DNS, IPv6, Advanced, Forget / Cancel / Save) |
| `network-details-manual` | Network | The details sheet: IPv4 Manual (address and gateway fields), the IPv4 group at the top |
| `network-details-forget` | Network | The details sheet: Forget pressed once (armed, "Forget office") |
| `network-details-loading` | Network | The details sheet before nmcli answers: "Reading the connection…" |
| `network-details-error` | Network | The details sheet when nmcli fails: "Couldn't read this connection" |
| `bluetooth` | Bluetooth | Bluetooth on: two paired devices (one connected, battery), one nearby |
| `bluetooth-loading` | Bluetooth | Bluetooth before ewe-bt answers: "Checking Bluetooth…" |
| `bluetooth-noadapter` | Bluetooth | Bluetooth: no adapter (the compact empty state) |
| `bluetooth-error` | Bluetooth | Bluetooth: ewe-bt fails ("Bluetooth isn't answering" + the reason) |
| `bluetooth-off` | Bluetooth | Bluetooth off |
| `bluetooth-searching` | Bluetooth | Bluetooth: Search pressed ("Searching…" with a spinner) |
| `bluetooth-pairing` | Bluetooth | Bluetooth: pairing a nearby device ("Pairing… Answer the prompt…") |
| `bluetooth-menu` | Bluetooth | Bluetooth: a paired device's menu (Forget …) |
| `bluetooth-empty` | Bluetooth | Bluetooth on with nothing paired or nearby |
| `bluetooth-shell-down` | Bluetooth | Bluetooth while the shell is down: the pairing warning under the shell alert |
| `input` | Keyboard and mouse | Keyboard and mouse: one layout (US), Typing |
| `input-layouts` | Keyboard and mouse | Keyboard and mouse: two layouts (US, Georgian Ergonomic), Alt+Shift switches, Num Lock on |
| `input-mouse` | Keyboard and mouse | Keyboard and mouse: the Mouse group at the top (Configure, Pointer speed, …) |
| `input-end` | Keyboard and mouse | Keyboard and mouse scrolled to its end: Cursor and Touchpad |
| `input-add-layout` | Keyboard and mouse | Keyboard and mouse: the Add a keyboard layout sheet |
| `input-loading` | Keyboard and mouse | Keyboard and mouse before Hyprland answers: "Reading the input settings…" |
| `input-ime-none` | Keyboard and mouse | Typing in other languages: none added |
| `input-ime` | Keyboard and mouse | Typing in other languages: Chinese and Japanese, on, Language options |
| `input-ime-missing` | Keyboard and mouse | Typing in other languages synced from the account but not installed here: the warning with Install |
| `input-ime-signout` | Keyboard and mouse | Typing in other languages just turned on: "Sign out once for older apps" |
| `input-ime-off` | Keyboard and mouse | Typing in other languages switched off (the engines dimmed) |
| `input-ime-add` | Keyboard and mouse | Typing in other languages: the Add a language sheet with download sizes |
| `power` | Power | Power: the lid, a battery at 84 % with a charge limit, the keyboard light |
| `power-end` | Power | Power scrolled to its end: Performance, Gaming, On battery |
| `power-game-on` | Power | Power: game mode on (Ultra, while a game runs): its steps listed |
| `power-desktop` | Power | Power on a desktop: no battery, no keyboard light, no power profiles, an ewe without ewe-game |
| `power-limits` | Power | Power: Performance at the top — the power profile and Quiet power limits on ("Balanced holds the processor at 17 W, like Windows") |
| `power-gaming` | Power | Power: Gaming at the top — Auto (Balanced on this laptop), Games open on Auto (the 100 Hz desk display), fullscreen, the frame rate cap's advice |
| `power-gaming-desktop` | Power | Power on a desktop with this ewe: Auto is Ultra, one 165 Hz display with variable refresh, the cap on Auto (no cap needed), no quiet power limits |
| `power-gaming-old` | Power | Power with an ewe-game from before the display and cap keys and no ewe-power: the Gaming rows it always had |
| `power-gaming-missing` | Power | Power: quiet power limits this processor cannot take, MangoHud missing (the cap dimmed, why), the chosen display unplugged |
| `power-gaming-restart` | Power | Power: a cap of 50 chosen while Steam runs — "Restart Steam to start the frame cap", the select still usable |
| `power-limits-thermald` | Power | Power: Quiet power limits chosen (on) but thermald holds the limits — its reason under the switch, no watts |
| `power-limits-refused` | Power | Power: Quiet power limits turned off on a computer where polkit refuses the system side — the plain banner, the line "Saved as off, but the system side has not followed yet" |
| `saver` | Screensaver | Screensaver off (Preview disabled), the idle timeline in words |
| `saver-on` | Screensaver | Screensaver on after 5 min, Clock, lock 5 min after it starts |
| `saver-lock` | Screensaver | Screensaver: Require password (straight to the lock screen; Style and Lock after dimmed) |
| `saver-nohypridle` | Screensaver | Screensaver: hypridle missing (the warning) |
| `defaults` | Default apps | Default apps: nine kinds, the apps' own names, None installed where there is none |
| `defaults-loading` | Default apps | Default apps before xdg-mime answers (each row "…") |
| `defaults-select` | Default apps | Default apps: the Browser list open |
| `time` | Time and place | Time and place: the clock (pinned), network time in sync, the zone set automatically, Formats from en_GB |
| `time-manual` | Time and place | Time and place: the zone picked by hand (Region + Zone lists) |
| `time-formats` | Time and place | Time and place: the Formats sheet (regions written their own way) |
| `time-formats-search` | Time and place | The Formats sheet searched for "ger" |
| `language` | Language | Language: English (United States), spelling in en_US (chosen from the display language) |
| `language-ka` | Language | Language on a Georgian desktop: Firefox/LibreOffice packs, dictionaries missing (Open Komble / Download), "Not in ewe Browser yet" |
| `language-ka-top` | Language | The same, at the top (Display language, Also for your apps) |
| `language-sheet` | Language | Language: the Display language sheet (Needs setup marks) |
| `language-add` | Language | Language: the Add a spelling language sheet |
| `user` | User | User: you (initial avatar), the Nextcloud account with storage, Google not connected |
| `user-end` | User | User scrolled to its end: Settings sync, Google |
| `user-picture` | User | User with a picture (~/.face, Rounded) and the account's own picture (Use account picture) |
| `user-conflict` | User | User: the sync conflict (Resolve in ewe Sync), Settings sync at the top |
| `user-signedout` | User | User: not signed in to Nextcloud (Sign in…), sync off |
| `user-shelldown` | User | User while the shell is down: the account can't be read |
| `user-loading` | User | User before the shell answers ("Reading…") |
| `user-edit-name` | User | User: the name being edited (the field in place of the name) |
| `user-google` | User | User: Google connected (Gmail unread, Drive folder), scrolled to its end |
| `system` | About this computer | About this computer: versions, Plugins (on right now), Session health, Shell |
| `system-end` | About this computer | About this computer scrolled to its end |
| `system-restart` | About this computer | Restart the shell? — the dialog |
| `system-loading` | About this computer | About this computer before the checks answer ("Checking…") |
| `appearance-w700` | Appearance | `appearance` in a 700×700 window |
| `appearance-w560` | Appearance | `appearance` in a 560×700 window |
| `appearance-w880` | Appearance | `appearance` in a 880×620 window |
| `wallpaper-w700` | Wallpaper | `wallpaper` in a 700×700 window |
| `wallpaper-w560` | Wallpaper | `wallpaper` in a 560×700 window |
| `wallpaper-w880` | Wallpaper | `wallpaper` in a 880×620 window |
| `animations-w700` | Animations | `animations` in a 700×700 window |
| `animations-w560` | Animations | `animations` in a 560×700 window |
| `animations-w880` | Animations | `animations` in a 880×620 window |
| `accessibility-w700` | Accessibility | `accessibility` in a 700×700 window |
| `accessibility-w560` | Accessibility | `accessibility` in a 560×700 window |
| `accessibility-w880` | Accessibility | `accessibility` in a 880×620 window |
| `layout-w700` | Layout | `layout` in a 700×700 window |
| `layout-w560` | Layout | `layout` in a 560×700 window |
| `layout-w880` | Layout | `layout` in a 880×620 window |
| `windowrules-w700` | Window rules | `windowrules` in a 700×700 window |
| `windowrules-w560` | Window rules | `windowrules` in a 560×700 window |
| `windowrules-w880` | Window rules | `windowrules` in a 880×620 window |
| `displays-w700` | Displays | `displays` in a 700×700 window |
| `displays-w560` | Displays | `displays` in a 560×700 window |
| `displays-w880` | Displays | `displays` in a 880×620 window |
| `startup-w700` | Startup apps | `startup` in a 700×700 window |
| `startup-w560` | Startup apps | `startup` in a 560×700 window |
| `startup-w880` | Startup apps | `startup` in a 880×620 window |
| `shortcuts-w700` | Keyboard shortcuts | `shortcuts` in a 700×700 window |
| `shortcuts-w560` | Keyboard shortcuts | `shortcuts` in a 560×700 window |
| `shortcuts-w880` | Keyboard shortcuts | `shortcuts` in a 880×620 window |
| `network-w700` | Network | `network` in a 700×700 window |
| `network-w560` | Network | `network` in a 560×700 window |
| `network-w880` | Network | `network` in a 880×620 window |
| `bluetooth-w700` | Bluetooth | `bluetooth` in a 700×700 window |
| `bluetooth-w560` | Bluetooth | `bluetooth` in a 560×700 window |
| `bluetooth-w880` | Bluetooth | `bluetooth` in a 880×620 window |
| `input-w700` | Keyboard and mouse | `input` in a 700×700 window |
| `input-w560` | Keyboard and mouse | `input` in a 560×700 window |
| `input-w880` | Keyboard and mouse | `input` in a 880×620 window |
| `power-w700` | Power | `power` in a 700×700 window |
| `power-w560` | Power | `power` in a 560×700 window |
| `power-w880` | Power | `power` in a 880×620 window |
| `saver-w700` | Screensaver | `saver` in a 700×700 window |
| `saver-w560` | Screensaver | `saver` in a 560×700 window |
| `saver-w880` | Screensaver | `saver` in a 880×620 window |
| `defaults-w700` | Default apps | `defaults` in a 700×700 window |
| `defaults-w560` | Default apps | `defaults` in a 560×700 window |
| `defaults-w880` | Default apps | `defaults` in a 880×620 window |
| `time-w700` | Time and place | `time` in a 700×700 window |
| `time-w560` | Time and place | `time` in a 560×700 window |
| `time-w880` | Time and place | `time` in a 880×620 window |
| `language-w700` | Language | `language` in a 700×700 window |
| `language-w560` | Language | `language` in a 560×700 window |
| `language-w880` | Language | `language` in a 880×620 window |
| `user-w700` | User | `user` in a 700×700 window |
| `user-w560` | User | `user` in a 560×700 window |
| `user-w880` | User | `user` in a 880×620 window |
| `system-w700` | About this computer | `system` in a 700×700 window |
| `system-w560` | About this computer | `system` in a 560×700 window |
| `system-w880` | About this computer | `system` in a 880×620 window |
| `appearance-w460` | Appearance | `appearance` in a 460×700 window |
| `network-w460` | Network | `network` in a 460×700 window |
| `displays-w460` | Displays | `displays` in a 460×700 window |
| `user-w460` | User | `user` in a 460×700 window |
| `find-results-w560` | (the rail) | `find-results` in a 560×700 window |
| `appearance-import-w560` | Appearance | `appearance-import` in a 560×700 window |
| `network-vpn-add-w560` | Network | `network-vpn-add` in a 560×700 window |
| `network-details-w560` | Network | `network-details` in a 560×700 window |
| `displays-revert-w560` | Displays | `displays-revert` in a 560×700 window |
| `startup-add-w560` | Startup apps | `startup-add` in a 560×700 window |
| `time-formats-w560` | Time and place | `time-formats` in a 560×700 window |
| `find-results-w700` | (the rail) | `find-results` in a 700×700 window |
