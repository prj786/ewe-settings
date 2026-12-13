//! Time and place (TimePlace.svelte): the clock (ticking every 5 s, written
//! the way the Formats region writes it) and network time; the time zone —
//! automatic, or a Region and a Zone picked by hand; and the Formats region
//! (dates, times, numbers, money, measurement and paper: `LC_TIME` & co.),
//! picked in a sheet where every region is written its own way.
//!
//! Reads: `time_info`, `formats_info`, `list_timezones` (on open),
//! `locale_info` (the sheet's regions, once). Writes: `set_timezone`,
//! `set_auto_timezone`, `set_ntp`, `set_formats` — each through pkexec or a
//! polkit-checked daemon, never in the demo. The shots' clock is pinned
//! (`intl::now(cx.demo)`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use ewe::prelude::*;
use ewe::widget::{Sheet, button, sheet};
use serde_json::Value;

use super::system::intl::{self, Moment};
use super::{Layers, PageMsg};
use crate::app::{Message, after};
use crate::cx::{Cx, Ran};
use crate::parts::{
    Choice, Pick, group, kv, note, page, pick_field_id, pick_list, row_of, select_row, toggle_row,
    words,
};

/// A row of one of the page's pick lists, before it is drawn: what it
/// picks (`id`), its words, whether it is the one in use.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub trail: String,
    pub selected: bool,
}

impl Item {
    /// The pick list's row, sending `on(id)` (nothing while `busy`).
    pub fn pick(self, busy: bool, on: impl Fn(String) -> Message) -> Pick {
        Pick::new(self.title, on(self.id))
            .trail(self.trail)
            .selected(self.selected)
            .busy(busy)
    }
}

/// A region the Formats sheet offers (`locale_info().choices`).
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub code: String,
    pub label: String,
    pub generated: bool,
}

/// The examples written at one minute, by (code, short).
type Examples = (Option<Moment>, HashMap<(String, bool), String>);

#[derive(Default)]
pub struct State {
    /// `time_info`: `{ timezone, auto, ntp, ntpSynced }`.
    pub info: Option<Value>,
    pub zones: Vec<String>,
    /// The Region list's pick while the zone is set by hand ("" = the zone's).
    pub picked_region: String,
    /// `formats_info`: `{ lang, langLabel, formats, formatsLabel, mixed }`.
    pub fmt: Option<Value>,
    /// The sheet's regions (read once).
    pub fmt_regions: Option<Vec<Region>>,
    pub fmt_query: String,
    pub show_fmt: bool,
    pub fmt_busy: bool,
    /// The clock (the page's `now`).
    pub now: Option<Moment>,
    /// The newest `time_info` / `formats_info` read.
    info_seq: u64,
    fmt_seq: u64,
    /// The regions' examples at the minute they were written for (a view
    /// runs on every redraw; ICU's formatters are built once a minute).
    examples: RefCell<Examples>,
    /// The clock's words for (tag, moment) and the week's start for a code:
    /// ICU's formatters are built once per locale and moment, not per frame.
    clock: RefCell<Option<(String, Moment, String)>>,
    week: RefCell<Option<(String, String)>>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Info(u64, Result<Value, String>),
    Zones(Result<Vec<String>, String>),
    Formats(u64, Result<Value, String>),
    Regions(Result<Value, String>),
    Tick,
    /// Read the zone again (after a write).
    Refresh,
    PickRegion(String),
    SetZone(String),
    ToggleAuto,
    ToggleNtp,
    /// A zone / NTP write came back; `Some(ms)`: read again that much later
    /// as well (automatic on: the detection takes a while).
    Wrote(Box<Ran>, Option<u64>),
    OpenFormats,
    CloseFormats,
    FmtQuery(String),
    /// The sheet's row picked: the region's code ("" = the display language's).
    PickFormats(String),
    FormatsSet(Box<Ran>),
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Time(msg))
}

/// `cityName(z)`: "America/Argentina/Buenos_Aires" → "Argentina/Buenos Aires",
/// "UTC" → "UTC".
pub fn city_name(z: &str) -> String {
    let city = z
        .split('/')
        .skip(1)
        .collect::<Vec<_>>()
        .join("/")
        .replace('_', " ");
    if city.is_empty() { z.to_string() } else { city }
}

