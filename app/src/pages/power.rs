//! Power (PowerPane.svelte): the lid when docked, the battery (charge,
//! health, the charge limit — a sysfs write the udev rule allows), the
//! keyboard light, the power profile, game mode (ewe-game) and low power
//! mode. The switches that are preferences go through `setPrefs`
//! (user-theme.json via ewe-conf); the rest are their own commands, each
//! read back 400 ms after it changed something.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use ewe::prelude::*;
use ewe::widget::empty_state;
use serde_json::{Value, json};
use settings_core::js::{self, Val};
use settings_core::overrides;

use super::input::kit;
use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{Cx, Ran};
use crate::parts::{Choice, choices, group, page, row_of, toggle_row};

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

#[derive(Default)]
pub struct State {
    seq: u64,
    /// `power_info` (None: still checking).
    pub info: Option<Value>,
    pub game: Game,
    pub game_busy: bool,
}

/// What `refresh()` read: the power state (None when it failed: the page
/// keeps what it had) and game mode.
#[derive(Debug, Clone, Default)]
pub struct Read {
    pub info: Option<Value>,
    pub game: Game,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Refresh,
    Read(u64, Box<Ran<Read>>),
    /// A command changed something: read again soon (`true`), or not.
    Changed(Box<Ran<bool>>),
    /// `gameSet` answered: the new status.
    GameSet(Box<Ran<Value>>),
    Prefs(Box<Ran>),
    Lid,
    ChargeLimit(String),
    Kbd(String),
    Profile(String),
    Game(bool),
    GameLevel(String),
    GameAuto,
    GameCloseApps,
    LowPower,
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Power(msg))
}

pub fn open(st: &mut State, cx: &mut Cx) -> Task<Message> {
    st.seq = OPENED.fetch_add(1, Ordering::Relaxed) + 1;
    refresh(st, cx)
}

/// `refresh()`: `power_info` (an error to the banner), then `refreshGame()`.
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
                Ok(v) => Game::Status(v),
                Err(_) => Game::Missing,
            };
            out.data = Some(read);
        }
    )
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

/// `$prefs.gameLevel || "ultra"`.
fn game_level(cx: &Cx) -> String {
    match cx.stores.prefs.get("gameLevel").map(Val::from_value) {
        Some(v) if v.truthy() => v.to_js_string(),
        _ => "ultra".into(),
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
        Msg::LowPower => prefs(
            cx,
            json!({ "lowPowerEnabled": !not_false(cx, "lowPowerEnabled") }),
        ),
    }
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
                .row(kit::select_row(
                    "Brightness",
                    "The keyboard's own light keys change it too",
                    levels,
                    &value,
                    false,
                    |v| m(Msg::Kbd(v)),
                ))
                .view(cx),
        );
    }
    let profiles: Vec<String> = st
        .info
        .as_ref()
        .and_then(|i| i["profiles"].as_array())
        .map(|a| a.iter().map(t).collect())
        .unwrap_or_default();
    let perf = if profiles.is_empty() {
        group("Performance").row(kit::kv_row(
            "Power profile",
            "Not available",
            "Install power-profiles-daemon from Komble to choose one",
            "",
        ))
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
        group("Performance").row(kit::select_row(
            "Power profile",
            "Balanced suits most days. Power saver makes the battery last longer.",
            opts,
            &current,
            false,
            |p| m(Msg::Profile(p)),
        ))
    };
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
        kit::select_row(
            "Charge limit",
            "Stop charging here to make the battery last longer",
            choices(&[
                ("60", "60%, longest life"),
                ("80", "80%, balanced"),
                ("100", "100%, full"),
            ]),
            &t(limit),
            false,
            |v| m(Msg::ChargeLimit(v)),
        )
    } else if present(limit) {
        kit::words_row(
            "Charge limit",
            "ewe needs one more permission to change it. Running the ewe installer again adds it.",
            format!("{}%", t(limit)),
        )
    } else {
        kit::words_row("Charge limit", "This battery has no charge limit", "—")
    };
    g.row(kit::kv_row("Charge", charge, "", ""))
        .row(kit::kv_row("Health", health_text(bat), "", ""))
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
                .row(kit::words_row(
                    "Game mode",
                    "Comes with ewe 0.42. Update ewe from Komble to get it.",
                    "—",
                ))
                .view(cx);
        }
        Game::Status(v) => v,
    };
    let on = Val::from_value(&game["on"]).truthy();
    let sub = if on {
        let level = if game["level"] == "ultra" {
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
    let level = game_level(cx);
    let ultra = level == "ultra";
    g = g
        .row(toggle_row("Game mode", sub, on, busy, move |_| m(Msg::Game(!on))))
        .row(kit::select_row(
            "Game mode level",
            if ultra {
                "Also the Performance power profile, ewe's background apps closed, and a fullscreen game sent straight to the display"
            } else {
                "Quiet banners, no window effects, and GameMode's CPU boost"
            },
            choices(&[("ultra", "Ultra"), ("balanced", "Balanced")]),
            &level,
            false,
            |v| m(Msg::GameLevel(v)),
        ))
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
            !ultra,
            |_| m(Msg::GameCloseApps),
        ));
    if on {
        for s in game["steps"].as_array().into_iter().flatten() {
            let note = t(&s["note"]);
            let k = if Val::from_value(&s["ok"]).truthy() {
                "Done"
            } else {
                "Skipped"
            };
            g = g.row(kit::kv_row(k, note.clone(), "", &note));
        }
    }
    let ready = &game["ready"];
    if !Val::from_value(&ready["gamemode"]).truthy() {
        g = g.row(kit::words_row(
            "CPU boost",
            "Install gamemode from Komble, or the gaming stack, for the CPU boost",
            "Not installed",
        ));
    } else if !Val::from_value(&ready["boost_allowed"]).truthy() {
        g = g.row(kit::words_row(
            "CPU boost",
            "GameMode needs ewe's permission for it. Updating ewe (sudo pacman -Syu) adds it.",
            "Not allowed yet",
        ));
    }
    g.view(cx)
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
        "power-game-on" => crate::demo::scroll_to_group("Gaming"),
        _ => Task::none(),
    }
}

/// dev-mock.html's answers: a laptop (84 %, limit 80 %, keyboard light 1 of
/// 3, three profiles) or, for `power-desktop`, a desktop with no ewe-game;
/// game mode off or (`?game=on`) a running Ultra with its steps.
pub fn demo(d: &crate::demo::Demo, cmd: &str, a: &Value) -> Option<Result<Value, String>> {
    let desktop = d.extra.get("power").is_some_and(|v| v == "desktop");
    match cmd {
        "power_info" if desktop => Some(Ok(json!({ "battery": null,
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
            Some(Ok(json!({ "ok": true, "on": on, "level": "ultra",
                "reasons": if on { json!(["window"]) } else { json!([]) }, "auto": true, "close_apps": true,
                "steps": steps, "ready": { "gamemode": true, "boost_allowed": false, "gamemode_ini": true } })))
        }
        "set_power_profile" | "set_charge_limit" | "set_kbd_backlight" => Some(Ok(Value::Null)),
        _ => None,
    }
}

/// `power-game-on`: `?game=on`; `power-desktop`: the desktop's answers.
pub fn demo_scene(d: &mut crate::demo::Demo, scene: &str) {
    match scene {
        "power-game-on" => {
            d.extra.insert("game".into(), json!("on"));
        }
        "power-desktop" => {
            d.extra.insert("power".into(), json!("desktop"));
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
}
