//! Power (PowerPane.svelte): the lid when docked, the battery (charge,
//! health, the charge limit — a sysfs write the udev rule allows), the
//! keyboard light, the power profile and quiet power limits (ewe-power),
//! game mode (ewe-game) and low power mode. The switches that are
//! preferences go through `setPrefs` (user-theme.json via ewe-conf); where
//! games open, fullscreen and the frame rate cap are `[desktop.game]` keys
//! written with `ewe-conf set`; the rest are their own commands, each read
//! back 400 ms after it changed something.
//!
//! An older ewe leaves rows out instead of failing: Auto, Games open on,
//! Open games fullscreen and Frame rate cap show only when `ewe-game status`
//! carries their fields (`effective_level`, `displays`, `fullscreen`,
//! `fps_cap_ready`), Quiet power limits only when there is an `ewe-power`
//! and this is a laptop.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use ewe::prelude::*;
use ewe::widget::empty_state;
use serde_json::{Value, json};
use settings_core::js::{self, Val};
use settings_core::overrides;

use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{Cx, Ran};
use crate::parts::{
    Choice, Group, Row, choices, group, kv, kv_hint, page, row_of, select_row, toggle_row, words,
};

/// How long after a change the page reads the power state again.
const AGAIN: Duration = Duration::from_millis(400); // ewe-lint: allow — PowerPane.svelte's setTimeout(refresh, 400)

static OPENED: AtomicU64 = AtomicU64::new(0);

/// Game mode as the page knows it (`undefined` · `null` · the status).
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Game {
    #[default]
    Asking,
    /// This ewe has no ewe-game yet.
    Missing,
    Status(Value),
}

/// Quiet power limits as the page knows them: still asking, an ewe without
/// `ewe-power`, or what `ewe-power status` said.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Limits {
    #[default]
    Asking,
    Missing,
    Status(Value),
}

#[derive(Default)]
pub struct State {
    seq: u64,
    /// `power_info` (None: still checking).
    pub info: Option<Value>,
    pub game: Game,
    pub game_busy: bool,
    /// `[desktop.game]` as ewe.conf has it (null: nothing read, or an ewe
    /// without the new keys — the defaults stand).
    pub conf: Value,
    pub limits: Limits,
    pub limits_busy: bool,
}

/// What `refresh()` read: the power state (None when it failed: the page
/// keeps what it had), game mode, its keys in ewe.conf and the power limits.
#[derive(Debug, Clone, Default)]
pub struct Read {
    pub info: Option<Value>,
    pub game: Game,
    pub conf: Value,
    pub limits: Limits,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Refresh,
    Read(u64, Box<Ran<Read>>),
    /// A command changed something: read again soon (`true`), or not.
    Changed(Box<Ran<bool>>),
    /// `gameSet` answered: the new status.
    GameSet(Box<Ran<Value>>),
    /// `ewe-power set` answered: the new status.
    LimitsSet(Box<Ran<Value>>),
    Prefs(Box<Ran>),
    Lid,
    ChargeLimit(String),
    Kbd(String),
    Profile(String),
    Game(bool),
    GameLevel(String),
    GameAuto,
    GameCloseApps,
    /// Games open on: "auto" or a connector.
    GameDisplay(String),
    GameFullscreen(bool),
    /// The frame rate cap: "off", "auto" or a number.
    GameFps(String),
    /// Quiet power limits on (auto) or off.
    Limits(bool),
    LowPower,
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Power(msg))
}

pub fn open(st: &mut State, cx: &mut Cx) -> Task<Message> {
    st.seq = OPENED.fetch_add(1, Ordering::Relaxed) + 1;
    refresh(st, cx)
}

/// `refresh()`: `power_info` (an error to the banner), then `refreshGame()`
/// — with `[desktop.game]` from ewe.conf when this ewe-game knows the keys
/// — and the power limits. A tool that is not there (null) is missing.
fn refresh(st: &State, cx: &Cx) -> Task<Message> {
    let seq = st.seq;
    crate::job!(
        cx,
        move |r| m(Msg::Read(seq, Box::new(r))),
        |api, s, fx, out| {
            let mut read = Read::default();
            match api.power_info().await {
                Ok(v) => read.info = Some(v),
                Err(e) => fx.error(e),
            }
            read.game = match api.game_status().await {
                Ok(Value::Null) | Err(_) => Game::Missing,
                Ok(v) => Game::Status(v),
            };
            if let Game::Status(g) = &read.game
                && knows_conf(g)
            {
                read.conf = api
                    .conf_get("desktop.game".into())
                    .await
                    .unwrap_or_default();
            }
            read.limits = match api.power_limits().await {
                Ok(Value::Null) | Err(_) => Limits::Missing,
                Ok(v) => Limits::Status(v),
            };
            out.data = Some(read);
        }
    )
}

/// An ewe-game that reads `[desktop.game]`'s new keys (display,
/// fullscreen, fps_cap, level = auto) says so with their fields.
fn knows_conf(g: &Value) -> bool {
    ["effective_level", "displays", "fullscreen", "fps_cap_ready"]
        .iter()
        .any(|k| g.get(*k).is_some())
}

/// `ewe-conf set desktop.game.<key> <value>`, read back 400 ms later (the
/// resolved display and cap come from `ewe-game status`).
fn set_game(cx: &Cx, key: &'static str, value: Value) -> Task<Message> {
    crate::job!(cx, |r| m(Msg::Changed(Box::new(r))), |api, s, fx, out| {
        match api.set_conf(format!("desktop.game.{key}"), value).await {
            Ok(()) => out.data = Some(true),
            Err(e) => fx.error(e),
        }
    })
}

/// `setPrefs(patch)`: a throw was only logged.
fn prefs(cx: &Cx, patch: Value) -> Task<Message> {
    crate::job!(cx, |r| m(Msg::Prefs(Box::new(r))), |api, s, fx, out| {
        overrides::set_prefs(api, s, patch).await?;
    })
}

/// `prefs.key === true`.
fn is_true(cx: &Cx, key: &str) -> bool {
    cx.stores.prefs.get(key) == Some(&Value::Bool(true))
}

/// `prefs.key !== false`.
fn not_false(cx: &Cx, key: &str) -> bool {
    cx.stores.prefs.get(key) != Some(&Value::Bool(false))
}

