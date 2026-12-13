# ewe Settings on libewe — the port (2026-12-13)

Owner, 2026-12-13: "follow plan and move one repo to libewe … plan next app and implement it
with libewe … ewe-shell we are not improving it here, just apps migration". RFC-014 §6 Phase 4
orders the ports "Settings, Komble, Safe, Mobile, then Files/Viewer; Mail and Player last";
Files (ewe-apps 0.8), Sync (0.19) and Komble (0.29) are done, so **ewe Settings is the fourth**.

ewe Settings (`ewe-settings`, 0.27.1-beta) leaves Tauri + WebKitGTK + Svelte and becomes a native
Rust app on **libewe** (`github.com/prj786/libewe`, RFC-014), the way Komble was ported
(`komble-arch/docs/KOMBLE-LIBEWE.md` — read it: its rules, scripts, gotchas and lessons apply
here unchanged unless this file says otherwise). The Rust back end stays; the page
(`src/App.svelte`, `src/lib/components/*.svelte`, `src/lib/*.js`, `app.css`, `components.css`,
`tokens.css`) becomes `view` + `update`, and the page's pure logic (`hypr.js`, `overrides.js`,
`animations.js`, `persist.js`, `search.js`, `stores.js`, `theme.js`) becomes Rust in
`settings-core`, tested.

## The three rules of this port

