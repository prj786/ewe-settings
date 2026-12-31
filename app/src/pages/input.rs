//! Keyboard and mouse (Input.svelte, with TypingLanguages.svelte in
//! [`ime`]): keyboard layouts and the layout switch, typing, the mouse
//! (for all pointing devices or one), the cursor, the touchpad.
//!
//! Input is applied live first (`hyprctl eval` of hypr.js' `inputLua` /
//! `deviceLua`, "Applied" or the error in the banner), then persisted
//! whole as ewe.conf `desktop.input` with the per-device overrides beside
//! it (ewe-conf derives input.lua and input-devices.json from it). The
//! overrides are read FIRST on opening: every write sends them along, and
//! sending them unread wiped every override (2026-09-20). Opening the page
//! writes nothing. The cursor goes through overrides.js' `setCursor` (the
//! prefs, then colorscheme.sh).

use std::sync::atomic::{AtomicU64, Ordering};

use ewe::iced::Pixels;
use ewe::iced::widget::{column, container, row, space, text};
use ewe::prelude::*;
use ewe::theme::Container;
use ewe::widget::{Sheet, button, icon_button};
use serde_json::{Value, json};
use settings_core::hypr::input::{
    GRP_OPTIONS, KbLayout, Presets, device_lua, input_defaults, input_lua, input_query,
    is_touchpad_name, kb_active_list, kb_opt_token, kb_opts_with, layouts_patch,
    parse_input_blocks,
};
use settings_core::js::{self, Val};
use settings_core::overrides;

use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{Cx, Ran};
use crate::parts::{
    Choice, Pick, Range, SliderHold, choices, group, lead_row, page, pick_field_id, pick_list,
    row_of, select, select_row, slider_row, toggle_row,
};

pub mod ime;

/// The per-device overrides ewe-conf keeps beside input.lua.
const DEVICES: &str = "quickshell/input-devices.json";

/// The sizes every cursor theme draws (ewe-conf refuses others); a size set
/// from the command line (60, 96) is listed too, so it still shows.
const CURSOR_SIZES: [(f64, &str); 4] = [
    (24.0, "Default"),
    (36.0, "Large"),
    (48.0, "Larger"),
    (72.0, "Largest"),
];

/// Which opening a read belongs to (a page shown again drops an older one's
/// answers).
static OPENED: AtomicU64 = AtomicU64::new(0);

pub struct State {
    /// Which opening this is (answers of an older one are dropped).
    pub seq: u64,
    /// The input settings as Hyprland answered (hypr.js' types).
    pub inp: Val,
    /// Hyprland answered (until then: "Reading the input settings…").
    pub loaded: bool,
    pub mice: Vec<String>,
    pub has_touchpad: bool,
    pub per_window_kb: bool,
    /// The per-window switch's change is out.
    pub per_window_busy: bool,
    /// Device name → its overrides (`input-devices.json`).
    pub dev: Val,
    /// "" = all pointing devices (the global `input {}`), else one device.
    pub target: String,
    pub show_add: bool,
    pub query: String,
    /// The system's XKB registry, or the curated presets.
    pub presets: Presets,
    pub rate: SliderHold,
    pub delay: SliderHold,
    pub sens: SliderHold,
    pub scroll: SliderHold,
    pub tp_scroll: SliderHold,
    pub ime: ime::Ime,
}

impl Default for State {
    fn default() -> Self {
        State {
            seq: 0,
            inp: input_defaults(),
            loaded: false,
            mice: Vec::new(),
            has_touchpad: false,
            per_window_kb: false,
            per_window_busy: false,
            dev: Val::obj(),
            target: String::new(),
            show_add: false,
            query: String::new(),
            presets: Presets::default(),
            rate: SliderHold::default(),
            delay: SliderHold::default(),
            sens: SliderHold::default(),
            scroll: SliderHold::default(),
            tp_scroll: SliderHold::default(),
            ime: ime::Ime::default(),
        }
    }
}

/// The first reads: the overrides, then Hyprland's input settings.
#[derive(Debug, Clone, Default)]
pub struct First {
    pub dev: Option<Val>,
    /// `input-devices.json` could not be read: the page never goes live
    /// (every write sends the overrides along — sending `{}` would wipe them).
    pub dev_failed: Option<String>,
    pub inp: Option<Val>,
}

/// The rest of the mount's reads.
#[derive(Debug, Clone, Default)]
pub struct Rest {
    pub mice: Option<Vec<String>>,
    pub per_window_kb: Option<bool>,
    pub registry: Option<Value>,
}

/// A slider of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slider {
    Rate,
    Delay,
    Sens,
    Scroll,
    TpScroll,
}

