//! Network and Bluetooth: what `Network.svelte`, `NetDetails.svelte` and
//! `Bluetooth.svelte` (ewe Settings 0.27.1) computed from the back end's
//! answers, in Rust — the answers' shapes, the words the pages put on them,
//! and the connection-details form (`NetDetails.svelte`'s `load`, `changes`
//! and `check`). No hypr.js part: the pages' own logic lived in the
//! components, so it is unit-tested here rather than run against node.
//!
//! The answers are read leniently, as the page read them (a missing field is
//! JavaScript's `undefined`: empty, false or absent).

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::js;

// ---------------------------------------------------------------------------
// net_status, net_connections
// ---------------------------------------------------------------------------

/// `net_status`: Wi-Fi, the wired port, the active connections, the VPNs,
/// this computer's addresses and the SSH hosts (`~/.ssh/config`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NetStatus {
    pub has_wifi: bool,
    pub wifi_on: bool,
    /// The first ethernet port (`null`: none).
    pub wired: Option<Wired>,
    /// The networks nearby, the connected one first, then by signal.
    pub wifi: Vec<Wifi>,
    /// Saved Wi-Fi profiles by SSID.
    pub saved: BTreeMap<String, Saved>,
    pub active: Vec<Active>,
    pub ips: Vec<String>,
    pub vpn: Vec<Vpn>,
    pub ssh_hosts: Vec<String>,
}

impl NetStatus {
    /// The answer as the page took it (anything unreadable is an error, as a
    /// rejected `invoke` was).
    pub fn from_value(v: Value) -> Result<NetStatus, String> {
        serde_json::from_value(v).map_err(|e| format!("net_status: unexpected answer: {e}"))
    }

    /// `activeSsid`: the network Wi-Fi is connected to ("" for none).
    pub fn active_ssid(&self) -> &str {
        self.wifi
            .iter()
            .find(|w| w.active)
            .map(|w| w.ssid.as_str())
            .unwrap_or("")
    }

    /// The Wi-Fi row's description: "Connected to office", "On, not
    /// connected" or "Off".
    pub fn wifi_sub(&self) -> String {
        if !self.wifi_on {
            return "Off".into();
        }
        match self.active_ssid() {
            "" => "On, not connected".into(),
            s => format!("Connected to {s}"),
        }
    }

    /// `wifiShown`: the first [`FEW`] networks, or all of them.
    pub fn wifi_shown(&self, all: bool) -> &[Wifi] {
        if all || self.wifi.len() <= FEW {
            &self.wifi
        } else {
            &self.wifi[..FEW]
        }
    }

    /// The active connections the page lists (not the loopback).
    pub fn listed_active(&self) -> impl Iterator<Item = &Active> {
        self.active.iter().filter(|c| c.kind != "loopback")
    }

    /// `connect(w)`'s first question: does joining `w` need a password typed
    /// here? A secured network with no saved profile, or one whose key sits
    /// with a secret agent ewe does not have.
    pub fn needs_key(&self, w: &Wifi) -> bool {
        let saved = self.saved.get(&w.ssid);
        !w.sec.is_empty() && saved.is_none_or(|s| s.psk == "agent")
    }

    /// The saved profile's name for `ssid` (what `wifi_connect` joins).
    pub fn profile_of(&self, ssid: &str) -> Option<String> {
        self.saved.get(ssid).map(|s| s.name.clone())
    }
}

/// Nearby networks shown before "Show all N networks".
pub const FEW: usize = 6;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Wired {
    pub dev: String,
    /// NetworkManager's device state: "connected", "connecting (getting IP
    /// configuration)", "disconnected", "unavailable" (no cable) …
    pub state: String,
}

impl Wired {
    /// No cable plugged in.
    pub fn unavailable(&self) -> bool {
        self.state == "unavailable"
    }

    /// The switch is on: connected or connecting.
    pub fn on(&self) -> bool {
        wired_is(&self.state, "connected") || wired_is(&self.state, "connecting")
    }

    /// The Wired row's description.
    pub fn sub(&self, busy: bool) -> &'static str {
        if self.unavailable() {
            "No cable plugged in"
        } else if wired_is(&self.state, "connected") {
            "Connected"
        } else if wired_is(&self.state, "connecting") || busy {
            "Connecting…"
        } else {
            "Off"
        }
    }
}

