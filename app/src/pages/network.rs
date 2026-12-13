//! Network (Network.svelte, ewe Settings 0.27.1): Wi-Fi (the networks
//! nearby, a password typed right under the one being joined), the wired
//! port, the active connections, the saved networks (each opens the
//! connection-details sheet, [`details`]), the VPNs (with their inline
//! credentials and the Add a VPN sheet, [`vpn`]), this computer's name on
//! the network, and the SSH hosts of `~/.ssh/config`.
//!
//! Everything is NetworkManager's (`nmcli` in settings-core), read every 8 s
//! while the page is shown — a cable plugged in or a Wi-Fi that drops shows
//! up by itself — and again a moment after each change. Only the newest
//! answer of a reading lands. Passwords and VPN secrets go to nmcli alone,
//! never to ewe.conf; the page's copies are [`look::Secret`]s.

pub mod details;
pub mod look;
pub mod scroll;
pub mod vpn;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use ewe::iced::widget::{Column, button as iced_button, container, row};
use ewe::iced::{Pixels, widget::Id};
use ewe::prelude::*;
use ewe::theme::Text as TextClass;
use ewe::widget::{badge, button, ellipsis, spinner, switch, text_field};
use serde_json::{Value, json};
use settings_core::flow::Tone as Said;
use settings_core::js;
use settings_core::net::{Conn, NetStatus, Wifi, bars, wants_credentials};

use self::look::Secret;
use self::vpn::{Add, Cred};
use super::{Layers, PageId, PageMsg};
use crate::app::{Message, after};
use crate::cx::{Cx, Ran};
use crate::parts::{self, glyph, group, kv, kv_mono, lead_row, page, row_of, toggle_row};

/// The password field under a network being joined (it takes the focus).
pub const PASSWORD: &str = "net-wifi-password";

#[derive(Debug, Default)]
pub struct State {
    /// `net_status` (None until NetworkManager answers: "Checking the
    /// network…").
    pub status: Option<NetStatus>,
    /// The saved Wi-Fi and wired profiles.
    pub conns: Vec<Conn>,
    /// The SSID awaiting a password ("" — none).
    pub pw_target: String,
    pub pw_text: Secret,
    /// What a change is running on: an SSID, "wired" or a VPN's name.
    pub busy: String,
    /// The Wi-Fi switch's change is out (a second press waits for it).
    pub wifi_busy: bool,
    /// Show all the networks nearby, not just the first six.
    pub all_wifi: bool,
    pub hostname: String,
    pub host_draft: String,
    pub host_busy: bool,
    pub cred: Cred,
    pub add: Add,
    pub details: details::State,
    /// Answers numbered below this are an earlier opening's.
    floor: u64,
    /// The newest reading asked for.
    asked: u64,
    landed_status: u64,
    landed_conns: u64,
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// Read the network again (after a change).
    Refresh,
    /// The 8 s poll: skipped while a reading is still out (a slow nmcli
    /// never stacks readings).
    Poll,
    Status(u64, Box<Ran<NetStatus>>),
    Conns(u64, Box<Ran<Vec<Conn>>>),
    Hostname(Result<String, String>),
    ToggleWifi,
    WifiSet(Box<Ran<()>>),
    /// A network's row: join it (or ask for its password first).
    Connect(String),
    Password(Secret),
    PasswordClose,
    Joined(Box<Ran<()>>),
    ShowAll,
    ToggleWired,
    WiredSet(Box<Ran<()>>),
    VpnToggle(String),
    VpnSet(String, bool, Box<Ran<()>>),
    VpnInfo(String, Box<Ran<Value>>),
    CredUser(String),
    CredPass(Secret),
    CredPsk(Secret),
    CredSave(String),
    CredSaved(Box<Ran<()>>),
    CredCancel,
    HostDraft(String),
    HostSave,
    HostSaved(Box<Ran<String>>),
    AddOpen,
    AddClose,
    AddKind(String),
    AddName(String),
    AddGateway(String),
    AddUser(String),
    AddPass(Secret),
    AddPsk(Secret),
    AddPath(String),
    AddPick,
    AddPicked(Option<Vec<PathBuf>>),
    AddSubmit,
    Added(Box<Ran<()>>),
    /// A saved network's row: its details sheet.
    Open(String),
    Details(details::Msg),
    /// A scene's scroll: that group at the top (None: the page's end).
    SceneScroll(Option<&'static str>),
    /// A scene's scroll inside the details sheet.
    SceneSheet(scroll::To, &'static str),
}

pub(crate) fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Network(msg))
}

static SEQ: AtomicU64 = AtomicU64::new(0);