#[derive(Debug, Clone)]
pub enum Msg {
    First(u64, Box<Ran<First>>),
    Rest(u64, Box<Ran<Rest>>),
    /// The live statement ran: then the whole input goes to ewe-conf
    /// (`true`: the layouts changed, the per-window daemon restarts).
    /// Tagged with the opening it belongs to: a late answer never writes
    /// a page shown again (its fresh state holds the defaults).
    Evaluated(u64, Box<Ran<bool>>),
    /// The persisted write (and the daemon's state, when it was asked).
    Written(u64, Box<Ran<bool>>),
    /// The per-window daemon switched on or off: its state.
    PerWindowDone(Box<Ran<bool>>),
    Cursor(Box<Ran>),
    // Keyboard layouts
    OpenAdd,
    CloseAdd,
    Query(String),
    AddLayout(String),
    Variant(usize, String),
    Move(usize, usize),
    Remove(usize),
    // Typing
    Grp(String),
    PerWindow(bool),
    Numlock,
    Moved(Slider, f64),
    Released(Slider),
    // Mouse
    Target(String),
    Accel(String),
    Natural,
    LeftHanded,
    // Cursor
    CursorTheme(String),
    CursorSize(String),
    CursorColor(String),
    CursorClick(bool),
    // Touchpad: a switch by its key
    Tp(&'static str),
    Ime(ime::Msg),
}

pub fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Input(msg))
}

pub fn open(st: &mut State, cx: &mut Cx) -> Task<Message> {
    st.seq = OPENED.fetch_add(1, Ordering::Relaxed) + 1;
    let seq = st.seq;
    let current = st.inp.clone();
    crate::job!(
        cx,
        move |r| m(Msg::First(seq, Box::new(r))),
        |api, s, fx, out| {
            let mut first = First::default();
            // the overrides FIRST: every write sends them along
            match api.read_config(DEVICES.into()).await {
                Ok(text) => {
                    let text = if text.is_empty() {
                        "{}".to_string()
                    } else {
                        text
                    };
                    if let Ok(j) = Val::parse(&text)
                        && matches!(j, Val::Obj(_) | Val::Arr(_))
                    {
                        first.dev = Some(j);
                    }
                }
                Err(e) => first.dev_failed = Some(e),
            }
            out.data = Some(first);
            // nothing is written here: opening the page used to persist the live
            // values, which rewrote ewe.conf and input.lua just from looking
            let text = api
                .hyprctl_query(vec!["--batch".into(), input_query()])
                .await?;
            if let Some(d) = out.data.as_mut() {
                d.inp = Some(parse_input_blocks(&text, &current));
            }
        }
    )
}

/// The reads after Hyprland answered: the mice, the per-window daemon, the
/// XKB registry (and Typing in other languages asks ewe-ime).
fn rest(cx: &Cx, seq: u64) -> Task<Message> {
    let reads = crate::job!(
        cx,
        move |r| m(Msg::Rest(seq, Box::new(r))),
        |api, s, fx, out| {
            let mut rest = Rest::default();
            if let Ok(d) = api.devices().await {
                rest.mice = Some(
                    d["mice"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .map(|x| js::string_of(x.get("name").map(Val::from_value).as_ref()))
                                .collect()
                        })
                        .unwrap_or_default(),
                );
            }
            rest.per_window_kb = api.per_window_kb("status".into()).await.ok();
            if let Ok(r) = api.xkb_registry().await {
                rest.registry = Some(r);
            }
            out.data = Some(rest);
        }
    );
    Task::batch([reads, ime::refresh(cx)])
}

/// `applyInput(patch)`: the page holds the change at once; the live
/// statement runs, then the whole input is persisted.
fn apply_input(st: &mut State, cx: &Cx, patch: Val, layouts: bool) -> Task<Message> {
    if !st.loaded {
        return Task::none();
    }
    st.inp = Val::spread(&[&st.inp, &patch]);
    let stmt = input_lua(&st.inp);
    evaluate(st, cx, stmt, layouts)
}

/// `applyDevice(name, patch)`: one device's overrides.
fn apply_device(st: &mut State, cx: &Cx, name: String, patch: Val) -> Task<Message> {
    if !st.loaded {
        return Task::none();
    }
    let old = match st.dev.get(&name) {
        Some(o) if o.truthy() => o.clone(),
        _ => Val::obj(),
    };
    let o = Val::spread(&[&old, &patch]);
    let mut dev = Val::spread(&[&st.dev]);
    dev.set(name.clone(), o.clone());
    st.dev = dev;
    evaluate(st, cx, device_lua(&name, &o), false)
}

fn evaluate(st: &State, cx: &Cx, stmt: String, layouts: bool) -> Task<Message> {
    let seq = st.seq;
    crate::job!(
        cx,
        move |r| m(Msg::Evaluated(seq, Box::new(r))),
        |api, s, fx, out| {
            match api.run_evals(vec![stmt]).await {
                Ok(()) => fx.applied("Applied"),
                Err(e) => fx.error(e),
            }
            out.data = Some(layouts);
        }
    )
}

/// `writeInputFile()`: `desktop.input` = the input with the overrides, as
/// the page holds them now; after a layout change the per-window daemon
/// restarts (it snapshots the layout list at start).
fn write_input(st: &State, cx: &Cx, layouts: bool) -> Task<Message> {
    // never the defaults of a page that has not read Hyprland and the
    // overrides yet
    if !st.loaded {
        return Task::none();
    }
    let mut value = Val::spread(&[&st.inp]);
    value.set("devices", st.dev.clone());
    let value = value.to_value();
    let seq = st.seq;
    crate::job!(
        cx,
        move |r| m(Msg::Written(seq, Box::new(r))),
        |api, s, fx, out| {
            if let Err(e) = api.set_conf("desktop.input".into(), value).await {
                fx.error(e);
            }
            if layouts {
                out.data = api.per_window_kb("restart".into()).await.ok();
            }
        }
    )
}