/// `wiredIs(s, w)`: a device state is "connecting (getting IP
/// configuration)", "connected (externally)" … — the bare word never matches
/// on its own.
pub fn wired_is(state: &str, word: &str) -> bool {
    state.starts_with(word)
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Wifi {
    pub ssid: String,
    #[serde(deserialize_with = "number")]
    pub signal: f64,
    /// The security ("WPA2", "WPA3", "" for an open network).
    pub sec: String,
    pub active: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Saved {
    /// The profile's name (what `wifi_connect` brings up).
    pub name: String,
    /// "stored", "agent" or "none".
    pub psk: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Active {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub dev: String,
    pub state: String,
}

impl Active {
    /// "Wi-Fi · Connected".
    pub fn value(&self) -> String {
        format!("{} · {}", type_word(&self.kind), state_word(&self.state))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Vpn {
    pub name: String,
    pub active: bool,
}

/// One saved Wi-Fi or wired profile (`net_connections`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Conn {
    pub uuid: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub dev: String,
    pub active: bool,
}

impl Conn {
    pub fn from_values(v: Vec<Value>) -> Vec<Conn> {
        v.into_iter()
            .filter_map(|c| serde_json::from_value(c).ok())
            .collect()
    }

    /// Its row's glyph: Wi-Fi or a cable.
    pub fn glyph(&self) -> &'static str {
        if self.kind == "802-11-wireless" {
            "wifi"
        } else {
            "cable"
        }
    }

    /// "Wi-Fi · Connected" or "Wi-Fi".
    pub fn sub(&self) -> String {
        format!(
            "{}{}",
            type_word(&self.kind),
            if self.active { " · Connected" } else { "" }
        )
    }
}

/// What NetworkManager says, in words a person uses.
pub fn state_word(s: &str) -> String {
    match s {
        "activated" => "Connected".into(),
        "activating" => "Connecting…".into(),
        "deactivating" => "Disconnecting…".into(),
        _ => s.into(),
    }
}

/// A connection type, in words.
pub fn type_word(t: &str) -> String {
    match t {
        "802-11-wireless" => "Wi-Fi".into(),
        "802-3-ethernet" => "Wired".into(),
        "wireguard" => "WireGuard".into(),
        "vpn" => "VPN".into(),
        _ => t.into(),
    }
}

/// The signal as the Wi-Fi glyph's arcs (Lucide names).
pub fn bars(signal: f64) -> &'static str {
    if signal >= 67.0 {
        "wifi"
    } else if signal >= 34.0 {
        "wifi-high"
    } else if signal >= 15.0 {
        "wifi-low"
    } else {
        "wifi-zero"
    }
}

/// A VPN that failed for want of secrets (`/secrets|--ask|agent/i`): the
/// page asks for them inline instead of showing the error.
pub fn wants_credentials(err: &str) -> bool {
    let e = err.to_lowercase();
    e.contains("secrets") || e.contains("--ask") || e.contains("agent")
}

/// The Add a VPN sheet's kinds.
pub const VPN_KINDS: [(&str, &str); 3] = [
    ("l2tp", "L2TP/IPsec"),
    ("openvpn", "OpenVPN, from a file"),
    ("wireguard", "WireGuard, from a file"),
];

// ---------------------------------------------------------------------------
// The connection details sheet (NetDetails.svelte)
// ---------------------------------------------------------------------------

/// `net_conn_details`: one profile's settings (the keys the sheet may
/// change, as nmcli printed them) and what is live while it is up.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ConnDetails {
    pub uuid: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub dev: String,
    pub settings: BTreeMap<String, Value>,
    pub live: BTreeMap<String, Value>,
}

impl ConnDetails {
    pub fn from_value(v: Value) -> Result<ConnDetails, String> {
        serde_json::from_value(v).map_err(|e| format!("net_conn_details: unexpected answer: {e}"))
    }

    /// `s(k)`: a setting as text ("" when absent).
    pub fn s(&self, k: &str) -> String {
        match self.settings.get(k) {
            None | Some(Value::Null) => String::new(),
            Some(v) => js_string(v),
        }
    }

    /// `live(k)`: a live list (addresses, DNS servers …).
    pub fn live(&self, k: &str) -> Vec<String> {
        match self.live.get(k) {
            Some(Value::Array(a)) => a.iter().map(js_string).collect(),
            _ => Vec::new(),
        }
    }

    /// The hardware address while it is up.
    pub fn hwaddr(&self) -> Option<String> {
        match self.live.get("HWADDR") {
            None | Some(Value::Null) => None,
            Some(v) => Some(js_string(v)).filter(|s| !s.is_empty()),
        }
    }

    /// The link family whose MAC and MTU keys the profile answers for.
    pub fn link(&self) -> &'static str {
        if self.kind == "802-11-wireless" {
            "802-11-wireless"
        } else {
            "802-3-ethernet"
        }
    }

    /// The "Now" group's facts, in order: (name, value).
    pub fn now(&self) -> Vec<(&'static str, String)> {
        let mut out = vec![("Device", self.dev.clone())];
        if let Some(hw) = self.hwaddr() {
            out.push(("Hardware address", hw));
        }
        for a in self.live("IP4.ADDRESS") {
            out.push(("IPv4 address", a));
        }
        if let Some(g) = self.live("IP4.GATEWAY").into_iter().next() {
            out.push(("Gateway", g));
        }
        for a in self.live("IP6.ADDRESS") {
            out.push(("IPv6 address", a));
        }
        let dns: Vec<String> = self
            .live("IP4.DNS")
            .into_iter()
            .chain(self.live("IP6.DNS"))
            .collect();
        if !dns.is_empty() {
            out.push(("DNS servers", dns.join(", ")));
        }
        let dom = self.live("IP4.DOMAIN");
        if !dom.is_empty() {
            out.push(("Domain", dom.join(", ")));
        }
        out
    }

    /// `parseInt(s("connection.dns-over-tls"), 10)` as the form's value.
    fn dot(&self) -> String {
        let n = parse_int10(&self.s("connection.dns-over-tls"));
        if n.is_nan() {
            "-1".into()
        } else {
            js::num(n)
        }
    }
}