fn next_seq() -> u64 {
    SEQ.fetch_add(1, Ordering::Relaxed) + 1
}

/// The page shown: the plugins (`loadAddons()` — the VPN plugin's line),
/// the name, then the network.
pub fn open(st: &mut State, cx: &mut Cx) -> Task<Message> {
    st.floor = SEQ.load(Ordering::Relaxed) + 1;
    let addons = cx.load_addons(false);
    let api = cx.api.clone();
    let host = Task::perform(async move { api.hostname_get().await }, |r| {
        m(Msg::Hostname(r))
    });
    Task::batch([addons, host, refresh(st, cx)])
}

/// `refresh()`: `net_status`, then (whatever it answered) the saved
/// profiles.
fn refresh(st: &mut State, cx: &Cx) -> Task<Message> {
    let seq = next_seq();
    st.asked = seq;
    crate::job!(
        cx,
        move |r| m(Msg::Status(seq, Box::new(r))),
        |api, st, fx, out| {
            let v = api.net_status().await?;
            out.data = Some(NetStatus::from_value(v)?);
        }
    )
}

fn refresh_conns(cx: &Cx, seq: u64) -> Task<Message> {
    crate::job!(
        cx,
        move |r| m(Msg::Conns(seq, Box::new(r))),
        |api, st, fx, out| {
            out.data = Some(Conn::from_values(api.net_connections().await?));
        }
    )
}