/// The region of a zone ("Asia/Tbilisi" → "Asia").
fn region_of(z: &str) -> &str {
    z.split('/').next().unwrap_or("")
}

fn str_of<'v>(v: &'v Value, k: &str) -> &'v str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// `x ?? d` for a boolean answer.
fn flag(v: Option<&Value>, k: &str, d: bool) -> bool {
    match v.and_then(|v| v.get(k)) {
        None | Some(Value::Null) => d,
        Some(x) => settings_core::js::Val::from_value(x).truthy(),
    }
}

impl State {
    /// `example(code, now, short)`, remembered for the minute.
    fn example(&self, code: &str, now: Moment, short: bool, default: &str) -> String {
        let mut memo = self.examples.borrow_mut();
        let minute = Moment { second: 0, ..now };
        if memo.0 != Some(minute) {
            *memo = (Some(minute), HashMap::new());
        }
        memo.1
            .entry((code.to_string(), short))
            .or_insert_with(|| intl::example(code, minute, short, default))
            .clone()
    }

    /// "date, time" as the region writes it, remembered for the moment.
    fn clock_text(&self, now: Moment, tag: &str) -> String {
        let mut memo = self.clock.borrow_mut();
        if let Some((t, at, words)) = memo.as_ref()
            && t == tag
            && *at == now
        {
            return words.clone();
        }
        let words = format!(
            "{}, {}",
            intl::date_text(now, tag),
            intl::time_text(now, tag)
        );
        *memo = Some((tag.to_string(), now, words.clone()));
        words
    }

    /// The week's first day for `code`, remembered.
    fn week_of(&self, code: &str) -> String {
        let mut memo = self.week.borrow_mut();
        if let Some((c, w)) = memo.as_ref()
            && c == code
        {
            return w.clone();
        }
        let w = intl::week_start(code);
        *memo = Some((code.to_string(), w.clone()));
        w
    }

    fn auto(&self) -> bool {
        flag(self.info.as_ref(), "auto", true)
    }

    /// `regions`: every zone's region, once, in the zones' order.
    pub fn regions(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for z in &self.zones {
            let r = region_of(z);
            if !out.iter().any(|x| x == r) {
                out.push(r.to_string());
            }
        }
        out
    }

    /// `curRegion`: the Region list's pick, else the zone's region ("UTC").
    pub fn cur_region(&self) -> String {
        if !self.picked_region.is_empty() {
            return self.picked_region.clone();
        }
        let tz = self
            .info
            .as_ref()
            .map(|i| str_of(i, "timezone"))
            .unwrap_or("");
        region_of(if tz.is_empty() { "UTC" } else { tz }).to_string()
    }

    /// `zoneText`: "Tbilisi (Asia)", "—" before the answer.
    pub fn zone_text(&self) -> String {
        let tz = self
            .info
            .as_ref()
            .map(|i| str_of(i, "timezone"))
            .unwrap_or("");
        if tz.is_empty() {
            return "—".into();
        }
        format!("{} ({})", city_name(tz), region_of(tz))
    }

    /// `fmtCode`: the Formats region, else the display language.
    fn fmt_code(&self) -> String {
        self.fmt.as_ref().map_or_else(String::new, |f| {
            let formats = str_of(f, "formats");
            if formats.is_empty() {
                str_of(f, "lang").to_string()
            } else {
                formats.to_string()
            }
        })
    }

    /// `fmtCandidates`: "Same as the display language" (only while nothing
    /// is typed), then the regions the query finds, at most 60, each written
    /// its own way.
    pub fn fmt_candidates(&self, now: Moment, default: &str) -> Vec<Item> {
        let q = self.fmt_query.trim().to_lowercase();
        let lang = self.fmt.as_ref().map_or("", |f| str_of(f, "lang"));
        let formats = self.fmt.as_ref().map_or("", |f| str_of(f, "formats"));
        let mut out = Vec::new();
        if q.is_empty() {
            out.push(Item {
                id: String::new(),
                title: "Same as the display language".into(),
                trail: if lang.is_empty() {
                    String::new()
                } else {
                    self.example(lang, now, true, default)
                },
                selected: self.fmt.is_some() && formats.is_empty(),
            });
        }
        for c in self
            .fmt_regions
            .iter()
            .flatten()
            .filter(|c| {
                q.is_empty()
                    || c.label.to_lowercase().contains(&q)
                    || c.code.to_lowercase().contains(&q)
            })
            .take(60)
        {
            out.push(Item {
                id: c.code.clone(),
                title: c.label.clone(),
                trail: self.example(&c.code, now, true, default),
                selected: self.fmt.is_some() && formats == c.code,
            });
        }
        out
    }
}