/// `String(v)` for a JSON value.
fn js_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => js::num(n.as_f64().unwrap_or(f64::NAN)),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".into(),
        Value::Array(a) => a.iter().map(js_string).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// `parseInt(s, 10)`.
fn parse_int10(s: &str) -> f64 {
    let s = s.trim_start_matches(js::is_space);
    let (neg, rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return f64::NAN;
    }
    let v: f64 = digits.parse().unwrap_or(f64::NAN);
    if neg {
        -v
    } else {
        v
    }
}

/// `norm(v)`: "a, b c" → "a,b,c" — how the back end writes lists, so a
/// compare is fair.
pub fn norm(v: &str) -> String {
    v.split(|c: char| c == ',' || js::is_space(c))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(",")
}

/// `MAC_RE`: `/^[0-9a-f]{2}(:[0-9a-f]{2}){5}$/i`.
pub fn is_mac(s: &str) -> bool {
    let p: Vec<&str> = s.split(':').collect();
    p.len() == 6
        && p.iter()
            .all(|b| b.len() == 2 && b.chars().all(|c| c.is_ascii_hexdigit()))
}

/// The sheet's form (`f`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConnForm {
    pub auto: bool,
    /// "unknown" (Automatic), "yes", "no".
    pub metered: String,
    /// DNS over TLS: "-1" (Default), "0", "1", "2".
    pub dot: String,
    pub v4: String,
    pub v4addr: String,
    pub v4gw: String,
    pub auto_dns: bool,
    pub dns: String,
    pub search: String,
    pub v6: String,
    pub v6addr: String,
    pub v6gw: String,
    /// "default", "permanent", "stable", "random", "custom" (or a value
    /// nmcli had that none of these is, kept as it was).
    pub mac: String,
    pub mac_custom: String,
    pub mtu: String,
}

/// "a,b" → "a, b": a list as the form shows it.
fn spaced(list: &str) -> String {
    list.replace(',', ", ")
}

impl ConnForm {
    /// `load()`: the form from the profile.
    pub fn of(d: &ConnDetails) -> ConnForm {
        let lk = d.link();
        let mac = d.s(&format!("{lk}.cloned-mac-address"));
        let mtu = d.s(&format!("{lk}.mtu"));
        let or = |v: String, dflt: &str| if v.is_empty() { dflt.to_string() } else { v };
        let dns = [norm(&d.s("ipv4.dns")), norm(&d.s("ipv6.dns"))]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(",");
        let mac_ok = is_mac(&mac);
        ConnForm {
            auto: d.s("connection.autoconnect") != "no",
            metered: or(d.s("connection.metered"), "unknown"),
            dot: d.dot(),
            v4: or(d.s("ipv4.method"), "auto"),
            v4addr: spaced(&norm(&d.s("ipv4.addresses"))),
            v4gw: d.s("ipv4.gateway"),
            auto_dns: d.s("ipv4.ignore-auto-dns") != "yes",
            dns: spaced(&dns),
            search: spaced(&norm(&d.s("ipv4.dns-search"))),
            v6: or(d.s("ipv6.method"), "auto"),
            v6addr: spaced(&norm(&d.s("ipv6.addresses"))),
            v6gw: d.s("ipv6.gateway"),
            mac: if mac_ok {
                "custom".into()
            } else {
                or(mac.clone(), "default")
            },
            mac_custom: if mac_ok { mac } else { String::new() },
            mtu: if is_digits(&mtu) && mtu != "0" {
                mtu
            } else {
                String::new()
            },
        }
    }