/// `setTimeout(refresh, ms)`.
fn refresh_in(ms: u64) -> Task<Message> {
    after(Duration::from_millis(ms), m(Msg::Refresh)) // ewe-lint: allow — Network.svelte's settle times
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        // a timer or a reading that outlived the page (it starts over when
        // shown again)
        Msg::Refresh | Msg::Poll | Msg::Status(..) | Msg::Conns(..)
            if cx.page != PageId::Network =>
        {
            Task::none()
        }
        Msg::Refresh => refresh(st, cx),
        Msg::Poll if st.asked > st.landed_status => Task::none(),
        Msg::Poll => refresh(st, cx),
        Msg::Status(seq, mut r) => {
            cx.landed(&mut r);
            if seq < st.floor || seq <= st.landed_status {
                return Task::none();
            }
            st.landed_status = seq;
            match (r.data.take(), r.failed.take()) {
                (Some(s), _) => st.status = Some(s),
                (None, Some(e)) => cx.fail(e),
                (None, None) => {}
            }
            refresh_conns(cx, seq)
        }
        Msg::Conns(seq, mut r) => {
            // the page works without the list: an error leaves it as it was
            if seq >= st.floor
                && seq > st.landed_conns
                && let Some(c) = r.data.take()
            {
                st.landed_conns = seq;
                st.conns = c;
            }
            Task::none()
        }
        Msg::Hostname(r) => {
            if let Ok(h) = r {
                st.hostname = h.clone();
                st.host_draft = h;
            }
            Task::none()
        }
        Msg::ToggleWifi => {
            let Some(s) = &st.status else {
                return Task::none();
            };
            if st.wifi_busy {
                return Task::none();
            }
            st.wifi_busy = true;
            let on = !s.wifi_on;
            crate::job!(cx, |r| m(Msg::WifiSet(Box::new(r))), |api, st, fx, out| {
                api.wifi_set(on).await?;
            })
        }
        Msg::WifiSet(mut r) => {
            cx.landed(&mut r);
            st.wifi_busy = false;
            match r.failed.take() {
                Some(e) => {
                    cx.fail(e);
                    Task::none()
                }
                None => refresh_in(1500),
            }
        }
        Msg::Connect(ssid) => connect(st, cx, ssid),
        Msg::Password(p) => {
            st.pw_text = p;
            Task::none()
        }
        Msg::PasswordClose => {
            st.pw_target.clear();
            st.pw_text.clear();
            Task::none()
        }
        Msg::Joined(mut r) => {
            cx.landed(&mut r);
            match r.failed.take() {
                Some(e) => cx.fail(e),
                None => {
                    st.pw_target.clear();
                    st.pw_text.clear();
                }
            }
            st.busy.clear();
            refresh_in(1200)
        }
        Msg::ShowAll => {
            st.all_wifi = !st.all_wifi;
            Task::none()
        }
        Msg::ToggleWired => {
            let Some(w) = st.status.as_ref().and_then(|s| s.wired.as_ref()) else {
                return Task::none();
            };
            if w.unavailable() || st.busy == "wired" {
                return Task::none();
            }
            let (dev, on) = (w.dev.clone(), !w.on());
            st.busy = "wired".into();
            crate::job!(cx, |r| m(Msg::WiredSet(Box::new(r))), |api, st, fx, out| {
                api.wired_set(dev, on).await?;
                fx.applied(if on { "Wired connected" } else { "Wired off" });
            })
        }
        Msg::WiredSet(mut r) => {
            cx.landed(&mut r);
            if let Some(e) = r.failed.take() {
                cx.fail(e);
            }
            st.busy.clear();
            refresh_in(1200)
        }
        Msg::VpnToggle(name) => {
            let Some(v) = st
                .status
                .as_ref()
                .and_then(|s| s.vpn.iter().find(|v| v.name == name))
            else {
                return Task::none();
            };
            let was = v.active;
            st.busy = name.clone();
            let n = name.clone();
            crate::job!(
                cx,
                move |r| m(Msg::VpnSet(name, was, Box::new(r))),
                |api, st, fx, out| {
                    api.connection_set(n.clone(), !was).await?;
                    fx.applied(if was {
                        format!("{n} disconnected")
                    } else {
                        format!("{n} connected")
                    });
                }
            )
        }
        Msg::VpnSet(name, was, mut r) => {
            cx.landed(&mut r);
            if let Some(e) = r.failed.take() {
                if !was && wants_credentials(&e) {
                    st.busy.clear();
                    return ask_credentials(st, cx, name);
                }
                cx.fail(e);
            }
            st.busy.clear();
            refresh_in(1200)
        }
        Msg::VpnInfo(name, mut r) => {
            // the form works without the hint
            if st.cred.target == name
                && let Some(info) = r.data.take()
            {
                st.cred.needs_psk = truthy(&info["needsPsk"]);
                st.cred.user = info["user"].as_str().unwrap_or("").to_string();
            }
            Task::none()
        }
        Msg::CredUser(v) => {
            st.cred.user = v;
            Task::none()
        }
        Msg::CredPass(v) => {
            st.cred.pass = v;
            Task::none()
        }
        Msg::CredPsk(v) => {
            st.cred.psk = v;
            Task::none()
        }
        Msg::CredCancel => {
            st.cred.close();
            Task::none()
        }
        Msg::CredSave(name) => {
            if st.cred.user.is_empty() || st.cred.pass.is_empty() {
                st.cred.error = "Enter the user name and password.".into();
                return Task::none();
            }
            st.busy = name.clone();
            st.cred.error.clear();
            let user = st.cred.user.clone();
            let pass = st.cred.pass.expose().to_string();
            let psk = (!st.cred.psk.is_empty()).then(|| st.cred.psk.expose().to_string());
            crate::job!(
                cx,
                |r| m(Msg::CredSaved(Box::new(r))),
                |api, st, fx, out| {
                    api.vpn_set_secrets(name.clone(), user, pass, psk).await?;
                    api.connection_set(name.clone(), true).await?;
                    fx.applied(format!("{name} connected"));
                }
            )
        }
        Msg::CredSaved(mut r) => {
            cx.landed(&mut r);
            match r.failed.take() {
                Some(e) => st.cred.error = e,
                None => st.cred.close(),
            }
            st.busy.clear();
            refresh_in(1200)
        }
        Msg::HostDraft(v) => {
            st.host_draft = v;
            Task::none()
        }
        Msg::HostSave => {
            if !can_rename(st) {
                return Task::none();
            }
            st.host_busy = true;
            let name = js::trim(&st.host_draft).to_string();
            crate::job!(
                cx,
                |r| m(Msg::HostSaved(Box::new(r))),
                |api, st, fx, out| {
                    api.hostname_set(name.clone()).await?;
                    out.data = Some(name);
                }
            )
        }
        Msg::HostSaved(mut r) => {
            cx.landed(&mut r);
            match r.failed.take() {
                Some(e) => cx.fail(e),
                None => {
                    // the name that was saved (the field may hold another
                    // by now)
                    let name = r.data.take().unwrap_or_default();
                    st.hostname = name.clone();
                    st.host_draft = name.clone();
                    cx.say(format!("This computer is now {name}"), Said::Success);
                }
            }
            st.host_busy = false;
            Task::none()
        }
        Msg::AddOpen => {
            st.add.error.clear();
            st.add.open = true;
            Task::none()
        }
        Msg::AddClose => {
            st.add.open = false;
            Task::none()
        }
        Msg::AddKind(k) => {
            st.add.kind = k;
            Task::none()
        }
        Msg::AddName(v) => {
            st.add.name = v;
            Task::none()
        }
        Msg::AddGateway(v) => {
            st.add.gateway = v;
            Task::none()
        }
        Msg::AddUser(v) => {
            st.add.user = v;
            Task::none()
        }
        Msg::AddPass(v) => {
            st.add.pass = v;
            Task::none()
        }
        Msg::AddPsk(v) => {
            st.add.psk = v;
            Task::none()
        }
        Msg::AddPath(v) => {
            st.add.path = v;
            Task::none()
        }
        Msg::AddPick => st.add.pick(),
        Msg::AddPicked(p) => {
            if let Some(p) = p.as_ref().and_then(|p| p.first()) {
                st.add.path = p.to_string_lossy().to_string();
            }
            Task::none()
        }
        Msg::AddSubmit => add_vpn(st, cx),
        Msg::Added(mut r) => {
            cx.landed(&mut r);
            match r.failed.take() {
                Some(e) => st.add.error = e,
                None => {
                    st.add.reset();
                    st.add.open = false;
                }
            }
            st.add.busy = false;
            refresh_in(800)
        }
        Msg::Open(uuid) => details::open(&mut st.details, cx, uuid),
        Msg::Details(dm) => {
            let (t, changed) = details::update(&mut st.details, cx, dm);
            if changed {
                Task::batch([t, refresh(st, cx)])
            } else {
                t
            }
        }
        Msg::SceneScroll(Some(g)) => crate::demo::scroll_to_group(g),
        Msg::SceneScroll(None) => crate::demo::scroll_end(),
        Msg::SceneSheet(to, g) => scroll::within(parts::group_id(g), to).map(|_| Message::Nothing),
    }
}