/// `applyLayouts(list)`.
fn apply_layouts(st: &mut State, cx: &Cx, list: &[KbLayout]) -> Task<Message> {
    match layouts_patch(list) {
        Some(patch) => apply_input(st, cx, patch, true),
        None => Task::none(),
    }
}

/// `setMouse(patch)`: all pointing devices, or the one being configured.
fn set_mouse(st: &mut State, cx: &Cx, key: &str, v: Val) -> Task<Message> {
    let patch = Val::from_pairs([(key, v)]);
    if st.target.is_empty() {
        apply_input(st, cx, patch, false)
    } else {
        let name = st.target.clone();
        apply_device(st, cx, name, patch)
    }
}

/// A device's own value of `key`, else the global one (`dev[t]?.k ?? inp.k`).
fn mouse_val(st: &State, key: &str) -> Option<Val> {
    if st.target.is_empty() {
        return st.inp.get(key).cloned();
    }
    let own = st.dev.get(&st.target).and_then(|d| d.get(key));
    match own {
        None | Some(Val::Null) => st.inp.get(key).cloned(),
        Some(v) => Some(v.clone()),
    }
}

fn number(st: &State, key: &str) -> f64 {
    js::number_of(st.inp.get(key))
}

fn on(st: &State, key: &str) -> bool {
    js::truthy_of(st.inp.get(key))
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::First(seq, mut r) => {
            if seq != st.seq {
                return Task::none();
            }
            cx.landed(&mut r);
            let first = r.data.take().unwrap_or_default();
            if let Some(d) = first.dev {
                st.dev = d;
            }
            if let Some(e) = first.dev_failed {
                // without the overrides the page cannot write: it stays
                // "Reading…" and says why (0.27.1 went live with `{}`)
                cx.fail(e);
                return Task::none();
            }
            match first.inp {
                Some(inp) => {
                    st.inp = inp;
                    st.loaded = true;
                }
                None => {
                    if let Some(e) = r.failed {
                        cx.fail(e);
                    }
                }
            }
            // the rest of the mount's reads run either way
            rest(cx, seq)
        }
        Msg::Rest(seq, mut r) => {
            if seq != st.seq {
                return Task::none();
            }
            cx.landed(&mut r);
            let rest = r.data.take().unwrap_or_default();
            if let Some(mice) = rest.mice {
                st.has_touchpad = mice.iter().any(|n| is_touchpad_name(n));
                st.mice = mice;
            }
            if let Some(p) = rest.per_window_kb {
                st.per_window_kb = p;
            }
            if let Some(reg) = rest.registry {
                st.presets = Presets::from_registry(&reg);
            }
            Task::none()
        }
        Msg::Evaluated(seq, mut r) => {
            cx.landed(&mut r);
            if seq != st.seq {
                return Task::none();
            }
            let layouts = r.data.unwrap_or(false);
            write_input(st, cx, layouts)
        }
        Msg::Written(seq, mut r) => {
            cx.landed(&mut r);
            if seq == st.seq
                && let Some(v) = r.data
            {
                st.per_window_kb = v;
            }
            Task::none()
        }
        Msg::PerWindowDone(mut r) => {
            st.per_window_busy = false;
            cx.landed(&mut r);
            if let Some(v) = r.data {
                st.per_window_kb = v;
            }
            Task::none()
        }
        Msg::Cursor(mut r) => {
            cx.landed(&mut r);
            if let Some(e) = r.failed {
                // setCursor's throw was never caught by the page
                eprintln!("ewe-settings: cursor: {e}");
            }
            Task::none()
        }
        Msg::OpenAdd => {
            st.query.clear();
            st.show_add = true;
            ewe::focus::to(pick_field_id())
        }
        Msg::CloseAdd => {
            st.show_add = false;
            Task::none()
        }
        Msg::Query(q) => {
            st.query = q;
            Task::none()
        }
        Msg::AddLayout(code) => {
            st.show_add = false;
            st.query.clear();
            let mut list = kb_active_list(&st.inp);
            list.push(KbLayout {
                code,
                variant: String::new(),
            });
            apply_layouts(st, cx, &list)
        }
        Msg::Variant(i, v) => {
            let mut list = kb_active_list(&st.inp);
            if i >= list.len() {
                return Task::none();
            }
            list[i].variant = v;
            apply_layouts(st, cx, &list)
        }
        Msg::Move(from, to) => {
            let mut list = kb_active_list(&st.inp);
            if from >= list.len() || to >= list.len() {
                return Task::none();
            }
            let it = list.remove(from);
            list.insert(to, it);
            apply_layouts(st, cx, &list)
        }
        Msg::Remove(i) => {
            let list = kb_active_list(&st.inp);
            if list.len() <= 1 || i >= list.len() {
                return Task::none();
            }
            let rest: Vec<KbLayout> = list
                .into_iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, l)| l)
                .collect();
            apply_layouts(st, cx, &rest)
        }
        Msg::Grp(token) => {
            let opts = kb_opts_with(&st.inp, "grp:", &token);
            apply_input(
                st,
                cx,
                Val::from_pairs([("kb_options", Val::from(opts))]),
                false,
            )
        }
        Msg::PerWindow(_) if st.per_window_busy => Task::none(),
        Msg::PerWindow(on) => {
            st.per_window_busy = true;
            let action = if on { "on" } else { "off" };
            crate::job!(
                cx,
                |r| m(Msg::PerWindowDone(Box::new(r))),
                |api, s, fx, out| {
                    match api.per_window_kb(action.into()).await {
                        Ok(v) => out.data = Some(v),
                        Err(e) => fx.error(e),
                    }
                }
            )
        }
        Msg::Numlock => {
            let next = !on(st, "numlock_by_default");
            apply_input(
                st,
                cx,
                Val::from_pairs([("numlock_by_default", Val::Bool(next))]),
                false,
            )
        }
        Msg::Moved(which, v) => {
            hold(st, which).moved(v);
            Task::none()
        }
        Msg::Released(which) => {
            let h = hold(st, which);
            let Some(v) = h.released() else {
                return Task::none();
            };
            // the page holds the new value at once: nothing to wait for
            h.clear();
            match which {
                Slider::Rate => apply_input(
                    st,
                    cx,
                    Val::from_pairs([("repeat_rate", Val::Num(js::round(v)))]),
                    false,
                ),
                Slider::Delay => apply_input(
                    st,
                    cx,
                    Val::from_pairs([("repeat_delay", Val::Num(js::round(v)))]),
                    false,
                ),
                Slider::Sens => set_mouse(
                    st,
                    cx,
                    "sensitivity",
                    Val::Num(js::round(v * 100.0) / 100.0),
                ),
                Slider::Scroll => apply_input(
                    st,
                    cx,
                    Val::from_pairs([("scroll_factor", Val::Num(js::round(v * 10.0) / 10.0))]),
                    false,
                ),
                Slider::TpScroll => apply_input(
                    st,
                    cx,
                    Val::from_pairs([("tp_scroll_factor", Val::Num(js::round(v * 10.0) / 10.0))]),
                    false,
                ),
            }
        }
        Msg::Target(t) => {
            st.target = t;
            Task::none()
        }
        Msg::Accel(v) => set_mouse(st, cx, "accel_profile", Val::from(v)),
        Msg::Natural => {
            let now = js::truthy_of(mouse_val(st, "natural_scroll").as_ref());
            set_mouse(st, cx, "natural_scroll", Val::Bool(!now))
        }
        Msg::LeftHanded => {
            let now = js::truthy_of(mouse_val(st, "left_handed").as_ref());
            set_mouse(st, cx, "left_handed", Val::Bool(!now))
        }
        Msg::CursorTheme(v) => cursor(cx, json!({ "cursorTheme": v })),
        Msg::CursorSize(v) => {
            let n = Val::from(v).to_number();
            cursor(cx, json!({ "cursorSize": js::num_json(n) }))
        }
        Msg::CursorColor(v) => cursor(cx, json!({ "cursorColor": v })),
        Msg::CursorClick(on) => {
            crate::job!(cx, |r| m(Msg::Cursor(Box::new(r))), |api, s, fx, out| {
                overrides::set_cursor_click(api, s, fx, on).await?;
            })
        }
        Msg::Tp(key) => {
            let next = !on(st, key);
            apply_input(st, cx, Val::from_pairs([(key, Val::Bool(next))]), false)
        }
        Msg::Ime(msg) => ime::update(&mut st.ime, cx, msg),
    }
}

