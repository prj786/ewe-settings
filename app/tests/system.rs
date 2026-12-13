//! The System pages (Default apps, Time and place, Language, User, About
//! this computer) run the way the window runs them (tests/common's Runner)
//! against the demo's answers with every call written down: what each
//! control asks of the back end, in order, with the same argument objects
//! api.js sent — and that just looking writes nothing. Nothing reaches the
//! system: no xdg-mime, timedatectl, localectl, pkexec, busctl or ~/.face.

mod common;

use common::{Runner, SOON, Tap, core, started};
use ewe::test;
use ewe_settings::Message;
use ewe_settings::demo::Demo;
use ewe_settings::pages::{PageId, PageMsg, defaults, language, system, time, user};
use serde_json::{Value, json};

fn dflt(m: defaults::Msg) -> Message {
    Message::Page(PageMsg::Defaults(m))
}
fn tm(m: time::Msg) -> Message {
    Message::Page(PageMsg::Time(m))
}
fn lang(m: language::Msg) -> Message {
    Message::Page(PageMsg::Language(m))
}
fn usr(m: user::Msg) -> Message {
    Message::Page(PageMsg::User(m))
}
fn sys(m: system::Msg) -> Message {
    Message::Page(PageMsg::System(m))
}

/// The commands that change something (the window's and these pages').
const WRITES: [&str; 17] = [
    "set_conf",
    "write_prefs",
    "write_config",
    "remove_config",
    "run_evals",
    "apply_colorscheme",
    "hyprctl_reload",
    "restart_shell",
    "set_mime_default",
    "set_timezone",
    "set_auto_timezone",
    "set_ntp",
    "set_locale",
    "set_formats",
    "install_packages",
    "save_avatar",
    "set_real_name",
];

fn writes(tap: &Tap) -> Vec<String> {
    tap.names()
        .into_iter()
        .filter(|c| WRITES.contains(&c.as_str()))
        .collect()
}

/// The window on `scene`'s answers, on `page`, its reads in.
fn on(
    scene: &str,
    page: PageId,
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
    run.send(&mut a, &core, Message::Go(page));
    run.settle(&mut a, &core, SOON);
    tap.take();
    (tap, core, run, a)
}

#[test]
fn just_looking_at_the_system_pages_writes_nothing() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    for p in [
        PageId::Defaults,
        PageId::Time,
        PageId::Language,
        PageId::User,
        PageId::System,
    ] {
        run.send(&mut a, &core, Message::Go(p));
        run.settle(&mut a, &core, SOON);
    }
    assert!(
        writes(&tap).is_empty(),
        "opening the System pages wrote {:?}",
        writes(&tap)
    );
    let names = tap.names();
    for read in [
        "mime_default",
        "mime_apps",
        "app_names",
        "time_info",
        "formats_info",
        "list_timezones",
        "locale_info",
        "spell_info",
        "language_packs",
        "sync_app_installed",
        "user_info",
        "google_client_info",
        "diagnostics",
    ] {
        assert!(names.iter().any(|c| c == read), "{read} was not read");
    }
    // Default apps asks about each kind in APP_CATS' order, then the names
    let mimes: Vec<Value> = tap
        .of("mime_default")
        .iter()
        .map(|a| a["mime"].clone())
        .collect();
    assert_eq!(mimes[0], "x-scheme-handler/https");
    assert_eq!(mimes[8], "inode/directory");
    assert_eq!(
        tap.of("app_names")[0]["ids"],
        json!([
            "helium.desktop",
            "dev.zed.Zed.desktop",
            "org.gnome.Loupe.desktop",
            "mpv.desktop",
            "org.gnome.Nautilus.desktop",
            "zen.desktop",
            "kitty-open.desktop",
            "org.gnome.TextEditor.desktop",
            "vlc.desktop"
        ])
    );
    // User reads the shell's account statuses, never writes
    let ipc: Vec<(Value, Value)> = tap
        .of("qs_ipc")
        .into_iter()
        .map(|a| (a["target"].clone(), a["func"].clone()))
        .collect();
    assert!(ipc.contains(&(json!("cloud"), json!("status"))));
    assert!(ipc.contains(&(json!("google"), json!("status"))));
}

