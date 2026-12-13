//! Displays (Displays.svelte): the arrangement (drag a display to its side,
//! Arrange side by side), Separate or shared workspaces, and one group per
//! display — resolution, refresh rate, scale, rotation, mirror (the risky
//! ones: applied live, then "Keep these display settings?" for 10 s, the
//! previous settings back on Revert, Esc or the timer), variable refresh rate
//! and 10-bit colour (applied, checked 700 ms later, withdrawn when the
//! display refused), the primary display, its position, Turn off / Turn on.
//! Reset displays wakes them and applies the saved profile again.
//!
//! What is kept: `quickshell/display-profiles.json` (`{ version: 1, lastKey,
//! profiles }`, one profile per set of connected displays) and
//! `hypr/generated/monitors.lua` (written directly; `luaArgs` is the shell's —
//! `settings_core::hypr::displays`), then the shell is told. A nested or
//! virtual session (`WAYLAND-*`, `HEADLESS-*`) never keeps anything.

use std::time::{Duration, Instant};

use ewe::iced::widget::canvas::{self, Action, Geometry};
use ewe::iced::widget::{Column, Stack, column, container, pin, responsive, text};
use ewe::iced::{Event, Pixels, Point, Rectangle, Renderer, Size, mouse};
use ewe::prelude::*;
use ewe::theme::{Container, Text as TextClass, Theme, bg, outline};
use ewe::widget::{Dialog, RevertCountdown, badge, button, dialog, tooltip};
use serde_json::{Value, json};
use settings_core::api::Api;
use settings_core::flow::Effects;
use settings_core::hypr::displays::{
    key_for, lua_args, mode_map_for, mode_res, monitors_lua_text, nearest_valid_scale, res_size,
    scale_options, snapshot, spec_from_monitor, spec_h, spec_w,
};
use settings_core::js::{self, Val};

use super::startup::kit::empty;
use super::{Layers, PageMsg};
use crate::app::{Message, after};
use crate::cx::{Cx, Ran};
use crate::parts::{Choice, group, page, page_action, row_of, seg, select_row, toggle_row};

/// display-profiles.json.
pub const PROFILES: &str = "quickshell/display-profiles.json";
/// monitors.lua (written directly, as the shell writes it).
pub const MONITORS_LUA: &str = "hypr/generated/monitors.lua";

/// How long "Keep these display settings?" waits.
pub const KEEP_FOR: Duration = Duration::from_secs(10); // ewe-lint: allow — Displays.svelte's 10 s
/// The re-read after a live apply (`setTimeout(refresh, 600)`).
const SETTLE_MS: u64 = 600;
/// A safe change is checked this long after it is applied.
const VERIFY: Duration = Duration::from_millis(700); // ewe-lint: allow — Displays.svelte's 700 ms
/// The re-read after Reset displays.
const RESET_MS: u64 = 800;

/// A display drag in progress (`dragging`).
#[derive(Debug, Clone, PartialEq)]
pub struct Drag {
    pub name: String,
    /// The canvas frame, frozen while dragging (it never rescales under the
    /// pointer).
    pub frame: Frame,
    /// Where the press was (window coordinates).
    pub p0: Point,
    pub x0: f64,
    pub y0: f64,
    pub w: f64,
    pub h: f64,
    /// Past the 12 px threshold.
    pub moved: bool,
}

/// The confirm-or-revert question (`revertSpecs`, `revertLeft`).
#[derive(Debug, Clone)]
pub struct Revert {
    /// The settings that come back.
    pub specs: Vec<Val>,
    pub countdown: RevertCountdown,
    /// Seconds left, as the dialog says.
    pub left: u64,
    /// A shot holds the countdown (mock-shots.sh's `__shot.freeze`).
    pub frozen: bool,
}

#[derive(Default)]
pub struct State {
    /// `hyprctl monitors all -j`.
    pub monitors: Vec<Val>,
    /// display-profiles.json's `profiles` (`{}` until read).
    pub profiles: Val,
    pub last_key: String,
    pub loaded: bool,
    /// connector → can the hardware do adaptive sync at all.
    pub vrr: Val,
    pub revert: Option<Revert>,
    pub ws_busy: bool,
    pub drag: Option<Drag>,
    /// The dragged display's live position (layout units).
    pub drag_xy: Option<(f64, f64)>,
    /// The canvas frame last drawn (`arr.frame`: a drag freezes the one it
    /// started on); set by the view, as the window's tier is.
    pub frame: std::cell::Cell<Option<Frame>>,
    /// Each display's group title, by connector (`displayName`).
    pub titles: Vec<(String, String)>,
    /// A shot holds the countdown (mock-shots.sh's `__shot.freeze`).
    pub freeze: bool,
}

/// What a job brings back for the page (only what it touched).
#[derive(Debug, Clone, Default)]
pub struct Outcome {
    pub monitors: Option<Vec<Val>>,
    pub profiles: Option<(Val, String)>,
    pub vrr: Option<Val>,
    /// The page's first reads are in.
    pub opened: bool,
    /// A risky change went live: ask, these come back otherwise.
    pub revert: Option<Vec<Val>>,
    /// Read the displays again after this many ms.
    pub refresh_after: Option<u64>,
    pub ws_done: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Ran(Box<Ran<Outcome>>),
    Refresh,
    /// A risky change to one display (`riskyChange`).
    Risky(String, Val),
    /// Resolution picked: the first rate of it, the scale snapped.
    Resolution(String, String),
    /// VRR or 10-bit (`directChange`).
    Direct(String, Val),
    Primary(String),
    Arrange,
    Reset,
    Workspaces(&'static str),
    Keep,
    Revert,
    Tick(Instant),
    DragStart(String, Point),
    DragMove(Point),
    DragEnd,
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Displays(msg))
}

fn ran(r: Ran<Outcome>) -> Message {
    m(Msg::Ran(Box::new(r)))
}

// ---------------------------------------------------------------------------
// The specs
// ---------------------------------------------------------------------------

fn str_of(s: &Val, k: &str) -> String {
    js::string_of(s.get(k))
}

fn truthy(s: &Val, k: &str) -> bool {
    js::truthy_of(s.get(k))
}

fn num(s: &Val, k: &str) -> f64 {
    js::number_of(s.get(k))
}

/// `/^(eDP|LVDS|DSI)-/`: the laptop's own screen.
fn is_built_in(s: &Val) -> bool {
    let n = match s.get("name") {
        Some(v) if v.truthy() => v.to_js_string(),
        _ => String::new(),
    };
    ["eDP-", "LVDS-", "DSI-"].iter().any(|p| n.starts_with(p))
}

