//! Network and Bluetooth, run the way the window runs them (every task
//! driven, tests/common's Runner) against the demo's answers with every call
//! written down: what each control asks of the back end, in order, with the
//! arguments 0.27.1's page sent — and that a password typed on the page
//! reaches the one nmcli call it is for and nothing else (no ewe.conf, no
//! prefs, no file, no message printed, no toast, no banner).

mod common;

use common::{Runner, SOON, Tap, core, started};
use ewe::test;
use ewe_settings::Message;
use ewe_settings::demo::Demo;
use ewe_settings::pages::network::look::Secret;
use ewe_settings::pages::network::{self, details};
use ewe_settings::pages::{PageId, PageMsg, bluetooth};
use serde_json::json;

fn net(m: network::Msg) -> Message {
    Message::Page(PageMsg::Network(m))
}
fn det(m: details::Msg) -> Message {
    net(network::Msg::Details(m))
}
fn bt(m: bluetooth::Msg) -> Message {
    Message::Page(PageMsg::Bluetooth(m))
}

/// Every command that changes something (the system's or ewe's).
const WRITES: [&str; 24] = [
    "set_conf",
    "write_prefs",
    "write_config",
    "remove_config",
    "run_evals",
    "apply_colorscheme",
    "hyprctl_reload",
    "wifi_set",
    "wifi_connect",
    "wired_set",
    "connection_set",
    "vpn_set_secrets",
    "vpn_add_l2tp",
    "vpn_import",
    "net_conn_apply",
    "net_conn_forget",
    "hostname_set",
    "bt_power",
    "bt_discoverable",
    "bt_scan",
    "bt_pair",
    "bt_connect",
    "bt_disconnect",
    "bt_forget",
];

fn writes(tap: &Tap) -> Vec<String> {
    tap.names()
        .into_iter()
        .filter(|c| WRITES.contains(&c.as_str()))
        .collect()
}

/// The Network page shown, its readings in, the calls so far forgotten.
fn on_network(
    scene: &str,
) -> (
    std::sync::Arc<Tap>,
    ewe::app::Core,
    Runner,
    ewe_settings::Settings,
) {
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene(scene, true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    run.send(&mut a, &core, Message::Go(PageId::Network));
    run.settle(&mut a, &core, SOON);
    assert!(a.pages.network.status.is_some(), "net_status answered");
    tap.take();
    (tap, core, run, a)
}

fn on_bluetooth(
    scene: &str,
) -> (
    std::sync::Arc<Tap>,
    ewe::app::Core,
    Runner,
    ewe_settings::Settings,
) {
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene(scene, true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    run.send(&mut a, &core, Message::Go(PageId::Bluetooth));
    run.settle(&mut a, &core, SOON);
    assert!(a.pages.bluetooth.status.is_some(), "bt_status answered");
    tap.take();
    (tap, core, run, a)
}

/// `secret` is in the arguments of exactly the calls named, nowhere else:
/// not in any other call, not in a message the window handled (as `{:?}`
/// prints it), not in a toast or the banner.
fn only_in(tap: &Tap, run: &Runner, a: &ewe_settings::Settings, secret: &str, calls: &[&str]) {
    for (cmd, args) in tap.calls() {
        let has = args.to_string().contains(secret);
        if calls.contains(&cmd.as_str()) {
            assert!(has, "{cmd} carries the secret");
        } else {
            assert!(!has, "{cmd} must not see the secret: {args}");
        }
    }
    let log = format!("{:?}", run.log);
    assert!(!log.contains(secret), "a message printed the secret");
    assert!(!a.cx.error.contains(secret));
    assert!(!a.cx.said.clone().unwrap_or_default().contains(secret));
}

#[test]
fn opening_both_pages_reads_and_writes_nothing() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    tap.take();
    run.send(&mut a, &core, Message::Go(PageId::Network));
    run.settle(&mut a, &core, SOON);
    let names = tap.names();
    for c in [
        "addons_state",
        "hostname_get",
        "net_status",
        "net_connections",
    ] {
        assert_eq!(
            names.iter().filter(|n| *n == c).count(),
            1,
            "{c} once: {names:?}"
        );
    }
    let pos = |c: &str| names.iter().position(|n| n == c).unwrap();
    assert!(
        pos("net_connections") > pos("net_status"),
        "the profiles after the status"
    );
    run.send(&mut a, &core, Message::Go(PageId::Bluetooth));
    run.settle(&mut a, &core, SOON);
    assert!(tap.names().contains(&"bt_status".to_string()));
    assert!(writes(&tap).is_empty(), "looking wrote {:?}", writes(&tap));
    // what the page made of it
    run.send(&mut a, &core, Message::Go(PageId::Network));
    run.settle(&mut a, &core, SOON);
    let st = &a.pages.network;
    assert_eq!(st.hostname, "ewe-laptop");
    assert_eq!(st.conns.len(), 2);
    assert!(writes(&tap).is_empty());
}

#[test]
fn the_network_page_says_what_0_27_1_said() {
    let _pin = test::dark();
    let (_tap, core, _run, a) = on_network("network");
    let mut ui = test::app(&a, &core);
    for words in [
        "Network",
        "Wi-Fi, the wired connection, VPNs and this computer's name.",
        "Wi-Fi",
        "Connected to office",
        "office",
        "Connected",
        "Cafe Guest",
        "ნინოს ქსელი",
        "Wired",
        "No cable plugged in",
        "Active connections",
        "Wi-Fi · Connected",
        "IP address",
        "192.168.1.24/24",
        "Saved networks",
        "IP addresses, DNS servers and more for each network.",
        "Home",
        "VPN",
        "Work",
        "Add VPN…",
        "This computer",
        "Name on the network",
        "What other devices see. Letters, digits and dashes.",
        "ewe-laptop",
        "Rename",
        "SSH hosts",
        "Computers you've set up to reach over SSH.",
        "build-box",
    ] {
        assert!(ui.has_text(words), "{words}");
    }
    assert!(
        !ui.has_text("You can also switch them from Quick settings."),
        "only with the ewe.vpn plugin on"
    );
}

#[test]
fn every_search_row_of_both_pages_is_on_its_page() {
    // search.js' rows, held to the pages (scripts/check-search.mjs did it for
    // the Svelte files): a row's title or its group's
    let _pin = test::dark();
    let (_tap, core, mut run, mut a) = on_network("network");
    for (page, id) in [
        ("network", PageId::Network),
        ("bluetooth", PageId::Bluetooth),
    ] {
        run.send(&mut a, &core, Message::Go(id));
        run.settle(&mut a, &core, SOON);
        let mut ui = test::app(&a, &core);
        let rows = settings_core::search::rows_of(page);
        assert!(!rows.is_empty());
        for r in rows {
            let label = if r.label == "Add VPN" {
                "Add VPN…"
            } else {
                r.label
            };
            assert!(ui.has_text(label), "{page}: {}", r.label);
            assert!(ui.has_text(r.section), "{page}: {}", r.section);
        }
    }
}

#[test]
fn wifi_off_then_the_network_is_read_again() {
    let (tap, core, mut run, mut a) = on_network("network");
    run.send(&mut a, &core, net(network::Msg::ToggleWifi));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["wifi_set", "net_status", "net_connections"]);
    assert_eq!(tap.of("wifi_set")[0], json!({ "on": false }));
    // a failure is the banner, and nothing is read
    tap.take();
    tap.answer("wifi_set", Err("Error: radio is blocked".into()));
    run.send(&mut a, &core, net(network::Msg::ToggleWifi));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["wifi_set"]);
    assert_eq!(a.cx.error, "Error: radio is blocked");
}