/// JavaScript's `!!v`.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `connect(w)`: a saved profile joins without a prompt — NetworkManager has
/// the key. Only a network with no profile, or one whose key sits in a
/// secret agent ewe does not have, opens the password row first.
fn connect(st: &mut State, cx: &mut Cx, ssid: String) -> Task<Message> {
    let Some(s) = &st.status else {
        return Task::none();
    };
    let Some(w) = s.wifi.iter().find(|w| w.ssid == ssid) else {
        return Task::none();
    };
    // one join at a time: a second press waits for the first
    if w.active || !st.busy.is_empty() {
        return Task::none();
    }
    let profile = s.profile_of(&ssid);
    if s.needs_key(w) && st.pw_text.is_empty() && st.pw_target != ssid {
        st.pw_target = ssid;
        st.pw_text.clear();
        return ewe::focus::to(Id::new(PASSWORD));
    }
    st.busy = ssid.clone();
    let password = (!st.pw_text.is_empty()).then(|| st.pw_text.expose().to_string());
    crate::job!(cx, |r| m(Msg::Joined(Box::new(r))), |api, st, fx, out| {
        api.wifi_connect(ssid.clone(), password, profile).await?;
        fx.applied(format!("Connected to {ssid}"));
    })
}

/// `askCredentials(v)`: the form opens under the VPN; `vpn_info` says
/// whether it has a pre-shared key and who the user was.
fn ask_credentials(st: &mut State, cx: &mut Cx, name: String) -> Task<Message> {
    st.cred.target = name.clone();
    st.cred.error.clear();
    st.cred.pass.clear();
    st.cred.psk.clear();
    st.cred.needs_psk = false;
    st.cred.user.clear();
    let n = name.clone();
    let info = crate::job!(
        cx,
        move |r| m(Msg::VpnInfo(name, Box::new(r))),
        |api, st, fx, out| {
            out.data = Some(api.vpn_info(n).await?);
        }
    );
    Task::batch([info, ewe::focus::to(Id::new(vpn::CRED_USER))])
}

/// `addVpn()`.
fn add_vpn(st: &mut State, cx: &mut Cx) -> Task<Message> {
    if !st.add.ready() {
        return Task::none();
    }
    st.add.error.clear();
    st.add.busy = true;
    let a = &st.add;
    let kind = a.kind.clone();
    let name = js::trim(&a.name).to_string();
    let gateway = js::trim(&a.gateway).to_string();
    let user = a.user.clone();
    let pass = a.pass.expose().to_string();
    let psk = (!a.psk.is_empty()).then(|| a.psk.expose().to_string());
    let path = js::trim(&a.path).to_string();
    crate::job!(cx, |r| m(Msg::Added(Box::new(r))), |api, st, fx, out| {
        if kind == "l2tp" {
            api.vpn_add_l2tp(name.clone(), gateway, user, pass, psk)
                .await?;
            fx.applied(format!("{name} added"));
        } else {
            api.vpn_import(kind, path).await?;
            fx.applied("VPN added");
        }
    })
}