    /// `check()`: what stops a save, in words ("" — nothing).
    pub fn check(&self) -> Option<&'static str> {
        if self.v4 == "manual" && norm(&self.v4addr).is_empty() {
            return Some("Manual IPv4 needs at least one address, like 192.168.1.20/24.");
        }
        if self.v6 == "manual" && norm(&self.v6addr).is_empty() {
            return Some("Manual IPv6 needs at least one address.");
        }
        if !self.auto_dns && norm(&self.dns).is_empty() {
            return Some("Add a DNS server, or turn Automatic DNS back on.");
        }
        if self.mac == "custom" && !is_mac(js::trim(&self.mac_custom)) {
            return Some("A MAC address looks like 02:1a:2b:3c:4d:5e.");
        }
        None
    }

    /// `changes()`: the form as nmcli keys, only those that differ from the
    /// profile — in the order the page put them.
    pub fn changes(&self, d: &ConnDetails) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        let put = |out: &mut Vec<(String, String)>, k: &str, v: String| {
            let is_list =
                k.ends_with(".addresses") || k.ends_with(".dns") || k.ends_with(".dns-search");
            let cur = if is_list { norm(&d.s(k)) } else { d.s(k) };
            if v != cur {
                out.push((k.to_string(), v));
            }
        };
        put(
            &mut out,
            "connection.autoconnect",
            if self.auto { "yes" } else { "no" }.into(),
        );
        put(&mut out, "connection.metered", self.metered.clone());
        // compared as a number: the profile may say "-1 (default)"
        if d.dot() != self.dot {
            out.push(("connection.dns-over-tls".into(), self.dot.clone()));
        }
        let manual = |m: &str, v: &str| {
            if m == "manual" {
                v.to_string()
            } else {
                String::new()
            }
        };
        put(&mut out, "ipv4.method", self.v4.clone());
        put(
            &mut out,
            "ipv4.addresses",
            manual(&self.v4, &norm(&self.v4addr)),
        );
        put(
            &mut out,
            "ipv4.gateway",
            manual(&self.v4, js::trim(&self.v4gw)),
        );
        put(&mut out, "ipv6.method", self.v6.clone());
        put(
            &mut out,
            "ipv6.addresses",
            manual(&self.v6, &norm(&self.v6addr)),
        );
        put(
            &mut out,
            "ipv6.gateway",
            manual(&self.v6, js::trim(&self.v6gw)),
        );
        let all = norm(&self.dns);
        let all: Vec<&str> = all.split(',').filter(|a| !a.is_empty()).collect();
        let v4: Vec<&str> = all.iter().filter(|a| !a.contains(':')).copied().collect();
        let v6: Vec<&str> = all.iter().filter(|a| a.contains(':')).copied().collect();
        put(&mut out, "ipv4.dns", v4.join(","));
        put(&mut out, "ipv6.dns", v6.join(","));
        put(&mut out, "ipv4.dns-search", norm(&self.search));
        let ignore = if self.auto_dns { "no" } else { "yes" };
        put(&mut out, "ipv4.ignore-auto-dns", ignore.into());
        put(&mut out, "ipv6.ignore-auto-dns", ignore.into());
        let link = d.link();
        let mac = match self.mac.as_str() {
            "custom" => js::trim(&self.mac_custom).to_string(),
            "default" => String::new(),
            m => m.to_string(),
        };
        put(&mut out, &format!("{link}.cloned-mac-address"), mac);
        let mtu = match js::trim(&self.mtu) {
            "" => "0".to_string(),
            m => m.to_string(),
        };
        let cur = d.s(&format!("{link}.mtu"));
        let cur = if is_digits(&cur) { cur } else { "0".into() };
        if mtu != cur {
            out.push((format!("{link}.mtu"), mtu));
        }
        out
    }
}

/// `/^\d+$/`.
fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// The DNS presets under the servers field.
pub const DNS_PRESETS: [(&str, &str); 3] = [
    ("Cloudflare", "1.1.1.1, 1.0.0.1, 2606:4700:4700::1111"),
    ("Google", "8.8.8.8, 8.8.4.4, 2001:4860:4860::8888"),
    ("Quad9", "9.9.9.9, 149.112.112.112, 2620:fe::fe"),
];

/// An IP configuration's methods.
pub const METHODS: [(&str, &str); 3] = [
    ("auto", "Automatic"),
    ("manual", "Manual"),
    ("disabled", "Off"),
];

/// `withCurrent(cur)`: the methods, plus one set elsewhere (link-local,
/// shared, ignore …) so it stays pickable.
pub fn with_current(cur: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = METHODS
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    if !METHODS.iter().any(|(m, _)| *m == cur) {
        v.push((cur.to_string(), cur.to_string()));
    }
    v
}

// ---------------------------------------------------------------------------
// Bluetooth (Bluetooth.svelte)
// ---------------------------------------------------------------------------

/// `bt_status` (ewe-bt): the adapter (`null`: none) and the devices it knows.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct BtStatus {
    pub adapter: Option<Adapter>,
    pub devices: Vec<Device>,
}

impl BtStatus {
    pub fn from_value(v: Value) -> Result<BtStatus, String> {
        serde_json::from_value(v).map_err(|e| format!("bt_status: unexpected answer: {e}"))
    }

    pub fn powered(&self) -> bool {
        self.adapter.as_ref().is_some_and(|a| a.powered)
    }

