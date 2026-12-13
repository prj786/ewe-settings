//! The Look pages' writes, run the way the window runs them (every task
//! driven, tests/common's Runner) against the demo's answers with every call
//! written down: what each control asks of the back end, in order — the
//! same `ewe-conf` keys, the same files, the same live statements as 0.27.1
//! (settings-core's parity harness holds the text itself to the JavaScript).

mod common;

use common::{Runner, SOON, Tap, core, started};
use ewe_settings::Message;
use ewe_settings::demo::Demo;
use ewe_settings::pages::{PageId, PageMsg, accessibility, animations, appearance, wallpaper};
use serde_json::{Value, json};
use settings_core::hypr::animations::{anim_state_from_preset, animations_lua_lines, preset};

fn a11y(m: accessibility::Msg) -> Message {
    Message::Page(PageMsg::Accessibility(m))
}
fn anim(m: animations::Msg) -> Message {
    Message::Page(PageMsg::Animations(m))
}
fn look(m: appearance::Msg) -> Message {
    Message::Page(PageMsg::Appearance(m))
}
fn wall(m: wallpaper::Msg) -> Message {
    Message::Page(PageMsg::Wallpaper(m))
}

/// The commands that change something.
const WRITES: [&str; 9] = [
    "set_conf",
    "write_prefs",
    "write_config",
    "remove_config",
    "run_evals",
    "apply_colorscheme",
    "hyprctl_reload",
    "wallpaper_reapply",
    "restart_shell",
];

#[test]
fn just_looking_writes_nothing() {
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("wallpaper", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    for p in [
        PageId::Wallpaper,
        PageId::Animations,
        PageId::Accessibility,
        PageId::Appearance,
    ] {
        run.send(&mut a, &core, Message::Go(p));
        run.settle(&mut a, &core, SOON);
    }
    let writes: Vec<String> = tap
        .names()
        .into_iter()
        .filter(|c| WRITES.contains(&c.as_str()))
        .collect();
    assert!(writes.is_empty(), "opening the Look pages wrote {writes:?}");
    // Appearance read the schemes (list, one show each) and the look
    let names = tap.names();
    assert!(names.iter().any(|c| c == "theme_tokens"));
    assert!(
        tap.of("theme_scheme")
            .iter()
            .any(|a| a["args"] == json!(["list"]))
    );
    assert!(
        tap.of("theme_scheme")
            .iter()
            .any(|a| a["args"] == json!(["show", "ewe-light"]))
    );
}

#[test]
fn an_accessibility_mode_goes_through_ewe_conf_then_the_look_is_read_again() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    run.send(&mut a, &core, Message::Go(PageId::Accessibility));
    run.settle(&mut a, &core, SOON);
    tap.take();
    run.send(
        &mut a,
        &core,
        a11y(accessibility::Msg::Set("increase_contrast", json!(true))),
    );
    assert!(a.pages.accessibility.busy);
    run.settle(&mut a, &core, SOON);
    assert!(!a.pages.accessibility.busy);
    assert_eq!(tap.names(), ["set_conf", "theme_tokens"]);
    assert_eq!(
        tap.of("set_conf")[0],
        json!({ "key": "desktop.accessibility.increase_contrast", "value": true })
    );
    // a failed write is the banner
    tap.answer("set_conf", Err("ewe-conf set failed".into()));
    run.send(
        &mut a,
        &core,
        a11y(accessibility::Msg::Set("text_scale", json!(130))),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.error, "ewe-conf set failed");
}

#[test]
fn a_character_preset_persists_applies_live_and_tells_the_shell() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    run.send(&mut a, &core, Message::Go(PageId::Animations));
    run.settle(&mut a, &core, SOON);
    assert!(
        a.cx.stores.anim.is_some(),
        "animations.json read (the defaults: no file)"
    );
    tap.take();
    run.send(&mut a, &core, anim(animations::Msg::Preset("smooth")));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["write_config", "run_evals", "poke_shell"]);
    let smooth = anim_state_from_preset(preset("smooth").unwrap());
    assert_eq!(
        tap.of("write_config")[0],
        json!({ "rel": "quickshell/animations.json", "content": smooth.stringify(2) + "\n" })
    );
    assert_eq!(
        tap.of("run_evals")[0],
        json!({ "stmts": animations_lua_lines(&smooth, 1.0) })
    );
    assert_eq!(a.cx.said.as_deref(), Some("Smooth applied"));
    assert!(a.cx.stores.anim_owned);
}

