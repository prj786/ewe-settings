//! Accessibility (Accessibility.svelte, the AccessibilityModes card): four
//! role remaps that work with every scheme and look preset, stored in
//! ewe.conf `[desktop.accessibility]` through ewe-conf; ewe-theme applies
//! them to the shell's tokens and to this window's (libewe follows
//! theme-tokens.json), so the page changes the moment a mode does. The
//! values shown are what ewe-theme last built from, never a second copy.

use ewe::prelude::*;
use serde_json::{Value, json};
use settings_core::look::{a11y_truthy, accessibility};

use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{self, Cx, Ran};
use crate::parts::{group, page, row_of, seg, toggle_row};

#[derive(Default)]
pub struct State {
    /// A write is on its way (the rows are dimmed).
    pub busy: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// `desktop.accessibility.<key>` = value.
    Set(&'static str, Value),
    Ran(Box<Ran>),
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Accessibility(msg))
}

pub fn open(_st: &mut State, _cx: &mut Cx) -> Task<Message> {
    Task::none()
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Set(key, value) => {
            st.busy = true;
            crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
                api.set_conf(format!("desktop.accessibility.{key}"), value)
                    .await?;
                out.theme = cx::fetch_theme(api).await;
            })
        }
        Msg::Ran(mut r) => {
            st.busy = false;
            cx.landed(&mut r);
            if let Some(e) = r.failed {
                cx.fail(e);
            }
            Task::none()
        }
    }
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let a = accessibility(cx.theme.as_ref());
    let on = |k: &str| a11y_truthy(a.get(k));
    let flip = |k: &'static str| {
        let now = on(k);
        move |_| m(Msg::Set(k, json!(!now)))
    };
    let scale = match a.get("text_scale") {
        None | Some(Value::Null) => 100.0,
        Some(v) => settings_core::js::Val::from_value(v).to_number(),
    };
    let busy = st.busy;
    let seeing = group("Seeing")
        .first(true)
        .row(toggle_row(
            "Increase contrast",
            "Stronger outlines and text, a thicker focus ring, and a solid bar, dock and panels",
            on("increase_contrast"),
            busy,
            flip("increase_contrast"),
        ))
        .row(toggle_row(
            "Reduce transparency",
            "The bar, the dock, panels and the lock screen turn solid. App blur and window transparency turn off.",
            on("reduce_transparency"),
            busy,
            flip("reduce_transparency"),
        ))
        .row(
            row_of("Text size")
                .sub("Text and the controls around it grow to fit. At 130% the bar's icons are a size larger.")
                .dim(busy)
                .trail(seg(vec![(100.0, "100%"), (115.0, "115%"), (130.0, "130%")], scale, busy, |v: f64| {
                    m(Msg::Set("text_scale", settings_core::js::num_json(v)))
                })),
        );
    let motion = group("Motion").row(toggle_row(
        "Reduce motion",
        "Slides and zooms become quick fades. Nothing bounces or scales.",
        on("reduce_motion"),
        busy,
        flip("reduce_motion"),
    ));
    page(
        cx,
        "Accessibility",
        "Contrast, transparency, text size and motion. Every mode works with every scheme.",
        None,
        vec![seeing.view(cx), motion.view(cx)],
    )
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