/// `$prefs.gameLevel`, else what ewe-game read from ewe.conf, else the
/// default: auto where ewe-game knows it (it says `effective_level`), ultra
/// before.
fn game_level(cx: &Cx, game: &Value) -> String {
    match cx.stores.prefs.get("gameLevel").map(Val::from_value) {
        Some(v) if v.truthy() => v.to_js_string(),
        _ => match game["level"].as_str() {
            Some(l) if !l.is_empty() => l.to_string(),
            _ if game.get("effective_level").is_some() => "auto".into(),
            _ => "ultra".into(),
        },
    }
}

/// The level a game gets: Balanced or Ultra as chosen, and Auto's pick —
/// Balanced on a laptop, Ultra on a desktop (ewe-game's `effective_level`
/// when it does not say which this is).
fn picked_level(level: &str, game: &Value) -> &'static str {
    match level {
        "balanced" => "balanced",
        "ultra" => "ultra",
        _ => match game["laptop"].as_bool() {
            Some(true) => "balanced",
            Some(false) => "ultra",
            None if game["effective_level"] == "ultra" => "ultra",
            None => "balanced",
        },
    }
}

/// A change and its toast; read again 400 ms later when it worked.
fn change(cx: &Cx, what: Change) -> Task<Message> {
    crate::job!(cx, |r| m(Msg::Changed(Box::new(r))), |api, s, fx, out| {
        let r = match &what {
            Change::Limit(v, words) => api
                .set_charge_limit(*v)
                .await
                .map(|()| format!("Charge limit set to {words}%")),
            Change::Profile(p) => api
                .set_power_profile(p.clone())
                .await
                .map(|()| "Applied".to_string()),
            Change::Kbd(v) => api
                .set_kbd_backlight(*v)
                .await
                .map(|()| "Applied".to_string()),
        };
        match r {
            Ok(t) => {
                fx.applied(t);
                out.data = Some(true);
            }
            Err(e) => fx.error(e),
        }
    })
}

enum Change {
    /// The limit and how the page named it (`${v}%`).
    Limit(i64, String),
    Profile(String),
    Kbd(i64),
}

/// `Number(v)` of a select's value, as the command's integer.
fn int(v: &str) -> i64 {
    let n = Val::from(v).to_number();
    if n.is_finite() { n as i64 } else { 0 }
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Refresh => refresh(st, cx),
        Msg::Read(seq, mut r) => {
            if seq != st.seq {
                return Task::none();
            }
            cx.landed(&mut r);
            if let Some(read) = r.data.take() {
                if read.info.is_some() {
                    st.info = read.info;
                }
                st.game = read.game;
                st.conf = read.conf;
                st.limits = read.limits;
            }
            Task::none()
        }
        Msg::Changed(mut r) => {
            cx.landed(&mut r);
            if r.data == Some(true) {
                crate::app::after(AGAIN, m(Msg::Refresh))
            } else {
                Task::none()
            }
        }
        Msg::GameSet(mut r) => {
            cx.landed(&mut r);
            st.game_busy = false;
            match r.data.take() {
                Some(v) => {
                    st.game = Game::Status(v);
                    crate::app::after(AGAIN, m(Msg::Refresh))
                }
                None => Task::none(),
            }
        }
        Msg::LimitsSet(mut r) => {
            cx.landed(&mut r);
            st.limits_busy = false;
            match r.data.take() {
                Some(v) => {
                    if v.get("supported").is_some() {
                        st.limits = Limits::Status(v);
                    }
                    crate::app::after(AGAIN, m(Msg::Refresh))
                }
                None => Task::none(),
            }
        }
        Msg::Prefs(mut r) => {
            cx.landed(&mut r);
            if let Some(e) = r.failed {
                eprintln!("ewe-settings: power: {e}");
            }
            Task::none()
        }
        Msg::Lid => prefs(
            cx,
            json!({ "lidDockedSuspend": !is_true(cx, "lidDockedSuspend") }),
        ),
        Msg::ChargeLimit(v) => change(cx, Change::Limit(int(&v), v)),
        Msg::Kbd(v) => change(cx, Change::Kbd(int(&v))),
        Msg::Profile(p) => change(cx, Change::Profile(p)),
        Msg::Game(on) => {
            if st.game_busy {
                return Task::none();
            }
            st.game_busy = true;
            crate::job!(cx, |r| m(Msg::GameSet(Box::new(r))), |api, s, fx, out| {
                match api.game_set(on).await {
                    Ok(v) => {
                        fx.applied(if on {
                            "Game mode on"
                        } else {
                            "Game mode off, everything put back"
                        });
                        out.data = Some(v);
                    }
                    Err(e) => fx.error(e),
                }
            })
        }
        Msg::GameLevel(v) => prefs(cx, json!({ "gameLevel": v })),
        Msg::GameAuto => prefs(
            cx,
            json!({ "gameAuto": cx.stores.prefs.get("gameAuto") == Some(&Value::Bool(false)) }),
        ),
        Msg::GameCloseApps => prefs(
            cx,
            json!({ "gameCloseApps": cx.stores.prefs.get("gameCloseApps") == Some(&Value::Bool(false)) }),
        ),
        Msg::GameDisplay(v) => {
            put_conf(st, "display", json!(v));
            set_game(cx, "display", json!(v))
        }
        Msg::GameFullscreen(on) => {
            put_conf(st, "fullscreen", json!(on));
            set_game(cx, "fullscreen", json!(on))
        }
        Msg::GameFps(v) => {
            // off | auto | a number (the select's "60" is the integer 60)
            let value = match v.parse::<u32>() {
                Ok(n) => json!(n),
                Err(_) => json!(v),
            };
            put_conf(st, "fps_cap", value.clone());
            set_game(cx, "fps_cap", value)
        }
        Msg::Limits(on) => {
            if st.limits_busy {
                return Task::none();
            }
            st.limits_busy = true;
            crate::job!(cx, |r| m(Msg::LimitsSet(Box::new(r))), |api, s, fx, out| {
                match api.set_power_limits(on).await {
                    Ok(v) => {
                        fx.applied(if on {
                            "Quiet power limits on"
                        } else {
                            "Quiet power limits off"
                        });
                        out.data = Some(v);
                    }
                    Err(e) => fx.error(e),
                }
            })
        }
        Msg::LowPower => prefs(
            cx,
            json!({ "lowPowerEnabled": !not_false(cx, "lowPowerEnabled") }),
        ),
    }
}

