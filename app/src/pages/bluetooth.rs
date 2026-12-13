//! Bluetooth (Bluetooth.svelte, ewe Settings 0.27.1): bluez through
//! `ewe-bt` (settings-core). The pairing DIALOG is not here: it is the
//! shell's (BtAgent + BtPairing), the one place bluez's "confirm 123456?" /
//! "type the PIN" is answered — a pair started from this page pops it on the
//! desktop. This page only lists, starts and forgets.
//!
//! `bt_status` is read every 3 s while the page is shown. Search starts a
//! 30 s discovery (`bt_scan` returns at once) and the page shows
//! "Searching…" for 30.5 s; discovery someone else started (Quick settings)
//! shows the same, 4 s at a time while it lasts. Only the newest answer of
//! a reading lands.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use ewe::iced::widget::container;
use ewe::prelude::*;
use ewe::widget::{
    MenuAt, Placement, badge, button, empty_state, icon_button, menu, menu_at, menu_item,
};
use serde_json::{Value, json};
use settings_core::flow::Tone as Said;
use settings_core::net::{BtStatus, Device, SCAN_SECS, signal};

use super::{Layers, PageMsg};
use crate::app::{Message, after};
use crate::cx::{Cx, Ran};
use crate::parts::{alert, busy_button, glyph, group, lead_row, page, row_of, toggle_row};

/// Whose discovery the page is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scan {
    #[default]
    No,
    /// Search was pressed: 30.5 s.
    Ours,
    /// Someone else's discovery: 4 s at a time.
    Theirs,
}

#[derive(Debug, Default)]
pub struct State {
    /// `bt_status` (None until ewe-bt answers: "Checking Bluetooth…"). A
    /// failed reading is an adapter-less status with its reason in `error`.
    pub status: Option<BtStatus>,
    pub error: String,
    /// The address a pair, connect, disconnect or forget runs on.
    pub busy: String,
    pub scanning: Scan,
    /// The paired device whose ⋯ menu is open.
    pub menu: Option<String>,
    /// Answers numbered below this are an earlier opening's.
    floor: u64,
    landed: u64,
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// Read bluez again (every 3 s, and after a change).
    Refresh,
    Status(u64, Box<Ran<BtStatus>>),
    Power,
    Discoverable,
    /// The power or visibility answer, and when to read again.
    Set(u64, Box<Ran<()>>),
    Search,
    Searching(Box<Ran<()>>),
    /// The search window (or someone else's 4 s) is over.
    SearchEnd,
    Pair(String),
    Paired(String, Box<Ran<Value>>),
    /// Connect or Disconnect.
    Connect(String),
    Forget(String),
    /// A connect, disconnect or forget answered.
    Done(String, Box<Ran<()>>),
    Menu(Option<String>),
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Bluetooth(msg))
}

static SEQ: AtomicU64 = AtomicU64::new(0);

fn refresh(cx: &Cx) -> Task<Message> {
    let seq = SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    crate::job!(
        cx,
        move |r| m(Msg::Status(seq, Box::new(r))),
        |api, st, fx, out| {
            let v = api.bt_status().await?;
            out.data = Some(BtStatus::from_value(v)?);
        }
    )
}

pub fn open(st: &mut State, cx: &mut Cx) -> Task<Message> {
    st.floor = SEQ.load(Ordering::Relaxed) + 1;
    refresh(cx)
}

/// `$: if (st.adapter.discovering && !scanning)`: discovery someone else
/// started (Quick settings has the tab open) — show it.
fn follow(st: &mut State) {
    if st.scanning == Scan::No && st.status.as_ref().is_some_and(BtStatus::discovering) {
        st.scanning = Scan::Theirs;
    }
}