#[test]
fn the_speed_rewrites_prefs_user_lua_and_the_owned_animations() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    run.send(&mut a, &core, Message::Go(PageId::Animations));
    run.settle(&mut a, &core, SOON);
    // the page owns animations.json once it wrote it
    run.send(
        &mut a,
        &core,
        anim(animations::Msg::Leaf(
            "fade",
            settings_core::js::Val::from_pairs([("ms", 400.0.into())]),
        )),
    );
    run.settle(&mut a, &core, SOON);
    tap.take();
    run.send(&mut a, &core, anim(animations::Msg::Speed(2.0)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.names(),
        [
            "write_prefs",
            "hyprctl_query",
            "set_conf",
            "write_config",
            "run_evals",
            "poke_shell"
        ]
    );
    assert_eq!(
        tap.of("write_prefs")[0],
        json!({ "patch": { "animationSpeed": 2 } })
    );
    assert_eq!(tap.of("set_conf")[0]["key"], "desktop.layout");
    // the multiplier is baked into the live lines: 400 ms at 2× is 2.00
    let lines = tap.of("run_evals")[0]["stmts"].clone();
    assert!(lines.as_array().unwrap().iter().any(|l| {
        l.as_str()
            .unwrap()
            .contains("leaf = \"fade\", enabled = true, speed = 2.00")
    }));
}

#[test]
fn turning_animations_off_and_unfolding_a_row() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    run.send(&mut a, &core, Message::Go(PageId::Animations));
    run.settle(&mut a, &core, SOON);
    run.send(&mut a, &core, anim(animations::Msg::Enabled(false)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.said.as_deref(), Some("Animations off"));
    let st = a.cx.stores.anim.clone().unwrap();
    assert_eq!(
        st.get("enabled"),
        Some(&settings_core::js::Val::Bool(false))
    );
    run.send(&mut a, &core, anim(animations::Msg::Fold("windows")));
    assert!(a.pages.animations.open.contains("windows"));
    // a duration is written on release, with what the drag ended on
    run.send(&mut a, &core, anim(animations::Msg::Enabled(true)));
    run.settle(&mut a, &core, SOON);
    tap.take();
    run.send(
        &mut a,
        &core,
        anim(animations::Msg::DurMoved("windows", 340.0)),
    );
    assert!(tap.names().is_empty(), "nothing is written while dragging");
    run.send(&mut a, &core, anim(animations::Msg::DurReleased("windows")));
    run.settle(&mut a, &core, SOON);
    let content = tap.of("write_config")[0]["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(content.contains("\"ms\": 340"), "{content}");
}

#[test]
fn glass_returns_to_the_last_opacity_and_the_slider_writes_on_release() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    a.pages.appearance.last_glass = Some(70.0);
    tap.take();
    run.send(&mut a, &core, look(appearance::Msg::GlassToggle));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("set_conf")[0],
        json!({ "key": "desktop.theme.bar_opacity", "value": 70 })
    );
    // on a Glass bar the switch turns it off (100)
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("appearance-glass", true)),
        core,
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    tap.take();
    run.send(&mut a, &core, look(appearance::Msg::GlassToggle));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("set_conf")[0]["value"], json!(100));
    tap.take();
    run.send(&mut a, &core, look(appearance::Msg::GlassMoved(62.6)));
    run.send(&mut a, &core, look(appearance::Msg::GlassReleased));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("set_conf")[0],
        json!({ "key": "desktop.theme.bar_opacity", "value": 63 })
    );
    assert_eq!(
        tap.names().last().map(String::as_str),
        Some("theme_tokens"),
        "the look is read again"
    );
}

