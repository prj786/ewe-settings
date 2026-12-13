//! ewe Settings' back end, with no UI toolkit in it (`docs/SETTINGS-LIBEWE.md`).
//! Two builds stand on it until the switch: the Tauri app (`src-tauri`, thin
//! `#[tauri::command]` wrappers) and the libewe app (`app/`).
//!
//! The back end moved out of src-tauri as it was: [`backend`] (files,
//! hyprctl, the system's tools), [`shell`] (user-theme.json, the shell's
//! `qs ipc`), [`language`], [`addons`], [`crash`], [`util`]. Every command
//! the page invoked is also a method of [`api::Api`], real or fake;
//! [`launch`] is the `--page` flag both builds read.

pub mod addons;
pub mod api;
pub mod backend;
pub mod crash;
pub mod language;
pub mod launch;
pub mod shell;
pub mod util;