/// The page's copy of `[desktop.game] key` takes the new value at once (the
/// write and its read-back follow).
fn put_conf(st: &mut State, key: &str, v: Value) {
    if !st.conf.is_object() {
        st.conf = json!({});
    }
    st.conf[key] = v;
}

/// `x != null` on a JSON value.
fn present(v: &Value) -> bool {
    !v.is_null()
}

/// `${x}` of a JSON value.
fn t(v: &Value) -> String {
    js::Val::from_value(v).to_js_string()
}

/// "charging", "on battery" … (or the kernel's word, lower-cased).
fn status_word(s: &Value) -> String {
    match s.as_str() {
        Some("Charging") => "charging".into(),
        Some("Discharging") => "on battery".into(),
        Some("Full") => "full".into(),
        Some("Not charging") => "plugged in, not charging".into(),
        _ => {
            let v = Val::from_value(s);
            if v.truthy() {
                v.to_js_string().to_lowercase()
            } else {
                String::new()
            }
        }
    }
}

/// `healthText(b)`: "91% of new · 212 charges".
fn health_text(b: &Value) -> String {
    let h = &b["health"];
    if !present(h) {
        return "Unknown".into();
    }
    let pct = js::num(js::round(Val::from_value(h).to_number() * 100.0));
    let cycles = &b["cycles"];
    if present(cycles) {
        format!("{pct}% of new · {} charges", t(cycles))
    } else {
        format!("{pct}% of new")
    }
}

/// "Power saver", "Balanced", "Performance", or the profile capitalised.
fn profile_word(p: &str) -> String {
    match p {
        "power-saver" => "Power saver".into(),
        "balanced" => "Balanced".into(),
        "performance" => "Performance".into(),
        _ => {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        }
    }
}

// ── Gaming: displays, the frame rate cap, the words ──────────────────────

/// One display from `ewe-game status`'s `displays`.
#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    /// The connector ("DP-1").
    pub name: String,
    /// "Built-in display", or the model ("Dell U2724D").
    pub title: String,
    pub width: i64,
    pub height: i64,
    /// Whole hertz (59.95 is 60).
    pub hz: u32,
    pub vrr: bool,
    pub vrr_capable: bool,
}

impl Screen {
    fn from(d: &Value) -> Option<Screen> {
        let name = d["name"].as_str().filter(|n| !n.is_empty())?.to_string();
        let built_in = match d["external"].as_bool() {
            Some(external) => !external,
            None => ["eDP-", "LVDS-", "DSI-"]
                .iter()
                .any(|p| name.starts_with(p)),
        };
        let title = if built_in {
            "Built-in display".to_string()
        } else {
            match d["description"].as_str().map(str::trim) {
                Some(desc) if !desc.is_empty() => desc.to_string(),
                _ => name.clone(),
            }
        };
        let hz = d["refresh"].as_f64().unwrap_or(0.0);
        Some(Screen {
            name,
            title,
            width: d["width"].as_i64().unwrap_or(0),
            height: d["height"].as_i64().unwrap_or(0),
            hz: if hz.is_finite() && hz > 0.0 {
                hz.round() as u32
            } else {
                0
            },
            vrr: d["vrr"].as_bool().unwrap_or(false),
            vrr_capable: d["vrr_capable"].as_bool().unwrap_or(false),
        })
    }

    /// "Dell U2724D · 2560×1440 · 144 Hz" (what is known of it).
    pub fn label(&self) -> String {
        let mut parts = vec![self.title.clone()];
        if self.width > 0 && self.height > 0 {
            parts.push(format!("{}×{}", self.width, self.height));
        }
        if self.hz > 0 {
            parts.push(format!("{} Hz", self.hz));
        }
        parts.join(" · ")
    }
}

/// The displays ewe-game can open games on.
fn screens(game: &Value) -> Vec<Screen> {
    game["displays"]
        .as_array()
        .map(|a| a.iter().filter_map(Screen::from).collect())
        .unwrap_or_default()
}

