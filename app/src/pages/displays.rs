//! Displays — not ported yet: the **desktop** slice ports Displays.svelte (and the revert countdown) here
//! (`docs/SETTINGS-LIBEWE.md`, "Phase 2: the split"). Until then the page
//! shows its title and a plain note.

use ewe::prelude::*;

use super::{Layers, PageId};
use crate::app::Message;
use crate::cx::Cx;

#[derive(Default)]
pub struct State;

#[derive(Debug, Clone)]
pub enum Msg {}

pub fn open(_st: &mut State, _cx: &mut Cx) -> Task<Message> {
    Task::none()
}

pub fn update(_st: &mut State, _cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {}
}

pub fn view<'a>(_st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    crate::parts::placeholder(cx, PageId::Displays)
}

pub fn layers<'a>(_st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    Layers::default()
}

pub fn subscription(_st: &State, _cx: &Cx) -> Subscription<Message> {
    Subscription::none()
}

pub fn scene(_st: &mut State, _cx: &mut Cx, _scene: &str) -> Task<Message> {
    Task::none()
}

/// dev-mock.html's answers this page owns (None: not this page's command).
pub fn demo(
    _d: &crate::demo::Demo,
    _cmd: &str,
    _args: &serde_json::Value,
) -> Option<Result<serde_json::Value, String>> {
    None
}

/// What a `--shot` scene changes in the demo's answers for this page.
pub fn demo_scene(_d: &mut crate::demo::Demo, _scene: &str) {}