fn device(st: &State, address: &str) -> Option<Device> {
    st.status.as_ref().and_then(|s| s.device(address)).cloned()
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Refresh => refresh(cx),
        Msg::Status(seq, mut r) => {
            cx.landed(&mut r);
            if seq < st.floor || seq <= st.landed {
                return Task::none();
            }
            st.landed = seq;
            match (r.data.take(), r.failed.take()) {
                (Some(s), _) => {
                    st.status = Some(s);
                    st.error.clear();
                }
                // no adapter / no ewe-bt: the page says so instead of a
                // banner every 3 s
                (None, e) => {
                    st.status = Some(BtStatus::default());
                    st.error = e.unwrap_or_default();
                }
            }
            follow(st);
            Task::none()
        }
        Msg::Power | Msg::Discoverable => {
            let Some(a) = st.status.as_ref().and_then(|s| s.adapter.as_ref()) else {
                return Task::none();
            };
            let power = matches!(msg, Msg::Power);
            let on = if power { !a.powered } else { !a.discoverable };
            // the moment bluez has settled the change
            let wait: u64 = if power { 800 } else { 500 };
            crate::job!(
                cx,
                move |r| m(Msg::Set(wait, Box::new(r))),
                |api, st, fx, out| {
                    if power {
                        api.bt_power(on).await?;
                    } else {
                        api.bt_discoverable(on).await?;
                    }
                }
            )
        }
        Msg::Set(wait, mut r) => {
            cx.landed(&mut r);
            match r.failed.take() {
                Some(e) => {
                    cx.fail(e);
                    Task::none()
                }
                None => after(Duration::from_millis(wait), m(Msg::Refresh)), // ewe-lint: allow — Bluetooth.svelte's settle times
            }
        }
        Msg::Search => {
            if st.scanning != Scan::No {
                return Task::none();
            }
            crate::job!(
                cx,
                |r| m(Msg::Searching(Box::new(r))),
                |api, st, fx, out| {
                    api.bt_scan(SCAN_SECS).await?;
                }
            )
        }
        Msg::Searching(mut r) => {
            cx.landed(&mut r);
            match r.failed.take() {
                Some(e) => cx.fail(e),
                None => st.scanning = Scan::Ours,
            }
            Task::none()
        }
        Msg::SearchEnd => {
            st.scanning = Scan::No;
            follow(st);
            Task::none()
        }
        Msg::Pair(address) => {
            let Some(d) = device(st, &address) else {
                return Task::none();
            };
            st.busy = address.clone();
            cx.error.clear();
            let name = d.name.clone();
            crate::job!(
                cx,
                move |r| m(Msg::Paired(name, Box::new(r))),
                |api, st, fx, out| {
                    out.data = Some(api.bt_pair(address).await?);
                }
            )
        }
        Msg::Paired(name, mut r) => {
            cx.landed(&mut r);
            match (r.data.take(), r.failed.take()) {
                (_, Some(e)) => cx.fail(format!("{name}: {e}")),
                (Some(v), None) => match warning(&v) {
                    Some(w) => cx.fail(format!("{name} paired, but did not connect: {w}")),
                    None => cx.say(format!("{name} connected"), Said::Success),
                },
                (None, None) => {}
            }
            st.busy.clear();
            refresh(cx)
        }
        Msg::Connect(address) => {
            let Some(d) = device(st, &address) else {
                return Task::none();
            };
            if !st.busy.is_empty() {
                return Task::none();
            }
            st.busy = address.clone();
            cx.error.clear();
            let (name, connected) = (d.name.clone(), d.connected);
            let n = name.clone();
            crate::job!(
                cx,
                move |r| m(Msg::Done(n, Box::new(r))),
                |api, st, fx, out| {
                    if connected {
                        api.bt_disconnect(address).await?;
                        fx.applied(format!("{name} disconnected"));
                    } else {
                        api.bt_connect(address).await?;
                        fx.applied(format!("{name} connected"));
                    }
                }
            )
        }
        Msg::Forget(address) => {
            st.menu = None;
            let Some(d) = device(st, &address) else {
                return Task::none();
            };
            st.busy = address.clone();
            let name = d.name.clone();
            let n = name.clone();
            crate::job!(
                cx,
                move |r| m(Msg::Done(n, Box::new(r))),
                |api, st, fx, out| {
                    api.bt_forget(address).await?;
                    fx.applied(format!("{name} forgotten"));
                }
            )
        }
        Msg::Done(name, mut r) => {
            cx.landed(&mut r);
            if let Some(e) = r.failed.take() {
                cx.fail(format!("{name}: {e}"));
            }
            st.busy.clear();
            refresh(cx)
        }
        Msg::Menu(a) => {
            st.menu = a;
            Task::none()
        }
    }
}

/// `r && r.warning`: paired, but did not connect — and why.
fn warning(v: &Value) -> Option<String> {
    match v.get("warning")? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Null | Value::Bool(false) | Value::String(_) => None,
        Value::Number(n) if n.as_f64() == Some(0.0) => None,
        other => Some(other.to_string()),
    }
}