/// `displayName(s)`: "Built-in display", or the model (the connector when
/// there is none).
pub fn display_name(s: &Val) -> String {
    if is_built_in(s) {
        return "Built-in display".into();
    }
    match s.get("desc") {
        Some(d) if d.truthy() => d.to_js_string(),
        _ => str_of(s, "name"),
    }
}

/// `displayDesc(s)`: the connector, and the model under "Built-in display".
pub fn display_desc(s: &Val) -> String {
    let desc = if is_built_in(s) {
        s.get("desc").cloned().unwrap_or_default()
    } else {
        Val::Str(String::new())
    };
    [s.get("name").cloned().unwrap_or_default(), desc]
        .into_iter()
        .filter(Val::truthy)
        .map(|v| v.to_js_string())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// A nested or test session (`isVirtual`): never persisted.
pub fn is_virtual(monitors: &[Val]) -> bool {
    monitors.iter().any(|m| {
        let n = match m.get("name") {
            Some(v) if v.truthy() => v.to_js_string(),
            _ => String::new(),
        };
        n.starts_with("WAYLAND-") || n.starts_with("HEADLESS-")
    })
}

impl State {
    /// `specs = snapshot(monitors, profiles)`.
    pub fn specs(&self) -> Vec<Val> {
        snapshot(&self.monitors, &self.profiles)
    }

    /// The displays changed: their titles again.
    pub fn set_monitors(&mut self, monitors: Vec<Val>) {
        self.monitors = monitors;
        self.titles = self
            .monitors
            .iter()
            .map(|m| {
                let s = spec_from_monitor(m);
                (str_of(&s, "name"), display_name(&s))
            })
            .collect();
    }

    fn title(&self, name: &str) -> &str {
        self.titles
            .iter()
            .find(|(n, _)| n == name)
            .map_or("", |(_, t)| t.as_str())
    }
}

fn active(specs: &[Val]) -> Vec<Val> {
    specs
        .iter()
        .filter(|s| !truthy(s, "disabled"))
        .cloned()
        .collect()
}

/// `specsWith(name, patch)`: copies, that display patched.
pub fn specs_with(specs: &[Val], name: &str, patch: &Val) -> Vec<Val> {
    specs
        .iter()
        .map(|s| {
            if str_of(s, "name") == name {
                Val::spread(&[s, patch])
            } else {
                Val::spread(&[s])
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// The flows (the page's async functions, call for call)
// ---------------------------------------------------------------------------

/// What the flows read and change of the page.
#[derive(Debug, Clone, Default)]
pub struct Live {
    pub monitors: Vec<Val>,
    pub profiles: Val,
    pub last_key: String,
}

impl Live {
    fn of(st: &State) -> Live {
        Live {
            monitors: st.monitors.clone(),
            profiles: st.profiles.clone(),
            last_key: st.last_key.clone(),
        }
    }
}

/// `refresh()`: the displays again; a failure is the banner.
pub async fn refresh(api: &Api, fx: &mut Effects) -> Option<Vec<Val>> {
    match api.monitors().await {
        Ok(Value::Array(a)) => Some(a.iter().map(Val::from_value).collect()),
        Ok(_) => Some(Vec::new()),
        Err(e) => {
            fx.error(e);
            None
        }
    }
}

/// `loadProfiles()`: a missing or broken file is no profiles.
pub async fn load_profiles(api: &Api) -> Option<(Val, String)> {
    let text = api.read_config(PROFILES.into()).await.ok()?;
    let text = if text.is_empty() { "{}" } else { text.as_str() };
    let j = Val::parse(text).ok()?;
    let profiles = j.get("profiles").filter(|p| p.truthy()).cloned();
    let last = j
        .get("lastKey")
        .filter(|p| p.truthy())
        .map(Val::to_js_string);
    if profiles.is_none() && last.is_none() {
        return None;
    }
    Some((profiles.unwrap_or_else(Val::obj), last.unwrap_or_default()))
}

/// `applySpecs(list)`: every display's `hl.monitor(…)` live; never every
/// display off. False (and the banner) when it did not go.
pub async fn apply_specs(api: &Api, fx: &mut Effects, list: &[Val]) -> bool {
    if list.iter().all(|s| truthy(s, "disabled")) {
        fx.error("Not applied: that would turn off every display.");
        return false;
    }
    let stmts = list
        .iter()
        .map(|s| format!("hl.monitor({})", lua_args(s)))
        .collect();
    match api.run_evals(stmts).await {
        Ok(()) => true,
        Err(e) => {
            fx.error(e);
            false
        }
    }
}

/// `commit(list)`: the profile for this set of displays saved, monitors.lua
/// written from every profile, the shell told.
pub async fn commit(api: &Api, live: &mut Live, list: Vec<Val>) -> Result<(), String> {
    if is_virtual(&live.monitors) {
        return Ok(()); // a nested/test session must never persist
    }
    let key = key_for(&list);
    let mut profiles = Val::spread(&[&live.profiles]);
    profiles.set(key.clone(), Val::Arr(list));
    live.profiles = profiles;
    live.last_key = key;
    let doc = Val::from_pairs([
        ("version", Val::Num(1.0)),
        ("lastKey", Val::Str(live.last_key.clone())),
        ("profiles", live.profiles.clone()),
    ]);
    api.write_config(PROFILES.into(), doc.stringify(2)).await?;
    api.write_config(
        MONITORS_LUA.into(),
        monitors_lua_text(&live.profiles, &live.last_key),
    )
    .await?;
    api.poke_shell().await
}

/// What a commit changed, for the page.
fn kept(out: &mut Outcome, live: &Live) {
    out.profiles = Some((live.profiles.clone(), live.last_key.clone()));
}

pub fn open(_st: &mut State, cx: &mut Cx) -> Task<Message> {
    crate::job!(cx, ran, |api, st, fx, out| {
        let mut fx2 = Effects::default();
        let (mons, profiles) =
            ewe::iced::futures::join!(refresh(api, &mut fx2), load_profiles(api));
        fx.errors.extend(fx2.errors);
        out.data = Some(Outcome {
            monitors: mons,
            profiles,
            opened: true,
            ..Outcome::default()
        });
    })
}

/// `riskyApply(list)`: live, then 10 s to keep it — the previous settings
/// come back by themselves, so a blacked-out screen always returns.
fn risky(st: &State, cx: &Cx, list: Vec<Val>) -> Task<Message> {
    let prev = st.specs();
    crate::job!(cx, ran, |api, st, fx, out| {
        let mut o = Outcome::default();
        if apply_specs(api, fx, &list).await {
            o.revert = Some(prev);
            o.refresh_after = Some(SETTLE_MS);
        } else {
            apply_specs(api, fx, &prev).await;
        }
        out.data = Some(o);
    })
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Ran(mut r) => {
            cx.landed(&mut r);
            let mut next: Vec<Task<Message>> = Vec::new();
            if let Some(o) = r.data.take() {
                if let Some(mons) = o.monitors {
                    st.set_monitors(mons);
                }
                if let Some((p, k)) = o.profiles {
                    st.profiles = p;
                    st.last_key = k;
                }
                if let Some(v) = o.vrr {
                    st.vrr = v;
                }
                if o.opened {
                    st.loaded = true;
                    next.push(crate::job!(cx, ran, |api, st, fx, out| {
                        if let Ok(c) = api.vrr_caps().await {
                            out.data = Some(Outcome {
                                vrr: Some(if c.is_null() {
                                    Val::obj()
                                } else {
                                    Val::from_value(&c)
                                }),
                                ..Outcome::default()
                            });
                        }
                    }));
                }
                if let Some(specs) = o.revert {
                    st.revert = Some(Revert {
                        specs,
                        countdown: RevertCountdown::with_length(Instant::now(), KEEP_FOR),
                        left: KEEP_FOR.as_secs(),
                        frozen: st.freeze,
                    });
                }
                if let Some(ms) = o.refresh_after {
                    next.push(after(Duration::from_millis(ms), m(Msg::Refresh)));
                }
                if o.ws_done {
                    st.ws_busy = false;
                }
            }
            if let Some(e) = r.failed {
                // the page's handlers left these uncaught: the console only
                eprintln!("ewe-settings: displays: {e}");
            }
            Task::batch(next)
        }
        Msg::Refresh => crate::job!(cx, ran, |api, st, fx, out| {
            out.data = Some(Outcome {
                monitors: refresh(api, fx).await,
                ..Outcome::default()
            });
        }),
        Msg::Risky(name, patch) => {
            let list = specs_with(&st.specs(), &name, &patch);
            risky(st, cx, list)
        }
        Msg::Resolution(name, res) => {
            let specs = st.specs();
            let Some(s) = specs.iter().find(|s| str_of(s, "name") == name) else {
                return Task::none();
            };
            let mon = st.monitors.iter().find(|x| str_of(x, "name") == name);
            let mm = mode_map_for(mon, Some(s));
            let Some(first) = mm.rates(&res).first() else {
                return Task::none();
            };
            let (w, h) = res_size(&res);
            let patch = Val::from_pairs([
                ("mode", Val::Str(first.mode.clone())),
                (
                    "scale",
                    Val::Num(nearest_valid_scale(w, h, num(s, "scale"))),
                ),
            ]);
            let list = specs_with(&specs, &name, &patch);
            risky(st, cx, list)
        }
        Msg::Direct(name, patch) => {
            let prev = st.specs();
            let next = specs_with(&prev, &name, &patch);
            let mut live = Live::of(st);
            crate::job!(cx, ran, |api, st, fx, out| {
                let mut o = Outcome::default();
                let r = direct(api, fx, &mut live, &name, &patch, &prev, next, &mut o).await;
                out.data = Some(o);
                r?;
            })
        }
        Msg::Primary(name) => {
            let next: Vec<Val> = st
                .specs()
                .iter()
                .map(|s| {
                    let mut c = Val::spread(&[s]);
                    c.set("primary", Val::Bool(str_of(s, "name") == name));
                    c
                })
                .collect();
            let mut live = Live::of(st);
            crate::job!(cx, ran, |api, st, fx, out| {
                let r = commit(api, &mut live, next).await;
                let mut o = Outcome::default();
                kept(&mut o, &live);
                out.data = Some(o);
                r?;
                fx.applied("Primary display saved");
            })
        }
        Msg::Arrange => {
            let all = arranged(&st.specs());
            let mut live = Live::of(st);
            crate::job!(cx, ran, |api, st, fx, out| {
                let mut o = Outcome::default();
                if apply_specs(api, fx, &all).await {
                    let r = commit(api, &mut live, all).await;
                    kept(&mut o, &live);
                    out.data = Some(o.clone());
                    r?;
                    fx.applied("Layout saved");
                    o.refresh_after = Some(SETTLE_MS);
                }
                out.data = Some(o);
            })
        }
        Msg::Reset => {
            let profiles = st.profiles.clone();
            crate::job!(cx, ran, |api, st, fx, out| {
                let mut o = Outcome::default();
                let r = reset(api, fx, &profiles, &mut o).await;
                out.data = Some(o);
                r?;
            })
        }
        Msg::Workspaces(v) => {
            let mode = ws_mode(cx);
            if st.ws_busy || v == mode {
                return Task::none();
            }
            st.ws_busy = true;
            crate::job!(cx, ran, |api, st, fx, out| {
                match api
                    .set_conf("desktop.workspaces.mode".into(), json!(v))
                    .await
                {
                    Ok(()) => match api.read_prefs().await {
                        Ok(p) => {
                            st.set_prefs(p);
                            fx.applied("Saved");
                        }
                        Err(e) => fx.error(e),
                    },
                    Err(e) => fx.error(e),
                }
                out.data = Some(Outcome {
                    ws_done: true,
                    ..Outcome::default()
                });
            })
        }
        Msg::Keep => {
            st.revert = None;
            // what is actually live (read again), not what was asked for —
            // the compositor may have picked a close-enough mode
            let mut live = Live::of(st);
            crate::job!(cx, ran, |api, st, fx, out| {
                let mut o = Outcome::default();
                if let Some(mons) = refresh(api, fx).await {
                    live.monitors = mons.clone();
                    o.monitors = Some(mons);
                }
                let specs = snapshot(&live.monitors, &live.profiles);
                let r = commit(api, &mut live, specs).await;
                kept(&mut o, &live);
                out.data = Some(o);
                r?;
                fx.applied("Saved");
            })
        }
        Msg::Revert => match st.revert.take() {
            Some(rv) => crate::job!(cx, ran, |api, st, fx, out| {
                apply_specs(api, fx, &rv.specs).await;
                out.data = Some(Outcome {
                    refresh_after: Some(SETTLE_MS),
                    ..Outcome::default()
                });
            }),
            None => Task::none(),
        },
        Msg::Tick(now) => {
            let Some(rv) = st.revert.as_mut().filter(|r| !r.frozen) else {
                return Task::none();
            };
            rv.left = rv.countdown.seconds_left(now);
            if rv.countdown.is_over(now) {
                return update(st, cx, Msg::Revert);
            }
            Task::none()
        }
        Msg::DragStart(name, at) => {
            let specs = st.specs();
            let act = active(&specs);
            if act.len() < 2 || st.revert.is_some() {
                return Task::none();
            }
            let (Some(frame), Some(s)) = (
                st.drag.as_ref().map(|d| d.frame).or(st.frame.get()),
                act.iter().find(|s| str_of(s, "name") == name),
            ) else {
                return Task::none();
            };
            let (x0, y0) = (num(s, "x"), num(s, "y"));
            st.drag = Some(Drag {
                name,
                frame,
                p0: at,
                x0,
                y0,
                w: spec_w(s),
                h: spec_h(s),
                moved: false,
            });
            st.drag_xy = Some((x0, y0));
            Task::none()
        }
        Msg::DragMove(p) => {
            if let Some(d) = st.drag.as_mut() {
                let f = d.frame;
                let mut x = d.x0 + f64::from(p.x - d.p0.x) / f.k;
                let mut y = d.y0 + f64::from(p.y - d.p0.y) / f.k;
                x = (f.min_x - d.w).max(x.min(f.max_x));
                y = (f.min_y - d.h).max(y.min(f.max_y));
                if (x - d.x0).abs() + (y - d.y0).abs() > 12.0 {
                    d.moved = true;
                }
                st.drag_xy = Some((x, y));
            }
            Task::none()
        }
        Msg::DragEnd => {
            let (Some(d), xy) = (st.drag.take(), st.drag_xy.take()) else {
                return Task::none();
            };
            let Some((x, y)) = xy.filter(|_| d.moved) else {
                return Task::none();
            };
            match dropped(&st.specs(), &d, x, y) {
                Some(next) => risky(st, cx, next),
                None => Task::none(),
            }
        }
    }
}

/// `directChange(name, patch)`: VRR and 10-bit apply, then are checked —
/// Hyprland quietly ignores what the hardware cannot do, and "Applied" for a
/// no-op is how a switch ends up "not working".
#[allow(clippy::too_many_arguments)]
async fn direct(
    api: &Api,
    fx: &mut Effects,
    live: &mut Live,
    name: &str,
    patch: &Val,
    prev: &[Val],
    next: Vec<Val>,
    o: &mut Outcome,
) -> Result<(), String> {
    if !apply_specs(api, fx, &next).await {
        return Ok(());
    }
    tokio::time::sleep(VERIFY).await;
    if let Some(mons) = refresh(api, fx).await {
        live.monitors = mons.clone();
        o.monitors = Some(mons);
    }
    let took = live
        .monitors
        .iter()
        .find(|x| str_of(x, "name") == name)
        .map(spec_from_monitor)
        .is_some_and(|l| {
            patch
                .entries()
                .iter()
                .all(|(k, v)| js::string_of(l.get(k)) == v.to_js_string())
        });
    if !took {
        apply_specs(api, fx, prev).await; // withdraw it, so config and reality agree
        fx.error(format!(
            "{name}: the display did not accept this change (unsupported by the hardware)"
        ));
        o.refresh_after = Some(SETTLE_MS);
        return Ok(());
    }
    let r = commit(api, live, next).await;
    kept(o, live);
    r?;
    fx.applied("Applied");
    Ok(())
}

/// `resetDisplays()`: the escape hatch when a screen goes dark — dpms on,
/// the saved profile for what is connected, the wallpaper again.
async fn reset(api: &Api, fx: &mut Effects, profiles: &Val, o: &mut Outcome) -> Result<(), String> {
    api.dpms_on().await?;
    let mons = match refresh(api, fx).await {
        Some(m) => {
            o.monitors = Some(m.clone());
            m
        }
        None => Vec::new(),
    };
    let key = key_for(&mons.iter().map(spec_from_monitor).collect::<Vec<_>>());
    if let Some(prof) = profiles.get(&key).filter(|p| p.truthy()) {
        let list = match prof {
            Val::Arr(a) => a.clone(),
            _ => Vec::new(),
        };
        apply_specs(api, fx, &list).await;
    }
    api.wallpaper_reapply().await?;
    fx.applied("Displays reset");
    o.refresh_after = Some(RESET_MS);
    Ok(())
}

/// `autoArrange()`'s layout: the displays in use left to right, the primary
/// first (then by position), all at the top.
pub fn arranged(specs: &[Val]) -> Vec<Val> {
    let mut all: Vec<Val> = specs.iter().map(|s| Val::spread(&[s])).collect();
    let mut order: Vec<usize> = (0..all.len())
        .filter(|i| !truthy(&all[*i], "disabled"))
        .collect();
    let p = |s: &Val| if truthy(s, "primary") { 1.0 } else { 0.0 };
    order.sort_by(|a, b| {
        let (a, b) = (&all[*a], &all[*b]);
        let d = p(b) - p(a);
        let d = if d != 0.0 {
            d
        } else {
            num(a, "x") - num(b, "x")
        };
        d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut x = 0.0;
    for i in order {
        let s = &mut all[i];
        s.set("x", Val::Num(x));
        s.set("y", Val::Num(0.0));
        x += spec_w(s);
    }
    all
}

/// The Workspaces mode (`$prefs.workspacesMode`).
fn ws_mode(cx: &Cx) -> &'static str {
    if cx
        .stores
        .prefs
        .get("workspacesMode")
        .and_then(Value::as_str)
        == Some("shared")
    {
        "shared"
    } else {
        "separate"
    }
}

// ---------------------------------------------------------------------------
// The arrangement canvas
// ---------------------------------------------------------------------------

/// The canvas' scale and offset (`frameFor`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub k: f64,
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
    pub ox: f64,
    pub oy: f64,
}

/// One display on the canvas: where it is (layout units) and where it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Rect {
    pub spec: Val,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub px: f64,
    pub py: f64,
    pub pw: f64,
    pub ph: f64,
}

/// `Math.min(...xs)` / `Math.max(...xs)` (NaN wins).
fn js_min(xs: impl Iterator<Item = f64>) -> f64 {
    xs.fold(f64::INFINITY, |a, b| {
        if a.is_nan() || b.is_nan() {
            f64::NAN
        } else {
            a.min(b)
        }
    })
}
fn js_max(xs: impl Iterator<Item = f64>) -> f64 {
    xs.fold(f64::NEG_INFINITY, |a, b| {
        if a.is_nan() || b.is_nan() {
            f64::NAN
        } else {
            a.max(b)
        }
    })
}

/// `frameFor(rects, width, height)`: fit the displays in the canvas, at
/// most 0.12 px a pixel, centred.
pub fn frame_for(rects: &[(f64, f64, f64, f64)], width: f64, height: f64) -> Frame {
    let min_x = js_min(rects.iter().map(|r| r.0));
    let min_y = js_min(rects.iter().map(|r| r.1));
    let max_x = js_max(rects.iter().map(|r| r.0 + r.2));
    let max_y = js_max(rects.iter().map(|r| r.1 + r.3));
    let k = (width / (max_x - min_x).max(1.0))
        .min(height / (max_y - min_y).max(1.0))
        .min(0.12);
    Frame {
        k,
        min_x,
        min_y,
        max_x,
        max_y,
        ox: (width - (max_x - min_x) * k) / 2.0 - min_x * k,
        oy: (height - (max_y - min_y) * k) / 2.0 - min_y * k,
    }
}

/// `arrLayout(active, drag, dragXY, width, height)`.
pub fn arr_layout(
    active: &[Val],
    drag: Option<&Drag>,
    xy: Option<(f64, f64)>,
    width: f64,
    height: f64,
) -> Option<(Frame, Vec<Rect>)> {
    if active.len() < 2 {
        return None;
    }
    let mut rects: Vec<Rect> = active
        .iter()
        .map(|s| {
            let live = drag.filter(|d| d.name == str_of(s, "name")).and(xy);
            let (x, y) = live.unwrap_or((num(s, "x"), num(s, "y")));
            Rect {
                spec: s.clone(),
                x,
                y,
                w: spec_w(s),
                h: spec_h(s),
                px: 0.0,
                py: 0.0,
                pw: 0.0,
                ph: 0.0,
            }
        })
        .collect();
    let frame = match drag {
        Some(d) => d.frame,
        None => frame_for(
            &rects
                .iter()
                .map(|r| (r.x, r.y, r.w, r.h))
                .collect::<Vec<_>>(),
            width,
            height,
        ),
    };
    for r in &mut rects {
        r.px = frame.ox + r.x * frame.k;
        r.py = frame.oy + r.y * frame.k;
        r.pw = (r.w * frame.k).max(26.0);
        r.ph = (r.h * frame.k).max(20.0);
    }
    Some((frame, rects))
}

/// `alignCross(v, o, olen, dlen)`: keep the spans overlapping (at least
/// min(120, both)), magnetised to an aligned edge within 80.
pub fn align_cross(v: f64, o: f64, olen: f64, dlen: f64) -> f64 {
    let need = 120f64.min(olen).min(dlen);
    let mut a = (o - dlen + need).max(v.min(o + olen - need));
    if (a - o).abs() < 80.0 {
        a = o;
    } else if (a + dlen - (o + olen)).abs() < 80.0 {
        a = o + olen - dlen;
    }
    a
}

/// `snapRect(d, statics)`: the dropped display edge to edge against its
/// nearest neighbour (a gap between displays traps the cursor at the seam).
pub fn snap_rect(d: (f64, f64, f64, f64), statics: &[(f64, f64, f64, f64)]) -> (f64, f64) {
    let (dx, dy, dw, dh) = d;
    let mut best: Option<(f64, f64, f64)> = None;
    for &(rx, ry, rw, rh) in statics {
        let cands = [
            (rx - dw, align_cross(dy, ry, rh, dh)),
            (rx + rw, align_cross(dy, ry, rh, dh)),
            (align_cross(dx, rx, rw, dw), ry - dh),
            (align_cross(dx, rx, rw, dw), ry + rh),
        ];
        for (cx, cy) in cands {
            let dist = (cx - dx).powi(2) + (cy - dy).powi(2);
            if best.is_none_or(|b| dist < b.2) {
                best = Some((cx, cy, dist));
            }
        }
    }
    match best {
        Some((x, y, _)) => (js::round(x), js::round(y)),
        None => (js::round(dx), js::round(dy)),
    }
}

/// `endDrag()`'s new specs: snapped, normalised to a 0,0 origin; `None`
/// when the display did not move.
pub fn dropped(specs: &[Val], d: &Drag, x: f64, y: f64) -> Option<Vec<Val>> {
    let act = active(specs);
    let statics: Vec<(f64, f64, f64, f64)> = act
        .iter()
        .filter(|s| str_of(s, "name") != d.name)
        .map(|s| (num(s, "x"), num(s, "y"), spec_w(s), spec_h(s)))
        .collect();
    let (sx, sy) = snap_rect((x, y, d.w, d.h), &statics);
    let mut next: Vec<Val> = specs
        .iter()
        .map(|s| {
            let mut c = Val::spread(&[s]);
            if str_of(s, "name") == d.name {
                c.set("x", Val::Num(sx));
                c.set("y", Val::Num(sy));
            }
            c
        })
        .collect();
    let on: Vec<usize> = (0..next.len())
        .filter(|i| !truthy(&next[*i], "disabled"))
        .collect();
    let nx = js_min(on.iter().map(|i| num(&next[*i], "x")));
    let ny = js_min(on.iter().map(|i| num(&next[*i], "y")));
    for i in on {
        let s = &mut next[i];
        let (x, y) = (num(s, "x") - nx, num(s, "y") - ny);
        s.set("x", Val::Num(x));
        s.set("y", Val::Num(y));
    }
    let cur = specs.iter().find(|s| str_of(s, "name") == d.name)?;
    let moved = next.iter().find(|s| str_of(s, "name") == d.name)?;
    if num(moved, "x") == num(cur, "x") && num(moved, "y") == num(cur, "y") {
        return None;
    }
    Some(next)
}

/// The pointer on the canvas: a press on a display starts a drag; while
/// dragging, every move and the release (anywhere in the window, as the
/// page's pointer capture) go to the page.
struct Pointer {
    rects: Vec<(String, Rectangle)>,
    dragging: bool,
    enabled: bool,
}

impl canvas::Program<Message, Theme, Renderer> for Pointer {
    type State = ();

    fn update(
        &self,
        _state: &mut (),
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if self.enabled => {
                let p = cursor.position_in(bounds)?;
                let (name, _) = self.rects.iter().rev().find(|(_, r)| r.contains(p))?;
                Some(
                    Action::publish(m(Msg::DragStart(name.clone(), cursor.position()?)))
                        .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if self.dragging => {
                Some(Action::publish(m(Msg::DragMove(*position))))
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if self.dragging => {
                Some(Action::publish(m(Msg::DragEnd)).and_capture())
            }
            Event::Mouse(mouse::Event::CursorLeft) if self.dragging => {
                Some(Action::publish(m(Msg::DragEnd)))
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &(),
        _renderer: &Renderer,
        _theme: &Theme,
        _bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        Vec::new()
    }

    fn mouse_interaction(
        &self,
        _state: &(),
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.dragging {
            return mouse::Interaction::Grabbing;
        }
        match cursor.position_in(bounds) {
            Some(p) if self.enabled && self.rects.iter().any(|(_, r)| r.contains(p)) => {
                mouse::Interaction::Grab
            }
            _ => mouse::Interaction::default(),
        }
    }
}

/// `.arrange__screen`: a 2px `border-strong` edge, `surface-raised`;
/// primary: `accent-text` edge on `accent-subtle`; dragged: `shadow-float`.
fn screen_look(primary: bool, dragging: bool) -> Container<'static> {
    Container::custom(move |t: &Theme| {
        let tk = t.tokens();
        let c = &tk.color;
        container::Style {
            background: Some(bg(if primary {
                c.accent_subtle
            } else {
                c.surface_raised
            })),
            border: outline(
                if primary {
                    c.accent_text
                } else {
                    c.border_strong
                },
                tk.shape.border_2,
                tk.shape.secondary,
            ),
            shadow: if dragging {
                ewe::theme::shadow(tk.shadow.float)
            } else {
                Default::default()
            },
            text_color: Some(ewe::theme::color(c.text_primary)),
            ..Default::default()
        }
    })
}

/// The arrangement: the displays drawn to scale, the dragged one on top.
fn arrangement<'a>(st: &'a State, act: Vec<Val>) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let canvas_h = 5.0 * s.control_xl - 2.0 * (s.space_s + s.space_xs);
    let dragging = st.drag.as_ref().map(|d| d.name.clone());
    let enabled = st.revert.is_none();
    let inner = responsive(move |size: Size| {
        let s = ewe::theme::tokens().size;
        let Some((frame, rects)) = arr_layout(
            &act,
            st.drag.as_ref(),
            st.drag_xy,
            f64::from(size.width),
            f64::from(size.height),
        ) else {
            return Element::from(column![]);
        };
        st.frame.set(Some(frame));
        let mut layers = Stack::new().width(size.width).height(size.height);
        let mut order: Vec<&Rect> = rects.iter().collect();
        // the dragged display above the rest (`z-index: 10`)
        order.sort_by_key(|r| dragging.as_deref() == Some(str_of(&r.spec, "name").as_str()));
        for r in order {
            let name = str_of(&r.spec, "name");
            let is_drag = dragging.as_deref() == Some(name.as_str());
            let res = mode_res(&str_of(&r.spec, "mode"));
            let face = container(
                Column::new()
                    .push(
                        container(
                            ewe::widget::ellipsis(display_name(&r.spec))
                                .size(s.font_xs)
                                .line_height(Pixels(s.line_xs))
                                .font(ewe::font::sans(ewe::iced::font::Weight::Medium)),
                        )
                        .padding(Padding::from([0.0, s.space_xs])),
                    )
                    .push(super::startup::kit::mono_xs(res))
                    .align_x(Alignment::Center),
            )
            .center_x(r.pw as f32)
            .center_y(r.ph as f32)
            .clip(true)
            .class(screen_look(truthy(&r.spec, "primary"), is_drag));
            layers = layers.push(pin(face).x(r.px as f32).y(r.py as f32));
        }
        let pointer = Pointer {
            rects: rects
                .iter()
                .map(|r| {
                    (
                        str_of(&r.spec, "name"),
                        Rectangle::new(
                            Point::new(r.px as f32, r.py as f32),
                            Size::new(r.pw as f32, r.ph as f32),
                        ),
                    )
                })
                .collect(),
            dragging: dragging.is_some(),
            enabled,
        };
        layers = layers.push(
            canvas::Canvas::new(pointer)
                .width(Length::Fill)
                .height(Length::Fill),
        );
        layers.into()
    });
    // `.arrange` 8px in (not at the top), the canvas 12px in from that
    container(
        container(inner)
            .padding(s.space_s + s.space_xs)
            .width(Length::Fill)
            .height(canvas_h + 2.0 * (s.space_s + s.space_xs)),
    )
    .padding(Padding {
        top: 0.0,
        right: s.space_s,
        bottom: s.space_s,
        left: s.space_s,
    })
    .width(Length::Fill)
    .into()
}

// ---------------------------------------------------------------------------
// The page
// ---------------------------------------------------------------------------

/// `rotations`.
pub const ROTATIONS: [(&str, &str); 4] =
    [("0", "Normal"), ("1", "90°"), ("2", "180°"), ("3", "270°")];

/// The select's value for a spec's key (`enc(v)`: `String(v ?? "")`).
fn enc(v: Option<&Val>) -> String {
    match v {
        None | Some(Val::Null) => String::new(),
        Some(v) => v.to_js_string(),
    }
}

/// A KV row (KV.svelte, `mono`): the value in `text-secondary`, Geist Mono.
fn kv_row<'a>(k: &'a str, v: String) -> crate::parts::Row<'a> {
    let s = ewe::theme::tokens().size;
    row_of(k).trail(
        text(v)
            .size(s.font_s)
            .line_height(Pixels(s.line_s))
            .font(ewe::font::MONO)
            .wrapping(text::Wrapping::None)
            .class(TextClass::Secondary),
    )
}

fn display_group<'a>(
    st: &'a State,
    cx: &'a Cx,
    specs: &[Val],
    sp: &Val,
    first: bool,
) -> Element<'a, Message> {
    let name = str_of(sp, "name");
    let mut g = group(st.title(&name)).desc(display_desc(sp)).first(first);
    if truthy(sp, "disabled") {
        let n = name.clone();
        g = g.row(
            row_of("Turned off")
                .sub("Turn it on to use it again")
                .trail(
                    button("Turn on")
                        .size(ControlSize::Sm)
                        .on_press(m(Msg::Risky(
                            n,
                            Val::from_pairs([("disabled", Val::Bool(false))]),
                        ))),
                ),
        );
        return g.view(cx);
    }
    let mon = st.monitors.iter().find(|x| str_of(x, "name") == name);
    let mm = mode_map_for(mon, Some(sp));
    let mode = str_of(sp, "mode");
    let cur_res = mode_res(&mode);
    let res_opts: Vec<Choice> = mm
        .res_list
        .iter()
        .map(|r| Choice {
            value: r.clone(),
            label: r.replacen('x', " × ", 1),
        })
        .collect();
    let rate_opts: Vec<Choice> = mm
        .rates(&cur_res)
        .iter()
        .map(|o| Choice {
            value: o.mode.clone(),
            label: o.label.clone(),
        })
        .collect();
    let scale = num(sp, "scale");
    let scale_opts: Vec<Choice> = scale_options(&cur_res, scale)
        .into_iter()
        .map(|o| Choice {
            value: js::num(o.value),
            label: o.label,
        })
        .collect();
    let rot_opts = crate::parts::choices(&ROTATIONS);
    let n = name.clone();
    g = g.row(select_row(
        "Resolution",
        res_opts,
        &cur_res,
        false,
        move |v| m(Msg::Resolution(n.clone(), v)),
    ));
    let n = name.clone();
    g = g.row(select_row(
        "Refresh rate",
        rate_opts,
        &mode,
        false,
        move |v| {
            m(Msg::Risky(
                n.clone(),
                Val::from_pairs([("mode", Val::Str(v))]),
            ))
        },
    ));
    let n = name.clone();
    g = g.row(
        select_row(
            "Scale",
            scale_opts,
            &enc(sp.get("scale")),
            false,
            move |v| {
                m(Msg::Risky(
                    n.clone(),
                    Val::from_pairs([("scale", Val::Num(Val::Str(v).to_number()))]),
                ))
            },
        )
        .sub("Only the sizes this resolution divides into evenly"),
    );
    let n = name.clone();
    g = g.row(select_row(
        "Rotation",
        rot_opts,
        &enc(sp.get("transform")),
        false,
        move |v| {
            m(Msg::Risky(
                n.clone(),
                Val::from_pairs([("transform", Val::Num(Val::Str(v).to_number()))]),
            ))
        },
    ));
    if specs.len() > 1 {
        let mut opts = vec![Choice {
            value: String::new(),
            label: "Off".into(),
        }];
        opts.extend(
            specs
                .iter()
                .filter(|o| str_of(o, "name") != name && !truthy(o, "disabled"))
                .map(|o| Choice {
                    value: str_of(o, "name"),
                    label: display_name(o),
                }),
        );
        let n = name.clone();
        g = g.row(
            select_row("Mirror", opts, &enc(sp.get("mirror")), false, move |v| {
                m(Msg::Risky(
                    n.clone(),
                    Val::from_pairs([("mirror", Val::Str(v))]),
                ))
            })
            .sub("Show another display's picture on this one"),
        );
    }
    let vrr_ok = !st
        .vrr
        .get(&name)
        .is_some_and(|v| v.strict_eq(&Val::Bool(false)));
    let vrr = truthy(sp, "vrr");
    let n = name.clone();
    g = g.row(toggle_row(
        "Variable refresh rate",
        if vrr_ok {
            "Smoother games and video, as the display follows the frame rate"
        } else {
            "This display can't change its refresh rate on the fly"
        },
        vrr,
        !vrr_ok,
        move |_| {
            m(Msg::Direct(
                n.clone(),
                Val::from_pairs([("vrr", Val::Bool(!vrr))]),
            ))
        },
    ));
    let ten = sp
        .get("bitdepth")
        .is_some_and(|b| b.strict_eq(&Val::Num(10.0)));
    let n = name.clone();
    g = g.row(toggle_row(
        "10-bit color",
        "Smoother gradients without banding. Some apps don't handle it well.",
        ten,
        false,
        move |_| {
            m(Msg::Direct(
                n.clone(),
                Val::from_pairs([("bitdepth", Val::Num(if ten { 8.0 } else { 10.0 }))]),
            ))
        },
    ));
    let primary: Element<'a, Message> = if truthy(sp, "primary") {
        badge("Primary").tone(Tone::Accent).into()
    } else {
        button("Make primary")
            .size(ControlSize::Sm)
            .on_press(m(Msg::Primary(name.clone())))
            .into()
    };
    g = g.row(
        row_of("Primary display")
            .sub("Arranging starts from it, at the top left")
            .trail(primary),
    );
    g = g.row(kv_row(
        "Position",
        format!("{}, {}", str_of(sp, "x"), str_of(sp, "y")),
    ));
    if specs.len() > 1 {
        g = g.row(
            row_of("Turn off this display").trail(
                button("Turn off")
                    .size(ControlSize::Sm)
                    .on_press(m(Msg::Risky(
                        name,
                        Val::from_pairs([("disabled", Val::Bool(true))]),
                    ))),
            ),
        );
    }
    g.view(cx)
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let specs = st.specs();
    let act = active(&specs);
    let reset = tooltip(
        button("Reset displays").on_press(m(Msg::Reset)),
        "Wake sleeping displays and apply the saved settings again",
    );
    let action = page_action(cx, "Reset displays", reset);
    let mut blocks: Vec<Element<'a, Message>> = Vec::new();
    if !st.loaded {
        blocks.push(
            group("Displays")
                .first(true)
                .row(row_of("").sub("Reading the displays…"))
                .view(cx),
        );
    } else if specs.is_empty() {
        blocks.push(
            group("Displays")
                .first(true)
                .block(empty(
                    "monitor",
                    "No displays reported",
                    "The desktop didn't list any. Check that you're signed in to ewe.",
                    None,
                ))
                .view(cx),
        );
    }
    if st.loaded && act.len() > 1 {
        blocks.push(
            group("Arrangement")
                .first(blocks.is_empty())
                .desc("Drag a display to the side it sits on. Each set of displays keeps its own settings.")
                .action(
                    button("Arrange side by side")
                        .size(ControlSize::Sm)
                        .on_press(m(Msg::Arrange)),
                )
                .setting("Arrangement", arrangement(st, act.clone()))
                .view(cx),
        );
        let mode = ws_mode(cx);
        blocks.push(
            group("Workspaces")
                .row(
                    row_of("Separate or shared")
                        .setting("Workspaces")
                        .sub(if mode == "shared" {
                            "One set across every display. Switching one switches all of them."
                        } else {
                            "Every display has its own. Switching changes only the display you're on."
                        })
                        .trail(seg(
                            vec![("separate", "Separate"), ("shared", "Shared")],
                            mode,
                            st.ws_busy,
                            |v| m(Msg::Workspaces(v)),
                        )),
                )
                .view(cx),
        );
    }
    // the displays in use first, the turned-off ones after them
    let ordered: Vec<&Val> = specs
        .iter()
        .filter(|s| !truthy(s, "disabled"))
        .chain(specs.iter().filter(|s| truthy(s, "disabled")))
        .collect();
    for sp in ordered {
        let first = blocks.is_empty();
        blocks.push(display_group(st, cx, &specs, sp, first));
    }
    page(
        cx,
        "Displays",
        "Resolution, refresh rate, scale and where each display sits.",
        Some(action),
        blocks,
    )
}

