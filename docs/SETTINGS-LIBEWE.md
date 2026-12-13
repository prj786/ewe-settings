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
| `monitors.lua` (lead, phase 1) | the Rust port follows the **shell's current** `HyprMon.qml luaArgs` (always `disabled = false`, `transform`, `mirror = ""`), fixture-tested against its logic; every other hypr.js output stays byte-identical to hypr.js | "both writers byte-identical" is the contract; 0.27.1 and the shell already diverge since ewe `89da8ea` — recorded under "Known differences" as an intended fix |
| the window title (lead, phase 1) | exactly `ewe Settings` while the app id is `ewe-settings-next` | ewe's `hyprland.lua:808` floats the window by title (`^ewe [Ss]ettings$`, 880×620) |
| the last Glass opacity (lead, phase 1) | `$XDG_STATE_HOME/<app id>/last-glass.json` (libewe's app-state helper; `ewe-settings-next` until the switch) | 0.27.1 kept it in WebKit's localStorage (`ewe-settings.lastGlass`), per machine |

## Layout

```
Cargo.toml           the native workspace: crates/settings-core + app (src-tauri excluded: its
                     own lock and target, so the Tauri CLI, the PKGBUILD and CI are unchanged
                     until the switch). [patch.crates-io] iced_tiny_skia = libewe's, same rev;
                     release: fat LTO, opt-level "s", tiny-skia/-path/iced_tiny_skia at 3;
                     profile `fast` for shots.
crates/settings-core settings-core: no UI toolkit. Moved out of src-tauri/src with git mv:
                     backend, language, addons, shell, crash, util (tests with them); the Tauri
                     build calls them through thin #[tauri::command] wrappers
                     (src-tauri/src/commands.rs). New: api (every api.js command as a typed
                     async method over one invoke, real or fake), js (JavaScript's numbers,
                     toFixed, Math.round, parseInt/Float, ordered objects, JSON.stringify),
                     hypr/ (hypr.js: animations, wallpapers done; displays, rules, shortcuts,
                     apps, input, idle for the slices), overrides + animations (the write-through
                     flows, call for call), flow (the stores they share, what they say), look
                     (stores.js, theme.js, the Look pages' rules), search (search.js, one row
                     table per page), pages (pages.js), launch (--page, both builds).
                     tests/hypr_parity.rs + tests/parity/{run.mjs,expected.json,README.md}.
app/                 the libewe app: package + binary `ewe-settings-next` (lib `ewe_settings`)
                     until the switch. app/demo/*.json: the demo's theme answers (real ewe-theme
                     output, scripts/demo-data.sh) and the scenes' own data.
scripts/             (phase 0) mock-shots.sh, mock-shot.py, vite.mock.config.js: 0.27.1's
                     reference shots; scenes.md (the 197 scenes); side.py; measure.sh.
                     (phase 1) shot.sh, shots.sh (the app's --shot scenes), demo-data.sh.
```

## Phases

| phase | what | who |
|---|---|---|
| 0 | this plan; the contract inventory (below, filled by the ref agent); reference shots of 0.27.1 (both themes, every page and state, narrow) + the measuring script, branch `settings/ref` | lead + agent (Opus) |
| 1 | foundation (`feat/settings-libewe`): settings-core split (Tauri build still on it), the hypr parity harness (node vs Rust), the app `ewe-settings-next` — window 1020×700, no client decorations, its own header, the side navigation (four groups, icons, the find field with results + reveal/flash of the found row, Ctrl+1…9, Up/Down, Ctrl+F), the narrow tier, toasts, live theme, single instance + `--page`, `--version`, `--shot=` scenes, tests — and the **Look** group: Appearance, Wallpaper, Animations, Accessibility | agent (Opus) |
| 2 | in parallel, branches off phase 1: **desktop** (Layout, Window rules, Displays + the revert countdown, Startup apps, Keyboard shortcuts); **net** (Network + connection details + VPN + wired + Wi-Fi, Bluetooth); **devices** (Keyboard and mouse, Typing languages, Power, Screensaver); **system** (Default apps, Time and place, Language, User, About this computer). Each slice ports its part of hypr.js with parity tests and fills its search-index entries | agents (Opus) |
| 3 | merge (`int/settings-phase2`): every page in one app, parity shots of every scene in both themes beside 0.27.1, flows across pages, measurements, a read-only review (Fable) and its fixes, the switch checklist | lead + agents |
| 4 | the switch: src-tauri and the Svelte page removed (tag `tauri-final`), `app/` built as `ewe-settings`, PKGBUILD (cargo, no npm/webkit2gtk), release — **only when the owner says** | lead |

## Architecture (phase 1)

### The module map (`app/src`)

```
main.rs        tiny-skia unless ICED_BACKEND says otherwise; ewe::app::run::<Settings>
lib.rs         the modules
app.rs         Settings (the App): Cx + Pages + Find + Launch; Message; update; view (the rail,
               the error banner, the page, the page's sheet and dialog, the toasts; the root
               sized for --shot-width/height); keys (Ctrl+1…9, Ctrl+F, Esc); the shell probe;
               Find's reveal state machine; App::ID "ewe-settings-next", title "ewe Settings"
cx.rs          Cx, what every page shares: api, stores (settings_core::flow::Stores: prefs,
               layout, anim), theme (ewe-theme show) + accent_presets, shell_up/misses,
               version, addons, error (the banner), toasts + said, page, found, tier;
               Ran<T> (what a job brings back), job! (run a job off the UI thread),
               fetch_theme (numbered: an older answer never replaces a newer one),
               landed() (merge what a job touched, its toast, its banner), say/say_with/fail
pages/mod.rs   PageId (19, pages.js order), the registry macro: Pages, PageMsg, Layers
               (sheet + dialog), open/update/view/layers/scene/subscription/reset/demo
pages/*.rs     one module per page — Look: appearance, wallpaper, animations, accessibility;
               the 15 others are placeholders for the slices
parts.rs       the page grammar: page() (header + scroll area + the shell's alert), Group
               (overline title, desc, a well of rows, or bare blocks; Find's marks), Row,
               toggle_row, slider_row (+ SliderHold), select_row (+ Choice), seg, Alert
               (alert()), well(), note(), row_pad(), small(), page_action(), placeholder()
grid.rs        fill_grid (CSS repeat(auto-fill, minmax(..)), .start(), .aspect()), fold (a line
               whose trail drops under its lead when narrow: the page header)
rail.rs        the rail (App.svelte's .settings-nav): brand, Find, groups or results, version
find.rs        Find a setting's state and messages
reveal.rs      the reveal: scroll a container to the middle (or top) of the page, focus the
               first control inside it (two-pass widget operation)
style.rs       the app's own looks from tokens (found mark, row hover, scheme card, choice card,
               dashed edge, wallpaper tile, swatch, banner …)
demo.rs        Demo (the Fake: dev-mock.html's answers + the scenes' changes), scene_start,
               scene, scroll_end, scroll_to_group, base/page_of (scene names)
launch.rs      Launch: --page, --shot, --shot-width/height
trace.rs       start-up marks (EWE_APPS_TRACE=1): main, window, painted
```

### The Message tree

```rust
Message::Go(PageId) | Shortcut(PageId)       // the rail, Up/Down on it, Ctrl+1…9
Message::Find(FindMsg)                       // Query, Clear, Open (Ctrl+F), Close, Down, Submit, Pick(i)
Message::Page(PageMsg)                       // PageMsg::<Page>(<page>::Msg) — one variant per page
Message::Theme(Option<(seq, Value)>)         // ewe-theme show answered
Message::Prefs(Result<Value>) | Version(String) | Addons(Result<Value>)   // App.svelte's onMount reads
Message::Probe | Probed(bool)                // the shell (two misses = down; every 10 s while down)
Message::StartShell | ShellStarted(..) | ShellCheck | ShellChecked(bool)  // "Start the shell"
Message::Focused                             // the window got the keyboard: plugins, shell, look again
Message::DismissError | Toast(ToastEvent) | Copy(String)
Message::Activated(Launch)                   // a second launch (--page)
Message::Revealed(seq, bool) | RevealRetry(seq) | Unmark(seq)   // Find's reveal
Message::Escape | Shot | Painted | Nothing
```

### How to add a page (what a phase-2 slice does)

Every page is registered already (`pages/mod.rs`); a slice replaces its placeholder file
`app/src/pages/<id>.rs` and touches no shared file. A page module has:

```rust
#[derive(Default)] pub struct State { … }               // the Svelte component's own variables
#[derive(Debug, Clone)] pub enum Msg { …, Ran(Box<Ran<MyData>>) }
fn m(msg: Msg) -> Message { Message::Page(PageMsg::<Page>(msg)) }
pub fn open(st, cx) -> Task<Message>          // onMount: its reads (a job!); runs every time it is shown
pub fn update(st, cx, msg) -> Task<Message>
pub fn view<'a>(st, cx) -> Element<'a, Message>          // parts::page(cx, title, desc, action, blocks)
pub fn layers<'a>(st, cx) -> Layers<'a>       // its Sheet and Dialog (libewe's), or Layers::default()
pub fn subscription(st, cx) -> Subscription<Message>     // timers while shown (Bluetooth's scan poll)
pub fn scene(st, cx, scene) -> Task<Message>  // --shot=<scene>: what mock-shots.sh clicked/typed
pub fn demo(d: &Demo, cmd, args) -> Option<Result<Value, String>>   // dev-mock.html's answers it owns
pub fn demo_scene(d: &mut Demo, scene)        // a scene's changes to them (d.extra["…"] = …)
```

- **Back end**: never call settings-core from `update`/`view`. `crate::job!(cx, |r| m(Msg::Ran(Box::new(r))),
  |api, st, fx, out| { … })` runs an async body off the UI thread: `api` (every api.js command:
  `api.net_status()`, `api.set_conf(key, value)`, `api.monitors()` …), `st` (a fork of the stores:
  prefs/layout/anim — only what you touch goes back), `fx` (toasts `fx.applied(..)`, banner
  `fx.error(..)`), `out` (`out.data = Some(..)` your page's data; `out.theme =
  cx::fetch_theme(api).await` when the look must be read again; `?` on a `Result<_, String>` lands
  in `out.failed`). On `Msg::Ran(mut r)`: `cx.landed(&mut r)` (stores, look, toast, banner), then
  `r.failed` → `cx.fail(e)` where the Svelte `run()` put errors in the banner (or `eprintln!` where it
  only logged). Keep the Svelte call order: the flow tests compare it.
- **Shared logic**: what Svelte imported from hypr.js / overrides.js is in settings-core already
  or goes into your `crates/settings-core/src/hypr/<part>.rs` (doc comment lists what is yours),
  with parity cases (below). `overrides::{apply_gaps, set_layout_mode, set_column_width,
  set_tiling, set_cursor, set_color_scheme, write_user_lua, load_layout}` are ported and
  parity-tested: call them, do not copy.
- **The page**: `parts::page(cx, "Title", "One line.", Some(action), blocks)`; blocks are
  `parts::group("Group title").desc(..).row(parts::toggle_row(..))….view(cx)` (the first group
  `.first(true)`), `parts::alert(Tone, title, desc)`, `parts::note(..)`; bare content (cards, a
  canvas) `group(..).bare().setting("Find label", el)`. Rows: `row_of(title).sub(..).dim(..)
  .indent(..).trail(control)`, `toggle_row(title, sub, on, dim, |v| m(..))` (a click anywhere
  toggles), `slider_row(label, &hold, value, Range { from, to, step, unit }, dim, moved,
  released)` with a `SliderHold` per slider (write on release, hold the value until the answer),
  `select_row(label, choices(&[(value, label)]), value, dim, picked)`, `seg(vec![(value,
  "Label")], value, disabled, picked)` — phase 3's full catalogue is "Architecture (phase 3)". Page actions Find may name: `parts::page_action(cx, "Label", button)`. Sizes and
  colours from tokens only (`cargo ewe lint`); a look no part has goes into your page file as a
  `Container::custom`/`Button::custom` from tokens (style.rs is shared: add to it only at the end).
- **Find a setting**: fill your page's table in `crates/settings-core/src/search.rs` (`const
  NETWORK: &[Row] = &[…]`), copying search.js' rows verbatim, in order. A row is found by its
  title inside its group's title: make the row's title (or `.setting("…")`) and the group's title
  exactly search.js' `label` and `section`. The reveal waits up to 4 s for the row (data loading),
  then the group, then the top.
- **Scenes**: implement every scene of yours in `scripts/scenes.md` (exact names) in `scene()` +
  `demo_scene()` + `demo()`; the data is `mock-shots.sh`'s for that scene. `scripts/shots.sh
  target/fast/ewe-settings-next <dir> <scene…>` shoots them (both themes; `-w<W>` sizes; the a11y
  ones by themselves), `python3 -I scripts/side.py <dir> <scene-theme…>` puts them beside the
  references (`<dir>/ref` → the phase-0 set). Look at every pair.
- **Tests**: a new `app/tests/<slice>.rs` with `mod common;` (`Tap::new(Demo::for_scene(..))`,
  `started(&tap, &core, &mut run)`, `run.send(..)`, `run.settle(..)`, `tap.names()`, `tap.of(cmd)`):
  what each control asks of the back end, in order; that opening your pages writes nothing; the
  view's words (`ewe::test::app(&a, &core).has_text(..)`). Never the real back end: the Tap is
  dev-mock.html.
- **Parity**: fill `cases_<slice>()` / `call_<slice>()` / `constant_<slice>()` / `flow_<slice>()` in
  `crates/settings-core/tests/hypr_parity.rs` (one function each per slice, so branches never
  touch the same lines), then `PARITY_UPDATE=1 cargo test -p settings-core --test hypr_parity`
  (node runs the old JS) and commit `expected.json` (at the merge it is simply regenerated).
  `tests/parity/README.md` has the details.
- **Checks** before every commit: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo test --workspace`, `cargo-ewe ewe lint` in `app/` (libewe's devkit,
  `~/Projects/ewe/libewe/target/debug/cargo-ewe`), and `cargo check` in `src-tauri` if you touched
  settings-core's moved modules.

## Architecture (phase 3: one app)

Phase 3 (`int/settings-phase2`) turned the four slices' local copies into one set of parts; the
slices' `kit.rs` files are gone (`startup/kit.rs`, `system/kit.rs`, `input/kit.rs`, the rows of
`network/look.rs`). A page builds from these and from libewe's components only.

### The parts (`app/src/parts.rs`, one copy each)

| part | what it is (0.27.1) | used by |
|---|---|---|
| `page`, `group(..)…view(cx)`, `Group::first(..)` | Page.svelte, Group.svelte (`.first(true)` = no top margin unless the shell's alert is above — `Group::view` checks `cx.shell_up`) | every page |
| `row_of`, `Row` (`sub`, `setting`, `dim`, `indent`, `block`, `on_row`, `trail`) | Row.svelte, 40/48 px | every page |
| `toggle_row` | ToggleRow.svelte | every page |
| `slider_row(label, &hold, value, Range{from,to,step,unit}, dim, moved, released)`, `SliderHold` (f64) | SliderRow.svelte: JavaScript's readout `Number(v.toFixed(decimals(step)))`, the f32 widget value read as its shortest digits (0.2, never 0.20000000298023224), held after release until the write returns (6 s) | Layout, Appearance, Animations, Keyboard and mouse, Screensaver |
| `select(options, value, picked)` (`.none("—")`, `.dim`, `.size`, `.label`), `select_row` | SelectRow.svelte on libewe's select: the trigger as wide as the value it shows (`grid::Fit`, 4–10 × control-md), "—" when no option matches, **picking the value shown sends nothing** (bits-ui's `onValueChange`), drawn in a layer of its own (see Gotchas: tiny-skia text clip) | Displays, Wallpaper, Animations, Keyboard and mouse, Power, Screensaver, Default apps, Time and place, Add a VPN |
| `menu_select(id, options, value, none, open, toggle, close, picked)` | the select whose list the page holds open (so a scene can open it): the trigger + libewe `menu_at`, a check on the chosen item; for short lists (a menu does not scroll) | Window rules |
| `kv`, `kv_mono`, `kv_hint`, `fact`, `words` | KV.svelte / a row's plain trail: 12/16 `text-secondary`, at most 60 % of the row (`.page .ewe-row__trail`), one line ending in "…", the whole text (or the hint) on hover; `fact` uncapped (a sheet's rows have no 60 % rule) | Network (+ details sheet), Displays, Power, Default apps, Time, Language, User, About |
| `lead_row(lead, title)` (`glyph(name)`, `.sub`, `.title_el`, `.mono`, `.active`, `.dim`, `.trail`, `.on_press`) `.view()` | a row with `.ewe-row__lead`: a glyph, a layout's code badge, an input method's mark | Network, Bluetooth, Keyboard and mouse (+ Typing in other languages) |
| `sheet_row(title, sub, block, trail)` | a row in a sheet: title and description end in "…" | the connection-details sheet |
| `well(cells)`, `sheet_well(cells)` | `.ewe-list` in the pane (`surface-overlay`) / in a sheet (`surface-raised`, libewe `Container::ListRaised`), padding inside the 1px border, 1px dividers | every group / the sheets |
| `pick_list(query, placeholder, empty, items, on_query, on_clear)`, `Pick::new(title, msg)` (`.desc`, `.trail`, `.selected`, `.busy`), `pick_field_id()` | PickList.svelte: the search field, rows in a raised list ≤ 8 × control-lg that scrolls inside its edge, Up/Down between rows, "Nothing matches “…”." | Add an app, Add a rule for…, Add a keyboard layout, Add a language (input methods), Display language, Add a spelling language, Formats |
| `busy_button(label, size)` | a disabled button with a spinner ("Searching…") | Bluetooth |
| `add_button(label, msg)`, `danger_x(label, msg)`, `empty(glyph, title, desc, action)` | the page action "Add …", IconBtn's danger ×, `.ewe-empty` in a group | Startup apps, Window rules, Displays, Keyboard shortcuts |
| `face`, `Shape`, `face_source`, `letter`, `meter` | `.ewe-avatar` in the person's shape, the Storage meter | User |
| `alert(tone, title, desc)` (`.action`, `.dismiss`, `.banner`), `note`, `small`, `mono_xs`, `seg`, `page_action` | Alert.svelte (padding inside its 1px border), `.note`, the overline sizes, Seg.svelte, a header action Find may name | many |
| `STRUT`, `NUDGE`, `TRAIL_SHARE`, `PICK_TRAIL_SHARE` | the 1px min-height strut, the row's 1px text nudge, the 60 % / 45 % trail caps — named, with their lint reason | the parts |