fn hold(st: &mut State, which: Slider) -> &mut SliderHold {
    match which {
        Slider::Rate => &mut st.rate,
        Slider::Delay => &mut st.delay,
        Slider::Sens => &mut st.sens,
        Slider::Scroll => &mut st.scroll,
        Slider::TpScroll => &mut st.tp_scroll,
    }
}

/// overrides.js' `setCursor(patch)`.
fn cursor(cx: &Cx, patch: Value) -> Task<Message> {
    crate::job!(cx, |r| m(Msg::Cursor(Box::new(r))), |api, s, fx, out| {
        overrides::set_cursor(api, s, fx, patch).await?;
    })
}

/// `curSize` and the sizes offered: the four Mocu draws, and the size in
/// use when it is another one (`"60 pixels"`), in order.
fn cursor_sizes(prefs: &Value) -> (String, Vec<Choice>) {
    let cur = js::or_nullish(
        prefs.get("cursorSize").map(Val::from_value).as_ref(),
        Val::Num(24.0),
    )
    .to_number();
    let mut list: Vec<(f64, String)> = CURSOR_SIZES
        .iter()
        .map(|(v, l)| (*v, l.to_string()))
        .collect();
    if !CURSOR_SIZES.iter().any(|(v, _)| *v == cur) {
        list.push((cur, format!("{} pixels", js::num(cur))));
        list.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    }
    let choices = list
        .into_iter()
        .map(|(v, l)| Choice {
            value: js::num(v),
            label: l,
        })
        .collect();
    (js::num(cur), choices)
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let title = "Keyboard and mouse";
    let desc = "Keyboard layouts and typing in other languages, the mouse and the touchpad.";
    if !st.loaded {
        let g = group("Keyboard layouts")
            .first(true)
            .row(row_of("").sub("Reading the input settings…"));
        return page(cx, title, desc, None, vec![g.view(cx)]);
    }
    let mut blocks = vec![layouts(st, cx), typing(st, cx)];
    if let Some(g) = ime::view(&st.ime, cx) {
        blocks.push(g);
    }
    blocks.push(mouse(st, cx));
    blocks.push(cursor_group(cx));
    if st.has_touchpad {
        blocks.push(touchpad(st, cx));
    }
    page(cx, title, desc, None, blocks)
}