fn read_info(st: &mut State, cx: &Cx) -> Task<Message> {
    st.info_seq += 1;
    let seq = st.info_seq;
    let api = cx.api.clone();
    Task::perform(async move { api.time_info().await }, move |r| {
        m(Msg::Info(seq, r))
    })
}

fn read_formats(st: &mut State, cx: &Cx) -> Task<Message> {
    st.fmt_seq += 1;
    let seq = st.fmt_seq;
    let api = cx.api.clone();
    Task::perform(async move { api.formats_info().await }, move |r| {
        m(Msg::Formats(seq, r))
    })
}

pub fn open(st: &mut State, cx: &mut Cx) -> Task<Message> {
    st.now = Some(intl::now(cx.demo));
    let info = read_info(st, cx);
    let formats = read_formats(st, cx);
    let api = cx.api.clone();
    let zones = Task::perform(async move { api.list_timezones().await }, |r| {
        m(Msg::Zones(r))
    });
    Task::batch([info, formats, zones])
}

/// A write of the zone's (`setZone`, `toggleAuto`, `toggleNtp`).
#[derive(Debug, Clone)]
enum Write {
    Zone(String),
    Auto(bool),
    Ntp(bool),
}

/// The write through the back end, its toast, then the zone read again
/// 400 ms on — and 9 s on as well when automatic turned on (the detection
/// over two providers takes a while).
fn write(cx: &Cx, w: Write) -> Task<Message> {
    let also = matches!(w, Write::Auto(true)).then_some(9000);
    crate::job!(
        cx,
        move |r| m(Msg::Wrote(Box::new(r), also)),
        |api, st, fx, out| {
            let said = match w {
                Write::Zone(z) => {
                    api.set_timezone(z.clone()).await?;
                    format!("Time zone set to {}", city_name(&z))
                }
                Write::Auto(on) => {
                    api.set_auto_timezone(on).await?;
                    if on {
                        "Automatic time zone on. Finding where you are…".to_string()
                    } else {
                        "Time zone kept as it is".to_string()
                    }
                }
                Write::Ntp(on) => {
                    api.set_ntp(on).await?;
                    if on {
                        "Network time on"
                    } else {
                        "Network time off"
                    }
                    .to_string()
                }
            };
            fx.applied(said);
        }
    )
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Info(seq, r) => {
            if seq == st.info_seq {
                match r {
                    Ok(v) => st.info = Some(v),
                    Err(e) => cx.fail(e),
                }
            }
            Task::none()
        }
        Msg::Zones(r) => {
            match r {
                Ok(z) => st.zones = z,
                Err(e) => cx.fail(e),
            }
            Task::none()
        }
        Msg::Formats(seq, r) => {
            if seq == st.fmt_seq {
                match r {
                    Ok(v) => st.fmt = Some(v),
                    Err(e) => cx.fail(e),
                }
            }
            Task::none()
        }
        Msg::Regions(r) => {
            match r {
                Ok(v) => {
                    let list = v["choices"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|c| Region {
                            code: str_of(c, "code").to_string(),
                            label: str_of(c, "label").to_string(),
                            generated: c["generated"].as_bool().unwrap_or(false),
                        })
                        .collect();
                    st.fmt_regions = Some(list);
                }
                Err(e) => cx.fail(e),
            }
            Task::none()
        }
        Msg::Tick => {
            st.now = Some(intl::now(cx.demo));
            Task::none()
        }
        Msg::Refresh => read_info(st, cx),
        Msg::PickRegion(r) => {
            st.picked_region = r;
            Task::none()
        }
        Msg::SetZone(z) => write(cx, Write::Zone(z)),
        Msg::ToggleAuto => {
            let on = !st.auto();
            st.picked_region.clear();
            write(cx, Write::Auto(on))
        }
        Msg::ToggleNtp => write(cx, Write::Ntp(!flag(st.info.as_ref(), "ntp", true))),
        Msg::Wrote(mut r, also) => {
            cx.landed(&mut r);
            if let Some(e) = r.failed {
                cx.fail(e);
                return Task::none();
            }
            let soon = after(Duration::from_millis(400), m(Msg::Refresh)); // ewe-lint: allow — the page's setTimeout(refresh, 400)
            match also {
                Some(ms) => Task::batch([
                    soon,
                    after(Duration::from_millis(ms), m(Msg::Refresh)), // ewe-lint: allow — the detection's 9 s
                ]),
                None => soon,
            }
        }
        Msg::OpenFormats => {
            st.fmt_query.clear();
            st.show_fmt = true;
            let focus = ewe::focus::to(pick_field_id());
            if st.fmt_regions.is_some() {
                return focus;
            }
            let api = cx.api.clone();
            let load = Task::perform(async move { api.locale_info().await }, |r| {
                m(Msg::Regions(r))
            });
            Task::batch([focus, load])
        }
        Msg::CloseFormats => {
            st.show_fmt = false;
            st.fmt_query.clear();
            Task::none()
        }
        Msg::FmtQuery(q) => {
            st.fmt_query = q;
            Task::none()
        }
        Msg::PickFormats(code) => {
            if st.fmt_busy {
                return Task::none();
            }
            let (formats, mixed) = st.fmt.as_ref().map_or(("", false), |f| {
                (str_of(f, "formats"), flag(Some(f), "mixed", false))
            });
            if st.fmt.is_some() && code == formats && !mixed {
                st.show_fmt = false;
                return Task::none();
            }
            let region = st
                .fmt_regions
                .iter()
                .flatten()
                .find(|c| !code.is_empty() && c.code == code)
                .cloned();
            st.fmt_busy = true;
            if let Some(c) = region.as_ref().filter(|c| !c.generated) {
                cx.say(
                    format!("Preparing {}…", c.label),
                    settings_core::flow::Tone::Success,
                );
            }
            let label = region.map(|c| c.label).unwrap_or_default();
            crate::job!(
                cx,
                |r| m(Msg::FormatsSet(Box::new(r))),
                |api, st, fx, out| {
                    api.set_formats(code.clone()).await?;
                    fx.applied(if code.is_empty() {
                        "Formats follow the language. Applies after you sign out.".to_string()
                    } else {
                        format!("Formats of {label}. Applies after you sign out.")
                    });
                }
            )
        }
        Msg::FormatsSet(mut r) => {
            st.fmt_busy = false;
            cx.landed(&mut r);
            if let Some(e) = r.failed {
                cx.fail(e);
                return Task::none();
            }
            st.show_fmt = false;
            st.fmt_query.clear();
            read_formats(st, cx)
        }
    }
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let now = st.now.unwrap_or_else(|| intl::now(cx.demo));
    let default = intl::default_tag(cx.demo);
    let (lang, formats) = st
        .fmt
        .as_ref()
        .map_or(("", ""), |f| (str_of(f, "lang"), str_of(f, "formats")));
    let tag = intl::formats_tag(formats, lang, &default);
    let info = st.info.as_ref();
    let ntp = flag(info, "ntp", true);
    let synced = flag(info, "ntpSynced", false);
    let clock = group("Clock")
        .first(cx.shell_up)
        .row(kv("Date and time", st.clock_text(now, &tag)))
        .row(toggle_row(
            "Network time",
            if ntp {
                if synced {
                    "Keeps the clock right. In sync."
                } else {
                    "Keeps the clock right. Syncing…"
                }
            } else {
                "Keeps the clock right over the internet"
            },
            ntp,
            false,
            |_| m(Msg::ToggleNtp),
        ));

    let auto = st.auto();
    let mut zone = group("Time zone")
        .desc("A zone you pick yourself stays until you turn automatic back on.")
        .row(toggle_row(
            "Set the time zone automatically",
            "From where your network is, each time you connect. A VPN pauses it.",
            auto,
            false,
            |_| m(Msg::ToggleAuto),
        ));
    if auto {
        zone = zone.row(kv("Time zone", st.zone_text()));
    } else {
        let cur = st.cur_region();
        let regions: Vec<Choice> = st
            .regions()
            .into_iter()
            .map(|r| Choice {
                value: r.clone(),
                label: r,
            })
            .collect();
        let zones: Vec<Choice> = st
            .zones
            .iter()
            .filter(|z| region_of(z) == cur)
            .map(|z| Choice {
                value: z.clone(),
                label: city_name(z),
            })
            .collect();
        let tz = info.map(|i| str_of(i, "timezone")).unwrap_or("");
        zone = zone
            .row(select_row("Region", regions, &cur, false, |r| {
                m(Msg::PickRegion(r))
            }))
            .row(select_row("Zone", zones, tz, false, |z| m(Msg::SetZone(z))));
    }

    let mixed = flag(st.fmt.as_ref(), "mixed", false);
    let shown = match &st.fmt {
        None => "…".to_string(),
        Some(f) => [str_of(f, "formatsLabel"), str_of(f, "langLabel")]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or("Not set")
            .to_string(),
    };
    let mut fmts = group("Formats")
        .desc("Dates, times, numbers and measurements. Applies after you sign out.")
        .row(
            row_of("Region")
                .sub(if mixed {
                    "Set by hand. Pick one to put them in step."
                } else if !formats.is_empty() {
                    ""
                } else {
                    "Same as the display language"
                })
                .trail(words(shown))
                .trail(
                    button("Change…")
                        .size(ControlSize::Sm)
                        .on_press(m(Msg::OpenFormats)),
                ),
        );
    let code = st.fmt_code();
    if !code.is_empty() {
        fmts = fmts.row(kv("Example", st.example(&code, now, false, &default)));
        let week = st.week_of(&code);
        if !week.is_empty() {
            fmts = fmts.row(kv("Calendar", week));
        }
    }
    page(
        cx,
        "Time and place",
        "The clock, the time zone and how dates and numbers are written.",
        None,
        vec![clock.view(cx), zone.view(cx), fmts.view(cx)],
    )
}