/// Rename may be pressed (and Enter in the field renames).
fn can_rename(st: &State) -> bool {
    let d = js::trim(&st.host_draft);
    !st.host_busy && !d.is_empty() && d != st.hostname
}

// ---------------------------------------------------------------------------
// The view
// ---------------------------------------------------------------------------

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let first = cx.shell_up;
    let mut blocks: Vec<Element<'a, Message>> = Vec::new();
    match &st.status {
        None => blocks.push(
            group("Wi-Fi")
                .first(first)
                .row(row_of("Wi-Fi").sub("Checking the network…"))
                .view(cx),
        ),
        Some(s) => {
            let mut first = first;
            let mut take_first = || std::mem::replace(&mut first, false);
            if s.has_wifi {
                blocks.push(wifi_group(st, s, cx, take_first()));
            }
            if let Some(w) = &s.wired {
                let busy = st.busy == "wired";
                blocks.push(
                    group("Wired")
                        .first(take_first())
                        .row(toggle_row(
                            "Wired",
                            w.sub(busy),
                            w.on(),
                            w.unavailable(),
                            |_| m(Msg::ToggleWired),
                        ))
                        .view(cx),
                );
            }
            let mut active = group("Active connections").first(take_first());
            let mut any = false;
            for c in s.listed_active() {
                active = active.row(kv(c.name.clone(), c.value()));
                any = true;
            }
            if !any {
                active = active.row(row_of("").sub("Nothing connected."));
            }
            for ip in &s.ips {
                active = active.row(kv_mono("IP address", ip.clone()));
            }
            blocks.push(active.view(cx));
            blocks.push(saved_group(st, cx));
            blocks.push(vpn_group(st, s, cx));
            blocks.push(host_group(st, cx));
            if !s.ssh_hosts.is_empty() {
                let mut g = group("SSH hosts").desc("Computers you've set up to reach over SSH.");
                for (i, h) in s.ssh_hosts.iter().enumerate() {
                    let r = lead_row(glyph("terminal"), h.clone()).mono(true).view();
                    g = if i == 0 {
                        g.setting("SSH hosts", r)
                    } else {
                        g.block(r)
                    };
                }
                blocks.push(g.view(cx));
            }
        }
    }
    page(
        cx,
        "Network",
        "Wi-Fi, the wired connection, VPNs and this computer's name.",
        None,
        blocks,
    )
}

/// Wi-Fi: the switch, the networks nearby (six, then the rest on request).
fn wifi_group<'a>(
    st: &'a State,
    s: &'a NetStatus,
    cx: &'a Cx,
    first: bool,
) -> Element<'a, Message> {
    let mut g = group("Wi-Fi").first(first).row(toggle_row(
        "Wi-Fi",
        s.wifi_sub(),
        s.wifi_on,
        false,
        |_| m(Msg::ToggleWifi),
    ));
    if s.wifi_on {
        let shown = s.wifi_shown(st.all_wifi);
        if shown.is_empty() {
            g = g.row(row_of("").sub("No networks found nearby."));
        }
        for w in shown {
            g = g.block(network(st, w));
        }
        if s.wifi.len() > settings_core::net::FEW {
            let (glyph, label) = if st.all_wifi {
                ("chevron-up", "Show fewer".to_string())
            } else {
                (
                    "chevron-down",
                    format!("Show all {} networks", s.wifi.len()),
                )
            };
            g = g.block(parts::row_pad(
                button(label)
                    .ghost()
                    .size(ControlSize::Sm)
                    .icon(glyph)
                    .on_press(m(Msg::ShowAll)),
            ));
        }
    }
    g.view(cx)
}