/// "Keep these display settings?" — the question is the decision, the
/// primary action repeats its verb, and doing nothing (Esc, the timer)
/// brings the previous settings back. A click outside does nothing.
fn keep_dialog<'a>(rv: &Revert) -> Dialog<'a, Message> {
    dialog("Keep these display settings?")
        .icon("monitor")
        .description(format!(
            "The previous settings come back in {}\u{a0}s.",
            rv.left
        ))
        .action("Revert", m(Msg::Revert))
        .primary_action("Keep settings", m(Msg::Keep))
        .on_close(m(Msg::Revert))
}

pub fn layers<'a>(st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    Layers {
        sheet: None,
        dialog: st.revert.as_ref().map(keep_dialog),
    }
}

pub fn subscription(st: &State, _cx: &Cx) -> Subscription<Message> {
    match &st.revert {
        // one tick a second while it counts
        Some(rv) if !rv.frozen => rv.countdown.subscription().map(|t| m(Msg::Tick(t))),
        _ => Subscription::none(),
    }
}

/// dev-mock.html's eDP-1 (BOE) and DP-1 (Dell), as `mon(…)` builds them.
fn mon(name: &str, w: u32, h: u32, x: u32, scale: f64, desc: &str, disabled: bool) -> Val {
    Val::from_value(
        &json!({ "name": name, "description": desc, "width": w, "height": h, "refreshRate": 120, "x": x, "y": 0,
        "scale": scale, "transform": 0, "vrr": false, "currentFormat": "XRGB8888", "disabled": disabled,
        "mirrorOf": "none", "availableModes": [format!("{w}x{h}@120.00Hz"), format!("{w}x{h}@60.00Hz"), "1920x1080@60.00Hz"] }),
    )
}

