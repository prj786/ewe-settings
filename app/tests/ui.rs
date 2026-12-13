//! The window under `ewe::test`: the rail, the keys, Find a setting, the
//! launch, the banner, the shell's alert, every page drawn. The demo's
//! answers are run in first (tests/common: the task loop without a window);
//! the simulator itself runs no task.

mod common;

use std::path::PathBuf;

use common::{Runner, SOON, Tap, app_on, core, started};
use ewe::app::{App, Args};
use ewe::iced::keyboard::{Key, Modifiers};
use ewe::test;
use ewe_settings::Message;
use ewe_settings::cx::Hit;
use ewe_settings::demo::Demo;
use ewe_settings::find::FindMsg;
use ewe_settings::launch::Launch;
use ewe_settings::pages::PageId;

fn key(a: &ewe_settings::Settings, k: &str, mods: Modifiers) -> Option<Message> {
    a.shortcuts()
        .dispatch(&Key::Character(k.into()), mods, false)
        .cloned()
}

#[test]
fn the_window_opens_on_appearance_with_the_rail_and_its_four_groups() {
    let _pin = test::dark();
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let a = started(&tap, &core, &mut run);
    assert_eq!(a.cx.page, PageId::Appearance);
    let mut ui = test::app(&a, &core);
    for words in [
        "ewe Settings",
        "Look",
        "Desktop",
        "Devices",
        "System",
        "Appearance",
        "Keyboard and mouse",
        "Screensaver",
    ] {
        assert!(ui.has_text(words), "{words}");
    }
    // the page: its title, the two built-in schemes, the presets' row
    assert!(ui.has_text("Scheme, accent, the look of controls, and Glass."));
    assert!(ui.has_text("Ewe Dark"));
    assert!(ui.has_text("Ewe Light"));
    assert!(ui.has_text("From wallpaper"));
    assert!(ui.has_text("Corners"));
    assert!(ui.has_text("#eeb407"));
    // ewe's version in the foot, not the app's
    assert_eq!(a.cx.version, "0.21.2-beta");
}

#[test]
fn the_page_flag_opens_its_page_and_a_second_launch_goes_there() {
    let _pin = test::dark();
    let parse = |raw: &[&str]| {
        Launch::parse(&Args::parse(
            raw.iter().map(|s| s.to_string()).collect(),
            PathBuf::from("/"),
        ))
    };
    let tap = Tap::new(Demo::new(true));
    let a = ewe_settings::Settings::new(
        settings_core::api::Api::fake(tap.clone()),
        true,
        parse(&["--page", "wallpaper"]),
    );
    assert_eq!(a.cx.page, PageId::Wallpaper);
    let mut a = app_on(&tap);
    let core = core();
    // typing in Find, then the shell asks for a page: the search closes
    let _ = a.update(&core, Message::Find(FindMsg::Query("glass".into())));
    let _ = a.update(
        &core,
        Message::Activated(Box::new(parse(&["--page=animations"]))),
    );
    assert_eq!(a.cx.page, PageId::Animations);
    assert!(!a.find.searching());
    // an id the rail does not know is ignored
    let _ = a.update(
        &core,
        Message::Activated(Box::new(parse(&["--page", "sound"]))),
    );
    assert_eq!(a.cx.page, PageId::Animations);
}

#[test]
fn ctrl_digits_open_the_first_nine_pages_and_ctrl_f_finds() {
    let tap = Tap::new(Demo::new(true));
    let a = app_on(&tap);
    assert!(matches!(
        key(&a, "1", Modifiers::CTRL),
        Some(Message::Shortcut(PageId::Appearance))
    ));
    assert!(matches!(
        key(&a, "3", Modifiers::CTRL),
        Some(Message::Shortcut(PageId::Animations))
    ));
    assert!(matches!(
        key(&a, "9", Modifiers::CTRL),
        Some(Message::Shortcut(PageId::Shortcuts))
    ));
    assert!(matches!(
        key(&a, "f", Modifiers::CTRL),
        Some(Message::Find(FindMsg::Open))
    ));
    assert!(key(&a, "1", Modifiers::CTRL | Modifiers::SHIFT).is_none());
}

#[test]
fn a_page_from_the_rail_starts_over() {
    let _pin = test::dark();
    let (tap, core) = (Tap::new(Demo::new(true)), core());
    let mut a = app_on(&tap);
    let msgs = {
        let mut ui = test::app(&a, &core);
        ui.click_text("Animations");
        ui.messages()
    };
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Message::Go(PageId::Animations)))
    );
    let _ = a.update(&core, Message::Go(PageId::Animations));
    a.pages.animations.open.insert("windows");
    let _ = a.update(&core, Message::Go(PageId::Wallpaper));
    let _ = a.update(&core, Message::Go(PageId::Animations));
    assert!(
        a.pages.animations.open.is_empty(),
        "a page shown again is mounted afresh"
    );
}

