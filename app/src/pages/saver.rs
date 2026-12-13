//! Screensaver (Saver.svelte): what the screens show when you step away,
//! and when the session locks. The settings live in the prefs' `saver`
//! (user-theme.json via ewe-conf); every change also writes
//! `hypr/generated/hypridle.conf` itself (hypr.js' `hypridleConfText`, the
//! AC timeline — the shell rewrites the battery one when the power flips)
//! and restarts hypridle. Preview asks the shell (`qs ipc call saver show`).

use ewe::prelude::*;
use ewe::widget::{button, tooltip};
use serde_json::Value;
use settings_core::hypr::idle::{self, idle_policy_text, policy_words, saver_of};
use settings_core::js::{self, Val};

use super::input::kit::{self, Hold, Range};
use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{Cx, Ran};
use crate::parts::{alert, choices, group, page, row_of, toggle_row};

#[derive(Default)]
pub struct State {
    /// `diagnostics` said hypridle is missing.
    pub no_hypridle: bool,
    /// Start after, between the drag and the write.
    pub min: Hold,
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// `diagnostics` answered: hypridle is there (`d.hypridle !== "no"`).
    Diagnosed(bool),
    /// A change to the prefs' `saver`.
    Change(Val),
    MinMoved(f64),
    MinReleased,
    Changed(Box<Ran>),
    Preview,
    Previewed(Box<Ran>),
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Saver(msg))
}

pub fn open(_st: &mut State, cx: &mut Cx) -> Task<Message> {
    let api = cx.api.clone();
    let diag = Task::perform(async move { api.diagnostics().await }, |r| {
        // a failed probe hides nothing
        m(Msg::Diagnosed(
            r.map(|d| d.get("hypridle").and_then(Value::as_str) != Some("no"))
                .unwrap_or(true),
        ))
    });
    // `loadAddons()`: Insomnia is named only while it is installed and on
    let api = cx.api.clone();
    let addons = Task::perform(
        async move { api.addons_state(Some(false)).await },
        Message::Addons,
    );
    Task::batch([diag, addons])
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Diagnosed(ok) => {
            st.no_hypridle = !ok;
            Task::none()
        }
        Msg::Change(patch) => {
            crate::job!(cx, |r| m(Msg::Changed(Box::new(r))), |api, s, fx, out| {
                idle::change(api, s, fx, &patch).await;
            })
        }
        Msg::MinMoved(v) => {
            st.min.moved(v);
            Task::none()
        }
        Msg::MinReleased => match st.min.released() {
            Some(v) => update(
                st,
                cx,
                Msg::Change(Val::from_pairs([("min", Val::Num(js::round(v)))])),
            ),
            None => Task::none(),
        },
        Msg::Changed(mut r) => {
            cx.landed(&mut r);
            let min = js::number_of(saver_of(&cx.stores.prefs).get("min"));
            st.min.settle(min);
            Task::none()
        }
        Msg::Preview => crate::job!(cx, |r| m(Msg::Previewed(Box::new(r))), |api, s, fx, out| {
            if let Err(e) = api.qs_ipc("saver".into(), "show".into(), None).await {
                fx.error(e);
            }
        }),
        Msg::Previewed(mut r) => {
            cx.landed(&mut r);
            Task::none()
        }
    }
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let saver = saver_of(&cx.stores.prefs);
    let enabled = js::truthy_of(saver.get("enabled"));
    let lock = js::truthy_of(saver.get("lock"));
    let min = js::number_of(saver.get("min"));
    let style = js::string_of(saver.get("style"));
    let lock_after = js::number_of(saver.get("lockAfterMin"));
    let set = |key: &'static str, v: Val| m(Msg::Change(Val::from_pairs([(key, v)])));

    let preview = button("Preview").on_press_maybe(enabled.then(|| m(Msg::Preview)));
    let preview = tooltip(
        preview,
        if enabled {
            "Shows the screensaver now. Any key dismisses it."
        } else {
            "Turn the screensaver on to preview it"
        },
    );
    let action = crate::parts::page_action(cx, "Preview", preview);

    let mut blocks: Vec<Element<'a, Message>> = Vec::new();
    if st.no_hypridle {
        blocks.push(
            alert(
                Tone::Warning,
                Some("The idle service isn't installed"),
                Some(
                    "The screensaver and automatic locking need it. Install hypridle from Komble.",
                ),
            )
            .into(),
        );
    }
    let first = blocks.is_empty();
    blocks.push(
        group("Screensaver")
            .first(first)
            .row(toggle_row(
                "Screensaver",
                "Covers every display after the idle time. Any key, click or mouse move dismisses it.",
                enabled,
                false,
                move |_| set("enabled", Val::Bool(!enabled)),
            ))
            .row(kit::slider_row(
                "Start after",
                "",
                min,
                Range {
                    from: 1.0,
                    to: 60.0,
                    step: 1.0,
                    unit: " min",
                },
                &st.min,
                !enabled,
                |v| m(Msg::MinMoved(v)),
                m(Msg::MinReleased),
            ))
            .row(kit::select_row(
                "Style",
                "",
                choices(&[("clock", "Clock"), ("blank", "Blank")]),
                &style,
                !enabled || lock,
                move |v| set("style", Val::from(v)),
            ))
            .view(cx),
    );
    let lock_after_value = js::num(lock_after);
    blocks.push(
        group("Locking")
            .desc("With the screensaver off, the desktop still locks after 5 minutes idle.")
            .row(toggle_row(
                "Require password",
                "When you're idle, go straight to the lock screen instead of the screensaver",
                lock,
                !enabled,
                move |_| set("lock", Val::Bool(!lock)),
            ))
            .row(kit::select_row(
                "Lock after the screensaver starts",
                "",
                choices(&[
                    ("0", "Never"),
                    ("1", "1 min"),
                    ("5", "5 min"),
                    ("10", "10 min"),
                    ("15", "15 min"),
                    ("30", "30 min"),
                ]),
                &lock_after_value,
                !enabled || lock,
                move |v| set("lockAfterMin", Val::Num(Val::from(v).to_number())),
            ))
            .view(cx),
    );
    let holds = if cx.addons.has("ewe.insomnia") {
        ", a fullscreen window or Insomnia"
    } else {
        " or a fullscreen window"
    };
    // the AC timeline (the shell regenerates the battery one when power flips)
    let words = policy_words(&idle_policy_text(&saver, false));
    blocks.push(
        group("When you're idle")
            .desc(format!(
                "On battery every step comes sooner. Playing media{holds} holds it all off."
            ))
            .row(row_of("Right now").sub(words))
            .view(cx),
    );
    page(
        cx,
        "Screensaver",
        "What the screens show when you step away, and when the session locks.",
        Some(action),
        blocks,
    )
}