#[test]
fn a_default_app_is_set_for_every_type_of_its_kind_then_read_again() {
    let (tap, core, mut run, mut a) = on("defaults", PageId::Defaults);
    assert!(a.pages.defaults.loaded);
    run.send(
        &mut a,
        &core,
        dflt(defaults::Msg::Set("Browser", "zen.desktop".into())),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("set_mime_default"),
        [json!({ "desktopId": "zen.desktop",
            "mimes": ["x-scheme-handler/https", "x-scheme-handler/http", "text/html"], "setBrowser": true })]
    );
    assert_eq!(a.cx.said.as_deref(), Some("Applied"));
    // 400 ms later every kind is read again
    let names = tap.names();
    assert_eq!(names[0], "set_mime_default");
    assert_eq!(names.iter().filter(|c| *c == "mime_default").count(), 9);
    tap.take();
    run.send(
        &mut a,
        &core,
        dflt(defaults::Msg::Set("Video Player", "vlc.desktop".into())),
    );
    run.settle(&mut a, &core, SOON);
    let set = &tap.of("set_mime_default")[0];
    assert_eq!(set["setBrowser"], false);
    assert_eq!(set["mimes"].as_array().unwrap().len(), 7);
    // a refusal is the banner, and nothing is read again
    tap.take();
    tap.answer("set_mime_default", Err("xdg-mime: refused".into()));
    run.send(
        &mut a,
        &core,
        dflt(defaults::Msg::Set(
            "Text Editor",
            "org.gnome.TextEditor.desktop".into(),
        )),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.error, "xdg-mime: refused");
    assert_eq!(tap.names(), ["set_mime_default"]);
}

#[test]
fn the_default_apps_page_says_the_apps_by_name() {
    let _pin = test::dark();
    let (_tap, core, _run, a) = on("defaults", PageId::Defaults);
    let mut ui = test::app(&a, &core);
    for words in [
        "Default apps",
        "Open with",
        "Browser",
        "Text editor",
        "File manager",
        "None installed",
    ] {
        assert!(ui.has_text(words), "{words}");
    }
}

#[test]
fn the_zone_network_time_and_automatic_go_to_the_back_end_and_are_read_again() {
    let (tap, core, mut run, mut a) = on("time", PageId::Time);
    run.send(
        &mut a,
        &core,
        tm(time::Msg::SetZone("Europe/Berlin".into())),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["set_timezone", "time_info"]);
    assert_eq!(tap.of("set_timezone")[0], json!({ "tz": "Europe/Berlin" }));
    assert_eq!(a.cx.said.as_deref(), Some("Time zone set to Berlin"));
    tap.take();
    run.send(&mut a, &core, tm(time::Msg::ToggleNtp));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["set_ntp", "time_info"]);
    assert_eq!(tap.of("set_ntp")[0], json!({ "on": false }));
    assert_eq!(a.cx.said.as_deref(), Some("Network time off"));
    tap.take();
    // automatic is on: off keeps the zone
    run.send(&mut a, &core, tm(time::Msg::ToggleAuto));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("set_auto_timezone"), [json!({ "on": false })]);
    assert_eq!(a.cx.said.as_deref(), Some("Time zone kept as it is"));
    // a refusal (polkit said no) is the banner
    tap.take();
    tap.answer("set_ntp", Err("Failed to set ntp: Access denied".into()));
    run.send(&mut a, &core, tm(time::Msg::ToggleNtp));
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.error, "Failed to set ntp: Access denied");
    assert_eq!(tap.names(), ["set_ntp"]);
}

#[test]
fn turning_automatic_on_reads_again_when_the_detection_had_time() {
    let (tap, core, mut run, mut a) = on("time-manual", PageId::Time);
    assert_eq!(a.pages.time.info.as_ref().unwrap()["auto"], false);
    run.send(&mut a, &core, tm(time::Msg::PickRegion("Europe".into())));
    assert_eq!(a.pages.time.cur_region(), "Europe");
    run.send(&mut a, &core, tm(time::Msg::ToggleAuto));
    assert!(a.pages.time.picked_region.is_empty());
    run.settle(&mut a, &core, std::time::Duration::from_secs(12));
    assert_eq!(tap.of("set_auto_timezone"), [json!({ "on": true })]);
    assert_eq!(
        a.cx.said.as_deref(),
        Some("Automatic time zone on. Finding where you are…")
    );
    // 400 ms and 9 s later
    assert_eq!(tap.names().iter().filter(|c| *c == "time_info").count(), 2);
}