/// `[desktop.game] key` as ewe.conf has it, as the select's value: a string
/// as it is, a number as its digits.
fn conf_word(conf: &Value, key: &str) -> Option<String> {
    match &conf[key] {
        Value::String(v) if !v.is_empty() => Some(v.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Game mode level's choices: Auto first where this ewe-game knows it (or
/// ewe.conf already says auto), else the two it always had.
fn level_choices(game: &Value, level: &str) -> Vec<Choice> {
    if game.get("effective_level").is_some() || level == "auto" {
        choices(&[
            ("auto", "Auto (recommended)"),
            ("balanced", "Balanced"),
            ("ultra", "Ultra"),
        ])
    } else {
        choices(&[("ultra", "Ultra"), ("balanced", "Balanced")])
    }
}

/// The caps the Frame rate cap offers (and the one ewe.conf holds).
const FPS: [u32; 8] = [30, 45, 50, 60, 72, 90, 120, 144];

/// The cap's choices: Off, Auto, the common rates, and a rate set
/// elsewhere (`ewe-conf set desktop.game.fps_cap 100`) so it shows.
fn fps_choices(current: &str) -> Vec<Choice> {
    let mut c = choices(&[("off", "Off"), ("auto", "Auto")]);
    let mut rates: Vec<u32> = FPS.to_vec();
    if let Ok(n) = current.parse::<u32>()
        && !rates.contains(&n)
    {
        rates.push(n);
        rates.sort_unstable();
    }
    c.extend(rates.into_iter().map(|n| Choice {
        value: n.to_string(),
        label: format!("{n} fps"),
    }));
    c
}

/// "50–75": the uneven rates a game lands on between half the refresh and
/// three quarters of it, in fives.
fn uneven(hz: u32) -> String {
    let lo = (hz / 2 + 1).div_ceil(5) * 5;
    let hi = ((f64::from(hz) * 0.75 / 5.0).round() as u32) * 5;
    if hi > lo {
        format!("{lo}–{hi}")
    } else {
        lo.to_string()
    }
}

/// The frame rate cap's one line of advice for the display games open on:
/// `cap` is "off", "auto" or a number, `auto_fps` what ewe-game resolved
/// Auto to (when it says). Without variable refresh a frame rate that
/// divides the refresh evenly looks steadier than a higher, uneven one.
pub fn fps_advice(cap: &str, d: Option<&Screen>, auto_fps: Option<u32>) -> String {
    let Some(d) = d.filter(|d| d.hz > 0) else {
        return match cap {
            "off" => "Games run as fast as they can".into(),
            "auto" => "A steady rate that suits the display games open on".into(),
            n => format!("Games hold {n} frames a second"),
        };
    };
    let (hz, half) = (d.hz, d.hz / 2);
    let no_vrr = if d.vrr_capable {
        "Variable refresh is off on this display"
    } else {
        "This display has no variable refresh"
    };
    match cap {
        "off" if d.vrr => "Variable refresh is on here: no cap needed".into(),
        "off" => format!(
            "{no_vrr}: a steady {half} looks smoother than {}",
            uneven(hz)
        ),
        "auto" if d.vrr => "Auto: no cap, as variable refresh keeps any rate smooth".into(),
        "auto" => {
            let n = auto_fps.unwrap_or(if hz >= 90 { half } else { hz });
            if n >= hz {
                format!("Auto holds {hz}, this display's own rate")
            } else {
                format!(
                    "Auto holds {n}, half of this display's {hz} Hz: steadier than {}",
                    uneven(hz)
                )
            }
        }
        n => {
            let Ok(n) = n.parse::<u32>() else {
                return String::new();
            };
            if n == 0 {
                String::new()
            } else if n > hz {
                format!("Above this display's {hz} Hz: the extra frames never show")
            } else if d.vrr {
                format!("Variable refresh keeps {n} smooth here")
            } else if hz % n == 0 {
                format!("{n} divides this display's {hz} Hz evenly: smooth and steady")
            } else {
                let even = hz / hz.div_ceil(n);
                format!("{n} does not divide this display's {hz} Hz evenly: {even} looks smoother")
            }
        }
    }
}

/// Watts as people read them: 17, 17.5.
fn watts(v: &Value) -> Option<String> {
    let w = v.as_f64().filter(|w| w.is_finite() && *w > 0.0)?;
    Some(if (w - w.round()).abs() < 0.05 {
        format!("{}", w.round() as i64)
    } else {
        format!("{w:.1}")
    })
}

/// Whether the quiet limits are chosen (`mode`: auto | off; `on` when the
/// tool does not say).
fn limits_chosen(v: &Value) -> bool {
    match v["mode"].as_str() {
        Some(mode) => mode != "off",
        None => Val::from_value(&v["on"]).truthy(),
    }
}

/// The quiet line under Quiet power limits: what the processor may draw now.
pub fn limits_line(v: &Value) -> String {
    let pl1 = watts(&v["pl1_w"]);
    let firmware = watts(&v["firmware_pl1_w"]);
    if !limits_chosen(v) {
        return match firmware {
            Some(w) => format!("Off: the processor may draw up to {w} W in every profile"),
            None => "Off: the processor may draw its full power in every profile".into(),
        };
    }
    let profile = v["profile"].as_str().unwrap_or("");
    match (profile, pl1) {
        ("balanced", Some(w)) => format!("Balanced holds the processor at {w} W, like Windows"),
        ("power-saver", Some(w)) => format!("Power saver holds the processor at {w} W"),
        ("performance", Some(w)) => {
            format!("Performance leaves the processor its full {w} W")
        }
        (_, Some(w)) => format!("The processor is held at {w} W"),
        (_, None) => {
            "Like Windows: Balanced holds the processor at its base power, Power saver lower".into()
        }
    }
}

/// Quiet power limits, under the power profile: a laptop's switch; left out
/// on a desktop and on an ewe without `ewe-power`; explained, not offered,
/// where this processor cannot take them.
fn limits_row<'a>(st: &'a State) -> Option<Row<'a>> {
    let Limits::Status(v) = &st.limits else {
        return None;
    };
    if v["laptop"] == Value::Bool(false) {
        return None;
    }
    if !Val::from_value(&v["supported"]).truthy() {
        let why = match v["reason"].as_str().map(str::trim) {
            Some(r) if !r.is_empty() => r.to_string(),
            _ => "This processor's power limits cannot be set from here".into(),
        };
        return Some(
            row_of("Quiet power limits")
                .sub(why)
                .dim(true)
                .trail(words("Not available")),
        );
    }
    let on = limits_chosen(v);
    Some(toggle_row(
        "Quiet power limits",
        limits_line(v),
        on,
        st.limits_busy,
        move |_| m(Msg::Limits(!on)),
    ))
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let lid = group("When the lid closes")
        .first(true)
        .desc("With no external display, closing the lid always suspends. The session locks first.")
        .row(toggle_row(
            "Suspend even when docked",
            "Off: with an external display connected, keep working and turn off the built-in screen",
            is_true(cx, "lidDockedSuspend"),
            false,
            |_| m(Msg::Lid),
        ));
    let mut blocks = vec![lid.view(cx), battery(st, cx)];
    let kbd = st.info.as_ref().map(|i| &i["kbdBacklight"]);
    if let Some(k) = kbd.filter(|k| Val::from_value(&k["present"]).truthy()) {
        let max = if present(&k["max"]) {
            Val::from_value(&k["max"]).to_number()
        } else {
            3.0
        };
        let named = t(&k["max"]);
        let levels: Vec<Choice> = (0..=(max.max(0.0) as i64))
            .map(|i| Choice {
                value: i.to_string(),
                label: if i == 0 {
                    "Off".into()
                } else {
                    format!("{i} of {named}")
                },
            })
            .collect();
        let value = if present(&k["value"]) {
            t(&k["value"])
        } else {
            "0".into()
        };
        blocks.push(
            group("Keyboard backlight")
                .row(
                    select_row("Brightness", levels, &value, false, |v| m(Msg::Kbd(v)))
                        .sub("The keyboard's own light keys change it too"),
                )
                .view(cx),
        );
    }
    let profiles: Vec<String> = st
        .info
        .as_ref()
        .and_then(|i| i["profiles"].as_array())
        .map(|a| a.iter().map(t).collect())
        .unwrap_or_default();
    let mut perf = if profiles.is_empty() {
        group("Performance").row(
            kv("Power profile", "Not available")
                .sub("Install power-profiles-daemon from Komble to choose one"),
        )
    } else {
        let opts = profiles
            .iter()
            .map(|p| Choice {
                value: p.clone(),
                label: profile_word(p),
            })
            .collect();
        let current = st
            .info
            .as_ref()
            .map(|i| t(&i["profile"]))
            .unwrap_or_default();
        group("Performance").row(
            select_row("Power profile", opts, &current, false, |p| {
                m(Msg::Profile(p))
            })
            .sub("Balanced suits most days. Power saver makes the battery last longer."),
        )
    };
    if let Some(r) = limits_row(st) {
        perf = perf.row(r);
    }
    blocks.push(perf.view(cx));
    blocks.push(gaming(st, cx));
    blocks.push(
        group("On battery")
            .row(toggle_row(
                "Low power mode",
                "While unplugged, check for changes less often, and the screensaver, lock and suspend come sooner",
                not_false(cx, "lowPowerEnabled"),
                false,
                |_| m(Msg::LowPower),
            ))
            .view(cx),
    );
    page(
        cx,
        "Power",
        "The lid, the battery, the keyboard light and the power profile.",
        None,
        blocks,
    )
}

fn battery<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let g = group("Battery");
    let Some(info) = st.info.as_ref() else {
        return g.row(row_of("").sub("Checking…")).view(cx);
    };
    let bat = &info["battery"];
    if !Val::from_value(bat).truthy() {
        let empty = empty_state("power", "No battery")
            .description("This computer runs on mains power.")
            .compact();
        return g.block(empty).view(cx);
    }
    let charge = if present(&bat["capacity"]) {
        let word = status_word(&bat["status"]);
        if Val::from_value(&bat["status"]).truthy() {
            format!("{}%, {word}", t(&bat["capacity"]))
        } else {
            format!("{}%", t(&bat["capacity"]))
        }
    } else {
        "—".into()
    };
    let limit = &bat["chargeLimit"];
    let limit_row = if present(limit) && Val::from_value(&bat["chargeLimitWritable"]).truthy() {
        select_row(
            "Charge limit",
            choices(&[
                ("60", "60%, longest life"),
                ("80", "80%, balanced"),
                ("100", "100%, full"),
            ]),
            &t(limit),
            false,
            |v| m(Msg::ChargeLimit(v)),
        )
        .sub("Stop charging here to make the battery last longer")
    } else if present(limit) {
        row_of("Charge limit").sub("ewe needs one more permission to change it. Running the ewe installer again adds it.").trail(words(format!("{}%", t(limit))))
    } else {
        row_of("Charge limit")
            .sub("This battery has no charge limit")
            .trail(words("—"))
    };
    g.row(kv("Charge", charge))
        .row(kv("Health", health_text(bat)))
        .row(limit_row)
        .view(cx)
}