// ---------------------------------------------------------------------------
// The view
// ---------------------------------------------------------------------------

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let mut blocks: Vec<Element<'a, Message>> = Vec::new();
    let mut first = cx.shell_up;
    match &st.status {
        None => blocks.push(
            group("This computer")
                .first(first)
                .row(row_of("Bluetooth").sub("Checking Bluetooth…"))
                .view(cx),
        ),
        Some(s) => match &s.adapter {
            None => {
                let (title, desc) = if st.error.is_empty() {
                    (
                        "No Bluetooth found",
                        "If this computer has Bluetooth, it may be switched off with a key or in the firmware settings.",
                    )
                } else {
                    ("Bluetooth isn't answering", st.error.as_str())
                };
                let empty = empty_state("bluetooth", title)
                    .description(desc.to_string())
                    .compact();
                blocks.push(
                    group("This computer")
                        .first(first)
                        .block(container(empty).width(Length::Fill))
                        .view(cx),
                );
            }
            Some(a) => {
                let powered = a.powered;
                if !cx.shell_up && powered {
                    blocks.push(
                        alert(
                            Tone::Warning,
                            None,
                            Some("The shell isn't running, so only devices that need no code (most headphones) can pair right now."),
                        )
                        .into(),
                    );
                    first = false;
                }
                let mut this = group("This computer").first(first).row(toggle_row(
                    "Bluetooth",
                    a.sub(),
                    powered,
                    false,
                    |_| m(Msg::Power),
                ));
                if powered {
                    this = this.row(toggle_row(
                        "Visible to other devices",
                        "A phone or another computer can find this one and pair from its side. Turns off by itself after 3 minutes.",
                        a.discoverable,
                        false,
                        |_| m(Msg::Discoverable),
                    ));
                }
                blocks.push(this.view(cx));
                if powered {
                    blocks.push(my_devices(st, s, cx));
                    blocks.push(nearby(st, s, cx));
                }
            }
        },
    }
    page(
        cx,
        "Bluetooth",
        "Pair headphones, keyboards and phones, and connect the ones you've paired.",
        None,
        blocks,
    )
}

/// The ⋯ button of a paired device (its menu opens under it).
fn more_id(address: &str) -> ewe::iced::widget::Id {
    ewe::iced::widget::Id::from(format!("bt-more-{address}"))
}

/// My devices: connected ones with their battery, Connect / Disconnect,
/// and Forget in the ⋯ menu.
fn my_devices<'a>(st: &'a State, s: &'a BtStatus, cx: &'a Cx) -> Element<'a, Message> {
    let mut g = group("My devices").desc("Paired devices reconnect by themselves.");
    let mut any = false;
    for d in s.paired() {
        any = true;
        let busy = st.busy == d.address;
        let mut r = lead_row(glyph(d.glyph()), d.name.clone())
            .sub(d.paired_desc(busy).unwrap_or_default())
            .active(d.connected);
        if d.connected {
            r = r.trail(badge("Connected").tone(Tone::Success));
        }
        r = r.trail(
            button(if d.connected { "Disconnect" } else { "Connect" })
                .size(ControlSize::Sm)
                .on_press_maybe((!busy).then(|| m(Msg::Connect(d.address.clone())))),
        );
        let open = st.menu.as_deref() == Some(d.address.as_str());
        let more = icon_button("ellipsis", format!("More for {}", d.name))
            .size(ControlSize::Sm)
            .on_press_maybe(
                (!busy).then(|| m(Msg::Menu(if open { None } else { Some(d.address.clone()) }))),
            );
        r = r.trail(container(more).id(more_id(&d.address)));
        let menu_open = open.then(|| {
            let mn = menu().item(
                menu_item(format!("Forget {}", d.name))
                    .icon("trash-2")
                    .danger()
                    .on_press(m(Msg::Forget(d.address.clone()))),
            );
            (MenuAt::Widget(more_id(&d.address)), mn)
        });
        let row: Element<'a, Message> = menu_at(r.view(), menu_open)
            .placement(Placement::BelowEnd)
            .on_close(m(Msg::Menu(None)))
            .into();
        g = g.block(row);
    }
    if !any {
        g = g.row(row_of("").sub("No paired devices yet. Search for one below."));
    }
    g.view(cx)
}

/// Nearby devices: Search, and Pair on each.
fn nearby<'a>(st: &'a State, s: &'a BtStatus, cx: &'a Cx) -> Element<'a, Message> {
    let search: Element<'a, Message> = if st.scanning == Scan::No {
        button("Search")
            .size(ControlSize::Sm)
            .on_press(m(Msg::Search))
            .into()
    } else {
        busy_button("Searching…", ControlSize::Sm)
    };
    let mut g = group("Nearby devices")
        .desc("When a device shows a code, the desktop asks you to confirm it.")
        .action(search);
    let mut any = false;
    for d in s.nearby() {
        any = true;
        let busy = st.busy == d.address;
        let sub = if busy {
            "Pairing… Answer the prompt on the desktop if one appears.".to_string()
        } else {
            signal(d.rssi).to_string()
        };
        let pair = button(if busy { "Pairing…" } else { "Pair" })
            .size(ControlSize::Sm)
            .on_press_maybe(st.busy.is_empty().then(|| m(Msg::Pair(d.address.clone()))));
        g = g.block(
            lead_row(glyph(d.glyph()), d.name.clone())
                .sub(sub)
                .trail(pair)
                .view(),
        );
    }
    if !any {
        g = g.row(row_of("").sub(if st.scanning == Scan::No {
            "Nothing found yet. Put the device in pairing mode, then search."
        } else {
            "Searching… Put the device in pairing mode (hold its button until it blinks)."
        }));
    }
    g.view(cx)
}

