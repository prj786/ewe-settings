# ewe-settings

**Settings**, the settings app for [ewe](https://github.com/prj786/ewe) —
an Arch-only Hyprland desktop. A native Rust app on
[libewe](https://github.com/prj786/libewe) (ewe's toolkit on iced) since
0.28.0-beta — before that Tauri v2 + Svelte 5 (the tag `tauri-final`). The display name is
"Settings"; the package, the binary, the desktop file and the window
class stay `ewe-settings`. Formerly `hypr-shell-settings`; the
package `provides`/`replaces` the old name and ships a `hypr-settings`
compatibility symlink.

## Why it is a separate process

The shell itself is Quickshell/QML, and everything that has to be a Wayland
layer-shell surface — the bar, dock, notifications, OSD, lock screen — stays
there (Settings is an ordinary window, not a layer surface).

Settings is the one piece that does not need to be a layer surface: it is an
ordinary window. Moving it out keeps a large, rarely-open UI out of the shell
process, where a QML error takes the whole desktop down with it.

## How it talks to the shell

It does not. It writes the same files the shell already reads, then asks the
shell to re-read them:

```
Settings  ──writes──>  ~/.config/quickshell/user-theme.json
          ──pokes───>  qs ipc call settings reload
```

That is the contract, and it has three useful properties: there is still one
source of truth, a change survives a shell restart for free, and the existing
Google Drive sync needs no changes — those files are exactly what it already
backs up.

Writes are atomic (temp file + rename) and **merge** rather than replace, since
the shell writes this file too. The shell side merges for the same reason.

The IPC verbs this app depends on (`reload`, `ping`, `version`) live in
ewe's `Settings.qml`. They are public API in both directions: renaming
one breaks an installed binary.

If the shell is not running, writes still succeed — they simply take effect at
the next login. Nothing here requires the shell to be up.

## Privileges

No helper and no setuid anything: the files it writes are the user's own.
The few system changes go through `pkexec` — one polkit prompt each, fixed
scripts, every value checked first: the time zone latch, the display language
and the regional formats (`localectl set-locale`, generating the locale when
needed, always naming LANG and the formats together so one never drops the
other), and on-demand installs. `install_packages` (the one install path, also
for input methods) takes official-repo packages of a few families only —
`hunspell-*`, `firefox-i18n-*`, `thunderbird-i18n-*`, `libreoffice-fresh-*` /
`-still-*`, `fcitx5*` — checks them against the sync databases, skips what is
installed and runs `pacman -S --needed --noconfirm`. A dictionary only the AUR
has opens Komble's search (`komble --search=hunspell-ka`) instead.

## Language (Settings → Language, Time and place → Formats)

- Spelling languages are `[desktop.language] spellcheck` in ewe.conf (a list
  of hunspell names, written through `ewe-conf set`; unset = the display
  language's dictionary when installed + `en_US`) and `check_spelling` (bool,
  default true). They sync, so a name with no dictionary here shows "not on
  this computer" with Download / Open Komble. Their reader was the Electron
  ewe Browser (retired in ewe 0.57.1); Web checks with every hunspell
  dictionary on the computer and does not follow these two keys yet, so the
  page no longer marks languages "Not in ewe Browser yet" (0.29.2).
- Formats = LC_TIME, LC_NUMERIC, LC_MONETARY, LC_MEASUREMENT, LC_PAPER from
  one region, separate from LANG; "Same as the display language" clears them.
  Apps read them at start: the page says "Applies after you sign out".
- Also for your apps: Firefox / Thunderbird / LibreOffice language packs for
  the display language, offered only for the apps that are installed.

## Version

The footer shows **ewe's** version, not this app's. Settings is part of
the desktop rather than a product with its own release cycle, and a second
number would only raise the question of which one is real. It is read from the
repo checkout, falling back to what the running shell reports.

The checkout is found via `$EWE_REPO` (or the legacy `$HYPR_SHELL_REPO`), then
`~/.local/share/ewe` (a get.sh install), then `~/hypr-shell` (a developer clone).

## Build

One cargo workspace: `crates/settings-core` (the back end and the old page's
logic, whose generated files are held byte-identical to the old JavaScript by
`crates/settings-core/tests/hypr_parity.rs`) and `app/` (the libewe app). The
port, its rules, the parts catalogue and how to add a page are in
[docs/SETTINGS-LIBEWE.md](docs/SETTINGS-LIBEWE.md).

```bash
cargo run -p ewe-settings                    # the app (talks to the real desktop!)
cargo run -p ewe-settings -- --page network  # open on a page
cargo test --workspace                        # flows on the demo back end, parity
scripts/shots.sh target/debug/ewe-settings <dir> appearance   # headless shots
```

`--shot=<scene>` runs a page on the demo back end (the old `dev-mock.html`'s
answers, `app/demo/`); `scripts/scenes.md` lists every scene.

Packaging is a `PKGBUILD` — Arch only, built on Arch:

```bash
makepkg -si
```

`options=(!lto !debug)`: makepkg's C LTO flags are kept away from the C and
assembly some crates build (it broke ring under Tauri); Rust's own LTO stays
on in `[profile.release]`.

## Licence

MIT. See [LICENSE](LICENSE). The app icon (`packaging/ewe-settings.svg`) is from Papirus (GPL-3.0).