#[test]
fn an_open_network_joins_at_once_and_a_saved_one_by_its_profile() {
    let _pin = test::dark();
    let (tap, core, mut run, mut a) = on_network("network");
    // the row's click is the join
    let msgs = {
        let mut ui = test::app(&a, &core);
        ui.click_text("Cafe Guest");
        ui.messages()
    };
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Message::Page(PageMsg::Network(network::Msg::Connect(s))) if s == "Cafe Guest"))
    );
    run.send(
        &mut a,
        &core,
        net(network::Msg::Connect("Cafe Guest".into())),
    );
    assert_eq!(
        a.pages.network.busy, "Cafe Guest",
        "Connecting… while it joins"
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.names(),
        ["wifi_connect", "net_status", "net_connections"]
    );
    assert_eq!(
        tap.of("wifi_connect")[0],
        json!({ "ssid": "Cafe Guest", "password": null, "profile": null })
    );
    assert_eq!(a.cx.said.as_deref(), Some("Connected to Cafe Guest"));
    assert!(a.pages.network.busy.is_empty());
    // the connected one: nothing
    tap.take();
    run.send(&mut a, &core, net(network::Msg::Connect("office".into())));
    run.settle(&mut a, &core, SOON);
    assert!(tap.names().is_empty());
}

#[test]
fn a_secured_network_asks_for_its_password_which_goes_to_nmcli_only() {
    let _pin = test::dark();
    let (tap, core, mut run, mut a) = on_network("network");
    let ssid = "ნინოს ქსელი";
    run.send(&mut a, &core, net(network::Msg::Connect(ssid.into())));
    run.settle(&mut a, &core, SOON);
    assert!(
        writes(&tap).is_empty(),
        "the first click only opens the password row"
    );
    assert_eq!(a.pages.network.pw_target, ssid);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Connect"));
    }
    let secret = "s3cr3t-hunter2";
    run.send(
        &mut a,
        &core,
        net(network::Msg::Password(Secret::new(secret))),
    );
    run.send(&mut a, &core, net(network::Msg::Connect(ssid.into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.names(),
        ["wifi_connect", "net_status", "net_connections"]
    );
    assert_eq!(
        tap.of("wifi_connect")[0],
        json!({ "ssid": ssid, "password": secret, "profile": null })
    );
    assert!(a.pages.network.pw_target.is_empty() && a.pages.network.pw_text.is_empty());
    only_in(&tap, &run, &a, secret, &["wifi_connect"]);
    // a failed join keeps the row (and its password) for another try
    tap.take();
    tap.answer(
        "wifi_connect",
        Err("Error: Secrets were required, but not provided.".into()),
    );
    run.send(&mut a, &core, net(network::Msg::Connect(ssid.into())));
    run.send(
        &mut a,
        &core,
        net(network::Msg::Password(Secret::new("wrong"))),
    );
    run.send(&mut a, &core, net(network::Msg::Connect(ssid.into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        a.cx.error,
        "Error: Secrets were required, but not provided."
    );
    assert_eq!(a.pages.network.pw_target, ssid);
    // Esc closes the row and wipes what was typed
    run.send(&mut a, &core, net(network::Msg::PasswordClose));
    assert!(a.pages.network.pw_target.is_empty() && a.pages.network.pw_text.is_empty());
}

#[test]
fn the_wired_switch_and_its_absent_cable() {
    let (tap, core, mut run, mut a) = on_network("network");
    run.send(&mut a, &core, net(network::Msg::ToggleWired));
    run.settle(&mut a, &core, SOON);
    assert!(tap.names().is_empty(), "no cable: nothing to switch");
    let (tap, core, mut run, mut a) = on_network("network-wired");
    run.send(&mut a, &core, net(network::Msg::ToggleWired));
    assert_eq!(a.pages.network.busy, "wired");
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["wired_set", "net_status", "net_connections"]);
    assert_eq!(
        tap.of("wired_set")[0],
        json!({ "dev": "enp3s0", "on": false })
    );
    assert_eq!(a.cx.said.as_deref(), Some("Wired off"));
}

#[test]
fn a_vpn_switches_and_one_without_secrets_asks_for_them_once() {
    let (tap, core, mut run, mut a) = on_network("network");
    run.send(&mut a, &core, net(network::Msg::VpnToggle("Work".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.names(),
        ["connection_set", "net_status", "net_connections"]
    );
    assert_eq!(
        tap.of("connection_set")[0],
        json!({ "name": "Work", "up": true })
    );
    assert_eq!(a.cx.said.as_deref(), Some("Work connected"));

    // NetworkManager wants the secrets: the form, the user from the profile
    tap.take();
    tap.answer(
        "connection_set",
        Err("Error: Connection activation failed: secrets were required, but not provided. Use --ask".into()),
    );
    tap.answer("vpn_info", Ok(json!({ "needsPsk": true, "user": "nino" })));
    run.send(&mut a, &core, net(network::Msg::VpnToggle("Work".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.names(),
        ["connection_set", "vpn_info"],
        "no banner, no reading"
    );
    assert_eq!(tap.of("vpn_info")[0], json!({ "name": "Work" }));
    assert!(a.cx.error.is_empty());
    let c = &a.pages.network.cred;
    assert_eq!(
        (c.target.as_str(), c.user.as_str(), c.needs_psk),
        ("Work", "nino", true)
    );
    {
        let _pin = test::dark();
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text(
            "This VPN needs your user name and password once. They're kept with it, so the switch works from then on."
        ));
        assert!(ui.has_text("Pre-shared key"));
    }
    // nothing typed: said, not sent
    tap.take();
    run.send(&mut a, &core, net(network::Msg::CredSave("Work".into())));
    assert_eq!(
        a.pages.network.cred.error,
        "Enter the user name and password."
    );
    assert!(tap.names().is_empty());
    // the secrets go into the profile, then it comes up
    let (pass, psk) = ("vpn-pass-7x", "psk-key-9q");
    tap.answer("connection_set", Ok(json!("")));
    run.send(
        &mut a,
        &core,
        net(network::Msg::CredPass(Secret::new(pass))),
    );
    run.send(&mut a, &core, net(network::Msg::CredPsk(Secret::new(psk))));
    run.send(&mut a, &core, net(network::Msg::CredSave("Work".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.names(),
        [
            "vpn_set_secrets",
            "connection_set",
            "net_status",
            "net_connections"
        ]
    );
    assert_eq!(
        tap.of("vpn_set_secrets")[0],
        json!({ "name": "Work", "user": "nino", "password": pass, "psk": psk })
    );
    assert_eq!(a.cx.said.as_deref(), Some("Work connected"));
    let c = &a.pages.network.cred;
    assert!(c.target.is_empty() && c.pass.is_empty() && c.psk.is_empty());
    only_in(&tap, &run, &a, pass, &["vpn_set_secrets"]);
    only_in(&tap, &run, &a, psk, &["vpn_set_secrets"]);
}

#[test]
fn a_vpn_that_fails_otherwise_is_the_banner() {
    let (tap, core, mut run, mut a) = on_network("network");
    tap.answer(
        "connection_set",
        Err("Error: unknown connection 'Work'".into()),
    );
    run.send(&mut a, &core, net(network::Msg::VpnToggle("Work".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.error, "Error: unknown connection 'Work'");
    assert!(a.pages.network.cred.target.is_empty());
}

#[test]
fn add_a_vpn_l2tp_and_from_a_file() {
    let (tap, core, mut run, mut a) = on_network("network");
    run.send(&mut a, &core, net(network::Msg::AddOpen));
    assert!(a.pages.network.add.open);
    // not ready: Add VPN does nothing
    run.send(&mut a, &core, net(network::Msg::AddSubmit));
    assert!(tap.names().is_empty());
    let pass = "l2tp-pass-3k";
    for m in [
        network::Msg::AddName("  Office VPN ".into()),
        network::Msg::AddGateway(" vpn.example.com".into()),
        network::Msg::AddUser("nino".into()),
        network::Msg::AddPass(Secret::new(pass)),
    ] {
        run.send(&mut a, &core, net(m));
    }
    run.send(&mut a, &core, net(network::Msg::AddSubmit));
    assert!(a.pages.network.add.busy);
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.names(),
        ["vpn_add_l2tp", "net_status", "net_connections"]
    );
    assert_eq!(
        tap.of("vpn_add_l2tp")[0],
        json!({ "name": "Office VPN", "gateway": "vpn.example.com", "user": "nino", "password": pass, "psk": null })
    );
    assert_eq!(a.cx.said.as_deref(), Some("Office VPN added"));
    let add = &a.pages.network.add;
    assert!(!add.open && add.name.is_empty() && add.pass.is_empty());
    only_in(&tap, &run, &a, pass, &["vpn_add_l2tp"]);

    // OpenVPN from a file; a failure stays in the sheet
    tap.take();
    run.send(&mut a, &core, net(network::Msg::AddOpen));
    run.send(&mut a, &core, net(network::Msg::AddKind("openvpn".into())));
    run.send(
        &mut a,
        &core,
        net(network::Msg::AddPath(" /home/nino/work.ovpn ".into())),
    );
    tap.answer("vpn_import", Err("no such file".into()));
    run.send(&mut a, &core, net(network::Msg::AddSubmit));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("vpn_import")[0],
        json!({ "kind": "openvpn", "path": "/home/nino/work.ovpn" })
    );
    assert_eq!(a.pages.network.add.error, "no such file");
    assert!(a.pages.network.add.open);
    tap.answer("vpn_import", Ok(json!("Connection 'work' added.")));
    run.send(&mut a, &core, net(network::Msg::AddSubmit));
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.said.as_deref(), Some("VPN added"));
    assert!(!a.pages.network.add.open);
    assert!(writes(&tap).iter().all(|c| c == "vpn_import"));
}

#[test]
fn renaming_this_computer() {
    let (tap, core, mut run, mut a) = on_network("network");
    // unchanged: Rename is off
    run.send(&mut a, &core, net(network::Msg::HostSave));
    assert!(tap.names().is_empty());
    run.send(
        &mut a,
        &core,
        net(network::Msg::HostDraft("  ewe-desk ".into())),
    );
    run.send(&mut a, &core, net(network::Msg::HostSave));
    assert!(a.pages.network.host_busy);
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["hostname_set"]);
    assert_eq!(tap.of("hostname_set")[0], json!({ "name": "ewe-desk" }));
    assert_eq!(a.pages.network.hostname, "ewe-desk");
    assert_eq!(a.cx.said.as_deref(), Some("This computer is now ewe-desk"));
    tap.answer("hostname_set", Err("A name uses letters, digits and dashes (up to 63), not starting or ending with a dash.".into()));
    run.send(&mut a, &core, net(network::Msg::HostDraft("-bad".into())));
    run.send(&mut a, &core, net(network::Msg::HostSave));
    run.settle(&mut a, &core, SOON);
    assert!(a.cx.error.starts_with("A name uses letters"));
    assert_eq!(a.pages.network.hostname, "ewe-desk");
}

#[test]
fn the_details_sheet_saves_only_what_changed() {
    let _pin = test::dark();
    let (tap, core, mut run, mut a) = on_network("network");
    run.send(&mut a, &core, net(network::Msg::Open("1".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["net_conn_details"]);
    assert_eq!(tap.of("net_conn_details")[0], json!({ "uuid": "1" }));
    {
        let mut ui = test::app(&a, &core);
        for words in [
            "Now",
            "Hardware address",
            "3C:22:FB:12:34:56",
            "General",
            "Connect automatically",
            "Metered",
            "MAC address",
            "IPv4",
            "DNS",
            "Cloudflare",
            "DNS over TLS",
            "IPv6",
            "Advanced",
            "MTU",
            "Forget",
            "Cancel",
            "Save",
        ] {
            assert!(ui.has_text(words), "{words}");
        }
    }
    // untouched: Save just closes
    tap.take();
    run.send(&mut a, &core, det(details::Msg::Save));
    assert!(a.pages.network.details.uuid.is_empty());
    assert!(tap.names().is_empty());
    // Manual without an address: said, not sent
    run.send(&mut a, &core, net(network::Msg::Open("1".into())));
    run.settle(&mut a, &core, SOON);
    tap.take();
    run.send(&mut a, &core, det(details::Msg::V4("manual".into())));
    run.send(&mut a, &core, det(details::Msg::Save));
    assert_eq!(
        a.pages.network.details.error,
        "Manual IPv4 needs at least one address, like 192.168.1.20/24."
    );
    assert!(tap.names().is_empty());
    run.send(
        &mut a,
        &core,
        det(details::Msg::V4Addr("192.168.1.20/24".into())),
    );
    run.send(&mut a, &core, det(details::Msg::Preset(0)));
    run.send(&mut a, &core, det(details::Msg::Save));
    assert!(a.pages.network.details.busy);
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.names(),
        ["net_conn_apply", "net_status", "net_connections"]
    );
    assert_eq!(
        tap.of("net_conn_apply")[0],
        json!({ "uuid": "1", "changes": {
            "ipv4.method": "manual",
            "ipv4.addresses": "192.168.1.20/24",
            "ipv4.dns": "1.1.1.1,1.0.0.1",
            "ipv6.dns": "2606:4700:4700::1111",
            "ipv4.ignore-auto-dns": "yes",
            "ipv6.ignore-auto-dns": "yes"
        } })
    );
    assert_eq!(a.cx.said.as_deref(), Some("office updated"));
    assert!(a.pages.network.details.uuid.is_empty(), "saved: closed");
}

#[test]
fn forget_arms_first_then_forgets() {
    let (tap, core, mut run, mut a) = on_network("network");
    run.send(&mut a, &core, net(network::Msg::Open("1".into())));
    run.settle(&mut a, &core, SOON);
    tap.take();
    run.send(&mut a, &core, det(details::Msg::Forget));
    assert!(a.pages.network.details.forget_armed);
    assert!(tap.names().is_empty(), "armed, not forgotten");
    {
        let _pin = test::dark();
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Forget office"));
    }
    // 4 s pass
    run.send(&mut a, &core, det(details::Msg::Disarm));
    assert!(!a.pages.network.details.forget_armed);
    run.send(&mut a, &core, det(details::Msg::Forget));
    run.send(&mut a, &core, det(details::Msg::Forget));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.names(),
        ["net_conn_forget", "net_status", "net_connections"]
    );
    assert_eq!(tap.of("net_conn_forget")[0], json!({ "uuid": "1" }));
    assert_eq!(a.cx.said.as_deref(), Some("Forgot office"));
    assert!(a.pages.network.details.uuid.is_empty());
}

#[test]
fn the_details_sheet_says_when_nmcli_fails() {
    let _pin = test::dark();
    let (tap, core, mut run, mut a) = on_network("network");
    tap.answer(
        "net_conn_details",
        Err("Error: unknown connection 1.".into()),
    );
    run.send(&mut a, &core, net(network::Msg::Open("1".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        a.pages.network.details.load_error,
        "Error: unknown connection 1."
    );
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("Couldn't read this connection"));
    assert!(
        ui.has_text("Connection"),
        "the sheet's title without a profile"
    );
}

#[test]
fn only_the_newest_reading_lands() {
    let (_tap, core, mut run, mut a) = on_network("network");
    let ran = |hosts: &[&str]| {
        let mut st = a_status();
        st.ssh_hosts = hosts.iter().map(|s| s.to_string()).collect();
        Box::new(ewe_settings::cx::Ran {
            data: Some(st),
            ..Default::default()
        })
    };
    run.send(
        &mut a,
        &core,
        net(network::Msg::Status(u64::MAX - 1, ran(&["new"]))),
    );
    run.send(
        &mut a,
        &core,
        net(network::Msg::Status(u64::MAX - 2, ran(&["old"]))),
    );
    assert_eq!(a.pages.network.status.as_ref().unwrap().ssh_hosts, ["new"]);
    // an earlier opening's answer never reaches the page shown again
    run.send(&mut a, &core, Message::Go(PageId::Bluetooth));
    run.send(&mut a, &core, Message::Go(PageId::Network));
    run.settle(&mut a, &core, SOON);
    run.send(&mut a, &core, net(network::Msg::Status(1, ran(&["stale"]))));
    assert_ne!(
        a.pages.network.status.as_ref().unwrap().ssh_hosts,
        ["stale"]
    );
}

fn a_status() -> settings_core::net::NetStatus {
    settings_core::net::NetStatus::from_value(json!({ "hasWifi": true, "wifiOn": true })).unwrap()
}

#[test]
fn the_bluetooth_page_says_what_0_27_1_said() {
    let _pin = test::dark();
    let (_tap, core, _run, a) = on_bluetooth("bluetooth");
    let mut ui = test::app(&a, &core);
    for words in [
        "Bluetooth",
        "Pair headphones, keyboards and phones, and connect the ones you've paired.",
        "This computer",
        "On. Other devices see this computer as “ewe”.",
        "Visible to other devices",
        "My devices",
        "Paired devices reconnect by themselves.",
        "WH-1000XM5",
        "Battery 80%",
        "Connected",
        "Disconnect",
        "MX Keys",
        "Not connected",
        "Connect",
        "Nearby devices",
        "When a device shows a code, the desktop asks you to confirm it.",
        "Search",
        "Pixel 9",
        "Good signal",
        "Pair",
    ] {
        assert!(ui.has_text(words), "{words}");
    }
}

#[test]
fn bluetooth_power_visibility_and_search() {
    let (tap, core, mut run, mut a) = on_bluetooth("bluetooth");
    run.send(&mut a, &core, bt(bluetooth::Msg::Power));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["bt_power", "bt_status"]);
    assert_eq!(tap.of("bt_power")[0], json!({ "on": false }));
    tap.take();
    run.send(&mut a, &core, bt(bluetooth::Msg::Discoverable));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["bt_discoverable", "bt_status"]);
    assert_eq!(tap.of("bt_discoverable")[0], json!({ "on": true }));
    // Search: discovery runs for 30 s; the page polls meanwhile (3 s)
    tap.take();
    run.send(&mut a, &core, bt(bluetooth::Msg::Search));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["bt_scan"]);
    assert_eq!(tap.of("bt_scan")[0], json!({ "seconds": 30 }));
    assert_eq!(a.pages.bluetooth.scanning, bluetooth::Scan::Ours);
    {
        let _pin = test::dark();
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Searching…"));
    }
    // pressed again while it searches: nothing
    tap.take();
    run.send(&mut a, &core, bt(bluetooth::Msg::Search));
    run.settle(&mut a, &core, SOON);
    assert!(tap.names().is_empty());
    run.send(&mut a, &core, bt(bluetooth::Msg::SearchEnd));
    assert_eq!(a.pages.bluetooth.scanning, bluetooth::Scan::No);
    // a failed power change is the banner
    tap.answer("bt_power", Err("org.bluez.Error.Blocked".into()));
    run.send(&mut a, &core, bt(bluetooth::Msg::Power));
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.error, "org.bluez.Error.Blocked");
}

#[test]
fn someone_elses_discovery_shows_as_searching() {
    let (tap, core, mut run, mut a) = on_bluetooth("bluetooth");
    tap.answer(
        "bt_status",
        Ok(json!({ "adapter": { "powered": true, "discovering": true, "alias": "ewe" }, "devices": [] })),
    );
    run.send(&mut a, &core, bt(bluetooth::Msg::Refresh));
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.pages.bluetooth.scanning, bluetooth::Scan::Theirs);
    // its 4 s pass while it still runs: again
    run.send(&mut a, &core, bt(bluetooth::Msg::SearchEnd));
    assert_eq!(a.pages.bluetooth.scanning, bluetooth::Scan::Theirs);
}

#[test]
fn pairing_connecting_and_forgetting() {
    let _pin = test::dark();
    let (tap, core, mut run, mut a) = on_bluetooth("bluetooth");
    let msgs = {
        let mut ui = test::app(&a, &core);
        ui.click_text("Pair");
        ui.messages()
    };
    assert!(msgs.iter().any(
        |m| matches!(m, Message::Page(PageMsg::Bluetooth(bluetooth::Msg::Pair(a))) if a == "EE:FF")
    ));
    a.cx.fail("an old error");
    run.send(&mut a, &core, bt(bluetooth::Msg::Pair("EE:FF".into())));
    assert_eq!(a.pages.bluetooth.busy, "EE:FF");
    assert!(a.cx.error.is_empty(), "pairing clears the banner");
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Pairing… Answer the prompt on the desktop if one appears."));
    }
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["bt_pair", "bt_status"]);
    assert_eq!(tap.of("bt_pair")[0], json!({ "address": "EE:FF" }));
    assert_eq!(a.cx.said.as_deref(), Some("Pixel 9 connected"));
    // paired but not connected: the banner says why
    tap.take();
    tap.answer(
        "bt_pair",
        Ok(json!({ "ok": true, "warning": "br-connection-profile-unavailable" })),
    );
    run.send(&mut a, &core, bt(bluetooth::Msg::Pair("EE:FF".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        a.cx.error,
        "Pixel 9 paired, but did not connect: br-connection-profile-unavailable"
    );
    // Connect / Disconnect
    tap.take();
    run.send(&mut a, &core, bt(bluetooth::Msg::Connect("CC:DD".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["bt_connect", "bt_status"]);
    assert_eq!(a.cx.said.as_deref(), Some("MX Keys connected"));
    tap.take();
    run.send(&mut a, &core, bt(bluetooth::Msg::Connect("AA:BB".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["bt_disconnect", "bt_status"]);
    assert_eq!(tap.of("bt_disconnect")[0], json!({ "address": "AA:BB" }));
    assert_eq!(a.cx.said.as_deref(), Some("WH-1000XM5 disconnected"));
    // the ⋯ menu's Forget
    tap.take();
    run.send(
        &mut a,
        &core,
        bt(bluetooth::Msg::Menu(Some("AA:BB".into()))),
    );
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Forget WH-1000XM5"));
    }
    run.send(&mut a, &core, bt(bluetooth::Msg::Forget("AA:BB".into())));
    assert_eq!(a.pages.bluetooth.menu, None);
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["bt_forget", "bt_status"]);
    assert_eq!(a.cx.said.as_deref(), Some("WH-1000XM5 forgotten"));
    // a failure names the device
    tap.answer("bt_connect", Err("org.bluez.Error.Failed".into()));
    run.send(&mut a, &core, bt(bluetooth::Msg::Connect("CC:DD".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.error, "MX Keys: org.bluez.Error.Failed");
    assert!(a.pages.bluetooth.busy.is_empty());
    assert!(
        writes(&tap).iter().all(|c| c.starts_with("bt_")),
        "only bluez was asked"
    );
}

#[test]
fn bluetooth_without_an_adapter_or_an_answer() {
    let _pin = test::dark();
    let (_tap, core, _run, a) = on_bluetooth("bluetooth-noadapter");
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("No Bluetooth found"));
    }
    let (_tap, core, _run, a) = on_bluetooth("bluetooth-error");
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("Bluetooth isn't answering"));
    assert!(ui.has_text("ewe-bt: org.bluez is not running"));
    assert!(a.cx.error.is_empty(), "no banner every 3 s");
}

#[test]
fn the_shell_down_warning_and_bluetooth_off() {
    let _pin = test::dark();
    let (_tap, core, _run, a) = on_bluetooth("bluetooth-shell-down");
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text(
            "The shell isn't running, so only devices that need no code (most headphones) can pair right now."
        ));
    }
    let (_tap, core, _run, a) = on_bluetooth("bluetooth-off");
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("Off"));
    assert!(!ui.has_text("My devices"));
    assert!(!ui.has_text("Visible to other devices"));
}

