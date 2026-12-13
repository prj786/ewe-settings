//! The window across its 19 pages (phase 3): Find a setting opens a row of
//! every page and the row is there to reveal; `--page <id>` handed to the
//! running window for every id the callers use (and the one it ignores);
//! Ctrl+1…9 and Up/Down on the rail walk the pages; opening every page writes
//! nothing. Run on the demo's answers (tests/common): nothing reaches the
//! system.

mod common;

use std::path::PathBuf;

use common::{Runner, SOON, Tap, core, started};
use ewe::app::{App, Args};
use ewe::iced::keyboard::{Key, Modifiers, key::Named};
use ewe::test;
use ewe_settings::Message;
use ewe_settings::cx::Hit;
use ewe_settings::demo::Demo;
use ewe_settings::find::FindMsg;
use ewe_settings::launch::Launch;
use ewe_settings::pages::PageId;
use ewe_settings::parts::found_id;

/// Every command that changes something, any page's.
const WRITES: [&str; 41] = [
    "set_conf",
    "write_prefs",
    "write_config",
    "remove_config",
    "run_evals",
    "apply_colorscheme",
    "hyprctl_reload",
    "wallpaper_reapply",
    "restart_shell",
    "theme_scheme_write",
    "wifi_set",
    "wifi_connect",
    "wired_set",
    "connection_set",
    "net_conn_apply",
    "net_conn_forget",
    "vpn_set_secrets",
    "vpn_add_l2tp",
    "vpn_import",
    "hostname_set",
    "bt_power",
    "bt_discoverable",
    "bt_scan",
    "bt_pair",
    "bt_connect",
    "bt_disconnect",
    "bt_forget",
    "install_packages",
    "set_power_profile",
    "set_charge_limit",
    "set_kbd_backlight",
    "game_set",
    "set_power_limits",
    "restart_hypridle",
    "mime_set_default",
    "set_timezone",
    "set_ntp",
    "set_locale",
    "save_avatar",
    "set_real_name",
    "per_window_kb",
];

fn writes(tap: &Tap) -> Vec<(String, serde_json::Value)> {
    tap.calls()
        .into_iter()
        .filter(|(c, a)| {
            WRITES.contains(&c.as_str())
                && !(c == "per_window_kb" && a["action"] == "status")
                // `ewe-theme scheme list|show|export` only read
                && !(c == "theme_scheme"
                    && matches!(a["args"][0].as_str(), Some("list" | "show" | "export")))
        })
        .collect()
}

#[test]
fn opening_all_nineteen_pages_writes_nothing() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    run.settle(&mut a, &core, SOON);
    tap.take();
    for p in PageId::ALL.iter().chain(PageId::ALL.iter().rev()) {
        run.send(&mut a, &core, Message::Go(*p));
        run.settle(&mut a, &core, std::time::Duration::from_millis(400));
        assert_eq!(a.cx.page, *p);
        // every page draws
        let _pin = test::dark();
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text(p.label()), "{}", p.id());
    }
    let w = writes(&tap);
    assert!(w.is_empty(), "opening the pages wrote {w:?}");
    // and nothing went to the system's theme either
    assert!(
        tap.of("theme_scheme")
            .iter()
            .all(|a| matches!(a["args"][0].as_str(), Some("list" | "show" | "export"))),
        "a scheme verb that writes ran"
    );
}

#[test]
fn find_a_setting_reaches_a_row_of_every_page() {
    let _pin = test::dark();
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    run.settle(&mut a, &core, SOON);
    for p in PageId::ALL {
        // the page's last row that is not the page itself (deep in the page)
        let rows = settings_core::search::rows_of(p.id());
        // (Keyboard shortcuts has no rows of its own: a read-only list)
        let Some(row) = rows
            .iter()
            .rev()
            .find(|r| !r.label.is_empty() && r.label != p.label())
        else {
            continue;
        };
        // start elsewhere, then search for the row by its label
        let other = if p == PageId::Appearance {
            PageId::System
        } else {
            PageId::Appearance
        };
        run.send(&mut a, &core, Message::Go(other));
        run.settle(&mut a, &core, std::time::Duration::from_millis(300));
        run.send(
            &mut a,
            &core,
            Message::Find(FindMsg::Query(row.label.to_string())),
        );
        let i = a
            .find
            .results
            .iter()
            .position(|e| e.page == p.id() && e.label == row.label && e.section == row.section)
            .unwrap_or_else(|| panic!("{}: {:?} is not found", p.id(), row.label));
        run.send(&mut a, &core, Message::Find(FindMsg::Pick(i)));
        assert_eq!(a.cx.page, p, "{}", row.label);
        let f = a.cx.found.clone().expect("a result is being opened");
        assert_eq!(
            (f.label, f.section, f.hit),
            (row.label, row.section, Some(Hit::Row))
        );
        // the page's reads land; the reveal looks for the row as the window
        // does (40 tries 100 ms apart; a row that names its group settles
        // for the group after 3): it finds the row, or at least its group
        run.settle(&mut a, &core, std::time::Duration::from_millis(600));
        let mut found = false;
        for _ in 0..40 {
            let mut ui = test::app(&a, &core);
            if ui.raw().find(found_id()).is_ok() {
                found = true;
                break;
            }
            drop(ui);
            run.send(&mut a, &core, Message::Revealed(f.seq, false));
        }
        let hit = a.cx.found.as_ref().and_then(|f| f.hit);
        assert!(
            found && hit.is_some(),
            "{}: {:?} in {:?} is not on the page to reveal",
            p.id(),
            row.label,
            row.section
        );
        // a row that is not its group's name is found as itself
        if row.label != row.section {
            assert_eq!(hit, Some(Hit::Row), "{}: {:?}", p.id(), row.label);
        }
    }
}