`grid.rs` adds `Capped` (a child at most a share of its row) and `Fit` (as wide as a measured
text) to `fill_grid` and `fold`. `style.rs` adds `select_trigger`, `pick_row`,
`danger_icon_button`, `letter_avatar`. Page-only looks stay with their page:
`network/look.rs` (`.ewe-net`, the join box, the forms, `Secret`), `input.rs`'s `code_badge`,
`system/intl.rs` (ICU).

### Shared plumbing (phase 3)

- **Plugins**: `cx.load_addons(refresh)` → `Message::Addons` → `cx.take_addons(r)` — the window at
  start and on focus, and every page that names a plugin on mount (Layout, Network, Keyboard
  shortcuts, Screensaver, About); no page has its own copy.
- **The demo** (`demo.rs`): a scene's own answers first (`d.answer(cmd, v)` → `extra["cmd:…"]`,
  `{"$error": …}` fails it; `d.file(rel, text)` → `extra["file:…"]` for `read_config`), then the
  page that owns the command (`pages::<page>::demo`), then dev-mock.html's (`read_config` of
  wallpapers.conf and `hypr/SHORTCUTS.md`, `hyprctl_query` incl. `--batch`, `addons_state`,
  `desktop_apps`, …). `d.hang(cmd)` (or `"read_config:<rel>"`) makes a command never answer —
  the loading scenes hang exactly what 0.27.1's shot hung (`net_status`, `wifi_connect`,
  `net_conn_details`, `bt_status`, `bt_pair`, `mime_default`, `diagnostics`, `qs_ipc`,
  `read_config:quickshell/animations.json`); no page keeps a `held` flag. Startup apps, Window
  rules and Keyboard shortcuts read their scene's file as they would really.
- **Tests**: `Tap::hang(cmd)` / `unhang` (a hung call is still written down); `tests/pages.rs`
  holds the window across all 19 pages.

## Phase 2: the split

Base: `feat/settings-libewe` (see Status for the SHA). Each slice branches off it (`settings/<slice>`
in its own worktree `.wt/settings-<slice>`), touches only the files listed, and commits locally.
The shared API (`parts::*`, `Cx`, `Ran`, `job!`, `Layers`, the registry, `PageMsg`, `Demo`,
`tests/common`) changes only additively; anything a slice needs from it goes into its page file
or the lead's merge.

