//! The connection-details sheet (NetDetails.svelte): one saved Wi-Fi or
//! wired profile — what is in effect now (addresses, gateway, DNS, the
//! hardware address) and what can be changed: IPv4 / IPv6 (automatic,
//! manual, off), DNS servers and search domains, DNS over TLS, metered, the
//! MAC address and the MTU. Only the keys that changed are sent
//! (`net_conn_apply`; `settings_core::net::ConnForm::changes`), and the back
//! end checks each value again before nmcli sees it. Forget arms for 4 s,
//! then forgets.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

use ewe::iced::widget::{Row as IcedRow, container};
use ewe::prelude::*;
use ewe::widget::{Sheet, button, sheet, switch, text_field};
use settings_core::net::{ConnDetails, ConnForm, DNS_PRESETS, METHODS};

use super::look::form;
use crate::app::Message;
use crate::cx::{Cx, Ran};
use crate::parts::{self, alert, fact, group, row_of, seg, sheet_row};

/// The sheet's state. `uuid` is the profile on show ("" — the sheet is
/// closed); what was read stays until the next opening reads again.
#[derive(Debug, Default)]
pub struct State {
    pub uuid: String,
    pub d: Option<ConnDetails>,
    pub f: Option<ConnForm>,
    pub load_error: String,
    pub error: String,
    pub busy: bool,
    /// Forget pressed once: the next press forgets (for 4 s).
    pub forget_armed: bool,
    /// The reading this sheet waits for (an older one never lands).
    seq: u64,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Loaded(u64, Box<Ran<ConnDetails>>),
    Close,
    Save,
    /// The profile it was for (`uuid`): another sheet opened since never
    /// takes its answer.
    Saved(String, Box<Ran<()>>),
    Forget,
    Forgot(String, Box<Ran<()>>),
    /// 4 s after Forget was armed.
    Disarm,
    Auto(bool),
    Metered(String),
    Mac(String),
    MacCustom(String),
    V4(String),
    V4Addr(String),
    V4Gw(String),
    AutoDns(bool),
    Dns(String),
    Preset(usize),
    Search(String),
    Dot(String),
    V6(String),
    V6Addr(String),
    V6Gw(String),
    Mtu(String),
}

fn m(msg: Msg) -> Message {
    super::m(super::Msg::Details(msg))
}

static SEQ: AtomicU64 = AtomicU64::new(0);

/// `$: if (uuid) load(uuid)`: the sheet opens on `uuid` and reads it.
pub fn open(st: &mut State, cx: &Cx, uuid: String) -> Task<Message> {
    st.uuid = uuid.clone();
    st.load_error.clear();
    st.error.clear();
    // an armed Forget or a running save belongs to the sheet it was in
    st.forget_armed = false;
    st.busy = false;
    st.d = None;
    st.f = None;
    st.seq = SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    let seq = st.seq;
    crate::job!(
        cx,
        move |r| m(Msg::Loaded(seq, Box::new(r))),
        |api, st, fx, out| {
            let d = api.net_conn_details(uuid).await?;
            out.data = Some(ConnDetails::from_value(d)?);
        }
    )
}

/// The sheet's messages. The `bool` asks the page to read the network again
/// (`changed()`: something was saved or forgotten).
pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> (Task<Message>, bool) {
    let none = (Task::none(), false);
    match msg {
        Msg::Loaded(seq, mut r) => {
            cx.landed(&mut r);
            if seq != st.seq {
                return none;
            }
            match r.data.take() {
                Some(d) => {
                    st.f = Some(ConnForm::of(&d));
                    st.d = Some(d);
                }
                None => st.load_error = r.failed.take().unwrap_or_default(),
            }
            none
        }
        Msg::Close => {
            st.uuid.clear();
            st.forget_armed = false;
            st.busy = false;
            none
        }
        Msg::Save => {
            let (Some(d), Some(f)) = (&st.d, &st.f) else {
                return none;
            };
            if let Some(e) = f.check() {
                st.error = e.into();
                return none;
            }
            st.error.clear();
            let changes: BTreeMap<String, String> = f.changes(d).into_iter().collect();
            if changes.is_empty() {
                st.uuid.clear();
                return none;
            }
            st.busy = true;
            let (uuid, name) = (st.uuid.clone(), d.name.clone());
            let tag = uuid.clone();
            let t = crate::job!(
                cx,
                move |r| m(Msg::Saved(tag, Box::new(r))),
                |api, st, fx, out| {
                    api.net_conn_apply(uuid, changes).await?;
                    fx.applied(format!("{name} updated"));
                }
            );
            (t, false)
        }
        Msg::Saved(uuid, mut r) | Msg::Forgot(uuid, mut r) => {
            cx.landed(&mut r);
            if uuid != st.uuid {
                // the sheet shows another network now: its toast and banner
                // stand, its error and its closing are not this one's
                return (Task::none(), r.failed.is_none());
            }
            st.busy = false;
            st.forget_armed = false;
            match r.failed.take() {
                Some(e) => {
                    st.error = e;
                    none
                }
                None => {
                    st.uuid.clear();
                    (Task::none(), true)
                }
            }
        }
        Msg::Forget => {
            if !st.forget_armed {
                st.forget_armed = true;
                return none;
            }
            let Some(d) = &st.d else {
                return none;
            };
            st.busy = true;
            let (uuid, name) = (st.uuid.clone(), d.name.clone());
            let tag = uuid.clone();
            let t = crate::job!(
                cx,
                move |r| m(Msg::Forgot(tag, Box::new(r))),
                |api, st, fx, out| {
                    api.net_conn_forget(uuid).await?;
                    fx.applied(format!("Forgot {name}"));
                }
            );
            (t, false)
        }
        Msg::Disarm => {
            st.forget_armed = false;
            none
        }
        edit => {
            if let Some(f) = st.f.as_mut() {
                edit_form(f, edit);
            }
            none
        }
    }
}