pub fn layers<'a>(_st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    Layers::default()
}

pub fn subscription(_st: &State, _cx: &Cx) -> Subscription<Message> {
    Subscription::none()
}

/// The reference scenes set the prefs' `saver` before opening the page
/// (`m.prefs.update(…)`).
pub fn scene(_st: &mut State, cx: &mut Cx, scene: &str) -> Task<Message> {
    let saver = match scene {
        "saver-on" => {
            serde_json::json!({ "enabled": true, "min": 5, "style": "clock", "lock": false, "lockAfterMin": 5 })
        }
        "saver-lock" => {
            serde_json::json!({ "enabled": true, "min": 10, "style": "clock", "lock": true, "lockAfterMin": 5 })
        }
        _ => return Task::none(),
    };
    cx.stores.patch_prefs("saver", saver);
    Task::none()
}

/// `saver-nohypridle`: `diagnostics` says hypridle is missing (the System
/// page answers `diagnostics` for every other scene).
pub fn demo(d: &crate::demo::Demo, cmd: &str, _a: &Value) -> Option<Result<Value, String>> {
    match cmd {
        "diagnostics" if d.extra.contains_key("saver.hypridle") => Some(Ok(serde_json::json!({
            "hypr": "0.57.0",
            "hypr_raw": "Hyprland 0.57.0 built from branch v0.57.0 at commit 0aa6745f clean",
            "kernel": "7.2.11-arch1-1", "gpu": "amdgpu", "mem": "12.0 GB of 30.8 GB in use",
            "disk": "254 GB of 953 GB used", "gsession": "active", "portal": "active",
            "portal_hypr": "active", "portal_gtk": "inactive", "browser": "helium.desktop",
            "hypridle": d.extra["saver.hypridle"] }))),
        "restart_hypridle" => Some(Ok(Value::Null)),
        _ => None,
    }
}

pub fn demo_scene(d: &mut crate::demo::Demo, scene: &str) {
    if scene == "saver-nohypridle" {
        d.extra
            .insert("saver.hypridle".into(), serde_json::json!("no"));
    }
}