/// Keyboard layouts: one row per layout (its code, its name, its variant,
/// up, down, remove).
fn layouts<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let add = button("Add layout…")
        .icon("plus")
        .size(ControlSize::Sm)
        .on_press(m(Msg::OpenAdd));
    let mut g = group("Keyboard layouts")
        .first(true)
        .desc("The first one is used when you sign in.")
        .action(add);
    let list = kb_active_list(&st.inp);
    let n = list.len();
    let s = ewe::theme::tokens().size;
    for (i, l) in list.iter().enumerate() {
        let name = st.presets.name_of(&l.code);
        let mut opts: Vec<Choice> = st
            .presets
            .variant_options(&l.code)
            .into_iter()
            .map(|(value, label)| Choice { value, label })
            .collect();
        let shown = st.presets.variant_label(&l.code, &l.variant);
        // a variant the list lacks shows as the value (bits-ui's trigger
        // printed it plainly), not as a muted placeholder
        if !opts.iter().any(|o| o.value == l.variant) {
            opts.push(Choice {
                value: l.variant.clone(),
                label: shown.clone(),
            });
        }
        let variant = Element::from(
            select(opts, &l.variant, move |v| m(Msg::Variant(i, v)))
                .none(shown)
                .size(ControlSize::Sm),
        );
        let btn =
            |glyph: &'static str, label: String, ok: bool, msg: Msg| -> Element<'a, Message> {
                icon_button(glyph, label)
                    .size(ControlSize::Sm)
                    .on_press_maybe(ok.then_some(m(msg)))
                    .into()
            };
        let buttons = row![
            btn(
                "arrow-up",
                format!("Move {name} up"),
                i > 0,
                Msg::Move(i, i.wrapping_sub(1))
            ),
            btn(
                "arrow-down",
                format!("Move {name} down"),
                i + 1 < n,
                Msg::Move(i, i + 1)
            ),
            btn("x", format!("Remove {name}"), n > 1, Msg::Remove(i)),
        ]
        .spacing(s.space_xxs);
        let el = lead_row(code_badge(l.code.to_uppercase(), true), name.clone())
            .trail(variant)
            .trail(buttons)
            .view();
        g = if i == 0 {
            g.setting("Keyboard layouts", el)
        } else {
            g.block(el)
        };
    }
    g.view(cx)
}

/// `.ewe-badge.layout-code`: the neutral badge, at least `control-lg -
/// space-xs` wide, its words in Geist Mono (`mono`) or the text face (an
/// input method's mark: 拼 あ 한).
pub fn code_badge<'a>(words: impl Into<String>, mono: bool) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let h = s.line_xs + 2.0 * t.shape.border_1;
    let w = ewe::iced::font::Weight::Medium;
    let font = if mono {
        ewe::font::mono(w)
    } else {
        ewe::font::sans(w)
    };
    let label = text(words.into())
        .size(s.font_xs)
        .line_height(Pixels(s.line_xs))
        .font(font)
        .wrapping(text::Wrapping::None);
    let min_inner = s.control_lg - s.space_xs - 2.0 * s.space_xs;
    container(column![space().width(min_inner), label].align_x(Alignment::Center))
        .padding(Padding::from([0.0, s.space_xs]))
        .height(h)
        .center_y(h)
        .class(Container::Badge {
            tone: Tone::Neutral,
            solid: false,
        })
        .into()
}

fn typing<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let grp: Vec<Choice> = GRP_OPTIONS
        .iter()
        .map(|(l, v)| Choice {
            value: v.to_string(),
            label: l.to_string(),
        })
        .collect();
    group("Typing")
        .row(
            select_row(
                "Switch layouts with",
                grp,
                &kb_opt_token(&st.inp, "grp:"),
                false,
                |v| m(Msg::Grp(v)),
            )
            .sub("Super+Space always works too"),
        )
        .row(toggle_row(
            "Remember the layout for each window",
            "Every window keeps its own keyboard layout",
            st.per_window_kb,
            false,
            |v| m(Msg::PerWindow(v)),
        ))
        .row(toggle_row(
            "Num Lock on at start",
            "",
            on(st, "numlock_by_default"),
            false,
            |_| m(Msg::Numlock),
        ))
        .row(slider(
            st,
            "Key repeat rate",
            "Characters per second while a key is held",
            number(st, "repeat_rate"),
            Range {
                from: 5.0,
                to: 80.0,
                step: 1.0,
                unit: "/s",
            },
            Slider::Rate,
        ))
        .row(slider(
            st,
            "Repeat delay",
            "How long to hold a key before it repeats",
            number(st, "repeat_delay"),
            Range {
                from: 150.0,
                to: 1000.0,
                step: 10.0,
                unit: " ms",
            },
            Slider::Delay,
        ))
        .view(cx)
}