pub fn layers<'a>(_st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    Layers::default()
}

/// Every 3 s while the page is shown (`setInterval(refresh, 3000)`), and the
/// end of the search window.
pub fn subscription(st: &State, _cx: &Cx) -> Subscription<Message> {
    let mut subs = vec![ewe::iced::time::every(Duration::from_secs(3)).map(|_| m(Msg::Refresh))]; // ewe-lint: allow — Bluetooth.svelte's poll
    match st.scanning {
        Scan::No => {}
        Scan::Ours => subs.push(
            ewe::iced::time::every(Duration::from_millis(u64::from(SCAN_SECS) * 1000 + 500)) // ewe-lint: allow — the search window
                .map(|_| m(Msg::SearchEnd)),
        ),
        Scan::Theirs => subs.push(
            ewe::iced::time::every(Duration::from_secs(4)) // ewe-lint: allow — someone else's discovery, 4 s at a time
                .map(|_| m(Msg::SearchEnd)),
        ),
    }
    Subscription::batch(subs)
}

/// What mock-shots.sh clicked or held.
pub fn scene(st: &mut State, cx: &mut Cx, scene: &str) -> Task<Message> {
    match scene {
        // bt_status hangs (demo_scene): "Checking Bluetooth…"
        "bluetooth-loading" => Task::none(),
        "bluetooth-searching" => update(st, cx, Msg::Search),
        // bt_pair hangs: the row as it waits for the shell's prompt
        "bluetooth-pairing" => update(st, cx, Msg::Pair("EE:FF".into())),
        "bluetooth-menu" => {
            st.menu = Some("AA:BB".into());
            Task::none()
        }
        _ => Task::none(),
    }
}

/// dev-mock.html's answers this page owns, with a scene's changes
/// (`Demo::extra["bt:<cmd>"]`: the answer, or `{"$error": "…"}`).
pub fn demo(d: &crate::demo::Demo, cmd: &str, _args: &Value) -> Option<Result<Value, String>> {
    if let Some(v) = d.extra.get(&format!("bt:{cmd}")) {
        return Some(match v.get("$error").and_then(Value::as_str) {
            Some(e) => Err(e.to_string()),
            None => Ok(v.clone()),
        });
    }
    match cmd {
        "bt_status" => Some(Ok(mock_status())),
        _ => None,
    }
}

/// dev-mock.html's `bt_status`.
fn mock_status() -> Value {
    json!({
        "adapter": { "powered": true, "discoverable": false, "discovering": false, "alias": "ewe" },
        "devices": [
            { "address": "AA:BB", "name": "WH-1000XM5", "icon": "audio-headset", "paired": true, "connected": true, "trusted": true, "battery": 80 },
            { "address": "CC:DD", "name": "MX Keys", "icon": "input-keyboard", "paired": true, "connected": false, "trusted": true },
            { "address": "EE:FF", "name": "Pixel 9", "icon": "phone", "paired": false, "connected": false, "rssi": -61 }
        ]
    })
}

/// What a `--shot` scene changes in the demo's answers for this page.
pub fn demo_scene(d: &mut crate::demo::Demo, scene: &str) {
    // `?shell=down`: the shell answers nothing
    match scene {
        "bluetooth-shell-down" => d.shell_down = true,
        "bluetooth-loading" => d.hang("bt_status"),
        "bluetooth-pairing" => d.hang("bt_pair"),
        _ => {}
    }
    let mut status = mock_status();
    let v = match scene {
        "bluetooth-noadapter" => json!({ "adapter": null, "devices": [] }),
        "bluetooth-error" => json!({ "$error": "ewe-bt: org.bluez is not running" }),
        "bluetooth-off" => {
            status["adapter"]["powered"] = json!(false);
            status
        }
        "bluetooth-empty" => {
            status["devices"] = json!([]);
            status
        }
        _ => return,
    };
    d.extra.insert("bt:bt_status".into(), v);
}