/// The reference scenes (mock-shots.sh). The demo answers hyprctl with the
/// two displays, so the scenes with other displays set them as the page
/// would have read them.
pub fn scene(st: &mut State, cx: &mut Cx, scene: &str) -> Task<Message> {
    let edp = || mon("eDP-1", 2880, 1800, 0, 2.0, "BOE NE160QDM", false);
    match scene {
        "displays-end" => crate::demo::scroll_end(),
        "displays-revert" => {
            // Turn off on the built-in display (the first Turn off), the
            // countdown held at 10 s
            st.freeze = true;
            update(
                st,
                cx,
                Msg::Risky(
                    "eDP-1".into(),
                    Val::from_pairs([("disabled", Val::Bool(true))]),
                ),
            )
        }
        "displays-one" => {
            st.set_monitors(vec![edp()]);
            Task::none()
        }
        "displays-off" => {
            st.set_monitors(vec![
                edp(),
                mon("DP-1", 2560, 1440, 1440, 1.0, "Dell U2724D", true),
            ]);
            Task::done(Message::Nothing).chain(crate::demo::scroll_end())
        }
        "displays-loading" => {
            st.loaded = false;
            st.set_monitors(Vec::new());
            Task::none()
        }
        "displays-empty" => {
            st.set_monitors(Vec::new());
            Task::none()
        }
        _ => Task::none(),
    }
}