#[test]
fn every_scene_of_both_pages_sets_up() {
    // the --shot scenes run on the demo without a window: they must not
    // panic and must leave the page in the state the reference shows
    let _pin = test::dark();
    for scene in [
        "network",
        "network-end",
        "network-loading",
        "network-password",
        "network-connecting",
        "network-wifi-off",
        "network-many",
        "network-wired",
        "network-nodevices",
        "network-vpn-credentials",
        "network-vpn-add",
        "network-vpn-import",
        "network-details",
        "network-details-end",
        "network-details-manual",
        "network-details-forget",
        "network-details-loading",
        "network-details-error",
        "bluetooth",
        "bluetooth-loading",
        "bluetooth-noadapter",
        "bluetooth-error",
        "bluetooth-off",
        "bluetooth-searching",
        "bluetooth-pairing",
        "bluetooth-menu",
        "bluetooth-empty",
        "bluetooth-shell-down",
    ] {
        let (tap, core, mut run) = (
            Tap::new(Demo::for_scene(scene, true)),
            core(),
            Runner::new(),
        );
        let mut a = ewe_settings::Settings::new(
            settings_core::api::Api::fake(tap.clone()),
            true,
            ewe_settings::launch::Launch {
                shot: Some(scene.into()),
                ..Default::default()
            },
        );
        let t = a.start();
        run.push(t);
        let t = ewe_settings::demo::scene_start(&mut a, scene);
        run.push(t);
        run.settle(&mut a, &core, SOON);
        let mut ui = test::app(&a, &core);
        let want: &[&str] = match scene {
            "network-loading" => &["Checking the network…"],
            "network-password" => &["Connect"],
            "network-connecting" => &["Connecting…"],
            "network-wifi-off" => &["Off", "Nothing connected."],
            "network-many" => &["Show all 9 networks"],
            "network-wired" => &["Wired connection 1", "Wired · Connected"],
            "network-nodevices" => &[
                "No VPNs yet.",
                "No saved networks yet. They appear here once you connect.",
            ],
            "network-vpn-credentials" => &["Pre-shared key", "nino"],
            "network-vpn-add" => &[
                "Add a VPN",
                "Server",
                "Leave it empty if your VPN has none.",
            ],
            "network-vpn-import" => &["File", "The file your VPN provider gave you."],
            "network-details" | "network-details-end" => &["Hardware address", "MTU"],
            "network-details-manual" => &["Address", "Gateway"],
            "network-details-forget" => &["Forget office"],
            "network-details-loading" => &["Reading the connection…"],
            "network-details-error" => &[
                "Couldn't read this connection",
                "Error: unknown connection 1.",
            ],
            "bluetooth-loading" => &["Checking Bluetooth…"],
            "bluetooth-noadapter" => &["No Bluetooth found"],
            "bluetooth-error" => &["Bluetooth isn't answering"],
            "bluetooth-off" => &["Off"],
            "bluetooth-searching" => &["Searching…"],
            "bluetooth-pairing" => &["Pairing…"],
            "bluetooth-menu" => &["Forget WH-1000XM5"],
            "bluetooth-empty" => &["No paired devices yet. Search for one below."],
            "bluetooth-shell-down" => &["The shell isn't running"],
            _ => &[],
        };
        for w in want {
            assert!(ui.has_text(w), "{scene}: {w}");
        }
        // a scene never writes what it did not mean to
        let w = writes(&tap);
        let allowed: &[&str] = match scene {
            "network-vpn-credentials" => &["connection_set"],
            // the click the reference made, on a command that hangs
            "network-connecting" => &["wifi_connect"],
            "bluetooth-pairing" => &["bt_pair"],
            "bluetooth-searching" => &["bt_scan"],
            _ => &[],
        };
        assert!(
            w.iter().all(|c| allowed.contains(&c.as_str())),
            "{scene} wrote {w:?}"
        );
    }
}