/// One network nearby (`.ewe-net`), and its password row while it waits
/// for one.
fn network<'a>(st: &'a State, w: &'a Wifi) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let (tone, weight) = if w.active {
        (TextClass::Accent, ewe::iced::font::Weight::Semibold)
    } else {
        (TextClass::Primary, ewe::iced::font::Weight::Normal)
    };
    let mut line = row![
        icon(bars(w.signal)).px(s.icon_md).class(if w.active {
            TextClass::Accent
        } else {
            TextClass::Secondary
        }),
        ellipsis(w.ssid.clone())
            .size(s.font_md)
            .line_height(Pixels(s.line_md))
            .font(ewe::font::sans(weight))
            .class(tone)
            .width(Length::Fill),
    ]
    .spacing(s.space_s)
    .align_y(Alignment::Center);
    if w.active {
        line = line.push(badge("Connected").tone(Tone::Success));
    } else if st.busy == w.ssid {
        line = line.push(spinner().size(IconSize::Sm));
        line = line.push(styled(Type::Caption, "Connecting…").class(TextClass::Muted));
    }
    if !w.sec.is_empty() {
        line = line.push(icon("lock").px(s.icon_sm).class(TextClass::Muted));
    }
    let press = m(Msg::Connect(w.ssid.clone()));
    let b = iced_button(container(line).center_y(s.control_xl))
        .padding(Padding::from([0.0, s.space_s]))
        .width(Length::Fill)
        .class(look::net_button(w.active))
        .on_press(press.clone());
    let b: Element<'a, Message> = ewe::focus::focusable(b)
        .on_activate(press)
        .ring(ewe::focus::Ring::Inside)
        .radius(t.shape.secondary)
        .into();
    if st.pw_target != w.ssid || w.active {
        return b;
    }
    // `.ewe-net__join` 2px under the row, 4px in, 4px over the next line
    let submit = m(Msg::Connect(w.ssid.clone()));
    let field = text_field(format!("Password for {}", w.ssid), st.pw_text.expose())
        .secure(true)
        .bare(true)
        .padding_x(0.0)
        .id(Id::new(PASSWORD))
        .on_input(|v| m(Msg::Password(Secret::new(v))))
        .on_submit(submit.clone())
        .on_escape(m(Msg::PasswordClose));
    let join = row![
        icon("lock").px(s.icon_sm).class(TextClass::Muted),
        field,
        button("Connect")
            .primary()
            .size(ControlSize::Sm)
            .on_press(submit),
    ]
    .spacing(s.space_xs)
    .align_y(Alignment::Center);
    let edge = t.shape.border_1;
    let boxed = container(join)
        .padding(Padding {
            top: s.space_xxs + edge,
            right: s.space_xxs + edge,
            bottom: s.space_xxs + edge,
            left: s.space_s + edge,
        })
        .width(Length::Fill)
        .class(look::join_box());
    let boxed = container(boxed).padding(Padding {
        top: s.space_xxs,
        right: s.space_xs,
        bottom: s.space_xs,
        left: s.space_xs,
    });
    Column::new().push(b).push(boxed).width(Length::Fill).into()
}

/// Saved networks: each opens its details sheet.
fn saved_group<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let mut g =
        group("Saved networks").desc("IP addresses, DNS servers and more for each network.");
    if st.conns.is_empty() {
        g = g.row(row_of("").sub("No saved networks yet. They appear here once you connect."));
    }
    for c in &st.conns {
        g = g.block(
            lead_row(glyph(c.glyph()), c.name.clone())
                .sub(c.sub())
                .trail(
                    icon("chevron-right")
                        .px(s.icon_md)
                        .class(TextClass::Secondary),
                )
                .on_press(m(Msg::Open(c.uuid.clone())))
                .view(),
        );
    }
    g.view(cx)
}

/// VPN: a switch each (a spinner while it works), the credentials form
/// under one that needs them, and Add VPN….
fn vpn_group<'a>(st: &'a State, s: &'a NetStatus, cx: &'a Cx) -> Element<'a, Message> {
    let desc = if cx.addons.has("ewe.vpn") {
        "You can also switch them from Quick settings."
    } else {
        ""
    };
    let add = parts::page_action(
        cx,
        "Add VPN",
        button("Add VPN…")
            .icon("plus")
            .size(ControlSize::Sm)
            .on_press(m(Msg::AddOpen)),
    );
    let mut g = group("VPN").desc(desc).action(add);
    if s.vpn.is_empty() {
        g = g.row(row_of("VPN").sub("No VPNs yet."));
    }
    for (i, v) in s.vpn.iter().enumerate() {
        let control: Element<'a, Message> = if st.busy == v.name {
            spinner().size(IconSize::Sm).into()
        } else {
            let name = v.name.clone();
            switch(v.active)
                .on_toggle(move |_| m(Msg::VpnToggle(name.clone())))
                .into()
        };
        let mut r = row_of(v.name.clone())
            .sub(if v.active { "Connected" } else { "" })
            .trail(control);
        if i == 0 {
            r = r.setting("VPN");
        }
        g = g.row(r);
        if st.cred.target == v.name && !v.active {
            g = g.block(vpn::cred_form(&st.cred, st.busy == v.name));
        }
    }
    g.view(cx)
}