pub fn layers<'a>(st: &'a State, cx: &'a Cx) -> Layers<'a> {
    Layers {
        sheet: st.show_fmt.then(|| formats_sheet(st, cx)),
        dialog: None,
    }
}

/// Pick the formats' region in a sheet.
fn formats_sheet<'a>(st: &'a State, cx: &'a Cx) -> Sheet<'a, Message> {
    let now = st.now.unwrap_or_else(|| intl::now(cx.demo));
    let items = st.fmt_candidates(now, &intl::default_tag(cx.demo));
    sheet("Formats")
        .on_close(m(Msg::CloseFormats))
        .push(pick_list(
            &st.fmt_query,
            "Search regions",
            "Nothing to pick from.",
            items
                .into_iter()
                .map(|it| it.pick(st.fmt_busy, |id| m(Msg::PickFormats(id))))
                .collect(),
            |q| m(Msg::FmtQuery(q)),
            m(Msg::FmtQuery(String::new())),
        ))
        .push(note(
            "Regions are written in their own way, as apps will show them. One that is not set up yet is prepared first and asks for your password.",
        ))
}

pub fn subscription(_st: &State, _cx: &Cx) -> Subscription<Message> {
    ewe::iced::time::every(Duration::from_secs(5)).map(|_| m(Msg::Tick)) // ewe-lint: allow — the page's 5 s clock
}