fn gaming<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let mut g = group("Gaming").desc(
        "Game mode keeps banners in the list and turns off window effects. Ultra goes further. Everything goes back when it ends.",
    );
    let game = match &st.game {
        Game::Asking => return g.row(row_of("").sub("Checking…")).view(cx),
        Game::Missing => {
            return g
                .row(
                    row_of("Game mode")
                        .sub("Comes with ewe 0.42. Update ewe from Komble to get it.")
                        .trail(words("—")),
                )
                .view(cx);
        }
        Game::Status(v) => v,
    };
    let on = Val::from_value(&game["on"]).truthy();
    let sub = if on {
        // the level it runs at (Auto's pick, where ewe-game says it)
        let running = game["effective_level"].as_str().or(game["level"].as_str());
        let level = if running == Some("ultra") {
            "Ultra"
        } else {
            "Balanced"
        };
        let manual = game["reasons"]
            .as_array()
            .is_some_and(|r| r.iter().any(|x| x == "manual"));
        format!(
            "On, {level}{}",
            if manual { "" } else { ", while a game runs" }
        )
    } else {
        "Also in Quick settings".into()
    };
    let busy = st.game_busy;
    let level = game_level(cx, game);
    let picked = picked_level(&level, game);
    let laptop = game["laptop"].as_bool() == Some(true);
    let levels = level_choices(game, &level);
    let level_sub = match (level.as_str(), picked) {
        ("auto", "ultra") => {
            "Ultra on this computer: the Performance power profile, nothing in the background"
        }
        ("auto", _) if laptop => "Balanced on this laptop: quiet, no performance fan curve",
        ("auto", _) => "Balanced on this computer: quiet, no performance fan curve",
        (_, "ultra") => {
            "Also the Performance power profile and ewe's background apps closed. Louder on a laptop"
        }
        _ => {
            "Quiet banners, no window effects and GameMode's CPU boost, without the louder fan curve"
        }
    };
    g = g
        .row(toggle_row("Game mode", sub, on, busy, move |_| m(Msg::Game(!on))))
        .row(
            select_row("Game mode level", levels, &level, false, |v| {
                m(Msg::GameLevel(v))
            })
            .sub(level_sub),
        )
        .row(toggle_row(
            "Turn on while a game runs",
            "A Steam game, gamescope, or any game that asks GameMode for a boost",
            not_false(cx, "gameAuto"),
            false,
            |_| m(Msg::GameAuto),
        ))
        .row(toggle_row(
            "Close background apps",
            "Ultra closes ewe Sync and ewe Browser's background process, and opens them again afterwards",
            not_false(cx, "gameCloseApps"),
            picked != "ultra",
            |_| m(Msg::GameCloseApps),
        ));
    g = games_open(g, st, game);
    if on {
        for s in game["steps"].as_array().into_iter().flatten() {
            let note = t(&s["note"]);
            let k = if Val::from_value(&s["ok"]).truthy() {
                "Done"
            } else {
                "Skipped"
            };
            g = g.row(kv_hint(k, note.clone(), &note));
        }
    }
    let ready = &game["ready"];
    if !Val::from_value(&ready["gamemode"]).truthy() {
        g = g.row(
            row_of("CPU boost")
                .sub("Install gamemode from Komble, or the gaming stack, for the CPU boost")
                .trail(words("Not installed")),
        );
    } else if !Val::from_value(&ready["boost_allowed"]).truthy() {
        g = g.row(row_of("CPU boost").sub("GameMode needs ewe's permission for it. Updating ewe (sudo pacman -Syu) adds it.").trail(words("Not allowed yet")));
    }
    g.view(cx)
}