#[test]
fn an_accent_on_a_built_in_scheme_goes_through_set_accent() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    run.settle(&mut a, &core, SOON);
    tap.take();
    run.send(
        &mut a,
        &core,
        look(appearance::Msg::Accent("#62a8f5".into())),
    );
    run.settle(&mut a, &core, SOON);
    let names = tap.names();
    let first: Vec<&str> = names.iter().take(5).map(String::as_str).collect();
    // the demo's prefs tint the borders, so the border statement runs live
    assert_eq!(
        first,
        [
            "write_prefs",
            "run_evals",
            "hyprctl_query",
            "set_conf",
            "apply_colorscheme"
        ]
    );
    assert_eq!(
        tap.of("write_prefs")[0],
        json!({ "patch": { "accent": "#62a8f5" } })
    );
    assert_eq!(
        tap.of("run_evals")[0],
        json!({ "stmts": ["hl.config({ general = { col = { active_border = \"rgba(62a8f5ff)\" } } })"] })
    );
    assert_eq!(
        tap.of("apply_colorscheme")[0],
        json!({ "scheme": "dark", "accent": "#62a8f5" })
    );
    // then the schemes and the look again
    assert!(names.iter().skip(5).any(|c| c == "theme_scheme"));
    assert_eq!(names.last().map(String::as_str), Some("theme_tokens"));
}

#[test]
fn an_accent_on_a_user_scheme_is_the_schemes_own() {
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("appearance-user-scheme", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    tap.take();
    run.send(
        &mut a,
        &core,
        look(appearance::Msg::Accent("#62a8f5".into())),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("theme_scheme")[0],
        json!({ "args": ["set", "accent", "#62a8f5"] })
    );
    assert!(tap.of("write_prefs").is_empty());
}

#[test]
fn removing_a_scheme_asks_first() {
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("appearance-user-scheme", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    run.send(
        &mut a,
        &core,
        look(appearance::Msg::AskRemove("gruvbox-dark".into())),
    );
    assert_eq!(
        a.pages
            .appearance
            .removing
            .as_ref()
            .map(|s| s.name.as_str()),
        Some("Gruvbox Dark")
    );
    {
        let _pin = ewe::test::dark();
        let layers = a.pages.layers(PageId::Appearance, &a.cx);
        assert!(layers.dialog.is_some());
    }
    run.send(&mut a, &core, look(appearance::Msg::CancelRemove));
    assert!(a.pages.appearance.removing.is_none());
    tap.take();
    run.send(
        &mut a,
        &core,
        look(appearance::Msg::AskRemove("gruvbox-dark".into())),
    );
    run.send(&mut a, &core, look(appearance::Msg::Remove));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("theme_scheme")[0],
        json!({ "args": ["remove", "gruvbox-dark"] })
    );
    assert_eq!(a.cx.said.as_deref(), Some("Removed **Gruvbox Dark**"));
}

#[test]
fn import_sends_the_name_and_the_flavour_and_shows_a_failure_in_its_sheet() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    run.send(&mut a, &core, look(appearance::Msg::ImportOpen));
    run.send(
        &mut a,
        &core,
        look(appearance::Msg::Url(
            "https://example.org/catppuccin/palette.json".into(),
        )),
    );
    run.send(
        &mut a,
        &core,
        look(appearance::Msg::Name("  Mine  ".into())),
    );
    run.send(
        &mut a,
        &core,
        look(appearance::Msg::Flavour("mocha".into())),
    );
    tap.take();
    tap.answer(
        "theme_scheme",
        Ok(json!({ "ok": true, "imported": { "slug": "mine", "name": "Mine" } })),
    );
    run.send(&mut a, &core, look(appearance::Msg::DoImport));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("theme_scheme")[0],
        json!({ "args": ["import", "https://example.org/catppuccin/palette.json", "--name", "Mine", "--flavour", "mocha"] })
    );
    assert!(a.pages.appearance.import.is_none(), "the sheet closes");
    assert_eq!(a.cx.said.as_deref(), Some("Imported **Mine**"));
    // a failure stays in the sheet
    tap.answer(
        "theme_scheme",
        Err("ewe-theme: could not read https://example.org/nope.yaml (404 Not Found)".into()),
    );
    run.send(&mut a, &core, look(appearance::Msg::ImportOpen));
    run.send(
        &mut a,
        &core,
        look(appearance::Msg::Url("https://example.org/nope.yaml".into())),
    );
    run.send(&mut a, &core, look(appearance::Msg::DoImport));
    run.settle(&mut a, &core, SOON);
    let imp = a.pages.appearance.import.as_ref().expect("the sheet stays");
    assert!(imp.error.contains("404 Not Found"));
}