/// The reference scenes: the page as it opens; `time-manual` (the demo
/// answers `auto: false`); the Formats sheet, and searched for "ger".
pub fn scene(st: &mut State, cx: &mut Cx, scene: &str) -> Task<Message> {
    match scene {
        "time-formats" => update(st, cx, Msg::OpenFormats),
        "time-formats-search" => {
            let t = update(st, cx, Msg::OpenFormats);
            st.fmt_query = "ger".into();
            t
        }
        _ => Task::none(),
    }
}

/// dev-mock.html's answers: the zone, the zones, the regions, the formats.
pub fn demo(d: &crate::demo::Demo, cmd: &str, _args: &Value) -> Option<Result<Value, String>> {
    use serde_json::json;
    let ka = d.extra.contains_key("lang_ka");
    Some(Ok(match cmd {
        "time_info" => json!({ "timezone": "Asia/Tbilisi",
            "auto": !d.extra.contains_key("manual_zone"), "ntp": true, "ntpSynced": true }),
        "list_timezones" => json!([
            "Asia/Tbilisi",
            "Asia/Tokyo",
            "Europe/Berlin",
            "Europe/London",
            "America/New_York"
        ]),
        "formats_info" => {
            if ka {
                json!({ "lang": "ka_GE.UTF-8", "langLabel": "Georgian (Georgia)", "formats": "de_DE.UTF-8",
                    "formatsLabel": "German (Germany)", "mixed": false })
            } else {
                json!({ "lang": "en_US.UTF-8", "langLabel": "English (United States)", "formats": "en_GB.UTF-8",
                    "formatsLabel": "English (United Kingdom)", "mixed": false })
            }
        }
        "locale_info" => {
            let choices: Vec<Value> = [
                ("en_US.UTF-8", "English (United States)", true),
                ("en_GB.UTF-8", "English (United Kingdom)", true),
                ("de_DE.UTF-8", "German (Germany)", true),
                ("ka_GE.UTF-8", "Georgian (Georgia)", ka),
                ("fr_FR.UTF-8", "French (France)", false),
                ("ja_JP.UTF-8", "Japanese (Japan)", false),
                ("ar_EG.UTF-8", "Arabic (Egypt)", false),
                ("ru_RU.UTF-8", "Russian (Russia)", false),
            ]
            .into_iter()
            .map(|(code, label, generated)| json!({ "code": code, "label": label, "generated": generated }))
            .collect();
            json!({
                "current": if ka { "ka_GE.UTF-8" } else { "en_US.UTF-8" },
                "currentLabel": if ka { "Georgian (Georgia)" } else { "English (United States)" },
                "generated": true,
                "choices": choices,
            })
        }
        "set_timezone" | "set_auto_timezone" | "set_ntp" | "set_formats" => Value::Null,
        _ => return None,
    }))
}