#[test]
fn find_a_setting_lists_results_and_opens_the_row() {
    let _pin = test::dark();
    let (tap, core) = (Tap::new(Demo::new(true)), core());
    let mut a = app_on(&tap);
    let _ = a.update(&core, Message::Go(PageId::Wallpaper));
    let _ = a.update(&core, Message::Find(FindMsg::Query("glass".into())));
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Glass"));
        assert!(ui.has_text("Appearance › Glass"));
        assert!(ui.has_text("Reduce transparency"));
        // the results replace the groups
        assert!(!ui.has_text("Keyboard and mouse"));
    }
    let _ = a.update(&core, Message::Find(FindMsg::Submit));
    assert_eq!(a.cx.page, PageId::Appearance);
    assert_eq!(a.find.picked, Some(0));
    let f = a.cx.found.clone().expect("a result is being opened");
    assert_eq!(
        (f.label, f.section, f.hit),
        ("Glass", "Glass", Some(Hit::Row))
    );
    // the row is not there yet (the page is loading): it looks again; a row
    // that names its group settles for the group after three tries
    for _ in 0..3 {
        let _ = a.update(&core, Message::Revealed(f.seq, false));
    }
    assert_eq!(a.cx.found.as_ref().unwrap().hit, Some(Hit::Group));
    let _ = a.update(&core, Message::Revealed(f.seq, true));
    assert!(a.cx.found.as_ref().unwrap().marked.is_some(), "marked");
    let _ = a.update(&core, Message::Unmark(f.seq));
    assert!(a.cx.found.as_ref().unwrap().marked.is_none());
    // leaving by the rail drops the target; a stale answer changes nothing
    let _ = a.update(&core, Message::Go(PageId::Accessibility));
    assert!(a.cx.found.is_none());
    let _ = a.update(&core, Message::Revealed(f.seq, true));
    assert!(a.cx.found.is_none());
}

#[test]
fn a_search_that_finds_nothing_says_so_and_esc_closes_it() {
    let _pin = test::dark();
    let (tap, core) = (Tap::new(Demo::new(true)), core());
    let mut a = app_on(&tap);
    let _ = a.update(&core, Message::Find(FindMsg::Query("zzqx".into())));
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Nothing matches “zzqx”. Try another word, like “dark” or “wifi”."));
    }
    let _ = a.update(&core, Message::Find(FindMsg::Clear));
    assert!(a.find.searching(), "cleared, still open");
    let _ = a.update(&core, Message::Find(FindMsg::Close));
    assert!(!a.find.searching());
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("Keyboard and mouse"), "the groups are back");
}

#[test]
fn the_banner_shows_an_error_until_dismissed() {
    let _pin = test::dark();
    let (tap, core) = (Tap::new(Demo::new(true)), core());
    let mut a = app_on(&tap);
    a.cx.fail("ewe-conf set desktop.theme.corner failed: ewe.conf is not writable");
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("ewe-conf set desktop.theme.corner failed: ewe.conf is not writable"));
    }
    let _ = a.update(&core, Message::DismissError);
    assert!(a.cx.error.is_empty());
}

#[test]
fn the_shell_is_down_only_after_two_misses() {
    let _pin = test::dark();
    let (tap, core) = (Tap::new(Demo::new(true)), core());
    let mut a = app_on(&tap);
    let _ = a.update(&core, Message::Probed(false));
    assert!(a.cx.shell_up, "one restart gap is not down");
    let _ = a.update(&core, Message::Probed(false));
    assert!(!a.cx.shell_up);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("The shell isn't running"));
        assert!(ui.has_text("Changes are saved and apply when it starts again."));
        assert!(ui.has_text("Start the shell"));
    }
    let _ = a.update(&core, Message::Probed(true));
    assert!(a.cx.shell_up);
}

#[test]
fn every_page_draws_its_title() {
    let _pin = test::dark();
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    for p in PageId::ALL {
        run.send(&mut a, &core, Message::Go(p));
        run.settle(&mut a, &core, SOON);
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text(p.label()), "{}", p.id());
    }
}

#[test]
fn the_narrow_rail_shows_icons_and_widens_while_searching() {
    let _pin = test::dark();
    let tap = Tap::new(Demo::new(true));
    let core = test::core_sized::<ewe_settings::Settings>(ewe::iced::Size::new(560.0, 700.0));
    let mut a = app_on(&tap);
    {
        let mut ui = test::app(&a, &core);
        assert!(
            !ui.has_text("Keyboard and mouse"),
            "labels are tooltips now"
        );
    }
    let _ = a.update(&core, Message::Find(FindMsg::Open));
    let _ = a.update(&core, Message::Find(FindMsg::Query("glass".into())));
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("Appearance › Glass"));
}

#[test]
fn the_results_fill_the_rail_down_to_the_version() {
    let _pin = test::dark();
    let (tap, core) = (Tap::new(Demo::new(true)), core());
    let mut a = app_on(&tap);
    let _ = a.update(&core, Message::Find(FindMsg::Query("bar".into())));
    assert!(a.find.results.len() > 12);
    let mut ui = test::app(&a, &core);
    // the twelfth result is on screen at 1020 × 700 (a second Fill under
    // the results halved their height: seven showed)
    ui.click_id(ewe_settings::find::result_id(11));
    let msgs = ui.messages();
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Message::Find(FindMsg::Pick(11))))
    );
}