#[test]
fn the_formats_region_is_set_in_its_sheet() {
    let (tap, core, mut run, mut a) = on("time", PageId::Time);
    run.send(&mut a, &core, tm(time::Msg::OpenFormats));
    run.settle(&mut a, &core, SOON);
    assert!(a.pages.time.show_fmt);
    assert_eq!(tap.names(), ["locale_info"]);
    // the region in use: the sheet just closes
    tap.take();
    run.send(
        &mut a,
        &core,
        tm(time::Msg::PickFormats("en_GB.UTF-8".into())),
    );
    assert!(!a.pages.time.show_fmt);
    assert!(tap.names().is_empty());
    // a region already set up
    run.send(&mut a, &core, tm(time::Msg::OpenFormats));
    run.send(
        &mut a,
        &core,
        tm(time::Msg::PickFormats("de_DE.UTF-8".into())),
    );
    assert!(a.pages.time.fmt_busy);
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["set_formats", "formats_info"]);
    assert_eq!(tap.of("set_formats")[0], json!({ "locale": "de_DE.UTF-8" }));
    assert_eq!(
        a.cx.said.as_deref(),
        Some("Formats of German (Germany). Applies after you sign out.")
    );
    assert!(!a.pages.time.show_fmt && !a.pages.time.fmt_busy);
    // one not set up yet says so first
    tap.take();
    run.send(&mut a, &core, tm(time::Msg::OpenFormats));
    run.send(
        &mut a,
        &core,
        tm(time::Msg::PickFormats("fr_FR.UTF-8".into())),
    );
    assert_eq!(a.cx.said.as_deref(), Some("Preparing French (France)…"));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("set_formats")[0], json!({ "locale": "fr_FR.UTF-8" }));
    // back to the display language's
    tap.take();
    run.send(&mut a, &core, tm(time::Msg::OpenFormats));
    run.send(&mut a, &core, tm(time::Msg::PickFormats(String::new())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("set_formats")[0], json!({ "locale": "" }));
    assert_eq!(
        a.cx.said.as_deref(),
        Some("Formats follow the language. Applies after you sign out.")
    );
}

#[test]
fn the_clock_reads_the_pinned_time_the_way_the_region_writes_it() {
    let _pin = test::dark();
    let (_tap, core, _run, a) = on("time", PageId::Time);
    let mut ui = test::app(&a, &core);
    for words in [
        "Sunday 13 December, 10:30",
        "Keeps the clock right. In sync.",
        "Tbilisi (Asia)",
        "English (United Kingdom)",
        "Sunday, 13 December 2026 · 10:30 · 1,234.5",
        "Weeks start on Monday",
    ] {
        assert!(ui.has_text(words), "{words}");
    }
}

#[test]
fn the_display_language_is_set_then_its_packs_and_spelling_read_again() {
    let (tap, core, mut run, mut a) = on("language", PageId::Language);
    // the language in use: nothing to do
    run.send(
        &mut a,
        &core,
        lang(language::Msg::PickLang("en_US.UTF-8".into())),
    );
    assert!(tap.names().is_empty());
    run.send(&mut a, &core, lang(language::Msg::OpenLang));
    run.send(
        &mut a,
        &core,
        lang(language::Msg::PickLang("fr_FR.UTF-8".into())),
    );
    assert_eq!(a.cx.said.as_deref(), Some("Preparing French (France)…"));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("set_locale"), [json!({ "locale": "fr_FR.UTF-8" })]);
    assert_eq!(
        a.cx.said.as_deref(),
        Some("Language set to French (France)")
    );
    let names = tap.names();
    assert_eq!(names[0], "set_locale");
    for read in ["locale_info", "spell_info", "language_packs"] {
        assert!(names.iter().any(|c| c == read), "{read}");
    }
    assert!(!a.pages.language.show_lang);
}