/// Where and how games open: the display, fullscreen, the frame rate cap —
/// each only where this ewe-game reports it.
fn games_open<'a>(mut g: Group<'a>, st: &'a State, game: &'a Value) -> Group<'a> {
    let shown = screens(game);
    let resolved = game["display"].as_str().unwrap_or("");
    let chosen = conf_word(&st.conf, "display").unwrap_or_else(|| "auto".into());
    let find = |name: &str| shown.iter().find(|d| d.name == name);
    if game["displays"].is_array() {
        let mut opts = vec![Choice {
            value: "auto".into(),
            label: "Auto".into(),
        }];
        opts.extend(shown.iter().map(|d| Choice {
            value: d.name.clone(),
            label: d.label(),
        }));
        let gone = chosen != "auto" && find(&chosen).is_none();
        if gone {
            opts.push(Choice {
                value: chosen.clone(),
                label: format!("{chosen}, not connected"),
            });
        }
        let now = find(resolved).map(|d| d.title.clone());
        let sub = match (chosen.as_str(), now) {
            ("auto", Some(n)) => {
                format!(
                    "Now {n}: the largest external display when one is on, else the built-in one"
                )
            }
            ("auto", None) => {
                "The largest external display when one is on, else the built-in one".into()
            }
            (_, Some(n)) if gone => format!("Not connected now: games open on {n} until it is"),
            (_, None) if gone => {
                "Not connected now: games open on Auto's display until it is".into()
            }
            _ => "Always this display while it is connected".into(),
        };
        g = g.row(
            select_row("Games open on", opts, &chosen, false, |v| {
                m(Msg::GameDisplay(v))
            })
            .sub(sub),
        );
    }
    if let Some(dflt) = game.get("fullscreen") {
        let on = match &st.conf["fullscreen"] {
            Value::Bool(b) => *b,
            _ => dflt.as_bool().unwrap_or(true),
        };
        g = g.row(toggle_row(
            "Open games fullscreen",
            "A game fills the display it opens on",
            on,
            false,
            move |_| m(Msg::GameFullscreen(!on)),
        ));
    }
    if game.get("fps_cap_ready").is_some() {
        let cap = conf_word(&st.conf, "fps_cap").unwrap_or_else(|| "off".into());
        let ready = Val::from_value(&game["fps_cap_ready"]).truthy();
        // the display games open on: the one chosen while it is there,
        // else the one ewe-game resolved
        let target = find(&chosen).or_else(|| find(resolved));
        let auto_fps = game["fps_cap"].as_u64().map(|n| n as u32);
        let sub = if ready {
            fps_advice(&cap, target, auto_fps)
        } else {
            match game["fps_cap_why"].as_str().map(str::trim) {
                Some(why) if !why.is_empty() => why.to_string(),
                _ => "Needs MangoHud: install it from Komble".into(),
            }
        };
        g = g.row(
            select_row("Frame rate cap", fps_choices(&cap), &cap, !ready, |v| {
                m(Msg::GameFps(v))
            })
            .sub(sub),
        );
    }
    g
}

pub fn layers<'a>(_st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    Layers::default()
}

pub fn subscription(_st: &State, _cx: &Cx) -> Subscription<Message> {
    Subscription::none()
}

pub fn scene(_st: &mut State, _cx: &mut Cx, scene: &str) -> Task<Message> {
    match scene {
        "power-end" => crate::demo::scroll_end(),
        "power-game-on" | "power-gaming" | "power-gaming-desktop" | "power-gaming-old" => {
            crate::demo::scroll_to_group("Gaming")
        }
        "power-limits" | "power-gaming-missing" => crate::demo::scroll_to_group("Performance"),
        _ => Task::none(),
    }
}

/// dev-mock.html's answers: a laptop (84 %, limit 80 %, keyboard light 1 of
/// 3, three profiles, quiet power limits at 17 W) at a desk with a 100 Hz
/// display without variable refresh, or, for `power-desktop`, a desktop with
/// no ewe-game and no ewe-power; game mode off or (`?game=on`) a running
/// Ultra with its steps. The gaming scenes: `power-gaming-desktop` (a
/// desktop on this ewe: Auto is Ultra, one 165 Hz display with variable
/// refresh), `power-gaming-old` (an ewe-game from before the display and
/// cap keys, no ewe-power), `power-gaming-missing` (no MangoHud, the chosen
/// display unplugged, a processor whose limits cannot be set).
pub fn demo(d: &crate::demo::Demo, cmd: &str, a: &Value) -> Option<Result<Value, String>> {
    let machine = d.extra.get("power").and_then(Value::as_str).unwrap_or("");
    let desktop = machine == "desktop";
    let gaming = d.extra.get("gaming").and_then(Value::as_str).unwrap_or("");
    let no_battery = desktop || machine == "desktop-game";
    match cmd {
        "power_info" if no_battery => Some(Ok(json!({ "battery": null,
            "kbdBacklight": { "present": false }, "profiles": [], "profile": "" }))),
        "power_info" => Some(Ok(json!({
            "battery": { "capacity": 84, "status": "Discharging", "health": 0.91, "cycles": 212,
                "chargeLimit": 80, "chargeLimitWritable": true },
            "kbdBacklight": { "present": true, "value": 1, "max": 3 },
            "profiles": ["power-saver", "balanced", "performance"], "profile": "balanced" }))),
        "game_status" if desktop => Some(Err("ewe-game not installed".into())),
        "game_status" | "game_set" => {
            let on = if cmd == "game_set" {
                a["on"].as_bool().unwrap_or(false)
            } else {
                d.extra.get("game").is_some_and(|v| v == "on")
            };
            let steps = if on {
                json!([
                    { "id": "quiet", "ok": true, "note": "Banners wait in the notification list" },
                    { "id": "effects", "ok": true, "note": "No animations, blur or shadows, and a fullscreen game goes straight to the display" },
                    { "id": "boost", "ok": true, "note": "GameMode on: CPU boost, split-lock mitigation off" },
                    { "id": "power", "ok": true, "note": "Power profile: Performance (was Balanced)" },
                    { "id": "apps", "ok": true, "note": "Closed until game mode ends: ewe Sync, ewe Browser" },
                    { "id": "shell", "ok": true, "note": "Desktop widgets hidden, video wallpaper still" }
                ])
            } else {
                json!([])
            };
            let mut st = json!({ "ok": true, "on": on, "level": "ultra",
                "reasons": if on { json!(["window"]) } else { json!([]) }, "auto": true, "close_apps": true,
                "steps": steps, "ready": { "gamemode": true, "boost_allowed": false, "gamemode_ini": true } });
            if gaming != "old" {
                let laptop = machine != "desktop-game";
                let level = if on { "ultra" } else { "auto" };
                let effective = if level == "auto" && laptop {
                    "balanced"
                } else {
                    "ultra"
                };
                let shown = demo_displays(laptop);
                let conf = d.conf_get("desktop.game");
                let (display, hz, vrr) = demo_target(&shown, &conf);
                let fps = match conf_word(&conf, "fps_cap").as_deref() {
                    Some("auto") if vrr => Value::Null,
                    Some("auto") if hz >= 90 => json!(hz / 2),
                    Some("auto") => json!(hz),
                    Some(n) => n.parse::<u32>().map_or(Value::Null, |n| json!(n)),
                    None => Value::Null,
                };
                let ready = gaming != "missing";
                let o = st.as_object_mut()?;
                o.insert("level".into(), json!(level));
                o.insert("effective_level".into(), json!(effective));
                o.insert("display".into(), json!(display));
                o.insert("displays".into(), shown);
                o.insert(
                    "fullscreen".into(),
                    conf.get("fullscreen").cloned().unwrap_or(json!(true)),
                );
                o.insert("fps_cap".into(), fps);
                o.insert("fps_cap_ready".into(), json!(ready));
                o.insert(
                    "fps_cap_why".into(),
                    if ready {
                        Value::Null
                    } else {
                        json!("Install MangoHud from Komble to cap the frame rate")
                    },
                );
                o.insert("laptop".into(), json!(laptop));
            }
            Some(Ok(st))
        }
        "power_limits" | "set_power_limits" if desktop || gaming == "old" => Some(Ok(Value::Null)),
        "power_limits" | "set_power_limits" => {
            if cmd == "set_power_limits" {
                let mode = if a["on"].as_bool().unwrap_or(true) {
                    "auto"
                } else {
                    "off"
                };
                d.set_conf("system.power.limits", json!(mode));
            }
            let mode = match d.conf_get("system.power.limits") {
                Value::String(m) => m,
                _ => "auto".into(),
            };
            let laptop = machine != "desktop-game";
            let supported = laptop && gaming != "missing";
            let on = supported && mode == "auto";
            Some(Ok(json!({ "ok": true, "supported": supported,
                "reason": if supported { Value::Null } else if laptop {
                    json!("This processor's firmware locks its power limits")
                } else { json!("Only laptops need quiet limits") },
                "on": on, "mode": mode, "mechanism": "rapl", "profile": "balanced",
                "base_w": 17, "pl1_w": if on { 17 } else { 37 }, "pl2_w": if on { 34 } else { 64 },
                "firmware_pl1_w": 37, "firmware_pl2_w": 64, "laptop": laptop })))
        }
        "set_power_profile" | "set_charge_limit" | "set_kbd_backlight" => Some(Ok(Value::Null)),
        _ => None,
    }
}