#[test]
fn an_armed_forget_and_a_late_answer_stay_with_their_own_network() {
    let (tap, core, mut run, mut a) = on_network("network");
    run.send(&mut a, &core, net(network::Msg::Open("1".into())));
    run.settle(&mut a, &core, SOON);
    // Forget armed on office, the sheet closed, another network opened at once
    run.send(&mut a, &core, det(details::Msg::Forget));
    assert!(a.pages.network.details.forget_armed);
    run.send(&mut a, &core, det(details::Msg::Close));
    run.send(&mut a, &core, net(network::Msg::Open("2".into())));
    run.settle(&mut a, &core, SOON);
    assert!(!a.pages.network.details.forget_armed);
    tap.take();
    run.send(&mut a, &core, det(details::Msg::Forget));
    run.settle(&mut a, &core, SOON);
    assert!(
        tap.of("net_conn_forget").is_empty(),
        "one click forgot the next network"
    );
    // office's save failing late: not this sheet's error, and it stays open
    let late = ewe_settings::cx::Ran::<()> {
        failed: Some("Error: office is gone".into()),
        ..Default::default()
    };
    run.send(
        &mut a,
        &core,
        det(details::Msg::Saved("1".into(), Box::new(late))),
    );
    assert_eq!(a.pages.network.details.uuid, "2");
    assert!(a.pages.network.details.error.is_empty());
}