fn slider<'a>(
    st: &'a State,
    label: &'a str,
    sub: &str,
    value: f64,
    r: Range,
    which: Slider,
) -> crate::parts::Row<'a> {
    let h = match which {
        Slider::Rate => &st.rate,
        Slider::Delay => &st.delay,
        Slider::Sens => &st.sens,
        Slider::Scroll => &st.scroll,
        Slider::TpScroll => &st.tp_scroll,
    };
    slider_row(
        label,
        h,
        value,
        r,
        false,
        move |v| m(Msg::Moved(which, v)),
        m(Msg::Released(which)),
    )
    .sub(sub)
}

fn mouse<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let pointers: Vec<&String> = st.mice.iter().filter(|n| !is_touchpad_name(n)).collect();
    let mut g = group("Mouse");
    if pointers.len() > 1 {
        let mut opts = vec![Choice {
            value: String::new(),
            label: "All pointing devices".into(),
        }];
        opts.extend(pointers.iter().map(|n| Choice {
            value: (*n).clone(),
            label: (*n).clone(),
        }));
        g = g.row(
            select_row("Configure", opts, &st.target, false, |v| m(Msg::Target(v)))
                .sub("Settings for one device override the ones for all"),
        );
    }
    let sens = js::number_of(mouse_val(st, "sensitivity").as_ref());
    let accel = if st.target.is_empty() {
        st.inp.get("accel_profile").cloned()
    } else {
        Some(js::or_nullish(
            st.dev.get(&st.target).and_then(|d| d.get("accel_profile")),
            Val::from(""),
        ))
    };
    // SelectRow's `String(value ?? "")`
    let accel = match accel {
        None | Some(Val::Null) => String::new(),
        Some(v) => v.to_js_string(),
    };
    g.row(slider(
        st,
        "Pointer speed",
        "",
        sens,
        Range {
            from: -1.0,
            to: 1.0,
            step: 0.05,
            unit: "",
        },
        Slider::Sens,
    ))
    .row(
        select_row(
            "Acceleration",
            choices(&[("", "Adaptive"), ("flat", "Flat")]),
            &accel,
            false,
            |v| m(Msg::Accel(v)),
        )
        .sub("Flat moves the pointer the same distance however fast you move"),
    )
    .row(toggle_row(
        "Natural scrolling",
        "The content follows your fingers, like on a phone",
        js::truthy_of(mouse_val(st, "natural_scroll").as_ref()),
        false,
        |_| m(Msg::Natural),
    ))
    .row(toggle_row(
        "Left-handed buttons",
        "",
        js::truthy_of(mouse_val(st, "left_handed").as_ref()),
        false,
        |_| m(Msg::LeftHanded),
    ))
    .row(slider(
        st,
        "Scroll speed",
        "",
        number(st, "scroll_factor"),
        Range {
            from: 0.1,
            to: 3.0,
            step: 0.1,
            unit: "",
        },
        Slider::Scroll,
    ))
    .view(cx)
}

fn cursor_group<'a>(cx: &'a Cx) -> Element<'a, Message> {
    let (size, sizes) = cursor_sizes(&cx.stores.prefs);
    let said = |key: &str, unset: &str| match cx.stores.prefs.get(key).map(Val::from_value) {
        Some(v) if v.truthy() => v.to_js_string(),
        _ => unset.into(),
    };
    let theme = said("cursorTheme", "mocu");
    let color = said("cursorColor", "auto");
    // on until it is turned off (ewe-conf's default)
    let click = cx
        .stores
        .prefs
        .get("cursorClick")
        .is_none_or(|v| Val::from_value(v).truthy());
    group("Cursor")
        .desc("Apps that were already open use the new cursor after they restart.")
        .row(
            select_row(
                "Cursor style",
                choices(&[
                    ("mocu", "Mocu"),
                    ("delta-sight", "Delta Sight"),
                    ("facet-spine", "Facet Spine"),
                ]),
                &theme,
                false,
                |v| m(Msg::CursorTheme(v)),
            )
            .sub("Delta Sight and Facet Spine are ewe's own"),
        )
        .row(
            select_row("Cursor size", sizes, &size, false, |v| {
                m(Msg::CursorSize(v))
            })
            .sub("A bigger pointer is easier to find on a large or busy screen"),
        )
        .row(
            select_row(
                "Cursor color",
                choices(&[
                    ("auto", "Automatic"),
                    ("white", "White"),
                    ("black", "Black"),
                ]),
                &color,
                false,
                |v| m(Msg::CursorColor(v)),
            )
            .sub("Automatic is white with a dark scheme and black with a light one"),
        )
        .row(toggle_row(
            "Click effect",
            "The pointer shrinks a little while you press a button. Not in games or with Reduce motion.",
            click,
            false,
            |v| m(Msg::CursorClick(v)),
        ))
        .view(cx)
}