/// dev-mock.html's answers this page owns (None: not this page's command).
pub fn demo(
    _d: &crate::demo::Demo,
    cmd: &str,
    _args: &serde_json::Value,
) -> Option<Result<serde_json::Value, String>> {
    match cmd {
        "vrr_caps" => Some(Ok(json!({ "eDP-1": false, "DP-1": true }))),
        _ => None,
    }
}

/// What a `--shot` scene changes in the demo's answers for this page.
pub fn demo_scene(_d: &mut crate::demo::Demo, _scene: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(v: serde_json::Value) -> Val {
        Val::from_value(&v)
    }

    #[test]
    fn the_mock_displays_frame_like_the_page() {
        // eDP-1 1440×900 at 0,0 and DP-1 2560×1440 at 1440,0 in a 670×176
        // canvas: k = 0.12, centred
        let f = frame_for(
            &[(0.0, 0.0, 1440.0, 900.0), (1440.0, 0.0, 2560.0, 1440.0)],
            670.0,
            176.0,
        );
        assert_eq!(f.k, 0.12);
        assert!((f.ox - 95.0).abs() < 1e-9);
        assert!((f.oy - 1.6).abs() < 1e-9);
    }

    #[test]
    fn a_drop_snaps_edge_to_edge_and_normalises() {
        let specs = vec![
            spec(
                json!({ "desc": "A", "name": "eDP-1", "mode": "2880x1800@120.00", "x": 0, "y": 0, "scale": 2, "transform": 0, "disabled": false, "primary": true }),
            ),
            spec(
                json!({ "desc": "B", "name": "DP-1", "mode": "2560x1440@120.00", "x": 1440, "y": 0, "scale": 1, "transform": 0, "disabled": false }),
            ),
        ];
        let d = Drag {
            name: "DP-1".into(),
            frame: frame_for(
                &[(0.0, 0.0, 1440.0, 900.0), (1440.0, 0.0, 2560.0, 1440.0)],
                670.0,
                176.0,
            ),
            p0: Point::ORIGIN,
            x0: 1440.0,
            y0: 0.0,
            w: 2560.0,
            h: 1440.0,
            moved: true,
        };
        // dropped to the left, a little low: it snaps to eDP-1's left edge,
        // its top magnetised to the top, then everything moves to 0,0
        let next = dropped(&specs, &d, -2500.0, 60.0).unwrap();
        assert_eq!(num(&next[1], "x"), 0.0);
        assert_eq!(num(&next[1], "y"), 0.0);
        assert_eq!(num(&next[0], "x"), 2560.0);
        // let go where it was: nothing to apply
        assert!(dropped(&specs, &d, 1450.0, 10.0).is_none());
        assert_eq!(align_cross(500.0, 0.0, 900.0, 1440.0), 500.0);
        assert_eq!(align_cross(60.0, 0.0, 900.0, 1440.0), 0.0, "magnetised");
        assert_eq!(
            align_cross(-480.0, 0.0, 900.0, 1440.0),
            -540.0,
            "bottoms aligned"
        );
    }

    #[test]
    fn arranging_puts_the_primary_first() {
        let specs = vec![
            spec(
                json!({ "name": "eDP-1", "mode": "2880x1800@120.00", "x": 0, "y": 0, "scale": 2, "primary": false }),
            ),
            spec(
                json!({ "name": "DP-1", "mode": "2560x1440@120.00", "x": 1440, "y": 300, "scale": 1, "primary": true }),
            ),
            spec(
                json!({ "name": "DP-2", "mode": "1920x1080@60.00", "x": 9, "y": 9, "scale": 1, "disabled": true }),
            ),
        ];
        let a = arranged(&specs);
        assert_eq!((num(&a[1], "x"), num(&a[1], "y")), (0.0, 0.0));
        assert_eq!((num(&a[0], "x"), num(&a[0], "y")), (2560.0, 0.0));
        assert_eq!((num(&a[2], "x"), num(&a[2], "y")), (9.0, 9.0));
    }

    #[test]
    fn names_and_descriptions() {
        let edp = spec(json!({ "desc": "BOE NE160QDM", "name": "eDP-1" }));
        assert_eq!(display_name(&edp), "Built-in display");
        assert_eq!(display_desc(&edp), "eDP-1 · BOE NE160QDM");
        let dp = spec(json!({ "desc": "Dell U2724D", "name": "DP-1" }));
        assert_eq!(display_name(&dp), "Dell U2724D");
        assert_eq!(display_desc(&dp), "DP-1");
        assert!(is_virtual(&[spec(json!({ "name": "HEADLESS-2" }))]));
        assert!(!is_virtual(&[dp]));
    }
}
