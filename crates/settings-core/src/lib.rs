//! ewe Settings' back end and the page's pure logic, with no UI toolkit in it
//! (`docs/SETTINGS-LIBEWE.md`). Two builds stand on it until the switch: the
//! Tauri app (`src-tauri`, thin `#[tauri::command]` wrappers) and the libewe
//! app (`app/`).
//!
//! **The back end** (moved out of src-tauri as it was): [`backend`] (files,
//! hyprctl, the system's tools), [`shell`] (user-theme.json, the shell's
//! `qs ipc`), [`language`], [`addons`], [`crash`], [`util`]. Every command
//! the page invoked is also a method of [`api::Api`], real or fake.
//!
//! **The page's logic, in Rust**: [`hypr`] (hypr.js: Lua and conf text,
//! byte-identical — `tests/hypr_parity.rs`), [`overrides`] and
//! [`animations`] (the write-through flows), [`look`] (stores.js, theme.js
//! and the Look pages' rules), [`search`] (Find a setting), [`pages`] (the
//! rail), [`launch`] (`--page`), [`net`] (Network and Bluetooth: the
//! answers, their words, the connection-details form), [`flow`] (the stores
//! the flows share) and
//! [`js`] (JavaScript's number printing and objects, where the bytes depend
//! on them). `persist.js` was dead code in 0.27.1 (it imported stores
//! stores.js never had); nothing of it is ported.

pub mod addons;
pub mod animations;
pub mod api;
pub mod backend;
pub mod crash;
pub mod flow;
pub mod hypr;
pub mod js;
pub mod language;
pub mod launch;
pub mod look;
pub mod net;
pub mod overrides;
pub mod pages;
pub mod search;
pub mod shell;
pub mod util;