    /// Discovery runs (someone started it: Quick settings, this page).
    pub fn discovering(&self) -> bool {
        self.adapter.as_ref().is_some_and(|a| a.discovering)
    }

    /// My devices.
    pub fn paired(&self) -> impl Iterator<Item = &Device> {
        self.devices.iter().filter(|d| d.paired)
    }

    /// Nearby devices: unpaired and with a name — bare addresses are beacons
    /// and TVs advertising, noise.
    pub fn nearby(&self) -> impl Iterator<Item = &Device> {
        self.devices
            .iter()
            .filter(|d| !d.paired && !d.name.is_empty() && d.name != d.address)
    }

    pub fn device(&self, address: &str) -> Option<&Device> {
        self.devices.iter().find(|d| d.address == address)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Adapter {
    pub powered: bool,
    pub discoverable: bool,
    pub discovering: bool,
    pub alias: String,
}

impl Adapter {
    /// The Bluetooth row's description.
    pub fn sub(&self) -> String {
        if self.powered {
            format!("On. Other devices see this computer as “{}”.", self.alias)
        } else {
            "Off".into()
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Device {
    pub address: String,
    pub name: String,
    /// bluez's Icon ("audio-headset", "input-keyboard", "phone" …).
    pub icon: String,
    pub paired: bool,
    pub connected: bool,
    pub trusted: bool,
    #[serde(deserialize_with = "opt_number")]
    pub battery: Option<f64>,
    #[serde(deserialize_with = "opt_number")]
    pub rssi: Option<f64>,
}

impl Device {
    /// bluez's Icon → the Lucide glyph the shell's BtAgent uses.
    pub fn glyph(&self) -> &'static str {
        match self.icon.as_str() {
            "audio-headset" => "headset",
            "audio-headphones" => "headphones",
            "audio-card" | "audio-speakers" => "speaker",
            "input-keyboard" => "keyboard",
            "input-mouse" => "mouse",
            "input-gaming" => "gamepad-2",
            "input-tablet" => "tablet",
            "phone" => "smartphone",
            "computer" => "laptop",
            "video-display" => "monitor",
            "printer" => "printer",
            "camera-photo" | "camera-video" => "camera",
            "multimedia-player" => "music",
            "network-wireless" => "wifi",
            _ if self.connected => "bluetooth-connected",
            _ => "bluetooth",
        }
    }

    /// `status(d)`: what is going on with a device ("" for nothing).
    pub fn status(&self, busy: bool) -> String {
        if busy {
            return if self.paired {
                if self.connected {
                    "Disconnecting…"
                } else {
                    "Connecting…"
                }
            } else {
                "Pairing…"
            }
            .into();
        }
        if self.connected {
            return self
                .battery
                .map(|b| format!("Battery {}%", js::num(b)))
                .unwrap_or_default();
        }
        if self.paired {
            "Not connected".into()
        } else {
            String::new()
        }
    }

    /// A paired device's description: its status, and "Not trusted" (None:
    /// no line at all).
    pub fn paired_desc(&self, busy: bool) -> Option<String> {
        let st = self.status(busy);
        if st.is_empty() && self.trusted {
            return None;
        }
        let sep = if !st.is_empty() && !self.trusted {
            " · "
        } else {
            ""
        };
        let tr = if self.trusted { "" } else { "Not trusted" };
        Some(format!("{st}{sep}{tr}"))
    }
}

/// The signal strength in words, not dBm.
pub fn signal(rssi: Option<f64>) -> &'static str {
    match rssi {
        None => "",
        Some(r) if r >= -60.0 => "Strong signal",
        Some(r) if r >= -75.0 => "Good signal",
        Some(_) => "Weak signal",
    }
}

/// How long Search keeps discovery running (`btScan(SCAN_SECS)`).
pub const SCAN_SECS: u32 = 30;

/// A JSON number (or a numeric string) as f64; 0 for anything else.
fn number<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    let v = Value::deserialize(d)?;
    Ok(to_number(&v).unwrap_or(0.0))
}

/// `null` / absent → None.
fn opt_number<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    let v = Option::<Value>::deserialize(d)?;
    Ok(v.as_ref().and_then(to_number))
}

fn to_number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => Some(js::parse_float(s)).filter(|f| !f.is_nan()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn mock_status() -> NetStatus {
        NetStatus::from_value(json!({
            "hasWifi": true, "wifiOn": true,
            "wired": { "dev": "enp3s0", "state": "unavailable" },
            "wifi": [
                { "ssid": "office", "signal": 82, "sec": "WPA2", "active": true },
                { "ssid": "Cafe Guest", "signal": 55, "sec": "", "active": false },
                { "ssid": "ნინოს ქსელი", "signal": 30, "sec": "WPA3", "active": false }
            ],
            "saved": { "office": { "name": "office", "psk": "stored" } },
            "active": [{ "name": "office", "type": "802-11-wireless", "dev": "wlan0", "state": "activated" },
                       { "name": "lo", "type": "loopback", "dev": "lo", "state": "activated" }],
            "ips": ["192.168.1.24/24"],
            "vpn": [{ "name": "Work", "active": false }],
            "sshHosts": ["build-box"]
        }))
        .unwrap()
    }

    #[test]
    fn the_status_reads_as_the_page_read_it() {
        let st = mock_status();
        assert_eq!(st.wifi_sub(), "Connected to office");
        assert_eq!(st.active_ssid(), "office");
        assert_eq!(st.listed_active().count(), 1, "the loopback is not listed");
        assert_eq!(st.active[0].value(), "Wi-Fi · Connected");
        assert_eq!(st.ssh_hosts, ["build-box"]);
        // a saved profile with its key joins without asking; an open network
        // never asks; a secured unknown one does
        assert!(!st.needs_key(&st.wifi[0]));
        assert!(!st.needs_key(&st.wifi[1]));
        assert!(st.needs_key(&st.wifi[2]));
        let mut agent = st.clone();
        agent.saved.get_mut("office").unwrap().psk = "agent".into();
        assert!(agent.needs_key(&agent.wifi[0]));
        assert_eq!(st.profile_of("office").as_deref(), Some("office"));
        assert_eq!(st.profile_of("Cafe Guest"), None);
        // off, and on without a network
        let mut off = st.clone();
        off.wifi_on = false;
        assert_eq!(off.wifi_sub(), "Off");
        off.wifi_on = true;
        off.wifi[0].active = false;
        assert_eq!(off.wifi_sub(), "On, not connected");
        // missing fields are JavaScript's undefined
        let bare = NetStatus::from_value(json!({ "wired": null })).unwrap();
        assert!(bare.wired.is_none() && bare.wifi.is_empty() && !bare.has_wifi);
        assert!(NetStatus::from_value(json!("")).is_err());
    }

    #[test]
    fn six_networks_then_show_all() {
        let mut st = mock_status();
        for i in 0..6 {
            st.wifi.push(Wifi {
                ssid: format!("n{i}"),
                ..Wifi::default()
            });
        }
        assert_eq!(st.wifi_shown(false).len(), FEW);
        assert_eq!(st.wifi_shown(true).len(), 9);
    }

    #[test]
    fn the_wired_port_in_words() {
        let w = |s: &str| Wired {
            dev: "enp3s0".into(),
            state: s.into(),
        };
        assert_eq!(w("unavailable").sub(false), "No cable plugged in");
        assert!(!w("unavailable").on());
        assert_eq!(w("connected").sub(false), "Connected");
        assert_eq!(w("connected (externally)").sub(false), "Connected");
        assert!(w("connected (externally)").on());
        assert_eq!(
            w("connecting (getting IP configuration)").sub(false),
            "Connecting…"
        );
        assert!(w("connecting (getting IP configuration)").on());
        assert_eq!(w("disconnected").sub(false), "Off");
        assert_eq!(w("disconnected").sub(true), "Connecting…");
        assert!(!w("disconnected").on());
    }

    #[test]
    fn words_glyphs_and_the_credentials_question() {
        assert_eq!(state_word("activated"), "Connected");
        assert_eq!(state_word("activating"), "Connecting…");
        assert_eq!(state_word("deactivating"), "Disconnecting…");
        assert_eq!(state_word("odd"), "odd");
        assert_eq!(type_word("802-3-ethernet"), "Wired");
        assert_eq!(type_word("wireguard"), "WireGuard");
        assert_eq!(type_word("vpn"), "VPN");
        assert_eq!(type_word("bridge"), "bridge");
        assert_eq!(bars(82.0), "wifi");
        assert_eq!(bars(67.0), "wifi");
        assert_eq!(bars(55.0), "wifi-high");
        assert_eq!(bars(30.0), "wifi-low");
        assert_eq!(bars(9.0), "wifi-zero");
        assert!(wants_credentials(
            "Error: Connection activation failed: secrets were required, but not provided. Use --ask"
        ));
        assert!(wants_credentials("no secret AGENT available"));
        assert!(!wants_credentials("Error: unknown connection 'Work'"));
        let c = Conn::from_values(vec![
            json!({ "uuid": "1", "name": "office", "type": "802-11-wireless", "active": true, "dev": "wlan0" }),
            json!({ "uuid": "2", "name": "Home", "type": "802-3-ethernet", "active": false }),
            json!("junk"),
        ]);
        assert_eq!(c.len(), 2);
        assert_eq!(
            (c[0].glyph(), c[0].sub().as_str()),
            ("wifi", "Wi-Fi · Connected")
        );
        assert_eq!((c[1].glyph(), c[1].sub().as_str()), ("cable", "Wired"));
    }

    fn office() -> ConnDetails {
        ConnDetails::from_value(json!({ "uuid": "1", "name": "office", "type": "802-11-wireless", "dev": "wlan0",
            "settings": { "connection.autoconnect": "yes", "connection.metered": "unknown", "connection.dns-over-tls": "-1",
                "ipv4.method": "auto", "ipv4.addresses": "", "ipv4.gateway": "", "ipv4.dns": "", "ipv4.dns-search": "",
                "ipv4.ignore-auto-dns": "no", "ipv6.method": "auto", "ipv6.addresses": "", "ipv6.gateway": "",
                "ipv6.dns": "", "ipv6.ignore-auto-dns": "no", "802-11-wireless.cloned-mac-address": "", "802-11-wireless.mtu": "auto" },
            "live": { "IP4.ADDRESS": ["192.168.1.24/24"], "IP4.GATEWAY": ["192.168.1.1"], "IP4.DNS": ["192.168.1.1"],
                "IP4.DOMAIN": ["home.arpa"], "IP6.ADDRESS": ["fe80::1c2b:3aff:fe4d:5e6f/64"], "HWADDR": "3C:22:FB:12:34:56" } }))
        .unwrap()
    }

    #[test]
    fn the_details_form_loads_and_an_untouched_form_changes_nothing() {
        let d = office();
        let f = ConnForm::of(&d);
        assert!(f.auto && f.auto_dns);
        assert_eq!(
            (
                f.metered.as_str(),
                f.dot.as_str(),
                f.v4.as_str(),
                f.v6.as_str()
            ),
            ("unknown", "-1", "auto", "auto")
        );
        assert_eq!(
            (f.mac.as_str(), f.mtu.as_str()),
            ("default", ""),
            "mtu \"auto\" is empty"
        );
        assert!(f.changes(&d).is_empty());
        assert_eq!(f.check(), None);
        assert_eq!(
            d.now(),
            vec![
                ("Device", "wlan0".to_string()),
                ("Hardware address", "3C:22:FB:12:34:56".into()),
                ("IPv4 address", "192.168.1.24/24".into()),
                ("Gateway", "192.168.1.1".into()),
                ("IPv6 address", "fe80::1c2b:3aff:fe4d:5e6f/64".into()),
                ("DNS servers", "192.168.1.1".into()),
                ("Domain", "home.arpa".into()),
            ]
        );
    }

    #[test]
    fn the_form_sends_only_what_changed_in_the_pages_order() {
        let d = office();
        let mut f = ConnForm::of(&d);
        f.v4 = "manual".into();
        f.v4addr = "192.168.1.20/24 , 10.0.0.2/8".into();
        f.v4gw = " 192.168.1.1 ".into();
        f.dot = "2".into();
        f.auto = false;
        f.dns = "1.1.1.1, 2606:4700:4700::1111 1.0.0.1".into();
        f.auto_dns = false;
        f.mac = "stable".into();
        f.mtu = " 1400 ".into();
        let c = f.changes(&d);
        let keys: Vec<&str> = c.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            keys,
            [
                "connection.autoconnect",
                "connection.dns-over-tls",
                "ipv4.method",
                "ipv4.addresses",
                "ipv4.gateway",
                "ipv4.dns",
                "ipv6.dns",
                "ipv4.ignore-auto-dns",
                "ipv6.ignore-auto-dns",
                "802-11-wireless.cloned-mac-address",
                "802-11-wireless.mtu",
            ]
        );
        let get = |k: &str| c.iter().find(|(x, _)| x == k).unwrap().1.clone();
        assert_eq!(get("ipv4.addresses"), "192.168.1.20/24,10.0.0.2/8");
        assert_eq!(get("ipv4.gateway"), "192.168.1.1");
        assert_eq!(get("ipv4.dns"), "1.1.1.1,1.0.0.1");
        assert_eq!(get("ipv6.dns"), "2606:4700:4700::1111");
        assert_eq!(get("connection.autoconnect"), "no");
        assert_eq!(get("802-11-wireless.mtu"), "1400");
        // back to Automatic: the addresses go with it
        let mut d2 = d.clone();
        d2.settings.insert("ipv4.method".into(), json!("manual"));
        d2.settings
            .insert("ipv4.addresses".into(), json!("192.168.1.20/24"));
        let mut f2 = ConnForm::of(&d2);
        assert_eq!(f2.v4addr, "192.168.1.20/24");
        f2.v4 = "auto".into();
        assert_eq!(
            f2.changes(&d2),
            vec![
                ("ipv4.method".to_string(), "auto".to_string()),
                ("ipv4.addresses".into(), String::new())
            ]
        );
    }