/// The demo's displays: a laptop's own 120 Hz panel with variable refresh
/// and a 100 Hz desk display without it, or a desktop's one 165 Hz display
/// with it.
fn demo_displays(laptop: bool) -> Value {
    if laptop {
        json!([
            { "name": "eDP-1", "description": "BOE NE160QDM", "width": 2880, "height": 1800,
              "refresh": 120.0, "scale": 2.0, "vrr_capable": true, "vrr": true, "external": false },
            { "name": "DP-1", "description": "Samsung S60D", "width": 2560, "height": 1440,
              "refresh": 100.0, "scale": 1.0, "vrr_capable": false, "vrr": false, "external": true }
        ])
    } else {
        json!([
            { "name": "DP-1", "description": "LG 27GP850", "width": 2560, "height": 1440,
              "refresh": 165.0, "scale": 1.0, "vrr_capable": true, "vrr": true, "external": true }
        ])
    }
}

/// Where the demo's games open (the chosen display while it is connected,
/// else the last external one, else the first), its refresh and VRR.
fn demo_target(shown: &Value, conf: &Value) -> (String, u32, bool) {
    let list = shown.as_array().cloned().unwrap_or_default();
    let chosen = conf_word(conf, "display").unwrap_or_default();
    let d = list
        .iter()
        .find(|d| d["name"] == chosen.as_str())
        .or_else(|| list.iter().rev().find(|d| d["external"] == true))
        .or_else(|| list.first())
        .cloned()
        .unwrap_or_default();
    (
        d["name"].as_str().unwrap_or("").to_string(),
        d["refresh"].as_f64().unwrap_or(60.0).round() as u32,
        d["vrr"].as_bool().unwrap_or(false),
    )
}