fn touchpad<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let tp = |title: &'a str, sub: &'a str, key: &'static str| {
        toggle_row(title, sub, on(st, key), false, move |_| m(Msg::Tp(key)))
    };
    group("Touchpad")
        .row(tp("Tap to click", "", "tp_tap"))
        .row(tp(
            "Natural scrolling",
            "The content follows your fingers",
            "tp_natural_scroll",
        ))
        .row(tp("Turn off while typing", "", "tp_dwt"))
        .row(tp(
            "Two-finger right-click",
            "Two fingers click right and three click middle, instead of corner zones",
            "tp_clickfinger",
        ))
        .row(tp(
            "Middle-button emulation",
            "Click left and right together for a middle click",
            "tp_mbe",
        ))
        .row(tp("Tap and drag", "", "tp_tap_drag"))
        .row(tp(
            "Drag lock",
            "Lifting your finger mid-drag doesn't drop what you're dragging",
            "tp_drag_lock",
        ))
        .row(slider(
            st,
            "Scroll speed",
            "",
            number(st, "tp_scroll_factor"),
            Range {
                from: 0.1,
                to: 3.0,
                step: 0.1,
                unit: "",
            },
            Slider::TpScroll,
        ))
        .view(cx)
}

pub fn layers<'a>(st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    Layers {
        sheet: add_sheet(st).or_else(|| ime::sheet_of(&st.ime)),
        dialog: None,
    }
}

/// Add a keyboard layout: pick it in a sheet (the first 60 that match).
fn add_sheet<'a>(st: &'a State) -> Option<Sheet<'a, Message>> {
    if !st.show_add {
        return None;
    }
    let active = kb_active_list(&st.inp);
    let items: Vec<Pick> = st
        .presets
        .add_candidates(&active, &st.query)
        .into_iter()
        .take(60)
        .map(|(c, n)| Pick::new(n, m(Msg::AddLayout(c.clone()))).trail(c.to_uppercase()))
        .collect();
    let list = pick_list(
        &st.query,
        "Search layouts",
        "Nothing to pick from.",
        items,
        |q| m(Msg::Query(q)),
        m(Msg::Query(String::new())),
    );
    Some(
        ewe::widget::sheet("Add a keyboard layout")
            .on_close(m(Msg::CloseAdd))
            .push(list),
    )
}

pub fn subscription(_st: &State, _cx: &Cx) -> Subscription<Message> {
    Subscription::none()
}

/// mock-shots.sh's `input-layouts` answer to the `--batch` (two layouts,
/// Alt+Shift, Num Lock on, …).
const SHOT_LAYOUTS: [&str; 19] = [
    "str: us,ge",
    "str: ,ergonomic",
    "str: grp:alt_shift_toggle",
    "int: 35",
    "int: 300",
    "int: 1",
    "float: 0.200000",
    "str: [[EMPTY]]",
    "int: 0",
    "int: 0",
    "float: 1.000000",
    "int: 1",
    "int: 1",
    "int: 1",
    "int: 0",
    "float: 1.000000",
    "int: 0",
    "int: 0",
    "int: 1",
];

/// The reference scenes: scrolled to a group, a sheet open, Hyprland's
/// answer the shot faked (the demo's `--batch` answer is dev-mock's "").
pub fn scene(st: &mut State, cx: &mut Cx, scene: &str) -> Task<Message> {
    match scene {
        "input-layouts" => {
            let text = SHOT_LAYOUTS
                .iter()
                .map(|b| format!("{b}\nset: true"))
                .collect::<Vec<_>>()
                .join("\n\n");
            st.inp = parse_input_blocks(&text, &input_defaults());
            Task::none()
        }
        "input-loading" => {
            // Hyprland never answers: nothing after it ran either
            st.loaded = false;
            st.seq = 0;
            Task::none()
        }
        "input-mouse" => crate::demo::scroll_to_group("Mouse"),
        "input-end" => crate::demo::scroll_end(),
        "input-add-layout" => update(st, cx, Msg::OpenAdd),
        "input-ime-none" | "input-ime" | "input-ime-missing" | "input-ime-signout"
        | "input-ime-off" => crate::demo::scroll_to_group("Typing in other languages"),
        "input-ime-add" => update(st, cx, Msg::Ime(ime::Msg::OpenAdd)),
        _ => Task::none(),
    }
}

/// dev-mock.html's answers for this page: the per-window daemon (off), the
/// XKB registry (dev-mock has none: the curated list), ewe-ime (by the
/// scene's `?ime=` mode) and the one install command.
pub fn demo(d: &crate::demo::Demo, cmd: &str, a: &Value) -> Option<Result<Value, String>> {
    match cmd {
        "per_window_kb" => Some(Ok(json!(false))),
        "xkb_registry" => Some(Ok(json!(""))),
        "install_packages" => Some(Ok(json!({ "ok": true, "installed": a["names"] }))),
        "ime" => {
            let mode = d.extra.get("ime").and_then(Value::as_str).unwrap_or("none");
            let verb = a["args"][0].as_str().unwrap_or("");
            Some(Ok(ime_answer(mode, verb)))
        }
        _ => None,
    }
}