| slice | pages (`app/src/pages/`) | settings-core | search tables | scenes (scenes.md) |
|---|---|---|---|---|
| **desktop** | `layout.rs` (Layout.svelte), `windowrules.rs`, `displays.rs` (+ the revert countdown: libewe `RevertCountdown` + `modal`), `startup.rs`, `shortcuts.rs` | `hypr/displays.rs` (HyprMon luaArgs: **follow the shell's current HyprMon.qml** — always `disabled = false`, `transform`, `mirror = ""`; parity-test it against the QML's logic in Rust fixtures, not hypr.js; record it in "Known differences" as an intended fix), `hypr/rules.rs`, `hypr/shortcuts.rs`, `hypr/apps.rs` (`cleanExec`) | LAYOUT, WINDOWRULES, DISPLAYS, STARTUP | `layout*`, `windowrules*`, `displays*`, `startup*`, `shortcuts*` |
| **net** | `network.rs` (Network.svelte + NetDetails.svelte's sheet, VPN, wired, Wi-Fi, hostname, SSH hosts), `bluetooth.rs` | none in hypr.js; a parser of yours goes in a new `crates/settings-core/src/net.rs` if it has logic | NETWORK, BLUETOOTH | `network*`, `bluetooth*` |
| **devices** | `input.rs` (Input.svelte + TypingLanguages.svelte), `power.rs` (PowerPane.svelte), `saver.rs` (Saver.svelte) | `hypr/input.rs` (INPUT_*, parseInputBlocks — split with `overrides::split_blocks`, numbers with `js::parse_int/parse_float` — inputLua, deviceLua, KB_*, GRP_OPTIONS, kbActiveList), `hypr/idle.rs` (hypridleConfText, idlePolicyText) | INPUT, POWER, SAVER | `input*`, `power*`, `saver*` |
| **system** | `defaults.rs` (DefaultApps.svelte), `time.rs` (TimePlace.svelte), `language.rs`, `user.rs` (UserPane.svelte), `system.rs` (SystemInfo.svelte) | `hypr/apps.rs` (`APP_CATS`) | DEFAULTS, TIME, LANGUAGE, USER, SYSTEM | `defaults*`, `time*`, `language*`, `user*`, `system*` |

Shared by all four (append-only, at the places named): `crates/settings-core/src/search.rs` (your
const tables only), `crates/settings-core/tests/hypr_parity.rs` (your `*_<slice>` functions only),
`expected.json` (regenerated), `app/tests/<slice>.rs` (new). Nothing else outside your files —
not app.rs, cx.rs, parts.rs, rail.rs, demo.rs, style.rs, grid.rs, pages/mod.rs, shots.sh.

What to watch, per slice:

- **desktop**: the layout store and its flows are in `cx.stores.layout` / `settings_core::overrides`
  (loaded lazily by `write_user_lua`; Layout's `loadLayout` on mount is `overrides::load_layout`).
  The Dock rows depend on `cx.addons.has("ewe.dock")`. The displays countdown is frozen at 10 s
  in its scene. Startup apps / window rules / display profiles write through `api.write_config`
  (the back end routes `quickshell/*.json` through `ewe-conf set`). Keyboard shortcuts reads
  `hypr/SHORTCUTS.md` (the demo's two groups; `shortcuts-full` reads the real file the ref copied
  to `.dev-mock/SHORTCUTS.md` — put a copy in `app/demo/` for the scene).
- **net**: `bt_scan` returns at once and discovery runs for N s: poll `bt_status` from
  `subscription()` while scanning. The pairing prompt is the shell's, not ours. Passwords only go
  to nmcli/the keyring, never to ewe.conf; a Wi-Fi password field is `text_field(..).secure(true)`.
  `run_out` merges stdout and stderr — an error can arrive as a value (the hostname row); keep the
  0.27.1 result but look at what you display. libewe has `wifi_picker` / `bluetooth_pairing`
  cards: use them only where they draw what 0.27.1 drew.
- **devices**: `per_window_kb status` sees every process of the user (the live desktop's daemon) —
  only through the Tap in tests. `install_packages` and `ime` run pkexec/pacman: never outside the
  demo. `set_cursor` (overrides) runs colorscheme.sh through `apply_colorscheme`: demo/Tap only.
  The Screensaver preview is a `qs_ipc` call. Low power mode changes the hypridle timeline.
- **system**: the shots' clock is pinned to **2026-12-13 10:30 Asia/Tbilisi** — the Time page
  (and "last synced") must read a demo clock in `--shot`/tests (`cx.demo`), never `now()`. Time,
  timezone, NTP, locale, hostname, user name and avatar commands change the machine: demo/Tap
  only. "Restart the shell" (About) is `Message::StartShell` (Cx's flow, the same as the page
  alert). Dead in 0.27.1, do not port: `KeyringNotes.svelte`, `avatar_from_url`,
  `net_connectivity`, `overrides.setColorScheme` (ported in core but unused).

## The contract inventory (who calls Settings, what it reads, writes and runs)

Checked 2026-12-13 (phase 0) against `v0.27.1-beta` (`src/`, `src-tauri/src/`) and with `git grep`
on HEAD of ewe (`92ffdeb`, 0.56), ewe-apps, ewe-sync, ewe-companion, ewe-mobile, ewe-os, ewe-safe,
eep, ewe-repo, ewe-browser, ewe-web, ewe-mail, ewe-cast, libewe, every `ewe-plugin-*`, the site and
Komble (`.wt/ref-komble`, `e0832ed`). Line numbers are those files at those commits.

**The binary and the window**

| contract | who relies on it | the libewe app |
|---|---|---|
| `/usr/bin/ewe-settings` (package `ewe-settings`; PKGBUILD: `provides`/`conflicts`/`replaces` `hypr-shell-settings`, the `/usr/bin/hypr-settings` symlink, hicolor PNG icons + `ewe-settings.svg`, depends `webkit2gtk-4.1 gtk3 quickshell`) | the shell: `Globals.qml:97/473-479` probes `command -v ewe-settings` then `hypr-settings` once at start (`settingsAppInstalled`; absent → the in-shell `Settings.qml` fallback); `warmup.sh:43` pre-reads `/usr/bin/ewe-settings`; ewe `PKGBUILD:46` depends; `phases/20-packages.sh:146-150` removes `hypr-shell-settings`, installs `ewe-settings` from the release; ewe-repo `publish.yml:14,110,121` downloads the release asset; Komble `first_party.rs:38-41` (`pacman -Q ewe-settings`, installs the GitHub release with `pacman -U`); ewe-companion `context.rs:88` (installed?) | binary `ewe-settings-next` → `ewe-settings` at the switch; keep the `hypr-settings` symlink and `provides/replaces` |
| **window title `ewe Settings`** | `hyprland.lua:808-814`: the ONLY window rule is `match = { title = "^ewe [Ss]ettings$" }` → `float, center, size = {880, 620}`. Nothing matches the class. **The live window is 880×620 floating, not 1020×700** (the Tauri default only shows outside ewe) | the window title must be exactly `ewe Settings` (also while `ewe-settings-next`, or the rule misses and it tiles) |
| Wayland app id = `StartupWMClass` = `ewe-settings` | `Shell.qml:162-168` / `Globals.qml:150-154` `focusWindowByClass("ewe-settings")` (and `hypr-settings`), `markLaunch` → `workspaces.lua:244/261` `launch_matches(win.class…)`; ewe-companion `windows.rs:151` names the class "ewe Settings" | `App::ID = "ewe-settings"` at the switch |
| desktop entry `ewe-settings.desktop`: `Name=ewe Settings`, `Exec=ewe-settings`, `Icon=ewe-settings`, `Categories=Settings;DesktopSettings;`, `Keywords=…`, `StartupWMClass=ewe-settings` (packaging/) | the launcher (the shell's synthetic "ewe Settings" result, `Launcher.qml:242-248`, only appears when the entry is absent) | unchanged file |
| one instance; a second launch is handed to the first (`tauri-plugin-single-instance`, D-Bus): it shows, unminimizes and focuses the window, and a `--page` on it is emitted as the `open-page` event (`lib.rs:46-57`; until 0.23.1 the page was dropped) | `Shell.openSettings(page)` always execs `ewe-settings --page <id>` even when a window exists (it focuses first) and relies on the hand-off; the companion and the browser exec it blindly | libewe's single instance (`App::activate`) with the argv; the running app goes to the page (and closes Find a setting, clears a pending reveal — `App.svelte:173-178`) |
| no window decorations; the page draws its own header; no min size (420×480 until 0.26.1: a tiled window smaller than its minimum drew squeezed with the pointer off) | Hyprland tiles/floats it to any size | no min size; the narrow tiers below |
| no tray, no autostart, quits when the window closes | — | same |
| panics go to the journal: `journalctl -t ewe-settings -p crit` (`crash.rs`, native journal datagram) | the owner's debugging (`ewe-diag`) | keep (libewe/app side) |
| `--version` | nobody (the Tauri build has none) | new: libewe prints `{"ok":true,"name","product","version","toolkit"}` (house rule 5) |
| the footer shows **ewe's** version, not the app's: `$EWE_REPO`/`$HYPR_SHELL_REPO`/`~/.local/share/ewe`/`~/hypr-shell` `VERSION`, else `qs ipc call settings version`, else `unknown` (`shell.rs:56-79`) | README "Version" | same lookup |

**Launch flags** (public API, house rule 4; `lib.rs:15-27` parses both spellings, the first `--page` wins, an empty one is none; the page ignores an id `pages.js` does not know)

| flag | page | callers |
|---|---|---|
| `ewe-settings` | Appearance (`pane` store default) | `Globals.openSettings()`: Quick settings gear (`QuickSettings.qml:1141`), Agenda "Open ewe Settings" (`:1988`), `openAccount` without ewe-sync (`:256`), the `ewe:settings` global shortcut (`IpcHub.qml:28-35`, Super+comma at `hyprland.lua:500`), `qs ipc call settings toggle/show/pane/pickWallpaper` (`IpcHub.qml:41-75`, all just `openSettings()` when the app is installed), ewe-plugin-example `Widget.qml:29`, the companion's "open settings" action |
| `--page wallpaper` | Wallpaper | desktop menu "Change wallpaper…" (`DesktopWidgets.qml:130`) |
| `--page displays` | Displays | desktop menu "Display settings" (`DesktopWidgets.qml:131`) |
| `--page network` | Network | Quick settings "Network settings" (`QuickSettings.qml:1811`) |
| `--page bluetooth` | Bluetooth | Quick settings "Bluetooth settings" (`:1896`) |
| `--page sound` | **none** — not a page id; Settings stays where it is | Quick settings "Sound settings" (`QuickSettings.qml:1501`): a dead link in ewe today (no Sound page exists) |
| `--page=language` (the `=` form) | Language | ewe-browser `spelling.ts:211` (`spawnDetached('ewe-settings', ['--page=language'])`) |
| `--page <any of the 19 ids>` | that page | ewe-companion → `shell_do("open", {what:"settings", page})` → `ewe.companion/Service.qml:204` → `Shell.openSettings(page)`; its validator `commands.rs:495-515` holds the 19 ids (`SETTINGS_PAGES`, mirrors `pages.js`; `scripts/coverage.py` reads `pages.js` from the sibling repo); `intent.rs:1083` maps "language" to `time`, `desktop.rs:776/823` use `input` |

The 19 page ids (nav order, Ctrl+1…9 = the first nine): `appearance wallpaper animations accessibility`
· `layout windowrules displays startup shortcuts` · `network bluetooth input power saver` ·
`defaults time language user system` (groups Look, Desktop, Devices, System). The ids are API (the
companion and docs name them; `docs/PLUGINS.md:306`, the site's plugin API page document
`ewe-settings --page <name>`): keep them, even where the label changed.

**Files on disk** (paths under `~/.config` unless absolute; "via ewe-conf" = `ewe-conf set --no-hooks
<key> <json>`, which regenerates the file — Settings never writes it then)

| file | Settings | others |
|---|---|---|
| `ewe/ewe.conf` | written only via `ewe-conf set --no-hooks` (`set_conf`, key charset `[A-Za-z0-9._]`) and `ewe-conf absorb --no-hooks user-theme <json>` (and `[system.power] limits` by `ewe-power set`, which writes it through ewe-conf itself); read via `ewe-conf get` (language, `conf_get desktop.game`) and `ewe-theme show` | ewe-conf is the one writer (rule 1); it syncs (auto-push) |
| `quickshell/user-theme.json` | `read_prefs` reads it (missing = `{}`); `write_prefs` merges the patch into it and persists through `ewe-conf absorb --no-hooks user-theme` (fallback without ewe-conf: atomic `json.tmp` + rename, pretty JSON + `\n`), then `qs ipc call settings reload` + `google syncSoon`. The absorbed snapshot leaves out every `game*` key the patch does not set (`absorb_payload`): Power → Gaming writes `[desktop.game]` with `ewe-conf set`, and a snapshot read a moment earlier (or a stale default `gameLevel: "ultra"`) would write the old value back | the shell writes it too (`Settings.qml:294`, same absorb); keys Settings writes: `accent tintBorders eventSounds animationSpeed tilingEnabled barLayout barEnabled barCollapse barShow{…} lidDockedSuspend lowPowerEnabled saver{enabled,min,style,lock,lockAfterMin} avatarShape cursorSize cursorColor colorScheme windowTransparency`; reads also `workspacesMode` |
| `quickshell/theme-tokens.json` | not read by the Tauri app (it runs `ewe-theme show`, see Programs) | the libewe runtime reads it and follows it live (Komble's way); same generator |
| `quickshell/animations.json` | read (Animations); written via ewe-conf `desktop.animations.detail` (pretty JSON + `\n`, the whole state) | ewe-conf regenerates `hypr/generated/animations.lua` (its `ANIM_CURVES`, `bin/ewe-conf:826-912`, "keep in lockstep" with hypr.js); the shell reads the json (`Globals.qml:802`) |
| `quickshell/display-profiles.json` | read; written via ewe-conf `desktop.displays` (`{version:1,lastKey,profiles}`) | the shell's `HyprMon.qml:300` writes the same key |
| `quickshell/window-rules.json` | read; written via ewe-conf `desktop.window_rules` (the `rules` array plucked), then `hyprctl reload` | ewe-conf regenerates `hypr/generated/windowrules.lua` |
| `quickshell/startup-apps.json` | read; written via ewe-conf `apps.startup` (the `apps` array plucked) | the shell (`Settings.qml:83`) |
| `quickshell/input-devices.json` | read FIRST on Keyboard and mouse (every input write sends `devices` along; sending it unread wiped the overrides, 2026-09-20) | ewe-conf writes it from `desktop.input` (with `hypr/generated/input.lua`) |
| `quickshell/pinned-apps.json`, `quickshell/places.json` | routed (`apps.pinned`, `apps.places`) but 0.27.1's page never writes them | the dock, Places |
| `hypr/generated/wallpapers.conf` | read (parse: `mode= mute= backend= <output|*>=<path>`); "written" as text but the back end parses it into `{mode, mute, backend?, default, outputs{}}` and sends `ewe-conf set desktop.wallpapers` | ewe-conf writes the file; the shell (`Settings.qml:1096`) |
| `hypr/generated/user.lua` | never written directly: `ewe-conf set desktop.layout {gaps_in,gaps_out,border_size,rounding,mode,column_width}` + the prefs keys feed ewe-conf's generator | the shell (via ewe-conf) |
| **`hypr/generated/monitors.lua`** | **written directly** (atomic: `<name>.hs-tmp` + rename, content + `\n`), `hypr.js monitorsLuaText` — see "byte-identical" below | the shell's `HyprMon.qml:304-331` writes the same file |
| **`hypr/generated/hypridle.conf`** | **written directly** (same atomic write), `hypr.js hypridleConfText(saver, false)` (always the AC timeline), then `pkill -x hypridle; sleep 0.6; setsid hypridle -c …` | the shell's `Settings.qml:336-375` writes it (and the battery timeline on AC changes) |
| `hypr/generated/kb-per-window.disabled` | created (off) / removed (on) by `per_window_kb` | the shell (`Settings.qml:840`) |
| `hypr/SHORTCUTS.md` | read (Keyboard shortcuts: `## ` headings, `\| keys \| what \|` rows; a row naming `ewe.<plugin>` only while that plugin is on) | shipped by ewe |
| read/write allow-list | `read_config`: `hypr/SHORTCUTS.md`, `hypr/generated/*`, `quickshell/*.json`; `write_config`/`remove_config`: `hypr/generated/*`, `quickshell/*.json`; no `..`, no absolute path | keep the allow-list in settings-core |
| `~/.face` | Change picture…: the image centre-cropped to 512² PNG (in the page, a canvas), via `~/.cache/ewe-avatar.png`, copied to `~/.face`, then AccountsService `SetIconFile` (busctl); "Use account picture" does the same from the cloud avatar | the lock screen, the greeter, ewe-sync's bundle |
| `ewe/oauth-client.json` | read only (Google card: exists / valid desktop-app client) | ewe-sync |
| `~/.ssh/config` | read (`Host` names → SSH hosts on Network) | — |
| `/sys/class/power_supply/*/{capacity,status,charge_control_end_threshold,energy_full,…,cycle_count}` | read; **writes `charge_control_end_threshold` directly** (20–100; writable only with ewe's udev rule) | — |
| `/sys/class/drm/card*-*/vrr_capable` | read (VRR capable per connector) | — |
| `/usr/share/X11/xkb/rules/base.lst` | read (layouts + variants) | — |
| `/usr/share/hunspell`, `/usr/share/myspell[/dicts]`, `/usr/share/i18n/SUPPORTED`, `/etc/locale.conf`, `/usr/share/zoneinfo/*`, `/etc/ewe/manual-timezone`, `/etc/ewe/no-auto-timezone`, `/etc/hostname`, `/usr/share/applications` + `~/.local/share/applications` (+ `XDG_DATA_DIRS`) desktop entries | read | — |
| WebKit localStorage `~/.local/share/io.github.prj786.ewe.settings/localstorage/tauri_localhost_0.localstorage`: `ewe-settings.lastGlass` (the opacity Glass returns to; this machine only) | read/write | the native app needs its own small state file (or reads this once) |

**Programs it runs** (argv, never a shell, except the few `sh -c` noted; `run_out` sets `LANG=C LC_ALL=C`
and **returns stdout + stderr concatenated** — so a failing `hostnamectl hostname` shows its error text
as the computer's name; don't port that quirk blindly). `ewe-conf`, `ewe-theme`, `ewe-plugin`, `ewe-bt`,
`ewe-ime`, `ewe-game`, `ewe-power` are found by `ewe_tool`: `~/.config/quickshell/../../bin/<name>` (the deployed
payload's `bin/`) first, then `/usr/bin/<name>` — never `$PATH`; `ewe-theme`, `ewe-bt`, `ewe-ime` are
run as `python3 <tool>`.

| program | for |
|---|---|
| `ewe-conf set --no-hooks <key> <json>` | every persisted setting (above); after it: `qs ipc call settings reload`, then `hyprctl reload` unless the key starts with `desktop.input`, `desktop.language` or `desktop.game` (ewe-game reads those; a reload during game mode would bring back the effects it turned off), then `google syncSoon`. Keys used: `desktop.theme.{corner,density,stroke,bar_opacity,app_blur,window_transparency}`, `desktop.accessibility.{increase_contrast,reduce_transparency,text_scale,reduce_motion}`, `desktop.bar.icon_size`, `desktop.layout`, `desktop.workspaces.mode`, `desktop.input`, `desktop.language.{spellcheck,check_spelling}`, `desktop.game.{level,auto,close_apps,display,fullscreen,fps_cap}` (`level` = auto, balanced or ultra; `display` = auto or a connector; `fps_cap` = off, auto or an integer — one key per write, read back from `ewe-game status` + `conf_get`, never from user-theme.json), plus the routed files' keys |
| `ewe-conf absorb --no-hooks user-theme <json>` / `ewe-conf get <key>` | prefs (never the game keys, see user-theme.json) / reading `[desktop.language]` and `[desktop.game]` (`conf_get`: JSON, a bare string as a string; unset or no ewe-conf = null) |
| `ewe-theme show ewe` | the live look (css vars, motion, variant, `input`, `accessibility`, `accent_presets`): at start, on window focus, and whenever the theme key of the prefs (accent, corner, density, stroke, neutralTint) changes; only the newest answer lands (a sequence number) |
| `ewe-theme scheme list \| show <slug> \| apply \| import <path\|url> [--name] [--flavour] \| duplicate \| remove \| export \| set accent <hex> \| from-wallpaper --apply [--light]` | Appearance; only the writing verbs (`apply import duplicate remove set from-wallpaper`) poke `google syncSoon` |
| `hyprctl monitors all -j`, `devices -j`, `getoption …`, `--batch "getoption …; …"` (getoption only), `eval '<hl.… one line>'` (one call per statement; any reply not starting `ok` is the error), `reload`, `dispatch 'hl.dsp.dpms("on")'` | Displays, Layout, Input, Animations (live apply) |
| `~/.config/hypr/scripts/wallpaper.sh --backend` / `--reapply` (`sh -c`) | Wallpaper (`img=<x> video=<y>`; `error:`/`note:` lines go to the banner / the toast) |
| `~/.config/quickshell/scripts/colorscheme.sh <dark\|light> <hex>` (`sh -c`, backgrounded) | accent changes and the cursor (size/colour): GTK/Qt/icons/cursor in one pass. **Never run it on the dev box** (test with a stub) |
| `pkill -x hypridle; sleep 0.6; setsid hypridle -c …` (`sh -c`) | Screensaver |
| `pgrep/pkill -f "[k]b-per-window.py"`, `setsid python3 ~/.config/hypr/scripts/kb-per-window.py` (`sh -c`) | Remember the layout for each window (status / on / off / restart after a layout change) |
| `systemctl --user restart ewe.service`; `systemctl --user show -p MainPID --value ewe.service` (then `hypr-shell.service`) + `/proc` to find the qs child | Restart the shell; targeting `qs ipc --pid` |
| `nmcli` (status, device, radio, connection show/up/modify/delete/import, device reapply, networking connectivity), `ip -4 -o addr show scope global` | Network |
| `hostnamectl hostname` / `set-hostname` (polkit may prompt) | Network → This computer |
| `ewe-bt status \| power <on> \| discoverable <on> \| scan <secs> \| pair \| connect \| disconnect \| trust \| forget <addr>` | Bluetooth (the pairing dialog is the shell's BtAgent, not Settings') |
| `timedatectl show \| list-timezones \| set-timezone \| set-ntp`; `pkexec sh -c "mkdir -p /etc/ewe && touch /etc/ewe/manual-timezone"` / auto on: `pkexec sh -c "rm -f /etc/ewe/manual-timezone /run/ewe-auto-timezone.stamp; … 60-ewe-auto-timezone settings up"` | Time and place |
| `localectl status \| list-locales`; `pkexec sh -c <locale-gen + localectl set-locale …>` (LANG and the five LC_ formats always named together) | Language, Formats |
| `pacman -Sp/-Q` (probe), `pkexec pacman -S --needed --noconfirm -- <pkgs>` (allow-list: `hunspell-*`, `firefox-i18n-*`, `thunderbird-i18n-*`, `libreoffice-fresh-*`/`-still-*`, `fcitx5*`) | dictionaries, language packs, input methods |
| `ewe-ime status \| catalog \| sizes \| add \| remove \| enable \| disable \| apply \| configure` | Typing in other languages |
| `powerprofilesctl get \| list \| set`, `brightnessctl -m -d '*::kbd_backlight' info` / `s <n>` | Power |
| `ewe-game status \| on \| off` | Power → Gaming. The rows that need this wave's ewe-game show only when `status` carries their fields: Auto (`effective_level`), Games open on (`displays`, `display` resolved), Open games fullscreen (`fullscreen`), Frame rate cap (`fps_cap_ready`, `fps_cap_why`, `fps_cap` resolved — dimmed only when it cannot work at all, `ready.mangohud` false or "… is not installed"; "Restart Steam to start the frame cap" leaves it changeable); `level` (configured) and `effective_level` + `laptop` say what Auto picks. A `null` answer (no tool) is "comes with ewe 0.42" |
| `ewe-power status \| set auto\|off` | Power → Performance → Quiet power limits (`{ok, supported, reason, on, mode, mechanism, profile, base_w, pl1_w, pl2_w, firmware_pl1_w, firmware_pl2_w, laptop}`): left out without the tool or on a desktop, dimmed with `reason` where unsupported. The switch is `mode` (the choice); the line under it is `reason` whenever set (thermald owns the limits, the service is stopped, the system side has not followed, off), else the first of `errors`, else the watts while `on`. `set` answers as it is: `{"ok": false, "code": "not-applied"}` = saved but refused (polkit: nobody signed in at the computer) → said plainly, and the page reads again; read again with the rest of the page after a profile change too |
| `xdg-mime query default` / `default`, `gio mime`, `xdg-settings set default-web-browser` | Default apps |
| `busctl call org.freedesktop.Accounts /org/freedesktop/Accounts/User<uid> … SetIconFile s` / `SetRealName s`; `id -u`, `getent passwd`, `uname -n`, `uptime -p` | User |
| `sh -c` diagnostics: `systemctl --user is-active graphical-session.target xdg-desktop-portal xdg-desktop-portal-hyprland xdg-desktop-portal-gtk`, `ewe-portal status`, `xdg-settings get default-web-browser`, `lspci -k` (driver in use), `free -b`, `df -B1 /`, `uname -r`, `hyprctl version`, `command -v hypridle` | About this computer, Screensaver (hypridle present?) |
| `ewe-plugin list --json` (cached 5 s, 15 s timeout; missing/old = "legacy": every plugin counts as installed) | Layout (Dock row), Network (VPN plugin line), Screensaver (Insomnia), Keyboard shortcuts (plugin rows), About (on right now); re-read on window focus |
| `/usr/bin/komble --addons` / `--options=<plugin id>` / `--search=<package>` (detached; `false` = Komble missing → a banner) | Open Komble, Dock settings, dictionaries only the AUR has |
| `/usr/bin/ewe-sync` (detached, no args) | Open ewe Sync, Sign in…, Resolve in ewe Sync |
| `curl -fsSL --max-time 20` | `avatar_from_url` — exported, **unused** by 0.27.1's page (so are `net_connectivity` and `setColorScheme`) |

**`qs ipc` calls** (all through `qs_call`: `qs ipc [--pid <qs>] call …`, 3 s timeout, a failed `--pid`
call retried once without it; never fatal)

| verb | when |
|---|---|
| `settings ping` | is the shell up? At start, on window focus, every 10 s while it is down or missed; two misses in a row before "The shell isn't running" (one restart gap is not down; a first miss is re-asked after 1.5 s) |
| `settings reload` | after every prefs write and every `ewe-conf set`, after Displays/Animations commits (`poke_shell`) |
| `settings version` | the footer's fallback |
| `google syncSoon` | after every write (fire-and-forget; the shell debounces and pushes the bundle) |
| `cloud status`, `google status` | User (every 2 s while signed out / busy / syncing, else every 14 s) |
| `saver show` | Screensaver → Preview |
| allow-listed but unused by the page | `cloud signIn … setAutoSync`, `google signIn … logOut`, `mail refresh/fetch/setNotify/status` (a missing `mail` target answers "") |

The generated `hypridle.conf` itself calls `qs ipc call saver dim|undim|show|hide` and `lock lock`;
the shell's `IpcHub` `settings` target (`reload ping version toggle show hide pane pickWallpaper`) is
what Settings depends on (public API both ways).

**Privilege**: no helper, no setuid, no polkit policy of its own. System changes go through `pkexec`
(one prompt each: time-zone latch, locale/formats, package installs), polkit-checked daemons
(`timedatectl`, `hostnamectl`, NetworkManager, AccountsService over busctl, bluez through ewe-bt),
and one sysfs write (charge limit). The back end checks every value first (time zones against
`/usr/share/zoneinfo`, locales against `SUPPORTED`, package families, nmcli keys/values, BT addresses,
desktop ids, MIME types, plugin ids, scheme verbs). The Tauri asset scope (`$HOME/**`,
`$HOME/.local/share/ewe/**`, `$HOME/.face`, `~/.cache/ewe-avatar.png`, `/usr/share/ewe/**`) only
exists for thumbnails and pictures — natively the app reads the files itself.

**Notifications**: none (no `notify-send`, no org.freedesktop.Notifications). Confirmations are the
in-window toast; failures the in-window error banner.

**Dialogs that are not the page's**: file choosers (`@tauri-apps/plugin-dialog` → GTK/portal):
Import scheme (`yaml yml toml json`), Wallpaper Choose file… (`jpg jpeg png webp gif mp4 webm mkv mov
m4v`), Add a VPN (`ovpn conf` / `conf`), Change picture… (`jpg jpeg png webp`); the accent's
Custom… is the system colour chooser (`<input type=color>`); Copy as YAML writes the clipboard. The
native app needs a portal file chooser and a colour picker (libewe or app-side) — or a decision.

**Behaviour of the page** (not look — what the Rust `update` must do)

- *Keys* (`App.svelte:66-150`, on the window, also while a field has focus): Ctrl+1…Ctrl+9 open the
  first nine pages (and clear a pending reveal); Ctrl+F (Shift allowed, Alt not) opens Find a setting
  (the narrow rail widens), focuses and selects its text; Up/Down on a rail item walk all 19 pages
  across the groups, wrapping, focus following, the page opening at once. In the find field: Down →
  the first result; Enter → open the first result; Esc with text → clears it (the field's own, it
  stops there); Esc when empty → closes the search and focuses the current page's rail item. In the
  results: Up/Down move (Up from the first → the field), Esc → the field. Segmented controls, the
  scheme cards, the accent swatches and pick lists: arrow keys move AND pick (scheme cards apply).
- *Find a setting* (`search.js`): a hand-written index (19 pages + ~150 rows: page, label, group,
  synonyms), `npm run check` (`scripts/check-search.mjs`) holds every label to its page file — the
  port needs the same test. Every query word must prefix a word of the entry, or the compact label
  start with the joined query; scores: exact label 100, label prefix 90, all words in the label 70,
  else 30, +15 for a page; ties by index order; 40 results. Results replace the groups while there
  is a query; each shows its label and "Page › Group" (pages: their group); the opened one is marked
  like the current page; "Nothing matches “…”. Try another word, like “dark” or “wifi”."; a polite
  live region says how many. Opening a result: its page opens, then *reveal* looks for the row
  (`[data-section] [data-setting]`) up to 4 s (40 × 100 ms; a row that names its whole group falls
  back to the group after 300 ms, others after 1.5 s), scrolls it to the centre (smooth unless reduce
  motion), marks it `is-found` (accent-subtle background) for **2.4 s** and focuses its control; it
  stops the moment another result is opened or the page is left (0.27.1's fix: a stale reveal
  scrolled the next page to the top). Without a row: the page scrolls to the top.
- *Narrow tiers*: below **720 px** of window width the rail is icons only (brand mark, a search
  button "Find a setting (Ctrl+F)", the page icons; headings, labels, the version hidden) and opens
  back up to full width while searching; below **480 px** the page header and groups drop to the
  smaller side padding; the page's header action wraps under the title when it would squeeze it.
- *Writes*: sliders write on release only (the knob shows the drag live, then holds the released
  value until the store comes back, giving up after 6 s); toggles/segments/selects write at once;
  nothing is written by viewing a page (dev-mock's `?calls` asserts it). Layout gaps/border/rounding,
  input and animations apply live first (`hyprctl eval`) then persist; a window rule or the tiling
  switch needs `hyprctl reload`; theme changes re-read `ewe-theme show`. Layout never writes before
  it has read the live gaps (else stale defaults reset them).
- *Displays*: risky changes (mode, scale, rotation, mirror, on/off, a drag) apply live, then the
  dialog "Keep these display settings?" counts **10 s** down (1 s ticks); Keep re-queries and saves
  what is actually live; Revert, Esc or the timer re-apply the previous specs (clicks outside are
  ignored). VRR and 10-bit apply, wait 700 ms, verify and withdraw with an error if the display
  refused. Never turns every output off; a nested/virtual session (`WAYLAND-*`/`HEADLESS-*`) never
  persists. Reset displays = dpms on + the saved profile + wallpaper reapply. The arrangement canvas:
  drag with a 12 px threshold, the frame frozen during a drag, dropped edge-to-edge on the nearest
  neighbour (overlap ≥ min(120, sizes), 80 px magnet), normalised to 0,0. Scales offered are only
  those Hyprland keeps (the 1/120 grid that divides both dimensions).
- *Polling*: Network every 8 s, Bluetooth every 3 s (+ 30 s scan window, 4 s when someone else
  scans), User every 2 s / 14 s, the clock every 5 s, the shell probe above; addons and the theme on
  window focus.
- *Toasts*: one at a time (a new one replaces it), bottom centre, 5 s or 8 s with an action, the 2 px
  accent timer pauses while hovered or focused, Esc closes, `**name**` in weight 600, tones
  info/success/warning/danger. *Error banner*: one danger Inline alert at the top of the pane,
  dismissable, single line with the full text as its tooltip.
- *Two-step buttons*: Forget (a connection) arms for 4 s; Remove (a scheme) asks in a danger dialog;
  Restart the shell asks first.

**Byte-identical generators** (`hypr.js`, "ported line-for-line from the shell's Settings.qml +
HyprMon.qml so both writers emit byte-identical files")

- What 0.27.1 actually writes itself: `monitors.lua` (`monitorsLuaText` + `luaArgs`) and
  `hypridle.conf` (`hypridleConfText`), each with the back end's trailing `\n`; and the live
  statements it sends to `hyprctl eval`: `hl.monitor(luaArgs)`, `inputLua`, `deviceLua`,
  `animationsLuaLines` (+ `animCurveLua`, `animLeafLua`), `animLuaLines`, the gaps/layout/border
  `hl.config` lines in `overrides.js`. `wallpapersConfText`, `animationsLuaText`, `windowRulesLuaText`
  and `tilingLua` produce text that is NOT written any more (ewe-conf generates those files from the
  JSON) — `wallpapersConfText` is still parsed back by the back end, so its format is the interface.
- **Drift found in phase 0**: the shell's `HyprMon.qml luaArgs` changed on 2026-12-05 (ewe `89da8ea`,
  "the panel comes back after a docked lid-open"): it now always writes `disabled = false`,
  `transform = N` and `mirror = ""` (comment: `"" clears a mirror (verified in the nest, Hyprland
  0.57)`), while `hypr.js luaArgs` omits `transform` when 0 and `mirror` when empty and never writes
  `disabled = false`. So today Settings and the shell write **different** `monitors.lua` for the same
  profiles (each write churns the file), and Settings' live `hl.monitor(…)` for "Mirror: Off" may not
  clear a mirror. `hypridleConfText` still matches `Settings.qml`. The plan's rule (Rust ≡ hypr.js,
  parity-tested with node) reproduces 0.27.1 exactly; whether the port should instead follow the
  shell's newer `luaArgs` is a lead/owner decision (it would change a file the shell also writes —
  arguably a fix, but not "the design does not change").
- ewe-conf (`bin/ewe-conf:826-1136`) and libewe's `crates/ewe-conf/src/generate.rs:52,202` carry
  their own copies of the animation curves/defaults "in lockstep" with hypr.js; `Settings.qml:204`
  and `hyprland.lua:357` mirror `ANIM_BASE`.

**Dead code in 0.27.1** (not to port): `src/lib/persist.js` (imports stores that do not exist),
`KeyringNotes.svelte` (imported nowhere), the `avatar_from_url`, `net_connectivity` commands and
`setColorScheme`; `pointer.rs` is a WebKit hover workaround (no native equivalent needed).

## Shots (the recipe)

```sh
S=<scratch folder>      # ref/ new/ side/ theme-dark/ theme-light/ (XDG_CONFIG_HOMEs) perf-home/
npm ci                  # Vite + the page, for the dev mock (node_modules stays in the worktree)
# the old page (ewe Settings 0.27.1) from the dev mock in WebKitGTK, headless, both themes
# (~400 shots, ~30 min: one cage per theme, side by side). .dev-mock/ is made on the first run
# from the ewe checkout beside this repo (EWE_DIR=… names another): ewe-theme's replies for Ewe
# Dark/Light (+ every accessibility mode on), Geist, the shipped wallpapers, SHORTCUTS.md.
scripts/mock-shots.sh $S/ref
MOCK_SCENES="network-details displays-revert" scripts/mock-shots.sh $S/ref   # only those
scripts/mock-shots.sh --list > /dev/null      # the scene table (scripts/scenes.md is it)
# the theme dirs for the libewe app and measure.sh
for v in dark light; do mkdir -p $S/theme-$v/quickshell
  ../ewe/bin/ewe-theme build --conf /nonexistent --scheme ewe-$v \
    --json $S/theme-$v/quickshell/theme-tokens.json --css /dev/null; done
# the app: every --shot scene in both themes into $S/new/<scene>-<theme>.png (phase 1's shots.sh:
# app-theme-<v>[-a11y] dirs made with ewe-theme build, the two a11y scenes in the a11y theme,
# -w<W> scenes at W×700, -w880 at 880×620; ~2.5 s a shot)
cargo build --profile fast -p ewe-settings-next
scripts/shots.sh target/fast/ewe-settings-next $S                      # every scene of scenes.md
scripts/shots.sh target/fast/ewe-settings-next $S wallpaper wallpaper-w560   # some
python3 -I scripts/side.py $S       # $S/side/<scene>-<theme>.png: old | new, and the diff below
python3 -I scripts/side.py $S appearance-dark find-results-light   # some
# speed and memory, back to back (headless cage, throwaway home, every system tool refused)
PERF_PAGES=all scripts/measure.sh /usr/bin/ewe-settings $S/theme-dark
PERF_PAGES=all scripts/measure.sh target/release/ewe-settings-next $S/theme-dark
```

**The scenes** are `scripts/scenes.md` (generated by `scripts/mock-shots.sh --list`; the scene
definitions, their mock data and their checks live in `mock-shots.sh`): 128 scenes at 1020×700
(the 19 pages as they open + 109 states) + 69 size variants = **197 scenes, 394 shots**. Names: `<page-id>` is the page as it opens,
`<page-id>-<state>` a state (kebab-case), `<scene>-w<width>` the same scene in a narrower window
(700 and 560 for every page: the icon rail; 460 for four pages: the small side padding; 880×620
for every page: the live size `hyprland.lua` gives the window). Files `<scene>-<theme>.png`
(`-dark`, `-light`). The libewe app's `--shot=<scene>` must set up the same state from the same
data — every scene's description in `scenes.md` says what is on screen, and `mock-shots.sh` says
exactly which mock answers it changed (`__shot.mock` / `wrap`) and what it clicked.

**How a shot is taken** (`scripts/mock-shot.py`, Komble's shooter): a GTK 3 window with one
WebKitGTK 4.1 view inside a headless `cage` (pixman, 1280×720 output, its own session bus, a
throwaway HOME and runtime dir, `env -i`: no `HYPRLAND_INSTANCE_SIGNATURE`, nothing reaches the
desktop); the view sits at the output's top left at the scene's size and the grab is cropped to it.
`dev-mock.html?still&scheme=ewe-<theme>&<query>` (`still` turns CSS transitions and animations off,
which also holds every toast: its timer is a CSS animation). The clock is pinned to
**2026-12-13 10:30 Asia/Tbilisi** (a user script replaces `Date`, `TZ=Asia/Tbilisi`,
`LANG=en_US.UTF-8`) so the Time page and "last synced" are the same every run — the app's demo
clock must say the same. A shot waits for the fonts (Geist, Geist Mono, Lucide), runs the scene's
steps 0.6 s apart (awaiting promises), checks the scene's `expect`, waits for images, then for 2 s
without a changed pixel (≤ 12 s). Timers that would end a state are frozen per scene
(`__shot.freeze(ms)`: the 10 s display countdown at 10, the 2.4 s find flash, the 4 s armed
Forget). A failed check retries the shot once in a fresh session; the run fails if it still fails.

**The data**: `dev-mock.html`'s answers (two displays eDP-1 2880×1800@2 "BOE NE160QDM" + DP-1
2560×1440 "Dell U2724D"; Wi-Fi `office` (connected), `Cafe Guest` (open), `ნინოს ქსელი` (WPA3);
VPN `Work`; SSH host `build-box`; BT WH-1000XM5 (connected, 80 %), MX Keys, Pixel 9 (nearby);
user Nino Beridze / `mock@ewe`, Nextcloud `nino@cloud.example.org`, 60 MB of 8 GB; battery 84 %,
limit 80 %, keyboard light 1/3, balanced; Asia/Tbilisi; en_US + formats en_GB; ewe `0.21.2-beta`
in the footer; plugins clipboard, sysmon, insomnia), plus per-scene changes in `mock-shots.sh`
(e.g. `wallpaper`: the six shipped wallpapers with `ewe-flock.jpg` in use; `windowrules`: three
rules; `startup`: Helium on, kitty off; `input-layouts`: `us,ge` / `,ergonomic`). Thumbnails and
pictures come from `.dev-mock/walls/` (`convertFileSrc` mocked).

**Not shot** (and why): the system file choosers (Import scheme, Choose file…, a VPN's Choose…,
Change picture…) and the colour chooser behind Custom… — they are GTK/portal windows, not the page;
the Bluetooth pairing prompt — it is the shell's (BtAgent), Settings only starts the pair
(`bluetooth-pairing` is Settings' side of it); a shortcut recorder and a window-rule edit dialog —
0.27.1 has neither (Keyboard shortcuts is a read-only list; a rule is edited in its row:
`windowrules`, `windowrules-select`); motion (a drag on the arrangement canvas, a slider mid-drag,
the countdown ticking, the reveal's smooth scroll, hover and keyboard-focus rings) — stills cannot
show it; check those by hand against the behaviour notes above.

The phase-0 set (394 PNGs + `shots.log`) is in the session scratch folder
`…/scratchpad/settings-port/ref/` (not committed: regenerate with the command above).

## Measured

**Phase 3, 2026-12-13** — `scripts/measure.sh`, headless cage 1280×720, Ewe Dark, fixture home
(every system tool refused: the shell counts as down in both), `PERF_PAGES=all` (every one of
the 19 pages handed to the running window with `--page`, 2 s apart), 1 warm-up + 5 runs each,
back to back on an otherwise idle box: the release build of `int/settings-phase2` @ `c8f7552`
(all 19 pages; fat LTO, opt-level "s", tiny-skia at 3, stripped) against the installed
`/usr/bin/ewe-settings` 0.27.1-beta.

| | 0.27.1 (Tauri + WebKitGTK) | ewe-settings-next (libewe, tiny-skia) |
|---|---|---|
| first frame | 455 ms (390–487) | **132 ms** (116–132) |
| painted (settled look) | 2036 ms | 1646 ms |
| PSS at +5 s | 312.1 MB (ewe-settings 123.2 + WebKitWebProcess 170.1 + WebKitNetworkProcess 19.2) | **23.4 MB** (one process) |
| RSS at +5 s | 494.1 MB | 30.1 MB |
| PSS after all 19 pages | 347.2 MB (344.5–354.8) | **26.7 MB** (26.0–26.8) |
| RSS after all 19 pages | 530.0 MB | 33.4 MB |
| processes | 3 | 1 |
| binary | 8.1 MB + webkit2gtk-4.1 + gtk3 | 18.6 MB stripped (no WebKit; the ICU data for dates, times and numbers compiled in) |

"Painted" is still bound by the shell probe in this fixture (the "The shell isn't running" alert
waits for the second miss, 1.5 s after the first — App.svelte's retry, kept), so the libewe
window settles ~1.5 s after its first frame for that reason alone. Visiting every page costs the
libewe window 3.3 MB of PSS (WebKit: 35 MB).

**Phase 1, 2026-12-13** — `scripts/measure.sh`, headless cage 1280×720, Ewe Dark, fixture home
(every system tool refused, so the shell counts as down in both), `PERF_PAGES=all`, 1 warm-up + 5
runs each, back to back, the release build of `feat/settings-libewe` @ `28f2771` (fat LTO,
opt-level "s", stripped) against the installed `/usr/bin/ewe-settings` 0.27.1-beta. The box was
busy (the four phase-2 slices compiling: load ~3 on 8 cores) — the medians held within ±10 %.

| | 0.27.1 (Tauri + WebKitGTK) | ewe-settings-next (libewe, tiny-skia) |
|---|---|---|
| first frame | 860 ms (644–943) | **214 ms** (190–230) |
| painted (settled look) | 2427 ms | 1733 ms |
| PSS at +5 s | 277.0 MB (ewe-settings 105.8 + WebKitWebProcess 151.0 + WebKitNetworkProcess 19.8) | **22.1 MB** (one process) |
| RSS at +5 s | 493.6 MB | 28.7 MB |
| PSS after all 19 pages | 313.3 MB | 22.4 MB (15 pages are placeholders) |
| processes | 3 | 1 |
| binary | 7.7 MiB package + webkit2gtk-4.1 | 15.9 MB (stripped; no WebKit) |

"Painted" is bound by the shell probe in this fixture, in both: the shell is down, and the
"The shell isn't running" alert waits for the second miss, 1.5 s after the first (App.svelte's
retry, kept) — the libewe frame is settled ~1.5 s after its first frame for that reason alone
(`perf-keep` frames: first frame = the whole page without the scheme cards and presets, which
land with `ewe-theme scheme list` through the fixture's Python stand-ins). The after-pages number
says little until the slices fill their pages; phase 3 measures again.

## Known differences from 0.27.1 (final, phase 3)

Every scene of `scripts/scenes.md` shot in both themes beside 0.27.1 and looked at (the per-scene
table: `…/scratchpad/settings-port/int/report.md`). What still differs, deduplicated across the
slices:

**Intended (decided)**
- **`monitors.lua` and the live `hl.monitor(…)` follow the shell's current `HyprMon.qml luaArgs`**
  (every enabled output says `disabled = false`, its `transform` — 0 too — and `mirror = ""`):
  0.27.1 and the shell wrote different files for the same profiles, and "Mirror: Off" / rotation
  back to Normal / relighting a lid-blanked panel could be ignored by Hyprland 0.57.
  `hypr::displays::lua_args` is held to the QML's own function under node; every other hypr.js
  output is byte-identical (675 parity cases).
- **The last Glass opacity** lives in `$XDG_STATE_HOME/<app id>/last-glass.json`, not WebKit's
  localStorage: what 0.27.1 remembered is not carried over (it falls back to 80 %, as a fresh
  0.27.1 does).
- **Custom… (accent)** is a small hex field in the window (+ Apply), not the GTK colour chooser;
  what is typed is written as `#rrggbb` (as `<input type=color>` gave it).
- **Fixes of 0.27.1 behaviour (lead, phase 3)**: while "Keep these display settings?" counts down
  the window stays on Displays (the rail, Ctrl+1…9, Find, a `--page` hand-off are refused; 0.27.1
  left the page and the displays unreverted); a second press waits for the first on the Wi-Fi
  switch, joining a network, the wired switch, a Bluetooth device's Connect, the per-window
  layout switch and Add (a dictionary); Keyboard and mouse does not go live when
  `input-devices.json` cannot be read (0.27.1 then wrote `devices: {}` with the next change); the
  Network page's 8 s poll waits for a reading still out.

**Accepted (the toolkit)**
- **Text** is rasterised by tiny-skia/cosmic-text, not WebKit: glyphs sit ~1 px higher and
  antialias differently (most of the 1–5 % of pixels that differ), and run ~2 % wider, so a line
  near its edge wraps a word earlier (Bluetooth's "Visible to other devices" at 700/560, Displays'
  Arrangement description beside its button at 700, Power's descriptions at 560, a sheet row's
  description ellipsizes a word later); lines break at spaces only (WebKit also after a hyphen:
  "built-/in screen"). In the narrow scenes these shifts move what follows by a line.
- **Scrollbars** are iced's, shown while a scroll area overflows (the page, a pick list), not
  WebKit's overlay.
- **Focus rings** show at once on programmatic focus — the control Find reveals, a dialog's first
  button, a field 0.27.1 autofocused (the pick lists' search, the Wi-Fi password): WebKit's
  `:focus-visible` waits for a key (and the reference window never had focus).
- **Selects** are libewe's (iced's pick list; a row's in the trail's 12/16 as 0.27.1's
  `font: inherit`): the open list has no check on the chosen item and cannot be opened by a scene
  (`defaults-select` shows it closed); Window rules' two lists are the page-held menu with the
  check (`parts::menu_select`, short lists only) — libewe's menu lines up with the trigger's left
  edge (0.27.1's stood 8 px out), draws the check in `accent-text` and no highlight on the chosen
  row; the Catppuccin flavour select (libewe's, a form field) is ~8 px narrower.
- **libewe's switch** draws the knob's ✓/✕ with more contrast than 0.27.1 (every switch); the
  dimmed track is flat.
- **libewe's slider** lets the thumb travel the whole track (0.27.1 kept it half a thumb in), so
  a value near an end sits 2–6 px off; its readout column has a fixed width (0.27.1's track
  shortened for a wider readout: Repeat delay ~6 px).
- **libewe's segmented control**, disabled, drops the selected segment's outline (0.27.1 kept it
  dimmed: Layout's Bar and dock with the bar off, Animations' Speed with animations off).
- **Pictures** are drawn square by tiny-skia (it ignores an image's corner radius): the wallpaper
  tiles' corners look ~2 px (the frame's), not `primary` (the avatars are cut round in their own
  pixels, `parts::face_source`).
- Small libewe looks: the custom accent swatch sits ~8 px further right; the scheme card's ⋯ menu
  is ~3 px shorter; the plain toast has no divider before its × and is ~4 px narrower; a long URL
  breaks at "/" (WebKit moved it whole to the next line).
- **Dialogs**: the countdown's number is in the body font, not Geist Mono tabular; Revert/Cancel
  are the bordered secondary button drawn as the dialog's action.
- libewe's field says "Optional" where 0.27.1 said "optional"; segmented items and switches are
  ~1 px narrower.
- The reveal scrolls at once (no smooth `scroll_to`; the 2.4 s mark is the same); in the results
  list Up on the first result wraps to the last; the toast's timer line runs in shots (no hold).
- A window rule's class field commits on Enter or when the focus leaves it (the browser's
  `change`); Esc does nothing (as in the page).

## Gotchas

(as found.)

Phase 3 (one app):
- **tiny-skia's cached text escapes its clip** (libewe ask 1): `fill_text` (pick_list's value
  and chevron, checkbox marks) is drawn without a mask when the widget's clip bounds lie within
  the layer. A widget that passes the scroll's viewport and overflows it draws over whatever is
  outside. App-side: draw it in a layer of its own visible part (`grid::Fit`).
- **A late answer lands on a fresh page.** A page shown again starts from `State::default()`;
  a job of the earlier opening still answers into it. Tag answers that write with the opening
  (`input`: `Evaluated(seq, …)`, `Written(seq, …)`; the details sheet: `Saved(uuid, …)`) and
  refuse writes until the page has read what every write sends along (`input`: `loaded`).
- **No timeout on network actions** (lead's decision): nmcli's own `--wait` ends them; the 8 s
  poll is skipped while a reading is out (`network::Msg::Poll`), and a timer or a reading that
  outlives the page reads nothing (`cx.page` gate).
- **libewe's menu does not scroll**: `parts::menu_select` only for short lists; every other
  select is libewe's (iced's pick list scrolls).
- `Number([null])` is 0 (`String([null])` is ""), and `/-?\d+/` then `parseInt` never reads
  hex ("0x10" → 0): `js::Val::to_number`, `overrides::first_int` (parity cases).
- A number where a string belongs (a hand-edited user-theme.json's `"accent": 123456`) never
  reached a command in 0.27.1 (Tauri's invoke refused it): don't let `String(v)` carry it through
  (`overrides::accent_arg`).
- `Demo::hang(cmd)` replaces a page's "held" flag; a hung call is still written down in tests
  (`Tap::hang`).

Phase 1 (the app):
- **iced's borders take no room; CSS's do** (`box-sizing: border-box` with padding inside the
  border). A box that must be the CSS size adds the border width to its padding: the list well
  (`parts::well`: padding xs + border_1), the scheme cards (s + border_2), the pane (border_1 around
  it — without it the wallpaper grid fits 4 columns where 0.27.1 fits 3 at 700 px).
- **A zero-size `space()` is dropped from layout**: a row's min height (40/48) is a 1 px wide
  strut, the row's left padding one less.
- **No tokio reactor in `update`**: a `tokio::time::sleep` made there panics ("no reactor
  running"); create it inside the task's async block (`app::after(duration, message)`).
- **Flex-shrink in the rail**: App.svelte's brand row gives up its height when the rail is taller
  than the window (and shrinks with the results while searching) — `rail::view` computes it; the
  rest scrolls with a hidden scrollbar.
- **The token lint flags hex strings anywhere in `app/src`**, data included: the demo's scheme
  colours live in `app/demo/scenes.json`; a colour the data names (an accent, a scheme's swatch) is
  parsed by `cx::data_colour` (one allowed `Rgba::parse`).
- **JavaScript numbers**: `serde_json` prints `6.0` where JSON.stringify prints `6`
  (`js::num_json`); `toFixed` rounds half-up on the exact binary value; `parseInt("12px")` is 12;
  key order is insertion order (`js::Val`, serde_json's `preserve_order` deliberately off — the
  real ewe.conf reads must not depend on it).
- **Tests**: the window probes the shell late (`shell_running`); `run.settle(..)` before
  `tap.take()` or the next test's calls start with it. `Row::sub` keeps its Svelte name
  (`#[allow(clippy::should_implement_trait)]`).
- **Scenes**: the page's first group has no top margin (`.page > * + .group`) unless the shell's
  alert is above it; a scene that scrolls waits for the page's data (`demo::scroll_end`), the
  reveal for its row (4 s, then the group, then the top).

Phase 0:
- **The window rule matches the title**, not the class (`hyprland.lua:808-814`, `^ewe [Ss]ettings$`
  → float, centre, 880×620). A native window titled anything else (say "ewe-settings-next") tiles
  instead; and the size people actually see is 880×620 — hence the `-w880` scenes.
- `ewe-settings --page sound` is sent by the shell's Quick settings "Sound settings" button and
  lands nowhere (no Sound page). Not this port's to fix (shell lane), but don't "fix" it by
  accepting unknown ids: unknown ids are ignored by contract.
- The shell's `HyprMon.qml luaArgs` drifted from `hypr.js` on 2026-12-05 — see "Byte-identical
  generators" above: the parity target (hypr.js) is no longer what the shell writes.
- `run_out` returns stdout + stderr: error text can land in values (the hostname row showed
  "hostnamectl: refused…" in a measurement run). The Rust settings-core should keep the 0.27.1
  results for parity but look at each caller that displays the text.
- `per_window_kb status` is `pgrep -f "[k]b-per-window.py"` — it sees every process of the user,
  so in a test or measurement it reports the live desktop's daemon.
- The reference shots wear the CURRENT ewe's tokens (`ewe-theme show` from ewe `92ffdeb`), exactly
  as the installed 0.27.1 does at run time (it never uses its compiled tokens.css when ewe-theme
  answers); regenerate `.dev-mock/` (`MOCK_REFRESH=1`) when the design system changes.
- Shot scripting: bits-ui Select and dropdown Menu triggers open on `pointerdown` (a `click` after
  it shuts a Menu again); Select items pick on `pointerup`; Sheets and Dialogs open on `click`.
  Wallpaper thumbnails are `loading="lazy"`: off-screen ones never load in a shot.

## libewe asks (from this port, for the lead — deduplicated in phase 3)

Built app-side for now (libewe stays pinned at `0fa4886`); each would let Settings drop its own
copy, and most are Komble's asks too:

1. **iced_tiny_skia: cached text ignores its clip** (a defect, libewe's patched copy as upstream):
   `Text::Cached` takes the widget's clip bounds as the text's physical bounds and skips the clip
   mask whenever they lie within the layer — pick_list passes the scrollable's viewport, so its
   value and chevron drew outside the scroll area (`displays-off`). Fix: the within-test on the
   text's own bounds (as `Text::Paragraph` does). App-side: `grid::Fit` draws the select in a
   layer of its own visible part.
2. **select**: a trigger as wide as its value (iced's pick list takes its widest option:
   `grid::Fit` measures), a check on the chosen item in its list, no `on_change` for the value
   shown, an open state the app may hold (scenes, Find's focus) — and `menu_at` that scrolls (a
   long list: `parts::menu_select` is for short lists only).
3. A **list well with CSS box sizing** (padding inside the border, 1px dividers 8px in), on
   `surface-overlay` (a page) and `surface-raised` (a sheet) (`parts::well`, `parts::sheet_well`).
4. **Settings rows**: a row with a lead (glyph / badge), a read-only value capped at 60 % of the
   row with an ellipsis and a tooltip (`key_value` is a different card), a sheet row whose words
   ellipsize, a 40/48px min height (`parts::Row`, `lead_row`, `kv`, `sheet_row`, `STRUT`).
5. **PickList** (a search field over a scrolling list of rows to pick one, Up/Down between
   them): six sheets here, Komble's too (`parts::pick_list`).
6. **inline_alert** as Settings draws it (padding inside a 1px border, the title in the tone, the
   description in text-primary, Settings' glyphs, no title at all) (`parts::Alert`).
7. **Layout**: a flex-wrap fold (`grid::fold`), an auto-fill grid with an aspect ratio
   (`grid::fill_grid`), a max-width share (`grid::Capped`), a page header that folds its action
   (`parts::page`).
8. **side_nav with a search field** and results in place of the groups (`rail.rs`; Komble too).
9. **dialog**: a secondary action drawn as the bordered secondary button (Revert, Cancel), and a
   description with a tabular figure (the countdown).
10. **button**: a busy look (a spinner in the disabled button, `parts::busy_button`).
11. A public **dashed border** box (`style::dashed` draws one on a canvas).
12. **accent_picker** without its "+" swatch, showing a custom colour's swatch, an `on_custom`
    that is not the GTK chooser (`appearance::accent_row`).
13. **switch** with an accessible name and no visible label.
14. **text_field**: the "optional" wording in lower case, or a way to set it.
15. **Toasts**: hold/pause the timer (shots; hover).
16. A **menu trigger** that shows on row hover (the scheme card's ⋯).
17. **Focus**: programmatic focus without a ring until a key is pressed; a smooth `scroll_to`.
18. **sheet**: an id on its body's scrollable (scenes scroll it: `network::scroll::within`).
19. **switch**: the knob's mark as quiet as 0.27.1's; **slider**: the thumb kept half a thumb
    inside the track, the readout column as wide as its text; **segmented**: a disabled
    control keeps its selected segment (dimmed); **image**: a corner radius tiny-skia honours
    (the wallpaper tiles); **menu**: the chosen row highlighted, the check in `text-primary`, a
    select's menu standing out by its items' padding; **toast**: the divider before ×.

## Slice notes (phase 2; phase 3's resolutions marked)

Net (Network, Bluetooth):
- **Fixed after the switch (owner, 2026-12-13: "fix the hostname bug"):** `hostname_get` now reads
  only `hostnamectl hostname`'s stdout when it succeeded, then `/etc/hostname`, then
  `/proc/sys/kernel/hostname`, keeping a first line that reads as one word (`pick_hostname`,
  unit-tested). What follows is the bug as it was. **`hostname_get` showed error text as the name, as 0.27.1 did.** `run_out` returns stdout +
  stderr, and `hostname_get` only falls back to `/etc/hostname` when that is empty — so a refused
  `hostnamectl hostname` answers its error text and the page shows it as the Name on the network.
  Kept for parity (the back end is shared with the Tauri build): **the owner's call** (Phase 4,
  "Before"). A stray stderr line can also skew a parse (nmcli's "versions don't match" warning
  would make `net_status`'s `wifiOn` false).
- **Secrets**: a Wi-Fi password, a VPN's password and pre-shared key are held as
  `network::look::Secret` (no `{:?}`, wiped on clear/drop) and go to exactly one back-end call
  each (`wifi_connect`, `vpn_set_secrets`, `vpn_add_l2tp`); `tests/net.rs` holds that no other
  call, message, toast or banner carries them. 0.27.1 quirk kept: a password typed under network
  A is sent when another secured network B is clicked before A's row is closed.
- `bt_scan` returns at once; "Searching…" is a 30.5 s window, someone else's discovery a 4 s one;
  the 3 s `bt_status` poll and Network's 8 s poll run while the page is shown.
- *Resolved in phase 3*: the loading scenes hang the command 0.27.1 hung (`Demo::hang`), no
  `held` flags; `sheet_row` is `parts::sheet_row`; every select measures its value.

Desktop:
- A Svelte page's handlers that did not catch (setTiling, setPrefs, setLayoutMode, a commit that
  failed) only reached the console: those land in `eprintln!`, not the banner — keep it that way.
- `String(new Error(…))` is "Error: …": Komble missing shows "Error: Komble isn't installed, …" in
  the banner, exactly as 0.27.1 did.
- *Resolved in phase 3*: a scene's own answers and the page's `demo()` come before demo.rs'
  built-ins; Window rules, Startup apps and Keyboard shortcuts read their scene's file; the
  plain demo opens Keyboard shortcuts filled (dev-mock's SHORTCUTS.md).

Devices / System: their parts (`input/kit.rs`, `system/kit.rs`) are `crate::parts` now; their
notes are in the commits (`d220cef`, `da4225d`, `6f547b9`) and under Known differences.

## Phase 4: the switch — checklist (done 2026-12-13, 0.28.0-beta)

The merged app is `ewe-settings-next` beside the Tauri build. The switch makes it `ewe-settings`
in the same package, with the same contracts (the inventory above), as **0.28.0-beta**. In
order (Komble's `docs/KOMBLE-LIBEWE.md` "Phase 4" is the model):

**Before**

1. The owner's go. Tag the last Tauri commit **`tauri-final`** (the 0.27.1 references and the
   parity harness's live mode are regenerated from it).
2. A real pass on a throwaway VM (`ewe-os/run-iso.sh`), the real back end, never the dev box:
   every page's writes (the `ewe-conf` keys, `monitors.lua`, `hypridle.conf`, the routed json
   files, nmcli, ewe-bt, timedatectl/localectl/pkexec, the picture through AccountsService),
   the Displays countdown on a real output, Restart the shell, the shell's callers (below), the
   window floating at 880×620 by its title. Fix what it finds on a `settings/vm-fixes` branch.
3. The owner's calls still open: `hostname_get` on stdout + exit status (it shows a refused
   hostnamectl's error as the name — kept for parity, see the net slice's notes); a "words"
   slice (Fluent catalogue) — optional, later.

**The names**

- `app/Cargo.toml`: package and `[[bin]]` `ewe-settings-next` → `ewe-settings` (the lib stays
  `ewe_settings`); `app.rs` `App::ID` `"ewe-settings-next"` → `"ewe-settings"` — the Wayland
  app id = `StartupWMClass=ewe-settings` the shell focuses by, the single-instance bus name
  (`org.ewe.ewe_settings`), the journal tag (`journalctl -t ewe-settings -p crit`: libewe's
  `desktop::init` logs panics under `App::ID`) and the state folder. `App::NAME` stays
  **`ewe Settings`** (the window title `hyprland.lua:808` floats by).
- The state file moves with the id: `$XDG_STATE_HOME/ewe-settings-next/last-glass.json` →
  `$XDG_STATE_HOME/ewe-settings/last-glass.json` (only dev boxes have the `-next` one; nothing
  to migrate for users — 0.27.1 kept it in WebKit's localStorage, not carried, see Known
  differences).
- The scripts and this file's recipes: `target/*/ewe-settings-next` → `ewe-settings`
  (`scripts/shots.sh` usage, `scripts/measure.sh` usage).

**The package** (`PKGBUILD`)

- `build()`: `cargo build --release --locked -p ewe-settings` from the workspace root — no
  `npm ci`, no Tauri CLI (the "through the Tauri CLI, NOT bare cargo build" comment goes; there
  is no devUrl any more). Keep `options=(!lto !debug)` (Rust LTO stays in `[profile.release]`).
- `package()`: `install -Dm755 target/release/ewe-settings "$pkgdir/usr/bin/ewe-settings"`; keep
  the `/usr/bin/hypr-settings` symlink, `packaging/ewe-settings.desktop` (unchanged),
  `packaging/ewe-settings.svg`, LICENSE. The PNG icons come from
  `src-tauri/icons/{32,64,128,256}x*.png` today: move them to `packaging/icons/` first.
- `depends`: drop `webkit2gtk-4.1`, `gtk3`; add `wayland`, `libxkbcommon` (winit opens them with
  dlopen, as ewe Files' PKGBUILD lists them); keep `quickshell` (`qs ipc`). The ICU data for
  Time and place / Language / User is compiled into the binary (`icu_*` with their compiled
  data) — no `icu` dependency. The programs it runs come with ewe and Arch as before.
- `makedepends`: `rust cargo git` (libewe is a git dependency) — no `nodejs`, `npm`.
- `provides`/`conflicts`/`replaces` `hypr-shell-settings` unchanged.
- `release.yml`: the Arch container's `pacman -S` list loses `nodejs npm webkit2gtk-4.1 gtk3`;
  the `_tag`/`pkgver` rewrite and the release asset's name (ewe-repo's `publish.yml` and
  Komble's `first_party.rs` fetch it by name) stay.

**CI** (`.github/workflows/ci.yml`): no WebKit stack and no Node; from the workspace root `cargo
fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo
test --workspace --locked` (the UI tests need no display; without node the parity test holds
the Rust to `expected.json`), the token lint (`cargo ewe lint` in `app/`, libewe's devkit),
`bash -n PKGBUILD`. `scripts/check-search.mjs` is replaced by the Rust tests (every search row
on its page: `tests/devices.rs`, `tests/desktop.rs`, `tests/pages.rs`).

**What goes, what stays**

- Goes: `src-tauri/` (and the workspace's `exclude`), the Svelte page (`src/`), `index.html`,
  `package.json`, `package-lock.json`, `vite.config.js`, `svelte.config.js`, `jsconfig.json`,
  `components.json`; `dev-mock.html`, `scripts/mock-shots.sh`, `scripts/mock-shot.py`,
  `scripts/vite.mock.config.js` with the page (the 0.27.1 references stay in the scratch
  folders; regenerate from `tauri-final`). `crates/settings-core/tests/parity/run.mjs` copies
  `src/lib/*.js`: keep it and its README pointing at `tauri-final` (the live JavaScript mode
  then needs a checkout of the tag), `expected.json` stays the reference.
- Stays: `crates/settings-core` (the back end and the page's logic, byte-identical generators),
  `app/`, `packaging/`, `scripts/{shots.sh,shot.sh,side.py,measure.sh,scenes.md,demo-data.sh}`,
  `app/demo/`.

**What ewe and the shell need: nothing.** Same `/usr/bin/ewe-settings` (and `hypr-settings`),
the same desktop entry, app id `ewe-settings`, the title `ewe Settings`, the same `--page <id>` /
`--page=<id>` handed to the running window, the same files, the same `ewe-conf` keys and `qs ipc`
verbs. ewe's PKGBUILD depends on `ewe-settings` (unchanged); `warmup.sh` pre-reads the binary
(unchanged). Check each caller on the VM after the switch: Quick settings' gear, Network
settings and Bluetooth settings (and Sound settings: lands nowhere, as today), the desktop
menu's Change wallpaper… and Display settings, Super+comma (`ewe:settings`), `qs ipc call
settings toggle`, the browser's spelling link (`--page=language`), the companion's open
settings, ewe-plugin-example's widget.

**Vault** (same change): `03-Components` (ewe Settings: native on libewe, the measured numbers),
`01-Overview/Roadmap and Status.md` + `Version Ledger.md` (ewe-settings 0.28.0-beta), the Decision
Index for the intended fixes recorded under Known differences (the revert countdown holds the
window, the busy guards, input overrides unreadable = no writes), `Troubleshooting Knowledge.md`
+ `03-Components/libewe.md`'s Build guard (tiny-skia's cached-text clip, below), `ewe-facts.json`
(ewe-settings' toolkit); `project-map/.vault/vault-check.sh` green.

## Status

- 2026-12-13: plan written; worktree `.wt/settings-libewe` (`feat/settings-libewe` from
  `v0.27.1-beta`); phase 0 (ref) and phase 1 (foundation) started.
- 2026-12-13: phase 0 done on `settings/ref` (`.wt/settings-ref`): the contract inventory above;
  `scripts/mock-shot.py`, `mock-shots.sh`, `vite.mock.config.js`, `side.py`, `measure.sh`,
  `scenes.md` (197 scenes); the reference set of 0.27.1 — 394 shots, both themes, all settled;
  `measure.sh` checked headless against the installed 0.27.1. Open for the lead: the `monitors.lua`
  drift (follow hypr.js or the shell's newer `luaArgs`), the window title, the file/colour choosers.
- 2026-12-13: **phase 1 checkpoint** `b3c8081` on `feat/settings-libewe` (the base of the phase-2
  slices): settings-core (the back end moved, `api`, `js`, the Look logic, the parity harness:
  257 cases byte-identical to the old JS), the Tauri build on top of it (`cargo check`, clippy,
  fmt), the app `ewe-settings-next` (window, rail, Find a setting with the reveal, toasts, banner,
  shell probe, live look, `--page`, `--shot`), the Look pages near parity (every Look scene of
  scenes.md shot in both themes beside 0.27.1), the per-page API for the slices ("How to add a
  page", "Phase 2: the split"). Look polish, measurements and the rest of this file follow.
- 2026-12-13: phase 1 measured (see "Measured": first frame 214 vs 860 ms, PSS 22 vs 277 MB, one
  process instead of three); the doc's phase-1 sections written (Layout, Architecture, How to add a
  page, Phase 2: the split, the app's Shots, Known differences, Gotchas, libewe asks).

- 2026-12-13: phase 2 **net** slice on `settings/net` (`.wt/settings-net`): Network (with the
  connection-details sheet, VPN credentials, Add a VPN, wired, Wi-Fi + password, this computer's
  name, SSH hosts) and Bluetooth; `settings_core::net` (the answers, their words, the details
  form; unit-tested); NETWORK / BLUETOOTH search rows; `app/tests/net.rs` (22 flows: every
  back-end call and its arguments, secrets in exactly one call); all 37 network/bluetooth scenes
  shot in both themes beside 0.27.1.
- 2026-12-13: **phase 3 (integration)** on `int/settings-phase2` (from `c1a7473`): one copy of
  every shared part (`b7e4006`: the slices' kits gone, the parts catalogue above); the read-only
  review's findings fixed with a regression test each (`b7e4006` #1/#12c, `def4bcb` #2–#8 and
  #12b, `d40c7b7` #9–#12a); the demo's plumbing (a scene's answers and the page's before the
  built-ins, `Demo::hang`, SHORTCUTS.md, one `desktop_apps`, one plugins read); `displays-off`'s
  value over the header = tiny-skia's cached-text clip (`7206142`); the window across its 19
  pages (`1563829`); all 197 scenes shot in both themes beside 0.27.1 and looked at (four
  read-only reviewers over every pair; every changed scene compared by hand), fixes from it (`92b584b`,
  `c8f7552`): 106 match, 78 known (documented), 9 text width, 4 minor; measured (first frame
  132 vs 455 ms, PSS 23 vs 312 MB, after all pages 27 vs 347 MB); 675 parity cases
  byte-identical; the switch checklist (Phase 4). **Next**: the owner's go for Phase 4.
- 2026-12-13: **the switch** — owner: "keep going, then release it so i can test". Branch
  `feat/libewe-switch` from `int/settings-phase2` (`359a00d` = the tag **`tauri-final`**, the
  last commit with the Tauri build): `app/` is package + binary `ewe-settings` 0.28.0-beta, App::ID
  `ewe-settings` (title stays `ewe Settings`), src-tauri and the Svelte page removed, icons in
  `packaging/icons/`, PKGBUILD (cargo, depends wayland libxkbcommon quickshell; makedepends rust
  cargo git), release.yml without node/webkit, CI = fmt + clippy + tests (parity held to
  expected.json) + `bash -n`. Not done before the release (the owner chose to test it themselves
  instead): the throwaway-VM pass of item 2 — a nested-Hyprland smoke with a sandboxed home
  stood in for it. Still open: the libewe asks. (`hostname_get` fixed after the release, below.)
- 2026-12-13: `hostname_get` fixed (owner: "fix the hostname bug"): stdout of a successful
  `hostnamectl hostname`, then `/etc/hostname`, then the kernel's name; an error message is never
  a name (`backend::pick_hostname`, 6 unit tests). Branch `fix/hostname`.