1. **The design does not change.** Same layout, sizes, spacing, colours (tokens), words, icons,
   states, keys and behaviour as ewe Settings 0.27.1-beta. The old page is the spec: `src/` at
   `v0.27.1-beta` (= main `b1a2b88`). English strings are copied verbatim. Reference screenshots
   of 0.27.1 (dark + light, 1020×700, every page and state, plus narrow) are made from the dev
   mock (`dev-mock.html`, the way Komble's `scripts/mock-shots.sh` at `tauri-final` did); compare
   the new app's shot of the same scene side by side before calling a page done. Every look is a
   libewe component or a class built from tokens — no raw colour, size or duration (house rule 8;
   `cargo ewe lint` clean).
2. **Faster and sturdier, measured.** No web view, no IPC, no JS. Nothing blocks the UI thread:
   every back-end call (nmcli, bluetoothctl, hyprctl, timedatectl, localectl, ewe-conf, ewe-theme,
   pacman) is a `Task`; only the newest answer of a repeated query lands. Measured against the
   installed Tauri build (`/usr/bin/ewe-settings`) back to back: first frame, PSS, PSS with every
   page visited.
3. **Same contracts — and byte-identical files.** Binary `ewe-settings`, app id /
   `StartupWMClass` `ewe-settings`, the same desktop entry, `--page <id>` / `--page=<id>` (also
   handed to the running instance), single instance, the same files on disk, the same `qs ipc`
   calls, the same `ewe-conf` writes. **`hypr.js` is "ported line-for-line from the shell's
   Settings.qml + HyprMon.qml so both writers emit byte-identical files"** — its Rust port must
   produce byte-identical output: parity tests run the old JS (node) and the Rust on the same
   inputs and compare (`settings-core/tests/hypr_parity.rs` + fixtures). Nothing in ewe, the
   shell or other apps changes. Until the switch the new binary is `ewe-settings-next` (App::ID
   `ewe-settings-next`) so it never takes the installed Settings' name.

## Decisions taken for this port (lead, 2026-12-13)

| question | decision | why |
|---|---|---|
| libewe rev | libewe `main` **`0fa4886`** (2026-12-09), pinned by rev (both lines + the workspace's `[patch.crates-io] iced_tiny_skia` at the same rev) | newest main: the renderer perf/idle-repaint fixes (#5, #6) help apps too |
| writing `ewe.conf` | through the **installed `ewe-conf` program**, as 0.27.1 does (`set_conf` → `ewe-conf set`), not libewe's in-process `Writer::system()` | the Rust ewe-conf is RFC-016's (the shell lane's) and not switched over in ewe yet (RFC-016 §11 1c); one writer stays one writer (house rule 1). Flip to `Writer::system()` when ewe ships the Rust ewe-conf |
| `ewe-system` (libewe's network/Bluetooth/power models) | **not adopted** in this port; Settings keeps its own back end (nmcli, bluetoothctl, …) moved to `settings-core` | parity first; ewe-system belongs to the shell lane (not improved here). Follow-up after the switch |
| renderer | tiny-skia, like Files, Sync and Komble | same numbers, no GPU stalls |
| words | English verbatim, no catalogue (0.27.1 has none) | parity; a words slice can follow later as for Komble |
| shell side | nothing changes in `ewe/` — Settings keeps writing the same json/lua/conf files and calling the same `qs ipc` verbs | apps migration only |

## Layout

```
Cargo.toml           the native workspace: crates/settings-core + app (src-tauri excluded: its
                     own lock and target, so the Tauri CLI, the PKGBUILD and CI are unchanged
                     until the switch). [patch.crates-io] iced_tiny_skia = libewe's, same rev.
crates/settings-core settings-core: the back end, no UI toolkit. Moved out of src-tauri/src with
                     git mv (backend, language, addons, shell, crash, util; tests with them) — the
                     Tauri build calls it through thin #[tauri::command] wrappers. New: the page's
                     pure logic in Rust: hypr (displays/idle/binds/rules/input generation and
                     parsing, byte-identical to hypr.js), overrides, animations, persist, search
                     (the index), launch (--page parsing, shared by both builds).
app/                 the libewe app: package + binary `ewe-settings-next` until the switch.
scripts/             mock-shot(s) (0.27.1's reference shots from dev-mock.html), shot(s).sh (the
                     app's --shot scenes), side.py (side by side), measure.sh.
```

## Phases

| phase | what | who |
|---|---|---|
| 0 | this plan; the contract inventory (below, filled by the ref agent); reference shots of 0.27.1 (both themes, every page and state, narrow) + the measuring script, branch `settings/ref` | lead + agent (Opus) |
| 1 | foundation (`feat/settings-libewe`): settings-core split (Tauri build still on it), the hypr parity harness (node vs Rust), the app `ewe-settings-next` — window 1020×700, no client decorations, its own header, the side navigation (four groups, icons, the find field with results + reveal/flash of the found row, Ctrl+1…9, Up/Down, Ctrl+F), the narrow tier, toasts, live theme, single instance + `--page`, `--version`, `--shot=` scenes, tests — and the **Look** group: Appearance, Wallpaper, Animations, Accessibility | agent (Opus) |
| 2 | in parallel, branches off phase 1: **desktop** (Layout, Window rules, Displays + the revert countdown, Startup apps, Keyboard shortcuts); **net** (Network + connection details + VPN + wired + Wi-Fi, Bluetooth); **devices** (Keyboard and mouse, Typing languages, Power, Screensaver); **system** (Default apps, Time and place, Language, User, About this computer). Each slice ports its part of hypr.js with parity tests and fills its search-index entries | agents (Opus) |
| 3 | merge (`int/settings-phase2`): every page in one app, parity shots of every scene in both themes beside 0.27.1, flows across pages, measurements, a read-only review (Fable) and its fixes, the switch checklist | lead + agents |
| 4 | the switch: src-tauri and the Svelte page removed (tag `tauri-final`), `app/` built as `ewe-settings`, PKGBUILD (cargo, no npm/webkit2gtk), release — **only when the owner says** | lead |

## The contract inventory

(phase 0 — the ref agent fills this in: every caller of `ewe-settings`, every file read/written,
every program run, every `qs ipc` verb, every flag — in Komble's table format.)

## Shots (the recipe)

(phase 0/1.)

## Measured

(phase 1 and 3.)

## Known differences from 0.27.1

(phase 3.)

## Gotchas

(as found.)

## Status

- 2026-12-13: plan written; worktree `.wt/settings-libewe` (`feat/settings-libewe` from
  `v0.27.1-beta`); phase 0 (ref) and phase 1 (foundation) started.