/// `time-manual`: the zone was picked by hand.
pub fn demo_scene(d: &mut crate::demo::Demo, scene: &str) {
    if scene == "time-manual" {
        d.extra.insert("manual_zone".into(), Value::Bool(true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_by_city_and_region() {
        assert_eq!(city_name("Asia/Tbilisi"), "Tbilisi");
        assert_eq!(
            city_name("America/Argentina/Buenos_Aires"),
            "Argentina/Buenos Aires"
        );
        assert_eq!(city_name("UTC"), "UTC");
        let st = State {
            zones: vec![
                "Asia/Tbilisi".into(),
                "Asia/Tokyo".into(),
                "Europe/Berlin".into(),
                "UTC".into(),
            ],
            info: Some(serde_json::json!({ "timezone": "Asia/Tbilisi", "auto": false })),
            ..State::default()
        };
        assert_eq!(st.regions(), ["Asia", "Europe", "UTC"]);
        assert_eq!(st.cur_region(), "Asia");
        assert_eq!(st.zone_text(), "Tbilisi (Asia)");
        assert!(!st.auto());
        assert_eq!(State::default().cur_region(), "UTC");
        assert_eq!(State::default().zone_text(), "—");
        assert!(State::default().auto());
    }

    #[test]
    fn the_formats_sheet_lists_regions_their_own_way() {
        let mut st = State {
            fmt: Some(serde_json::json!({ "lang": "en_US.UTF-8", "formats": "en_GB.UTF-8" })),
            fmt_regions: Some(vec![
                Region {
                    code: "en_GB.UTF-8".into(),
                    label: "English (United Kingdom)".into(),
                    generated: true,
                },
                Region {
                    code: "de_DE.UTF-8".into(),
                    label: "German (Germany)".into(),
                    generated: true,
                },
            ]),
            ..State::default()
        };
        let c = st.fmt_candidates(intl::DEMO_NOW, "en-US");
        assert_eq!(c.len(), 3);
        assert_eq!(c[0].title, "Same as the display language");
        assert!(!c[0].selected);
        assert!(c[1].selected);
        assert_eq!(c[2].trail, "13.12.26 · 10:30");
        st.fmt_query = "ger".into();
        let c = st.fmt_candidates(intl::DEMO_NOW, "en-US");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].title, "German (Germany)");
        // by code too
        st.fmt_query = "en_g".into();
        assert_eq!(
            st.fmt_candidates(intl::DEMO_NOW, "en-US")[0].id,
            "en_GB.UTF-8"
        );
    }
}