/// This computer: its name on the network.
fn host_group<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let ok = can_rename(st);
    let mut field = text_field("", st.host_draft.clone())
        .size(ControlSize::Sm)
        .mono(true)
        .width(6.0 * s.control_md)
        .on_input(|v| m(Msg::HostDraft(v)));
    if ok {
        field = field.on_submit(m(Msg::HostSave));
    }
    let rename = button(if st.host_busy {
        "Renaming…"
    } else {
        "Rename"
    })
    .size(ControlSize::Sm)
    .on_press_maybe(ok.then(|| m(Msg::HostSave)));
    let form = row![field, rename]
        .spacing(s.space_s)
        .align_y(Alignment::Center);
    group("This computer")
        .row(
            row_of("Name on the network")
                .sub("What other devices see. Letters, digits and dashes.")
                .trail(form),
        )
        .view(cx)
}

pub fn layers<'a>(st: &'a State, cx: &'a Cx) -> Layers<'a> {
    let sheet = if !st.details.uuid.is_empty() {
        Some(details::view(&st.details, cx))
    } else if st.add.open {
        Some(vpn::add_sheet(&st.add))
    } else {
        None
    };
    Layers {
        sheet,
        dialog: None,
    }
}

/// Every 8 s while the page is shown (`setInterval(refresh, 8000)`), and
/// the armed Forget's 4 s.
pub fn subscription(st: &State, _cx: &Cx) -> Subscription<Message> {
    let mut subs = vec![ewe::iced::time::every(Duration::from_secs(8)).map(|_| m(Msg::Poll))]; // ewe-lint: allow — Network.svelte's poll
    if st.details.forget_armed {
        subs.push(
            ewe::iced::time::every(Duration::from_secs(4)) // ewe-lint: allow — NetDetails.svelte's two-step Forget
                .map(|_| m(Msg::Details(details::Msg::Disarm))),
        );
    }
    Subscription::batch(subs)
}

/// What mock-shots.sh clicked or typed (a command it hung hangs in the
/// demo: `demo_scene`).
pub fn scene(st: &mut State, cx: &mut Cx, scene: &str) -> Task<Message> {
    let later = |ms: u64, msg: Msg| after(Duration::from_millis(ms), m(msg)); // ewe-lint: allow — the harness' steps
    let sheet = |st: &mut State, cx: &mut Cx| details::open(&mut st.details, cx, "1".into());
    match scene {
        "network-end" => crate::demo::scroll_end(),
        // net_status hangs (demo_scene): "Checking the network…"
        "network-loading" => Task::none(),
        "network-password" => update(st, cx, Msg::Connect("ნინოს ქსელი".into())),
        // wifi_connect hangs: the row as it joins
        "network-connecting" => update(st, cx, Msg::Connect("Cafe Guest".into())),
        "network-vpn-credentials" => Task::batch([
            update(st, cx, Msg::VpnToggle("Work".into())),
            later(400, Msg::SceneScroll(Some("VPN"))),
        ]),
        "network-vpn-add" => update(st, cx, Msg::AddOpen),
        "network-vpn-import" => {
            let t = update(st, cx, Msg::AddOpen);
            Task::batch([t, update(st, cx, Msg::AddKind("openvpn".into()))])
        }
        "network-details" | "network-details-error" => sheet(st, cx),
        // `$end` scrolled the page under the sheet too
        "network-details-end" => Task::batch([
            sheet(st, cx),
            crate::demo::scroll_end(),
            later(400, Msg::SceneSheet(scroll::To::End, "Advanced")),
        ]),
        "network-details-manual" => Task::batch([
            sheet(st, cx),
            later(300, Msg::Details(details::Msg::V4("manual".into()))),
            later(500, Msg::SceneSheet(scroll::To::Top, "IPv4")),
        ]),
        "network-details-forget" => Task::batch([
            sheet(st, cx),
            later(300, Msg::Details(details::Msg::Forget)),
        ]),
        // net_conn_details hangs: the sheet before nmcli answers
        "network-details-loading" => sheet(st, cx),
        _ => Task::none(),
    }
}

/// dev-mock.html's answers this page owns, with a scene's changes
/// (`Demo::extra["net:<cmd>"]`: the answer, or `{"$error": "…"}`).
pub fn demo(d: &crate::demo::Demo, cmd: &str, _args: &Value) -> Option<Result<Value, String>> {
    if let Some(v) = d.extra.get(&format!("net:{cmd}")) {
        return Some(match v.get("$error").and_then(Value::as_str) {
            Some(e) => Err(e.to_string()),
            None => Ok(v.clone()),
        });
    }
    Some(Ok(match cmd {
        "net_status" => mock_status(),
        "hostname_get" => json!("ewe-laptop"),
        "net_connections" => json!([
            { "uuid": "1", "name": "office", "type": "802-11-wireless", "active": true, "dev": "wlan0" },
            { "uuid": "2", "name": "Home", "type": "802-11-wireless", "active": false }
        ]),
        "net_conn_details" => conn_details(),
        _ => return None,
    }))
}