    #[test]
    fn the_form_checks_and_keeps_odd_values() {
        let mut d = office();
        d.settings.insert(
            "802-11-wireless.cloned-mac-address".into(),
            json!("02:1A:2B:3C:4D:5E"),
        );
        d.settings.insert("ipv6.method".into(), json!("link-local"));
        d.settings
            .insert("connection.dns-over-tls".into(), json!("1 (opportunistic)"));
        d.settings
            .insert("802-11-wireless.mtu".into(), json!("1500"));
        let mut f = ConnForm::of(&d);
        assert_eq!(
            (f.mac.as_str(), f.mac_custom.as_str()),
            ("custom", "02:1A:2B:3C:4D:5E")
        );
        assert_eq!(f.dot, "1");
        assert_eq!(f.mtu, "1500");
        assert_eq!(with_current(&f.v6).len(), 4, "link-local stays pickable");
        assert_eq!(with_current("auto").len(), 3);
        assert!(
            f.changes(&d).is_empty(),
            "a DoT of \"1 (opportunistic)\" is 1"
        );
        f.mac_custom = "nope".into();
        assert_eq!(
            f.check(),
            Some("A MAC address looks like 02:1a:2b:3c:4d:5e.")
        );
        f.mac = "random".into();
        f.auto_dns = false;
        assert_eq!(
            f.check(),
            Some("Add a DNS server, or turn Automatic DNS back on.")
        );
        f.v6 = "manual".into();
        assert_eq!(f.check(), Some("Manual IPv6 needs at least one address."));
        f.v4 = "manual".into();
        assert_eq!(
            f.check(),
            Some("Manual IPv4 needs at least one address, like 192.168.1.20/24.")
        );
        // the mtu cleared: 0 against the profile's 1500
        let mut g = ConnForm::of(&d);
        g.mtu = String::new();
        assert_eq!(
            g.changes(&d),
            vec![("802-11-wireless.mtu".to_string(), "0".to_string())]
        );
        assert_eq!(norm(" a, b\u{a0}c,,"), "a,b,c");
        assert!(
            is_mac("02:1a:2b:3c:4d:5e")
                && !is_mac("02:1a:2b:3c:4d")
                && !is_mac("02-1a-2b-3c-4d-5e")
        );
    }