#[test]
fn spelling_goes_through_ewe_conf_and_a_dictionary_through_pacman_or_komble() {
    let (tap, core, mut run, mut a) = on("language", PageId::Language);
    run.send(&mut a, &core, lang(language::Msg::SpellOn(false)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["set_conf", "spell_info"]);
    assert_eq!(
        tap.of("set_conf")[0],
        json!({ "key": "desktop.language.check_spelling", "value": false })
    );
    assert_eq!(a.cx.said.as_deref(), Some("Spell checking off"));
    // a dictionary the repositories have: installed, then the list saved
    tap.take();
    run.send(&mut a, &core, lang(language::Msg::OpenAdd));
    run.send(&mut a, &core, lang(language::Msg::Add("de_DE".into())));
    assert!(!a.pages.language.show_add);
    assert_eq!(
        a.cx.said.as_deref(),
        Some("Installing German (Germany) spelling…")
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["install_packages", "set_conf", "spell_info"]);
    assert_eq!(
        tap.of("install_packages")[0],
        json!({ "names": ["hunspell-de"] })
    );
    assert_eq!(
        tap.of("set_conf")[0],
        json!({ "key": "desktop.language.spellcheck", "value": ["en_US", "de_DE"] })
    );
    assert_eq!(a.cx.said.as_deref(), Some("German (Germany) added"));
    // one only the AUR has: saved, then Komble is asked for it
    tap.take();
    run.send(&mut a, &core, lang(language::Msg::Add("ka_GE".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["set_conf", "spell_info", "komble_search"]);
    assert_eq!(tap.of("komble_search"), [json!({ "query": "hunspell-ka" })]);
    assert_eq!(tap.of("set_conf")[0]["value"], json!(["en_US", "ka_GE"]));
    assert_eq!(
        a.cx.said.as_deref(),
        Some("Komble is looking for Georgian (Georgia)")
    );
}

#[test]
fn on_a_georgian_desktop_packs_and_missing_dictionaries_are_fetched() {
    let (tap, core, mut run, mut a) = on("language-ka", PageId::Language);
    // Firefox's pack
    run.send(
        &mut a,
        &core,
        lang(language::Msg::InstallPacks(vec!["firefox-i18n-ka".into()])),
    );
    assert_eq!(
        a.cx.said.as_deref(),
        Some("Installing Firefox in Georgian (Georgia)…")
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("install_packages"),
        [json!({ "names": ["firefox-i18n-ka"] })]
    );
    assert_eq!(
        a.cx.said.as_deref(),
        Some("Firefox in Georgian (Georgia) installed")
    );
    assert!(tap.names().iter().any(|c| c == "language_packs"));
    // German's dictionary from the repositories
    tap.take();
    run.send(
        &mut a,
        &core,
        lang(language::Msg::GetDictionary("de_DE".into())),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["install_packages", "spell_info"]);
    assert_eq!(
        a.cx.said.as_deref(),
        Some("German (Germany) spelling installed")
    );
    // Georgian's is in Komble
    tap.take();
    run.send(
        &mut a,
        &core,
        lang(language::Msg::GetDictionary("ka_GE".into())),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["komble_search"]);
    // no Komble: the banner
    tap.answer("komble_search", Ok(json!(false)));
    run.send(
        &mut a,
        &core,
        lang(language::Msg::GetDictionary("ka_GE".into())),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.error, "Komble is not installed.");
    // a language removed: the rest saved
    tap.take();
    run.send(&mut a, &core, lang(language::Msg::Remove("de_DE".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("set_conf")[0],
        json!({ "key": "desktop.language.spellcheck", "value": ["ka_GE", "en_US"] })
    );
}

#[test]
fn the_name_is_saved_through_accounts_service_when_it_changed() {
    let (tap, core, mut run, mut a) = on("user", PageId::User);
    run.send(&mut a, &core, usr(user::Msg::EditName));
    assert!(a.pages.user.editing_name);
    assert_eq!(a.pages.user.name_edit, "Nino Beridze");
    // unchanged: nothing is written
    run.send(&mut a, &core, usr(user::Msg::SaveName));
    run.settle(&mut a, &core, SOON);
    assert!(!a.pages.user.editing_name);
    assert!(writes(&tap).is_empty());
    run.send(&mut a, &core, usr(user::Msg::EditName));
    run.send(
        &mut a,
        &core,
        usr(user::Msg::NameInput("  Nino B.  ".into())),
    );
    run.send(&mut a, &core, usr(user::Msg::SaveName));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("set_real_name"), [json!({ "name": "Nino B." })]);
    assert_eq!(a.cx.said.as_deref(), Some("Name updated"));
    // and the page reads who you are again
    assert!(tap.names().iter().any(|c| c == "user_info"));
}

#[test]
fn the_picture_shape_is_a_pref_and_a_picture_becomes_a_512_png() {
    let (tap, core, mut run, mut a) = on("user", PageId::User);
    run.send(&mut a, &core, usr(user::Msg::Shape("square".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("write_prefs"),
        [json!({ "patch": { "avatarShape": "square" } })]
    );
    assert_eq!(a.cx.stores.prefs["avatarShape"], "square");
    // a picture: its centre cut square, 512² PNG, base64 to save_avatar
    let dir = tempfile::tempdir().unwrap();
    let pic = dir.path().join("wide.png");
    image::RgbaImage::from_pixel(300, 100, image::Rgba([200, 30, 30, 255]))
        .save(&pic)
        .unwrap();
    tap.take();
    run.send(&mut a, &core, usr(user::Msg::Picked(Some(vec![pic]))));
    run.settle(&mut a, &core, SOON);
    let saved = tap.of("save_avatar");
    assert_eq!(saved.len(), 1);
    let b64 = saved[0]["pngBase64"].as_str().unwrap();
    assert!(b64.starts_with("iVBORw0KGgo"), "a PNG");
    assert_eq!(a.cx.said.as_deref(), Some("Picture changed"));
    let face = user::encode_face(&dir.path().join("wide.png"), true).unwrap();
    assert_eq!(face, b64);
    // a warning from AccountsService is the banner
    tap.answer(
        "save_avatar",
        Ok(json!("AccountsService did not take the picture")),
    );
    run.send(
        &mut a,
        &core,
        usr(user::Msg::Cropped(Ok("iVBORw0KGgo=".into()))),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.error, "AccountsService did not take the picture");
    // a file that is no picture
    let bad = dir.path().join("not.png");
    std::fs::write(&bad, b"nope").unwrap();
    run.send(&mut a, &core, usr(user::Msg::Picked(Some(vec![bad]))));
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.error, "Error: could not read the image");
}

#[test]
fn the_user_page_shows_the_account_read_only() {
    let _pin = test::dark();
    let (tap, core, _run, a) = on("user", PageId::User);
    let mut ui = test::app(&a, &core);
    for words in [
        "Nino Beridze",
        "mock on ewe",
        "3 h 12 min",
        "nino@example.org · cloud.example.org",
        "60 MB of 8.0 GB",
        "~/Nextcloud",
        "3 upcoming events",
        "Up to date",
        "From “studio”, Oct 10, 1:00 PM",
        "Oct 10, 1:00 PM",
        "Not added",
        "Not connected",
        "Open ewe Sync",
    ] {
        assert!(ui.has_text(words), "{words}");
    }
    assert!(writes(&tap).is_empty());
}

#[test]
fn signed_out_and_in_conflict_the_way_out_is_ewe_sync() {
    let _pin = test::dark();
    let (tap, core, mut run, mut a) = on("user-signedout", PageId::User);
    assert!(test::app(&a, &core).has_text("Sign in…"));
    run.send(&mut a, &core, usr(user::Msg::OpenSync));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["open_sync_app"]);
    let (_tap, core, _run, a) = on("user-conflict", PageId::User);
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("Resolve in ewe Sync"));
    let (_tap, core, _run, a) = on("user-google", PageId::User);
    let mut ui = test::app(&a, &core);
    for words in [
        "Found",
        "nino.beridze@gmail.example",
        "3 unread",
        "~/Google Drive, when you're signed in",
    ] {
        assert!(ui.has_text(words), "{words}");
    }
}

#[test]
fn about_restarts_the_shell_only_after_asking_and_opens_komble() {
    let _pin = test::dark();
    let (tap, core, mut run, mut a) = on("system", PageId::System);
    {
        let mut ui = test::app(&a, &core);
        for words in [
            "0.21.2-beta",
            "0.57.0",
            "7.2.11",
            "amdgpu",
            "12.0 GB of 30.8 GB in use",
            "Clipboard & emoji, System monitor, Insomnia",
            "Running",
            "Helium",
        ] {
            assert!(ui.has_text(words), "{words}");
        }
    }
    run.send(&mut a, &core, sys(system::Msg::AskRestart));
    assert!(a.pages.system.confirm_restart);
    assert!(tap.names().is_empty(), "asking restarts nothing");
    run.send(&mut a, &core, sys(system::Msg::CancelRestart));
    assert!(!a.pages.system.confirm_restart);
    run.send(&mut a, &core, sys(system::Msg::AskRestart));
    run.send(&mut a, &core, sys(system::Msg::Restart));
    assert!(!a.pages.system.confirm_restart);
    run.settle(&mut a, &core, SOON);
    assert!(tap.names().iter().any(|c| c == "restart_shell"));
    // Komble → Plugins; without Komble the banner says so
    tap.take();
    run.send(&mut a, &core, sys(system::Msg::OpenKomble));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("open_addons"), [json!({ "options": null })]);
    tap.answer("open_addons", Ok(json!(false)));
    run.send(&mut a, &core, sys(system::Msg::OpenKomble));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        a.cx.error,
        "Error: Komble isn't installed, so there is nowhere to browse plugins."
    );
}

/// Standard base64 back to bytes (the test's own; padding allowed).
fn unbase64(s: &str) -> Vec<u8> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let clean: Vec<u8> = s.bytes().filter(|c| *c != b'=').collect();
    let mut out = Vec::new();
    for chunk in clean.chunks(4) {
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= u32::from(val(*c)) << (18 - 6 * i);
        }
        for i in 0..chunk.len().saturating_sub(1) {
            out.push((n >> (16 - 8 * i)) as u8);
        }
    }
    out
}