#[test]
fn a_wallpaper_writes_the_conf_and_reapplies() {
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("wallpaper", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    run.send(&mut a, &core, Message::Go(PageId::Wallpaper));
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.pages.wallpaper.files.len(), 6);
    assert_eq!(a.pages.wallpaper.outputs, ["eDP-1", "DP-1"]);
    tap.take();
    let blue = "/usr/share/ewe/system/branding/wallpapers/ewe-blue.jpg";
    run.send(&mut a, &core, wall(wallpaper::Msg::Assign(blue.into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["write_config", "wallpaper_reapply"]);
    assert_eq!(
        tap.of("write_config")[0],
        json!({ "rel": "hypr/generated/wallpapers.conf",
            "content": format!("# AUTO-GENERATED by Settings → Wallpaper. Do not edit by hand.\nmode=fill\nmute=1\n*={blue}\n") })
    );
    assert_eq!(a.cx.said.as_deref(), Some("Wallpaper applied"));
    // one display: its own line beside the others
    run.send(&mut a, &core, wall(wallpaper::Msg::Target("DP-1".into())));
    tap.take();
    run.send(
        &mut a,
        &core,
        wall(wallpaper::Msg::Assign("/x/y.png".into())),
    );
    run.settle(&mut a, &core, SOON);
    let content = tap.of("write_config")[0]["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        content.ends_with(&format!("*={blue}\nDP-1=/x/y.png\n")),
        "{content}"
    );
    // reapply's error line is the banner
    tap.answer(
        "wallpaper_reapply",
        Ok(Value::String("x\nerror: no such file\n".into())),
    );
    run.send(&mut a, &core, wall(wallpaper::Msg::Mute));
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.error, "no such file");
}

#[test]
fn a_video_without_mpvpaper_is_refused() {
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("wallpaper", true)),
        core(),
        Runner::new(),
    );
    tap.answer(
        "wallpaper_backend",
        Ok(Value::String("img=swaybg video=none".into())),
    );
    let mut a = started(&tap, &core, &mut run);
    run.send(&mut a, &core, Message::Go(PageId::Wallpaper));
    run.settle(&mut a, &core, SOON);
    tap.take();
    run.send(
        &mut a,
        &core,
        wall(wallpaper::Msg::Assign("/v/clip.mp4".into())),
    );
    run.settle(&mut a, &core, SOON);
    assert!(tap.names().is_empty());
    assert!(
        a.cx.error
            .starts_with("Video wallpapers need the mpvpaper package.")
    );
}

#[test]
fn every_look_scene_sets_up() {
    // the --shot scenes' data and state, as scripts/shots.sh runs them
    for scene in [
        "appearance-user-scheme",
        "appearance-scheme-menu",
        "appearance-remove",
        "appearance-custom-accent",
        "appearance-import-json",
        "appearance-import-error",
        "wallpaper-video",
        "animations-expanded",
        "animations-off",
        "animations-custom",
        "accessibility-on",
        "find-reveal",
        "toast-action",
        "error-banner",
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
        run.settle(&mut a, &core, std::time::Duration::from_secs(3));
        let _pin = ewe::test::dark();
        let mut ui = ewe::test::app(&a, &core);
        assert!(ui.has_text(a.cx.page.label()), "{scene}");
    }
}

#[test]
fn a_typed_custom_accent_is_written_as_rrggbb() {
    for (typed, want) in [
        ("  #3A86FF ", "#3a86ff"),
        ("#abc", "#aabbcc"),
        ("#cc3a86ff", "#3a86ff"),
    ] {
        let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
        let mut a = started(&tap, &core, &mut run);
        run.settle(&mut a, &core, SOON);
        tap.take();
        run.send(&mut a, &core, look(appearance::Msg::CustomOpen));
        run.send(
            &mut a,
            &core,
            look(appearance::Msg::CustomHex(typed.into())),
        );
        run.send(&mut a, &core, look(appearance::Msg::CustomApply));
        run.settle(&mut a, &core, SOON);
        assert_eq!(
            tap.of("write_prefs")[0],
            json!({ "patch": { "accent": want } }),
            "{typed:?}"
        );
        assert_eq!(tap.of("apply_colorscheme")[0]["accent"], json!(want));
    }
    // not a colour: nothing is written
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    run.settle(&mut a, &core, SOON);
    tap.take();
    run.send(
        &mut a,
        &core,
        look(appearance::Msg::CustomHex("blue".into())),
    );
    run.send(&mut a, &core, look(appearance::Msg::CustomApply));
    run.settle(&mut a, &core, SOON);
    assert!(tap.of("write_prefs").is_empty());
}