/// dev-mock.html's `ewe-ime` for a mode (`none` · `on` · `missing` ·
/// `signout` · `off`).
fn ime_answer(mode: &str, verb: &str) -> Value {
    let core = mode != "missing" && mode != "none";
    let table = [
        (
            "pinyin",
            "Chinese",
            "中文",
            "Pinyin",
            "fcitx5-chinese-addons",
            "拼",
            165.0,
        ),
        (
            "mozc",
            "Japanese",
            "日本語",
            "Mozc",
            "fcitx5-mozc",
            "あ",
            27.0,
        ),
        (
            "hangul",
            "Korean",
            "한국어",
            "Hangul",
            "fcitx5-hangul",
            "한",
            15.0,
        ),
        (
            "unikey",
            "Vietnamese",
            "Tiếng Việt",
            "Telex (Unikey)",
            "fcitx5-unikey",
            "VI",
            13.0,
        ),
        (
            "m17n_hi_inscript2",
            "Hindi",
            "हिन्दी",
            "InScript",
            "fcitx5-m17n",
            "हि",
            17.0,
        ),
        (
            "m17n_ta_tamil99",
            "Tamil",
            "தமிழ்",
            "Tamil99",
            "fcitx5-m17n",
            "த",
            17.0,
        ),
        (
            "m17n_th_kesmanee",
            "Thai",
            "ไทย",
            "Kedmanee",
            "fcitx5-m17n",
            "ก",
            17.0,
        ),
    ];
    let base = ["fcitx5", "fcitx5-gtk", "fcitx5-qt", "fcitx5-configtool"];
    let cat: Vec<Value> = table
        .iter()
        .map(|(id, language, native, method, pkg, glyph, _)| {
            let inst = core && matches!(*id, "pinyin" | "mozc");
            let mut packages: Vec<&str> = if core { vec![] } else { base.to_vec() };
            if !inst {
                packages.push(pkg);
            }
            json!({ "id": id, "language": language, "native": native, "method": method,
                "label": format!("{language} — {method}"), "package": pkg, "glyph": glyph,
                "installed": inst, "known": true, "core": core, "packages": packages })
        })
        .collect();
    if verb == "sizes" {
        let mb = 1_048_576.0;
        let sizes: serde_json::Map<String, Value> = table
            .iter()
            .zip(&cat)
            .map(|((id, .., fresh), c)| {
                let n = if c["packages"].as_array().is_some_and(|p| !p.is_empty()) {
                    js::round((fresh - if core { 13.0 } else { 0.0 }) * mb)
                } else {
                    0.0
                };
                (id.to_string(), js::num_json(n))
            })
            .collect();
        return json!({ "ok": true, "sizes": sizes });
    }
    let ids: &[&str] = if mode == "none" {
        &[]
    } else {
        &["pinyin", "mozc"]
    };
    let engines: Vec<Value> = cat
        .iter()
        .filter(|c| ids.contains(&c["id"].as_str().unwrap_or("")))
        .cloned()
        .collect();
    let enabled = mode != "none" && mode != "off";
    let live = enabled && core;
    let missing: Vec<&str> = if mode == "missing" {
        vec![
            "fcitx5",
            "fcitx5-gtk",
            "fcitx5-qt",
            "fcitx5-configtool",
            "fcitx5-chinese-addons",
            "fcitx5-mozc",
        ]
    } else {
        vec![]
    };
    let mut st = json!({ "ok": true, "enabled": enabled, "installed": core, "on": live, "running": live,
        "engines": engines, "missing": missing, "current": if live { "pinyin" } else { "" },
        "active": live, "glyph": if live { "拼" } else { "" }, "layout": "us", "trigger": "Ctrl+Space",
        "needs_signout": mode == "signout", "configtool": core,
        "cloud_pinyin": if core { json!(false) } else { Value::Null }, "catalog": cat });
    if verb == "remove" && engines.len() <= 1 {
        st["engines"] = json!([]);
        st["enabled"] = json!(false);
        st["on"] = json!(false);
        st["note"] = json!(
            "Typing in other languages is off. Its programs stay installed — Komble can remove them."
        );
    }
    st
}

/// A scene's `?ime=` mode.
pub fn demo_scene(d: &mut crate::demo::Demo, scene: &str) {
    let mode = match scene {
        "input-ime" | "input-ime-add" => "on",
        "input-ime-missing" => "missing",
        "input-ime-signout" => "signout",
        "input-ime-off" => "off",
        _ => return,
    };
    d.extra.insert("ime".into(), json!(mode));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_sizes_list_an_odd_one_in_order() {
        let (v, l) = cursor_sizes(&json!({}));
        assert_eq!(v, "24");
        assert_eq!(l.len(), 4);
        let (v, l) = cursor_sizes(&json!({ "cursorSize": 60 }));
        assert_eq!(v, "60");
        let labels: Vec<&str> = l.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Default", "Large", "Larger", "60 pixels", "Largest"]
        );
        let (v, _) = cursor_sizes(&json!({ "cursorSize": "36" }));
        assert_eq!(v, "36");
    }

    #[test]
    fn the_demo_answers_as_dev_mock() {
        let on = ime_answer("on", "status");
        assert_eq!(on["engines"].as_array().unwrap().len(), 2);
        assert_eq!(on["cloud_pinyin"], json!(false));
        let sizes = ime_answer("on", "sizes");
        assert_eq!(sizes["sizes"]["hangul"], json!(2_097_152));
        assert_eq!(sizes["sizes"]["unikey"], json!(0));
        assert_eq!(sizes["sizes"]["pinyin"], json!(0));
        let none = ime_answer("none", "sizes");
        assert_eq!(none["sizes"]["pinyin"], json!(173_015_040));
        assert_eq!(
            ime_answer("missing", "status")["missing"]
                .as_array()
                .unwrap()
                .len(),
            6
        );
    }
}