    #[test]
    fn bluetooth_devices_in_words() {
        let st = BtStatus::from_value(json!({
            "adapter": { "powered": true, "discoverable": false, "discovering": false, "alias": "ewe" },
            "devices": [
                { "address": "AA:BB", "name": "WH-1000XM5", "icon": "audio-headset", "paired": true, "connected": true, "trusted": true, "battery": 80 },
                { "address": "CC:DD", "name": "MX Keys", "icon": "input-keyboard", "paired": true, "connected": false, "trusted": true },
                { "address": "EE:FF", "name": "Pixel 9", "icon": "phone", "paired": false, "connected": false, "rssi": -61 },
                { "address": "11:22", "name": "11:22", "paired": false },
                { "address": "33:44", "paired": false }
            ]
        }))
        .unwrap();
        assert!(st.powered() && !st.discovering());
        assert_eq!(
            st.adapter.as_ref().unwrap().sub(),
            "On. Other devices see this computer as “ewe”."
        );
        let paired: Vec<&Device> = st.paired().collect();
        let nearby: Vec<&Device> = st.nearby().collect();
        assert_eq!(paired.len(), 2);
        assert_eq!(nearby.len(), 1, "bare addresses are noise");
        assert_eq!(paired[0].glyph(), "headset");
        assert_eq!(paired[1].glyph(), "keyboard");
        assert_eq!(nearby[0].glyph(), "smartphone");
        assert_eq!(paired[0].paired_desc(false).as_deref(), Some("Battery 80%"));
        assert_eq!(
            paired[1].paired_desc(false).as_deref(),
            Some("Not connected")
        );
        assert_eq!(
            paired[0].paired_desc(true).as_deref(),
            Some("Disconnecting…")
        );
        assert_eq!(paired[1].paired_desc(true).as_deref(), Some("Connecting…"));
        assert_eq!(nearby[0].status(true), "Pairing…");
        assert_eq!(signal(nearby[0].rssi), "Good signal");
        assert_eq!(signal(Some(-50.0)), "Strong signal");
        assert_eq!(signal(Some(-80.0)), "Weak signal");
        assert_eq!(signal(None), "");
        // untrusted, and connected without a battery
        let mut d = paired[0].clone();
        d.battery = None;
        assert_eq!(d.paired_desc(false), None);
        d.trusted = false;
        assert_eq!(d.paired_desc(false).as_deref(), Some("Not trusted"));
        d.connected = false;
        assert_eq!(
            d.paired_desc(false).as_deref(),
            Some("Not connected · Not trusted")
        );
        assert_eq!(d.glyph(), "headset");
        d.icon = "odd".into();
        assert_eq!(d.glyph(), "bluetooth");
        d.connected = true;
        assert_eq!(d.glyph(), "bluetooth-connected");
        // no adapter
        let none = BtStatus::from_value(json!({ "adapter": null, "devices": [] })).unwrap();
        assert!(!none.powered() && none.adapter.is_none());
    }
}