#[test]
fn a_slow_nmcli_never_stacks_polls_and_a_page_left_stops_reading() {
    let (tap, core, mut run, mut a) = on_network("network");
    tap.hang("net_status");
    tap.take();
    run.send(&mut a, &core, net(network::Msg::Poll));
    run.send(&mut a, &core, net(network::Msg::Poll));
    run.send(&mut a, &core, net(network::Msg::Poll));
    run.settle(&mut a, &core, std::time::Duration::from_millis(200));
    assert_eq!(tap.of("net_status").len(), 1, "polls stacked");
    // after a change the page still reads at once (not a poll)
    run.send(&mut a, &core, net(network::Msg::Refresh));
    run.settle(&mut a, &core, std::time::Duration::from_millis(200));
    assert_eq!(tap.of("net_status").len(), 2);
    // left: a timer that fires later reads nothing
    tap.unhang("net_status");
    run.send(&mut a, &core, Message::Go(PageId::Bluetooth));
    run.settle(&mut a, &core, SOON);
    tap.take();
    run.send(&mut a, &core, net(network::Msg::Refresh));
    run.send(&mut a, &core, net(network::Msg::Poll));
    run.settle(&mut a, &core, SOON);
    assert!(tap.of("net_status").is_empty(), "the page left still read");
}