fn launch(raw: &[&str]) -> Launch {
    Launch::parse(&Args::parse(
        raw.iter().map(|s| s.to_string()).collect(),
        PathBuf::from("/"),
    ))
}

#[test]
fn a_second_launch_goes_to_every_page_its_callers_name() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    // the desktop menu, Quick settings, the browser (`--page=`), the companion
    for (args, page) in [
        (&["--page", "wallpaper"][..], PageId::Wallpaper),
        (&["--page", "displays"][..], PageId::Displays),
        (&["--page", "network"][..], PageId::Network),
        (&["--page", "bluetooth"][..], PageId::Bluetooth),
        (&["--page=language"][..], PageId::Language),
        (&["--page", "time"][..], PageId::Time),
        (&["--page", "input"][..], PageId::Input),
    ] {
        // a search in progress closes, a pending reveal is dropped
        run.send(&mut a, &core, Message::Find(FindMsg::Query("dark".into())));
        let t = a.activate(
            &core,
            Args::parse(
                args.iter().map(|s| s.to_string()).collect(),
                PathBuf::from("/"),
            ),
        );
        run.push(t);
        run.settle(&mut a, &core, std::time::Duration::from_millis(300));
        assert_eq!(a.cx.page, page, "{args:?}");
        assert!(!a.find.searching(), "{args:?}: the search closed");
        assert!(a.cx.found.is_none());
    }
    // Quick settings' "Sound settings" (no Sound page): Settings stays put
    run.send(
        &mut a,
        &core,
        Message::Activated(Box::new(launch(&["--page", "sound"]))),
    );
    assert_eq!(a.cx.page, PageId::Input);
    // the first --page wins; an empty one is none
    assert_eq!(
        launch(&["--page", "network", "--page", "wallpaper"]).page,
        Some(PageId::Network)
    );
    assert_eq!(launch(&["--page="]).page, None);
}

#[test]
fn ctrl_digits_open_the_first_nine_pages() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    for (i, p) in PageId::ALL[..9].iter().enumerate().rev() {
        let m = a
            .shortcuts()
            .dispatch(
                &Key::Character((i + 1).to_string().into()),
                Modifiers::CTRL,
                false,
            )
            .cloned();
        assert!(
            matches!(m, Some(Message::Shortcut(q)) if q == *p),
            "Ctrl+{}",
            i + 1
        );
        run.send(&mut a, &core, m.unwrap());
        assert_eq!(a.cx.page, *p);
    }
    // the tenth page has no digit
    assert!(
        a.shortcuts()
            .dispatch(&Key::Character("0".into()), Modifiers::CTRL, false)
            .is_none()
    );
}

#[test]
fn up_and_down_on_the_rail_walk_all_nineteen_pages() {
    let _pin = test::dark();
    // tall enough for every item of the rail to be on screen (it scrolls)
    let core = test::core_sized::<ewe_settings::Settings>(ewe::iced::Size::new(1020.0, 1000.0));
    let (tap, mut run) = (Tap::new(Demo::new(true)), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    // down from Appearance through every group, wrapping back to it
    for step in 0..PageId::ALL.len() {
        let here = a.cx.page;
        let msgs = {
            let mut ui = test::app(&a, &core);
            ui.click_id(ewe_settings::rail::nav_id(here));
            ui.press(Key::Named(Named::ArrowDown));
            ui.messages()
        };
        let next = msgs
            .iter()
            .rev()
            .find_map(|m| match m {
                Message::Go(p) if *p != here => Some(*p),
                _ => None,
            })
            .unwrap_or_else(|| panic!("step {step}: Down from {} went nowhere", here.id()));
        assert_eq!(next, here.step(1), "Down from {}", here.id());
        run.send(&mut a, &core, Message::Go(next));
    }
    assert_eq!(a.cx.page, PageId::Appearance, "Down wraps");
    // and up once: System
    let msgs = {
        let mut ui = test::app(&a, &core);
        ui.click_id(ewe_settings::rail::nav_id(PageId::Appearance));
        ui.press(Key::Named(Named::ArrowUp));
        ui.messages()
    };
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Message::Go(PageId::System))),
        "Up from Appearance wraps to System"
    );
}