/// A field of the form changed (nothing is written until Save).
fn edit_form(f: &mut ConnForm, msg: Msg) {
    match msg {
        Msg::Auto(v) => f.auto = v,
        Msg::Metered(v) => f.metered = v,
        Msg::Mac(v) => f.mac = v,
        Msg::MacCustom(v) => f.mac_custom = v,
        Msg::V4(v) => f.v4 = v,
        Msg::V4Addr(v) => f.v4addr = v,
        Msg::V4Gw(v) => f.v4gw = v,
        Msg::AutoDns(v) => f.auto_dns = v,
        Msg::Dns(v) => f.dns = v,
        Msg::Preset(i) => {
            if let Some((_, dns)) = DNS_PRESETS.get(i) {
                f.dns = (*dns).to_string();
                f.auto_dns = false;
            }
        }
        Msg::Search(v) => f.search = v,
        Msg::Dot(v) => f.dot = v,
        Msg::V6(v) => f.v6 = v,
        Msg::V6Addr(v) => f.v6addr = v,
        Msg::V6Gw(v) => f.v6gw = v,
        Msg::Mtu(v) => f.mtu = v,
        _ => {}
    }
}

/// The sheet, while a profile is open.
pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Sheet<'a, Message> {
    let title =
        st.d.as_ref()
            .map_or_else(|| "Connection".to_string(), |d| d.name.clone());
    let mut sh = sheet(title).on_close(m(Msg::Close));
    match (&st.d, &st.f) {
        _ if !st.load_error.is_empty() => {
            sh = sh.push(alert(
                Tone::Danger,
                Some("Couldn't read this connection"),
                Some(&st.load_error),
            ));
        }
        (Some(d), Some(f)) => {
            for b in body(d, f, cx) {
                sh = sh.push(b);
            }
            if !st.error.is_empty() {
                sh = sh.push(alert(Tone::Danger, Some("Couldn't save"), Some(&st.error)));
            }
        }
        _ => sh = sh.push(parts::note("Reading the connection…")),
    }
    if let Some(d) = &st.d {
        let forget = if st.forget_armed {
            button(format!("Forget {}", d.name)).danger()
        } else {
            button("Forget").ghost()
        };
        sh = sh.footer_start(forget.on_press_maybe((!st.busy).then(|| m(Msg::Forget))));
    }
    sh.footer(button("Cancel").on_press(m(Msg::Close))).footer(
        button(if st.busy { "Saving…" } else { "Save" })
            .primary()
            .on_press_maybe((!st.busy && st.f.is_some()).then(|| m(Msg::Save))),
    )
}