/// `power-game-on`: `?game=on`; `power-desktop`: the desktop's answers; the
/// gaming scenes (see [`demo`]).
pub fn demo_scene(d: &mut crate::demo::Demo, scene: &str) {
    match scene {
        "power-game-on" => {
            d.extra.insert("game".into(), json!("on"));
        }
        "power-desktop" => {
            d.extra.insert("power".into(), json!("desktop"));
        }
        "power-gaming-desktop" => {
            d.extra.insert("power".into(), json!("desktop-game"));
            d.set_conf("desktop.game.fps_cap", json!("auto"));
        }
        "power-gaming-old" => {
            d.extra.insert("gaming".into(), json!("old"));
        }
        "power-gaming-missing" => {
            d.extra.insert("gaming".into(), json!("missing"));
            d.set_conf("desktop.game.display", json!("HDMI-A-1"));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_battery_in_words() {
        let b = json!({ "health": 0.91, "cycles": 212 });
        assert_eq!(health_text(&b), "91% of new · 212 charges");
        assert_eq!(health_text(&json!({ "health": 0.875 })), "88% of new");
        assert_eq!(health_text(&json!({})), "Unknown");
        assert_eq!(status_word(&json!("Discharging")), "on battery");
        assert_eq!(status_word(&json!("Unknown")), "unknown");
        assert_eq!(status_word(&json!(null)), "");
        assert_eq!(profile_word("power-saver"), "Power saver");
        assert_eq!(profile_word("quiet"), "Quiet");
        assert_eq!(int("80"), 80);
    }

    fn screen(hz: u32, vrr: bool, capable: bool) -> Screen {
        Screen {
            name: "DP-1".into(),
            title: "Samsung S60D".into(),
            width: 2560,
            height: 1440,
            hz,
            vrr,
            vrr_capable: capable,
        }
    }

    #[test]
    fn the_frame_rate_advice_follows_the_display() {
        let s60d = screen(100, false, false);
        let d = Some(&s60d);
        // the owner's desk display: 100 Hz, no variable refresh
        assert_eq!(
            fps_advice("off", d, None),
            "This display has no variable refresh: a steady 50 looks smoother than 55–75"
        );
        assert_eq!(
            fps_advice("auto", d, Some(50)),
            "Auto holds 50, half of this display's 100 Hz: steadier than 55–75"
        );
        assert_eq!(
            fps_advice("50", d, None),
            "50 divides this display's 100 Hz evenly: smooth and steady"
        );
        assert_eq!(
            fps_advice("60", d, None),
            "60 does not divide this display's 100 Hz evenly: 50 looks smoother"
        );
        assert_eq!(
            fps_advice("144", d, None),
            "Above this display's 100 Hz: the extra frames never show"
        );
        // under 90 Hz Auto holds the refresh itself
        let sixty = screen(60, false, false);
        assert_eq!(
            fps_advice("auto", Some(&sixty), None),
            "Auto holds 60, this display's own rate"
        );
        assert_eq!(
            fps_advice("45", Some(&sixty), None),
            "45 does not divide this display's 60 Hz evenly: 30 looks smoother"
        );
        assert_eq!(
            fps_advice("off", Some(&sixty), None),
            "This display has no variable refresh: a steady 30 looks smoother than 35–45"
        );
        // able to, but turned off: said so
        let off = screen(144, false, true);
        assert_eq!(
            fps_advice("off", Some(&off), None),
            "Variable refresh is off on this display: a steady 72 looks smoother than 75–110"
        );
        // with variable refresh on, no cap is needed
        let vrr = screen(165, true, true);
        assert_eq!(
            fps_advice("off", Some(&vrr), None),
            "Variable refresh is on here: no cap needed"
        );
        assert_eq!(
            fps_advice("auto", Some(&vrr), None),
            "Auto: no cap, as variable refresh keeps any rate smooth"
        );
        assert_eq!(
            fps_advice("90", Some(&vrr), None),
            "Variable refresh keeps 90 smooth here"
        );
        // no display known: plain words
        assert_eq!(
            fps_advice("off", None, None),
            "Games run as fast as they can"
        );
        assert_eq!(
            fps_advice("60", None, None),
            "Games hold 60 frames a second"
        );
        assert_eq!(
            fps_advice("off", Some(&screen(0, false, false)), None),
            "Games run as fast as they can"
        );
    }

    #[test]
    fn displays_choices_and_levels() {
        let edp = Screen::from(&json!({ "name": "eDP-1", "description": "BOE NE160QDM",
            "width": 2880, "height": 1800, "refresh": 119.98, "vrr": true, "external": false }))
        .unwrap();
        assert_eq!(edp.label(), "Built-in display · 2880×1800 · 120 Hz");
        assert!(edp.vrr && !edp.vrr_capable);
        // no `external`: the connector tells
        let lvds = Screen::from(&json!({ "name": "LVDS-1", "description": "x" })).unwrap();
        assert_eq!(lvds.label(), "Built-in display");
        let dp = Screen::from(&json!({ "name": "DP-2", "description": "  ", "width": 1920,
            "height": 1080, "refresh": 60, "external": true }))
        .unwrap();
        assert_eq!(dp.label(), "DP-2 · 1920×1080 · 60 Hz");
        assert!(Screen::from(&json!({ "description": "no connector" })).is_none());
        assert_eq!(
            screens(&json!({ "displays": [{ "name": "DP-1" }, {}] })).len(),
            1
        );

        // the cap's choices, and a rate set elsewhere shows among them
        let values = |c: Vec<Choice>| c.into_iter().map(|c| c.value).collect::<Vec<_>>();
        assert_eq!(
            values(fps_choices("off")),
            [
                "off", "auto", "30", "45", "50", "60", "72", "90", "120", "144"
            ]
        );
        assert_eq!(
            values(fps_choices("100")),
            [
                "off", "auto", "30", "45", "50", "60", "72", "90", "100", "120", "144"
            ]
        );
        assert_eq!(fps_choices("60")[5].label, "60 fps");
        assert_eq!(
            conf_word(&json!({ "fps_cap": 75 }), "fps_cap").as_deref(),
            Some("75")
        );
        assert_eq!(conf_word(&json!({ "display": "" }), "display"), None);
        assert_eq!(conf_word(&Value::Null, "display"), None);

        // Auto where ewe-game knows it; the two levels before
        let new = json!({ "effective_level": "balanced", "laptop": true });
        assert_eq!(
            values(level_choices(&new, "auto")),
            ["auto", "balanced", "ultra"]
        );
        assert_eq!(level_choices(&new, "auto")[0].label, "Auto (recommended)");
        assert_eq!(
            values(level_choices(&json!({}), "ultra")),
            ["ultra", "balanced"]
        );
        // Auto picks Balanced on a laptop, Ultra on a desktop
        assert_eq!(picked_level("auto", &new), "balanced");
        assert_eq!(picked_level("auto", &json!({ "laptop": false })), "ultra");
        assert_eq!(
            picked_level("auto", &json!({ "effective_level": "ultra" })),
            "ultra"
        );
        assert_eq!(picked_level("ultra", &new), "ultra");
        assert!(knows_conf(&new) && !knows_conf(&json!({ "level": "ultra", "on": false })));
    }

    #[test]
    fn the_power_limits_in_one_quiet_line() {
        let st = |mode: &str, profile: &str, pl1: f64| {
            json!({ "supported": true, "mode": mode, "profile": profile, "pl1_w": pl1,
                "firmware_pl1_w": 37, "laptop": true })
        };
        assert_eq!(
            limits_line(&st("auto", "balanced", 17.0)),
            "Balanced holds the processor at 17 W, like Windows"
        );
        assert_eq!(
            limits_line(&st("auto", "power-saver", 12.5)),
            "Power saver holds the processor at 12.5 W"
        );
        assert_eq!(
            limits_line(&st("auto", "performance", 37.0)),
            "Performance leaves the processor its full 37 W"
        );
        assert_eq!(
            limits_line(&st("off", "balanced", 37.0)),
            "Off: the processor may draw up to 37 W in every profile"
        );
        assert_eq!(
            limits_line(&json!({ "mode": "auto" })),
            "Like Windows: Balanced holds the processor at its base power, Power saver lower"
        );
        // no `mode`: `on` says it
        assert!(limits_chosen(&json!({ "on": true })));
        assert!(!limits_chosen(&json!({ "on": true, "mode": "off" })));
        assert_eq!(watts(&json!(16.96)).as_deref(), Some("17"));
        assert_eq!(watts(&json!(0)), None);
    }
}