#[test]
fn a_rename_says_the_name_that_was_saved() {
    let (_tap, core, mut run, mut a) = on_network("network");
    run.send(&mut a, &core, net(network::Msg::HostDraft("studio".into())));
    run.send(&mut a, &core, net(network::Msg::HostSave));
    // typed on while hostnamectl ran
    run.send(
        &mut a,
        &core,
        net(network::Msg::HostDraft("studio-2".into())),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.pages.network.hostname, "studio");
    assert_eq!(a.cx.said.as_deref(), Some("This computer is now studio"));
}

#[test]
fn a_second_press_waits_for_the_first() {
    // the Wi-Fi switch
    let (tap, core, mut run, mut a) = on_network("network");
    tap.hang("wifi_set");
    tap.take();
    run.send(&mut a, &core, net(network::Msg::ToggleWifi));
    run.send(&mut a, &core, net(network::Msg::ToggleWifi));
    run.settle(&mut a, &core, std::time::Duration::from_millis(200));
    assert_eq!(tap.of("wifi_set").len(), 1);
    // joining a network
    tap.hang("wifi_connect");
    run.send(
        &mut a,
        &core,
        net(network::Msg::Connect("Cafe Guest".into())),
    );
    run.send(
        &mut a,
        &core,
        net(network::Msg::Connect("Cafe Guest".into())),
    );
    run.settle(&mut a, &core, std::time::Duration::from_millis(200));
    assert_eq!(tap.of("wifi_connect").len(), 1);
    // the wired switch
    let (tap, core, mut run, mut a) = on_network("network-wired");
    tap.hang("wired_set");
    tap.take();
    run.send(&mut a, &core, net(network::Msg::ToggleWired));
    run.send(&mut a, &core, net(network::Msg::ToggleWired));
    run.settle(&mut a, &core, std::time::Duration::from_millis(200));
    assert_eq!(tap.of("wired_set").len(), 1);
    // a Bluetooth device's Connect
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("bluetooth", true)),
        core,
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    run.send(&mut a, &core, Message::Go(PageId::Bluetooth));
    run.settle(&mut a, &core, SOON);
    tap.hang("bt_connect");
    tap.hang("bt_disconnect");
    tap.take();
    let addr = a.pages.bluetooth.status.as_ref().unwrap().devices[0]
        .address
        .clone();
    run.send(&mut a, &core, bt(bluetooth::Msg::Connect(addr.clone())));
    run.send(&mut a, &core, bt(bluetooth::Msg::Connect(addr)));
    run.settle(&mut a, &core, std::time::Duration::from_millis(200));
    let asked = tap.of("bt_connect").len() + tap.of("bt_disconnect").len();
    assert_eq!(asked, 1);
}