/// CRC-32 (PNG's), bit by bit.
fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for b in bytes {
        c ^= u32::from(*b);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

#[test]
fn a_picture_is_turned_upright_by_its_exif_orientation() {
    // 2×1: red | blue, stored on its side — EXIF orientation 6 (turn 90°
    // clockwise): upright it is red over blue
    let mut img = image::RgbaImage::new(2, 1);
    img.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
    img.put_pixel(1, 0, image::Rgba([0, 0, 255, 255]));
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let exif: [u8; 26] = [
        0x49, 0x49, 0x2a, 0x00, 0x08, 0x00, 0x00, 0x00, 0x01, 0x00, 0x12, 0x01, 0x03, 0x00, 0x01,
        0x00, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let mut chunk = Vec::new();
    chunk.extend_from_slice(&(exif.len() as u32).to_be_bytes());
    let mut body = b"eXIf".to_vec();
    body.extend_from_slice(&exif);
    chunk.extend_from_slice(&body);
    chunk.extend_from_slice(&crc32(&body).to_be_bytes());
    // after the signature (8) and IHDR (25)
    png.splice(33..33, chunk);
    let dir = tempfile::tempdir().unwrap();
    let pic = dir.path().join("phone.png");
    std::fs::write(&pic, &png).unwrap();
    let out = image::load_from_memory(&unbase64(&user::encode_face(&pic, false).unwrap()))
        .unwrap()
        .to_rgba8();
    assert_eq!(out.dimensions(), (512, 512));
    let top = out.get_pixel(256, 16);
    let bottom = out.get_pixel(256, 496);
    assert!(top[0] > 200 && top[2] < 50, "top {top:?}");
    assert!(bottom[2] > 200 && bottom[0] < 50, "bottom {bottom:?}");
}

#[test]
fn a_second_add_waits_for_the_first_save() {
    let (tap, core, mut run, mut a) = on("language", PageId::Language);
    tap.hang("set_conf");
    // one only the AUR has: no install, straight to the save
    run.send(&mut a, &core, lang(language::Msg::OpenAdd));
    run.send(&mut a, &core, lang(language::Msg::Add("ka_GE".into())));
    run.send(&mut a, &core, lang(language::Msg::OpenAdd));
    run.send(&mut a, &core, lang(language::Msg::Add("ka_GE".into())));
    run.settle(&mut a, &core, std::time::Duration::from_millis(300));
    assert_eq!(tap.of("set_conf").len(), 1, "added twice");
}

#[test]
fn with_the_shell_down_the_account_cannot_be_read() {
    let _pin = ewe::test::dark();
    let (_tap, core, mut run, mut a) = on("user-shelldown", PageId::User);
    run.settle(&mut a, &core, SOON);
    let mut ui = ewe::test::app(&a, &core);
    assert!(ui.has_text("Can't be read while the shell isn't running."));
    assert!(!ui.has_text("nino@example.org · cloud.example.org"));
}