/// The groups: Now, General, IPv4, DNS, IPv6, Advanced.
fn body<'a>(d: &'a ConnDetails, f: &'a ConnForm, cx: &'a Cx) -> Vec<Element<'a, Message>> {
    let s = ewe::theme::tokens().size;
    let mut now = group("Now").first(true);
    if d.dev.is_empty() {
        now = now
            .row(parts::row_of("").sub("Not connected. Changes apply the next time it connects."));
    } else {
        for (k, v) in d.now() {
            now = now.row(row_of(k).trail(fact(v, "", true)));
        }
    }

    let mut mac: Vec<Element<'a, Message>> = vec![seg(
        vec![
            ("default".to_string(), "Default"),
            ("permanent".to_string(), "Device"),
            ("stable".to_string(), "Stable"),
            ("random".to_string(), "Random"),
            ("custom".to_string(), "Custom"),
        ],
        f.mac.clone(),
        false,
        |v| m(Msg::Mac(v)),
    )];
    if f.mac == "custom" {
        mac.push(
            text_field("02:1a:2b:3c:4d:5e", f.mac_custom.clone())
                .mono(true)
                .width(6.0 * s.control_md)
                .on_input(|v| m(Msg::MacCustom(v)))
                .into(),
        );
    }
    let general = group("General")
        .first(true)
        .block(sheet_row(
            "Connect automatically",
            "Join whenever it is in reach.",
            false,
            vec![switch(f.auto).on_toggle(|v| m(Msg::Auto(v))).into()],
        ))
        .block(sheet_row(
            "Metered",
            "Apps hold back large downloads on a metered connection.",
            true,
            vec![seg(
                vec![
                    ("unknown".to_string(), "Automatic"),
                    ("yes".to_string(), "Yes"),
                    ("no".to_string(), "No"),
                ],
                f.metered.clone(),
                false,
                |v| m(Msg::Metered(v)),
            )],
        ))
        .block(sheet_row(
            "MAC address",
            "What this device shows the network. Stable is a private address that stays the same on this network.",
            true,
            mac,
        ));

    let v4 = ip_group(
        "IPv4",
        &f.v4,
        &f.v4addr,
        &f.v4gw,
        ("192.168.1.20/24", "192.168.1.1"),
        Msg::V4,
        Msg::V4Addr,
        Msg::V4Gw,
    );

    let presets: Vec<Element<'a, Message>> = DNS_PRESETS
        .iter()
        .enumerate()
        .map(|(i, (label, _))| {
            button(*label)
                .size(ControlSize::Sm)
                .on_press(m(Msg::Preset(i)))
                .into()
        })
        .collect();
    let dns = group("DNS")
        .first(true)
        .block(sheet_row(
            "Automatic DNS",
            "Use the servers the network hands out, as well as any below.",
            false,
            vec![switch(f.auto_dns).on_toggle(|v| m(Msg::AutoDns(v))).into()],
        ))
        .block(form(vec![
            text_field("1.1.1.1, 2606:4700:4700::1111", f.dns.clone())
                .mono(true)
                .label("Servers")
                .optional(f.auto_dns)
                .helper("IPv4 and IPv6, separated by commas.")
                .on_input(|v| m(Msg::Dns(v)))
                .into(),
            IcedRow::with_children(presets)
                .spacing(s.space_s)
                .wrap()
                .into(),
            text_field("home.arpa, corp.example.com", f.search.clone())
                .mono(true)
                .label("Search domains")
                .optional(true)
                .helper("Short names are looked up in these. ~. sends every lookup to this connection's servers.")
                .on_input(|v| m(Msg::Search(v)))
                .into(),
        ]))
        .block(sheet_row(
            "DNS over TLS",
            "Encrypts lookups to servers that support it. Opportunistic falls back to plain DNS.",
            true,
            vec![seg(
                vec![
                    ("-1".to_string(), "Default"),
                    ("0".to_string(), "Off"),
                    ("1".to_string(), "Opportunistic"),
                    ("2".to_string(), "On"),
                ],
                f.dot.clone(),
                false,
                |v| m(Msg::Dot(v)),
            )],
        ));

    let v6 = ip_group(
        "IPv6",
        &f.v6,
        &f.v6addr,
        &f.v6gw,
        ("2001:db8::20/64", "2001:db8::1"),
        Msg::V6,
        Msg::V6Addr,
        Msg::V6Gw,
    );

    let advanced = group("Advanced").first(true).block(form(vec![
        text_field("Automatic", f.mtu.clone())
            .mono(true)
            .label("MTU")
            .optional(true)
            .helper("Leave it empty unless your network needs another packet size (576–9000).")
            .on_input(|v| m(Msg::Mtu(v)))
            .into(),
    ]));

    vec![
        now.view(cx),
        general.view(cx),
        v4.view(cx),
        dns.view(cx),
        v6.view(cx),
        advanced.view(cx),
    ]
}

/// IPv4 or IPv6: the method, and the address and gateway when it is Manual.
#[allow(clippy::too_many_arguments)]
fn ip_group<'a>(
    title: &'a str,
    method: &'a str,
    addr: &'a str,
    gw: &'a str,
    placeholders: (&'a str, &'a str),
    pick: fn(String) -> Msg,
    on_addr: fn(String) -> Msg,
    on_gw: fn(String) -> Msg,
) -> parts::Group<'a> {
    let s = ewe::theme::tokens().size;
    // a method set elsewhere (link-local, shared, ignore …) stays pickable
    let mut options: Vec<(String, &'a str)> =
        METHODS.iter().map(|(v, l)| (v.to_string(), *l)).collect();
    if !METHODS.iter().any(|(v, _)| *v == method) {
        options.push((method.to_string(), method));
    }
    let mut g = group(title).first(true).block(sheet_row(
        "Configuration",
        "",
        true,
        vec![seg(options, method.to_string(), false, move |v| m(pick(v)))],
    ));
    if method == "manual" {
        let fields: Vec<Element<'a, Message>> = vec![
            text_field(placeholders.0, addr.to_string())
                .mono(true)
                .label("Address")
                .on_input(move |v| m(on_addr(v)))
                .into(),
            text_field(placeholders.1, gw.to_string())
                .mono(true)
                .label("Gateway")
                .optional(true)
                .on_input(move |v| m(on_gw(v)))
                .into(),
        ];
        let grid =
            crate::grid::fill_grid(fields, 8.0 * s.control_md, s.space_s + s.space_xs).start();
        g = g.block(container(grid).padding(s.space_s).width(Length::Fill));
    }
    g
}