/// dev-mock.html's `net_status`.
fn mock_status() -> Value {
    json!({
        "hasWifi": true, "wifiOn": true,
        "wired": { "dev": "enp3s0", "state": "unavailable" },
        "wifi": [
            { "ssid": "office", "signal": 82, "sec": "WPA2", "active": true },
            { "ssid": "Cafe Guest", "signal": 55, "sec": "", "active": false },
            { "ssid": "ნინოს ქსელი", "signal": 30, "sec": "WPA3", "active": false }
        ],
        "saved": { "office": { "name": "office", "psk": "stored" } },
        "active": [{ "name": "office", "type": "802-11-wireless", "dev": "wlan0", "state": "activated" }],
        "ips": ["192.168.1.24/24"],
        "vpn": [{ "name": "Work", "active": false }],
        "sshHosts": ["build-box"]
    })
}

/// mock-shots.sh's `$conndetails` (dev-mock.html itself has no answer for
/// it: the sheet of an unanswered `invoke` would read "" and fail).
fn conn_details() -> Value {
    json!({ "uuid": "1", "name": "office", "type": "802-11-wireless", "dev": "wlan0",
        "settings": { "connection.autoconnect": "yes", "connection.metered": "unknown", "connection.dns-over-tls": "-1",
            "ipv4.method": "auto", "ipv4.addresses": "", "ipv4.gateway": "", "ipv4.dns": "", "ipv4.dns-search": "",
            "ipv4.ignore-auto-dns": "no", "ipv6.method": "auto", "ipv6.addresses": "", "ipv6.gateway": "",
            "ipv6.dns": "", "ipv6.ignore-auto-dns": "no", "802-11-wireless.cloned-mac-address": "", "802-11-wireless.mtu": "auto" },
        "live": { "IP4.ADDRESS": ["192.168.1.24/24"], "IP4.GATEWAY": ["192.168.1.1"], "IP4.DNS": ["192.168.1.1"],
            "IP4.DOMAIN": ["home.arpa"], "IP6.ADDRESS": ["fe80::1c2b:3aff:fe4d:5e6f/64"], "HWADDR": "3C:22:FB:12:34:56" } })
}

/// What a `--shot` scene changes in the demo's answers for this page
/// (mock-shots.sh's `__shot.wrap` / `__shot.mock` for it).
pub fn demo_scene(d: &mut crate::demo::Demo, scene: &str) {
    let mut status = mock_status();
    let mut set = |k: &str, v: Value| {
        d.extra.insert(format!("net:{k}"), v);
    };
    match scene {
        "network-loading" => d.hang("net_status"),
        "network-connecting" => d.hang("wifi_connect"),
        "network-details-loading" => d.hang("net_conn_details"),
        "network-wifi-off" => {
            status["wifiOn"] = json!(false);
            status["active"] = json!([]);
            status["ips"] = json!([]);
            set("net_status", status);
        }
        "network-many" => {
            if let Some(w) = status["wifi"].as_array_mut() {
                for (ssid, signal, sec) in [
                    ("Pixel 9", 64, "WPA2"),
                    ("TP-Link_5G", 44, "WPA2"),
                    ("eduroam", 38, "WPA2"),
                    ("Neighbours", 20, "WPA2"),
                    ("DIRECT-printer", 12, ""),
                    ("Guest", 9, ""),
                ] {
                    w.push(json!({ "ssid": ssid, "signal": signal, "sec": sec, "active": false }));
                }
            }
            set("net_status", status);
        }
        "network-wired" => {
            status["wifiOn"] = json!(false);
            status["wired"] = json!({ "dev": "enp3s0", "state": "connected" });
            status["active"] = json!([{ "name": "Wired connection 1", "type": "802-3-ethernet", "dev": "enp3s0", "state": "activated" }]);
            status["ips"] = json!(["192.168.1.31/24"]);
            set("net_status", status);
        }
        "network-nodevices" => {
            set(
                "net_status",
                json!({ "hasWifi": false, "wifiOn": false, "wired": null, "wifi": [], "saved": {}, "active": [], "ips": [], "vpn": [], "sshHosts": [] }),
            );
            set("net_connections", json!([]));
        }
        "network-vpn-credentials" => {
            set(
                "connection_set",
                json!({ "$error": "Error: Connection activation failed: secrets were required, but not provided. Use --ask" }),
            );
            set("vpn_info", json!({ "needsPsk": true, "user": "nino" }));
        }
        "network-details-error" => {
            set(
                "net_conn_details",
                json!({ "$error": "Error: unknown connection 1." }),
            );
        }
        _ => {}
    }
}
