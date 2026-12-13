//! ewe Settings on libewe (`docs/SETTINGS-LIBEWE.md`). The back end and the
//! page's pure logic are `settings-core`; this crate is the window.
//!
//! - [`app`]: the [`Settings`] app — its [`Message`] tree, `update`, the
//!   launch, the keys, the `--shot=` scenes.
//! - [`cx`]: what every page shares (the back end, the stores, the theme
//!   answer, the shell's state, toasts, the error banner, Find's target).
//! - [`pages`]: one module per page, registered once ([`pages::PageId`]).
//! - [`parts`]: the grammar every page is made of (Page.svelte, Group,
//!   Row, ToggleRow, SliderRow, SelectRow, Seg, Alert).
//! - [`rail`] and [`find`]: the side navigation and Find a setting.
//! - [`demo`]: the dev mock's answers (shots and tests).

pub mod app;
pub mod cx;
pub mod demo;
pub mod find;
pub mod grid;
pub mod launch;
pub mod pages;
pub mod parts;
pub mod rail;
pub mod reveal;
pub mod style;
pub mod trace;

pub use app::{Message, Settings};
