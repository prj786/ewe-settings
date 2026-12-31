//! The devices pages — Keyboard and mouse (with Typing in other languages),
//! Power, Screensaver — run the way the window runs them (tests/common's
//! Runner) against the demo's answers with every call written down: what
//! each control asks of the back end, in order, with the exact statements,
//! keys and file contents 0.27.1 sent; that opening them writes nothing; and
//! the words they show. Nothing reaches the system: no hyprctl, ewe-conf,
//! pkexec, ewe-ime, sysfs, colorscheme.sh or qs.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{Runner, SOON, Tap, core, started};
use ewe::app::Core;
use ewe::test;
use ewe_settings::demo::Demo;
use ewe_settings::launch::Launch;
use ewe_settings::pages::{PageId, PageMsg, input, power, saver};
use ewe_settings::{Message, Settings};
use serde_json::{Value, json};
use settings_core::api::{Api, Fake};
use settings_core::hypr::idle::hypridle_conf_text;
use settings_core::hypr::input::{
    device_lua, input_defaults, input_lua, input_query, parse_input_blocks,
};
use settings_core::js::Val;

fn inp(m: input::Msg) -> Message {
    Message::Page(PageMsg::Input(m))
}
fn ime(m: input::ime::Msg) -> Message {
    inp(input::Msg::Ime(m))
}
fn pw(m: power::Msg) -> Message {
    Message::Page(PageMsg::Power(m))
}
fn sv(m: saver::Msg) -> Message {
    Message::Page(PageMsg::Saver(m))
}

/// The commands that change something.
const WRITES: [&str; 17] = [
    "set_conf",
    "write_prefs",
    "write_config",
    "remove_config",
    "run_evals",
    "apply_colorscheme",
    "hyprctl_reload",
    "restart_hypridle",
    "install_packages",
    "set_power_profile",
    "set_charge_limit",
    "set_kbd_backlight",
    "game_set",
    "set_power_limits",
    "restart_shell",
    "per_window_kb",
    "ime",
];

/// A write among the calls (`per_window_kb status` and the `ime` reads are
/// questions, not writes).
fn writes(tap: &Tap) -> Vec<(String, Value)> {
    tap.calls()
        .into_iter()
        .filter(|(c, _)| WRITES.contains(&c.as_str()))
        .filter(|(c, a)| !(c == "per_window_kb" && a["action"] == "status"))
        .filter(|(c, a)| !(c == "ime" && matches!(a["args"][0].as_str(), Some("status" | "sizes"))))
        .collect()
}

/// The calls' names, without the window's own shell probe (it asks
/// `shell_running` on its own clock).
fn names(tap: &Tap) -> Vec<String> {
    tap.names()
        .into_iter()
        .filter(|c| c != "shell_running")
        .collect()
}

/// The calls without the shell probe.
fn calls(tap: &Tap) -> Vec<(String, Value)> {
    tap.calls()
        .into_iter()
        .filter(|(c, _)| c != "shell_running")
        .collect()
}

/// mock-shots.sh's `input-layouts` answer, with `kb_options` holding another
/// option beside the switch.
fn layouts_batch() -> String {
    [
        "str: us,ge",
        "str: ,ergonomic",
        "str: caps:escape,grp:alt_shift_toggle",
        "int: 35",
        "int: 300",
        "int: 1",
        "float: 0.200000",
        "str: [[EMPTY]]",
        "int: 0",
        "int: 0",
        "float: 1.000000",
        "int: 1",
        "int: 1",
        "int: 1",
        "int: 0",
        "float: 1.000000",
        "int: 0",
        "int: 0",
        "int: 1",
    ]
    .iter()
    .map(|b| format!("{b}\nset: true"))
    .collect::<Vec<_>>()
    .join("\n\n")
}

/// The Tap with Hyprland's answers of a test: the input `--batch` and the
/// devices (dev-mock answers "" and two mice).
struct Hypr {
    tap: Arc<Tap>,
    batch: Mutex<Option<Result<String, String>>>,
    mice: Mutex<Option<Vec<&'static str>>>,
}

impl Fake for Hypr {
    fn invoke(&self, cmd: &str, args: &Value) -> Result<Value, String> {
        if cmd == "hyprctl_query" {
            let first = args["args"][0].as_str().unwrap_or("");
            if first == "--batch"
                && args["args"][1]
                    .as_str()
                    .is_some_and(|q| q.contains("input:"))
                && let Some(b) = self.batch.lock().unwrap().clone()
            {
                self.tap
                    .calls
                    .lock()
                    .unwrap()
                    .push((cmd.into(), args.clone()));
                return b.map(Value::String);
            }
            if first == "devices"
                && let Some(mice) = self.mice.lock().unwrap().clone()
            {
                self.tap
                    .calls
                    .lock()
                    .unwrap()
                    .push((cmd.into(), args.clone()));
                let mice: Vec<Value> = mice.iter().map(|n| json!({ "name": n })).collect();
                return Ok(json!(json!({ "mice": mice }).to_string()));
            }
        }
        self.tap.invoke(cmd, args)
    }

    fn hangs(&self, cmd: &str, args: &Value) -> bool {
        self.tap.hangs(cmd, args)
    }
}

/// The window on `demo` with Hyprland answering `batch` (and `mice`), started.
fn window(
    demo: Demo,
    batch: Option<Result<String, String>>,
    mice: Option<Vec<&'static str>>,
) -> (Arc<Tap>, Core, Runner, Settings) {
    let tap = Tap::new(demo);
    let fake = Arc::new(Hypr {
        tap: tap.clone(),
        batch: Mutex::new(batch),
        mice: Mutex::new(mice),
    });
    let core = core();
    let mut run = Runner::new();
    let mut a = Settings::new(Api::fake(fake), true, Launch::default());
    let t = a.start();
    run.push(t);
    run.run(&mut a, &core, SOON, |a| {
        a.cx.theme.is_some()
            && !a.cx.version.is_empty()
            && a.cx.addons.loaded
            && !a.pages.appearance.schemes.is_empty()
    });
    (tap, core, run, a)
}

fn go(a: &mut Settings, core: &Core, run: &mut Runner, p: PageId) {
    run.send(a, core, Message::Go(p));
    run.settle(a, core, SOON);
}

// ---------------------------------------------------------------------------
// Opening
// ---------------------------------------------------------------------------

#[test]
fn opening_the_devices_pages_writes_nothing() {
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("input-ime", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    tap.take();
    for p in [PageId::Input, PageId::Power, PageId::Saver, PageId::Input] {
        go(&mut a, &core, &mut run, p);
    }
    assert!(writes(&tap).is_empty(), "opening wrote {:?}", writes(&tap));
}

#[test]
fn keyboard_and_mouse_reads_the_overrides_first_then_hyprland() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    tap.take();
    go(&mut a, &core, &mut run, PageId::Input);
    let calls = calls(&tap);
    assert_eq!(
        calls[0],
        (
            "read_config".to_string(),
            json!({ "rel": "quickshell/input-devices.json" })
        )
    );
    assert_eq!(
        calls[1],
        (
            "hyprctl_query".to_string(),
            json!({ "args": ["--batch", input_query()] })
        )
    );
    let names: Vec<String> = calls[2..].iter().map(|(c, _)| c.clone()).collect();
    for c in ["hyprctl_query", "per_window_kb", "xkb_registry", "ime"] {
        assert!(names.contains(&c.to_string()), "{c} asked: {names:?}");
    }
    assert_eq!(tap.of("per_window_kb")[0], json!({ "action": "status" }));
    assert_eq!(tap.of("ime")[0], json!({ "args": ["status"] }));
    let st = &a.pages.input;
    assert!(st.loaded);
    // dev-mock's batch answer is "": the defaults stand; one mouse, a touchpad
    assert_eq!(st.inp, input_defaults());
    assert_eq!(st.mice, ["logitech-mx-master-3", "elan-touchpad"]);
    assert!(st.has_touchpad);
    let mut ui = test::app(&a, &core);
    for words in [
        "Keyboard and mouse",
        "English (US)",
        "US",
        "Add layout…",
        "Switch layouts with",
        "25/s",
        "600 ms",
        "No languages added",
        "Pointer speed",
        "Acceleration",
        "Cursor size",
        "Drag lock",
    ] {
        assert!(ui.has_text(words), "{words}");
    }
    // one pointing device: no Configure row
    assert!(!ui.has_text("Configure"));
}

#[test]
fn hyprland_not_answering_puts_its_error_in_the_banner_and_writes_nothing() {
    let (tap, core, mut run, mut a) = window(
        Demo::new(true),
        Some(Err("hyprctl: no instance".into())),
        None,
    );
    tap.take();
    go(&mut a, &core, &mut run, PageId::Input);
    assert!(!a.pages.input.loaded);
    assert_eq!(a.cx.error, "hyprctl: no instance");
    assert!(writes(&tap).is_empty());
    // the rest of the reads still ran (0.27.1 asked them anyway)
    assert!(names(&tap).contains(&"xkb_registry".to_string()));
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("Reading the input settings…"));
    assert!(!ui.has_text("Typing"));
}

// ---------------------------------------------------------------------------
// Keyboard and mouse: what each control writes
// ---------------------------------------------------------------------------

/// The input as the page holds it after Hyprland answered `layouts_batch`.
fn layouts_inp() -> Val {
    parse_input_blocks(&layouts_batch(), &input_defaults())
}

/// `{ ...inp, devices }` as set_conf gets it.
fn conf_value(inp: &Val, devices: Value) -> Value {
    let mut v = Val::spread(&[inp]);
    v.set("devices", Val::from_value(&devices));
    v.to_value()
}

#[test]
fn a_switch_applies_live_then_persists_the_whole_input_with_the_overrides() {
    let (tap, core, mut run, mut a) = window(Demo::new(true), Some(Ok(layouts_batch())), None);
    let overrides = json!({ "logitech-mx-master-3": { "sensitivity": -0.4 } });
    tap.answer("read_config", Ok(json!(overrides.to_string())));
    go(&mut a, &core, &mut run, PageId::Input);
    assert_eq!(a.pages.input.inp, layouts_inp());
    tap.take();
    run.send(&mut a, &core, inp(input::Msg::Numlock));
    run.settle(&mut a, &core, SOON);
    // `int: 1` was the number 1: the switch turns it off (false)
    let mut want = layouts_inp();
    want.set("numlock_by_default", Val::Bool(false));
    assert_eq!(names(&tap), ["run_evals", "set_conf"]);
    assert_eq!(
        tap.of("run_evals")[0],
        json!({ "stmts": [input_lua(&want)] })
    );
    assert_eq!(
        tap.of("set_conf")[0],
        json!({ "key": "desktop.input", "value": conf_value(&want, overrides) })
    );
    assert_eq!(a.cx.said.as_deref(), Some("Applied"));

    // a failed live apply is the banner, and the write still goes
    tap.take();
    tap.answer("run_evals", Err("hyprctl eval: no such option".into()));
    run.send(&mut a, &core, inp(input::Msg::Tp("tp_tap")));
    run.settle(&mut a, &core, SOON);
    assert_eq!(names(&tap), ["run_evals", "set_conf"]);
    assert_eq!(a.cx.error, "hyprctl eval: no such option");
    assert_eq!(tap.of("set_conf")[0]["value"]["tp_tap"], json!(false));
}

#[test]
fn layouts_add_reorder_change_variant_and_remove() {
    let (tap, core, mut run, mut a) = window(Demo::new(true), None, None);
    go(&mut a, &core, &mut run, PageId::Input);
    let step = |a: &mut Settings, run: &mut Runner, m: input::Msg| {
        tap.take();
        run.send(a, &core, inp(m));
        run.settle(a, &core, SOON);
        let conf = tap.of("set_conf");
        assert_eq!(conf.len(), 1, "{:?}", names(&tap));
        (
            conf[0]["value"]["kb_layout"].as_str().unwrap().to_string(),
            conf[0]["value"]["kb_variant"].as_str().unwrap().to_string(),
            names(&tap),
        )
    };
    // Add a keyboard layout: the sheet, then a pick
    run.send(&mut a, &core, inp(input::Msg::OpenAdd));
    assert!(a.pages.input.show_add);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Add a keyboard layout"));
        assert!(ui.has_text("Georgian"));
        assert!(!ui.has_text("English (US)") || ui.has_text("English (UK)"));
    }
    let (l, v, names) = step(&mut a, &mut run, input::Msg::AddLayout("ge".into()));
    assert!(!a.pages.input.show_add);
    assert_eq!((l.as_str(), v.as_str()), ("us,ge", ""));
    // the per-window daemon snapshots the list: it restarts after the write
    assert_eq!(names, ["run_evals", "set_conf", "per_window_kb"]);
    assert_eq!(tap.of("per_window_kb")[0], json!({ "action": "restart" }));
    assert!(
        tap.of("run_evals")[0]["stmts"][0]
            .as_str()
            .unwrap()
            .contains("kb_layout = \"us,ge\", kb_variant = \"\"")
    );
    let (l, v, _) = step(&mut a, &mut run, input::Msg::Variant(1, "qwerty".into()));
    assert_eq!((l.as_str(), v.as_str()), ("us,ge", ",qwerty"));
    let (l, v, _) = step(&mut a, &mut run, input::Msg::Move(1, 0));
    assert_eq!((l.as_str(), v.as_str()), ("ge,us", "qwerty,"));
    let (l, v, _) = step(&mut a, &mut run, input::Msg::Remove(0));
    assert_eq!((l.as_str(), v.as_str()), ("us", ""));
    // the last layout stays
    tap.take();
    run.send(&mut a, &core, inp(input::Msg::Remove(0)));
    run.settle(&mut a, &core, SOON);
    assert!(tap.calls().is_empty());
}

#[test]
fn the_layout_switch_keeps_the_other_keyboard_options() {
    let (tap, core, mut run, mut a) = window(Demo::new(true), Some(Ok(layouts_batch())), None);
    go(&mut a, &core, &mut run, PageId::Input);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Georgian"));
        assert!(ui.has_text("GE"));
        assert!(ui.has_text("35/s"));
        assert!(ui.has_text("300 ms"));
        assert!(ui.has_text("0.2"), "Pointer speed");
    }
    tap.take();
    run.send(
        &mut a,
        &core,
        inp(input::Msg::Grp("grp:caps_toggle".into())),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("set_conf")[0]["value"]["kb_options"],
        "caps:escape,grp:caps_toggle"
    );
    tap.take();
    run.send(&mut a, &core, inp(input::Msg::Grp(String::new())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("set_conf")[0]["value"]["kb_options"], "caps:escape");
    // no daemon restart for an option
    assert_eq!(names(&tap), ["run_evals", "set_conf"]);
}

#[test]
fn sliders_write_once_on_release_rounded_as_the_page_did() {
    let (tap, core, mut run, mut a) = window(Demo::new(true), None, None);
    go(&mut a, &core, &mut run, PageId::Input);
    tap.take();
    use input::Slider::*;
    run.send(&mut a, &core, inp(input::Msg::Moved(Rate, 41.0)));
    run.send(&mut a, &core, inp(input::Msg::Moved(Rate, 42.4)));
    run.settle(&mut a, &core, SOON);
    assert!(tap.calls().is_empty(), "nothing while dragging");
    run.send(&mut a, &core, inp(input::Msg::Released(Rate)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("set_conf")[0]["value"]["repeat_rate"], json!(42));
    for (s, v, key, want) in [
        (Delay, 437.0, "repeat_delay", json!(437)),
        (Sens, f64::from(0.3f32), "sensitivity", json!(0.3)),
        (Sens, f64::from(-0.95f32), "sensitivity", json!(-0.95)),
        (Scroll, f64::from(1.7f32), "scroll_factor", json!(1.7)),
        (TpScroll, f64::from(0.1f32), "tp_scroll_factor", json!(0.1)),
    ] {
        tap.take();
        run.send(&mut a, &core, inp(input::Msg::Moved(s, v)));
        run.send(&mut a, &core, inp(input::Msg::Released(s)));
        run.settle(&mut a, &core, SOON);
        assert_eq!(tap.of("set_conf")[0]["value"][key], want, "{key}");
    }
    // a release without a drag writes nothing
    tap.take();
    run.send(&mut a, &core, inp(input::Msg::Released(Rate)));
    run.settle(&mut a, &core, SOON);
    assert!(tap.calls().is_empty());
}

#[test]
fn one_pointing_device_overrides_the_settings_for_all() {
    let mice = vec!["logitech-mx-master-3", "kensington-orbit", "elan-touchpad"];
    let (tap, core, mut run, mut a) = window(Demo::new(true), None, Some(mice));
    tap.answer(
        "read_config",
        Ok(json!(
            json!({ "kensington-orbit": { "left_handed": true } }).to_string()
        )),
    );
    go(&mut a, &core, &mut run, PageId::Input);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Configure"));
        assert!(ui.has_text("Settings for one device override the ones for all"));
    }
    run.send(
        &mut a,
        &core,
        inp(input::Msg::Target("logitech-mx-master-3".into())),
    );
    tap.take();
    run.send(&mut a, &core, inp(input::Msg::Natural));
    run.settle(&mut a, &core, SOON);
    let o = Val::from_pairs([("natural_scroll", Val::Bool(true))]);
    assert_eq!(
        tap.of("run_evals")[0],
        json!({ "stmts": [device_lua("logitech-mx-master-3", &o)] })
    );
    let v = &tap.of("set_conf")[0]["value"];
    assert_eq!(v["natural_scroll"], json!(false), "the global value stays");
    assert_eq!(
        v["devices"],
        json!({ "kensington-orbit": { "left_handed": true },
            "logitech-mx-master-3": { "natural_scroll": true } })
    );
    // the device's own speed, then back to all devices
    tap.take();
    run.send(
        &mut a,
        &core,
        inp(input::Msg::Moved(input::Slider::Sens, -0.5)),
    );
    run.send(
        &mut a,
        &core,
        inp(input::Msg::Released(input::Slider::Sens)),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("run_evals")[0]["stmts"][0],
        "hl.device({ name = \"logitech-mx-master-3\", sensitivity = -0.5, natural_scroll = true })"
    );
    run.send(&mut a, &core, inp(input::Msg::Target(String::new())));
    tap.take();
    run.send(&mut a, &core, inp(input::Msg::Accel("flat".into())));
    run.settle(&mut a, &core, SOON);
    let s = tap.of("run_evals")[0]["stmts"][0]
        .as_str()
        .unwrap()
        .to_string();
    assert!(s.starts_with("hl.config({ input = {"), "{s}");
    assert!(s.contains("accel_profile = \"flat\""));
}

#[test]
fn the_per_window_layout_switch_reports_the_daemon() {
    let (tap, core, mut run, mut a) = window(Demo::new(true), None, None);
    go(&mut a, &core, &mut run, PageId::Input);
    tap.take();
    tap.answer("per_window_kb", Ok(json!(true)));
    run.send(&mut a, &core, inp(input::Msg::PerWindow(true)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(names(&tap), ["per_window_kb"]);
    assert_eq!(tap.of("per_window_kb")[0], json!({ "action": "on" }));
    assert!(a.pages.input.per_window_kb);
    tap.answer("per_window_kb", Err("pkill failed".into()));
    run.send(&mut a, &core, inp(input::Msg::PerWindow(false)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.error, "pkill failed");
    assert!(a.pages.input.per_window_kb, "the state stays");
}

#[test]
fn the_cursor_goes_through_set_cursor() {
    let (tap, core, mut run, mut a) = window(Demo::new(true), None, None);
    go(&mut a, &core, &mut run, PageId::Input);
    tap.take();
    run.send(&mut a, &core, inp(input::Msg::CursorSize("36".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(names(&tap), ["write_prefs", "apply_colorscheme"]);
    assert_eq!(
        tap.of("write_prefs")[0],
        json!({ "patch": { "cursorSize": 36 } })
    );
    assert_eq!(
        tap.of("apply_colorscheme")[0],
        json!({ "scheme": "dark", "accent": "#eeb407" })
    );
    assert_eq!(a.cx.said.as_deref(), Some("Cursor changed"));
    assert_eq!(a.cx.stores.prefs["cursorSize"], json!(36));
    tap.take();
    run.send(
        &mut a,
        &core,
        inp(input::Msg::CursorTheme("delta-sight".into())),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(names(&tap), ["write_prefs", "apply_colorscheme"]);
    assert_eq!(
        tap.of("write_prefs")[0],
        json!({ "patch": { "cursorTheme": "delta-sight" } })
    );
    assert_eq!(a.cx.stores.prefs["cursorTheme"], json!("delta-sight"));
    tap.take();
    run.send(&mut a, &core, inp(input::Msg::CursorColor("black".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("write_prefs")[0],
        json!({ "patch": { "cursorColor": "black" } })
    );
    assert_eq!(a.cx.stores.prefs["cursorColor"], json!("black"));
}

#[test]
fn the_click_effect_saves_the_prefs_and_nothing_else() {
    let (tap, core, mut run, mut a) = window(Demo::new(true), None, None);
    go(&mut a, &core, &mut run, PageId::Input);
    tap.take();
    run.send(&mut a, &core, inp(input::Msg::CursorClick(false)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(names(&tap), ["write_prefs"], "no colorscheme.sh");
    assert_eq!(
        tap.of("write_prefs")[0],
        json!({ "patch": { "cursorClick": false } })
    );
    assert_eq!(a.cx.stores.prefs["cursorClick"], json!(false));
    assert_eq!(a.cx.said.as_deref(), Some("Click effect off"));
}

// ---------------------------------------------------------------------------
// Typing in other languages
// ---------------------------------------------------------------------------

#[test]
fn typing_in_other_languages_shows_each_state() {
    for (scene, words) in [
        (
            "input-ime-none",
            vec![
                "No languages added",
                "Nothing is installed until you add one.",
            ],
        ),
        (
            "input-ime",
            vec![
                "Type in these languages",
                "Chinese",
                "中文",
                "Pinyin",
                "Japanese",
                "Language options",
                "Dictionaries, fuzzy Pinyin and more. Online suggestions are off.",
                "Open…",
            ],
        ),
        (
            "input-ime-missing",
            vec![
                "Not installed on this computer",
                "This computer got the list from your account. Install the missing parts to type them here.",
                "Install",
            ],
        ),
        ("input-ime-signout", vec!["Sign out once for older apps"]),
        ("input-ime-off", vec!["Type in these languages", "Mozc"]),
    ] {
        let (tap, core, mut run) = (
            Tap::new(Demo::for_scene(scene, true)),
            core(),
            Runner::new(),
        );
        let mut a = started(&tap, &core, &mut run);
        go(&mut a, &core, &mut run, PageId::Input);
        let mut ui = test::app(&a, &core);
        for w in words {
            assert!(ui.has_text(w), "{scene}: {w}");
        }
    }
}

#[test]
fn adding_a_language_installs_it_then_adds_it() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Input);
    tap.take();
    run.send(&mut a, &core, ime(input::ime::Msg::OpenAdd));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("ime"), [json!({ "args": ["sizes"] })]);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Add a language"));
        assert!(ui.has_text("Korean — Hangul"));
        assert!(ui.has_text("About 15 MB to download"));
        assert!(ui.has_text("About 170 MB to download"));
    }
    let korean = a.pages.input.ime.st.as_ref().unwrap()["catalog"][2].clone();
    assert_eq!(korean["id"], "hangul");
    tap.take();
    run.send(&mut a, &core, ime(input::ime::Msg::Add(korean.clone())));
    // the install's toast shows at once, before the password prompt
    assert_eq!(
        a.cx.said.as_deref(),
        Some("Installing **Korean**… ewe asks for your password once.")
    );
    assert_eq!(a.pages.input.ime.busy, "hangul");
    run.settle(&mut a, &core, SOON);
    assert_eq!(names(&tap), ["install_packages", "ime", "ime"]);
    assert_eq!(
        tap.of("install_packages")[0],
        json!({ "names": korean["packages"] })
    );
    assert_eq!(tap.of("ime")[0], json!({ "args": ["add", "hangul"] }));
    assert_eq!(tap.of("ime")[1], json!({ "args": ["status"] }));
    assert_eq!(
        a.cx.said.as_deref(),
        Some("Korean added. Ctrl+Space switches to it.")
    );
    assert!(a.pages.input.ime.busy.is_empty());
    assert!(
        a.pages.input.ime.sizes.is_none(),
        "the sizes are asked again"
    );
    assert!(!a.pages.input.ime.show_add);

    // a refused install stops there: the banner, no add
    tap.take();
    tap.answer("install_packages", Err("pkexec: dismissed".into()));
    run.send(&mut a, &core, ime(input::ime::Msg::Add(korean)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(names(&tap), ["install_packages", "ime"]);
    assert_eq!(tap.of("ime")[0], json!({ "args": ["status"] }));
    assert_eq!(a.cx.error, "pkexec: dismissed");
}

#[test]
fn installing_what_is_missing_removing_switching_and_configuring() {
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("input-ime-missing", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Input);
    tap.take();
    run.send(&mut a, &core, ime(input::ime::Msg::InstallMissing));
    assert_eq!(
        a.cx.said.as_deref(),
        Some("Installing… ewe asks for your password once.")
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(names(&tap), ["install_packages", "ime", "ime", "ime"]);
    assert_eq!(
        tap.of("install_packages")[0]["names"]
            .as_array()
            .unwrap()
            .len(),
        6
    );
    assert_eq!(tap.of("ime")[0], json!({ "args": ["apply"] }));
    assert_eq!(a.cx.said.as_deref(), Some("Installed"));

    tap.take();
    run.send(
        &mut a,
        &core,
        ime(input::ime::Msg::Remove("pinyin".into(), "Chinese".into())),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("ime"), [json!({ "args": ["remove", "pinyin"] })]);
    assert_eq!(a.cx.said.as_deref(), Some("Chinese removed"));
    // the last one: ewe-ime's note instead
    tap.answer(
        "ime",
        Ok(json!({ "ok": true, "engines": [], "note": "Typing in other languages is off." })),
    );
    run.send(
        &mut a,
        &core,
        ime(input::ime::Msg::Remove("mozc".into(), "Japanese".into())),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        a.cx.said.as_deref(),
        Some("Typing in other languages is off.")
    );

    tap.take();
    run.send(&mut a, &core, ime(input::ime::Msg::SetOn(false)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("ime"), [json!({ "args": ["disable"] })]);
    tap.take();
    run.send(&mut a, &core, ime(input::ime::Msg::Configure));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("ime"), [json!({ "args": ["configure"] })]);
}

#[test]
fn an_ewe_without_ewe_ime_shows_no_typing_group() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    tap.answer("ime", Err("ewe-ime: not found".into()));
    go(&mut a, &core, &mut run, PageId::Input);
    assert_eq!(a.pages.input.ime.unavailable, "ewe-ime: not found");
    let mut ui = test::app(&a, &core);
    assert!(!ui.has_text("Typing in other languages"));
    assert!(ui.has_text("Mouse"));
}

// ---------------------------------------------------------------------------
// Power
// ---------------------------------------------------------------------------

#[test]
fn power_shows_the_laptop_and_each_command_reads_back_after_400_ms() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    tap.take();
    go(&mut a, &core, &mut run, PageId::Power);
    assert_eq!(names(&tap), READ);
    {
        let mut ui = test::app(&a, &core);
        for w in [
            "84%, on battery",
            "91% of new · 212 charges",
            "Charge limit",
            "Brightness",
            "Power profile",
            "Quiet power limits",
            "Balanced holds the processor at 17 W, like Windows",
            "Also in Quick settings",
            "Game mode level",
            "Balanced on this laptop: quiet, no performance fan curve",
            "Games open on",
            "Now Samsung S60D: the largest external display when one is on, else the built-in one",
            "Open games fullscreen",
            "Frame rate cap",
            "This display has no variable refresh: a steady 50 looks smoother than 55–75",
            "CPU boost",
            "Not allowed yet",
            "Low power mode",
        ] {
            assert!(ui.has_text(w), "{w}");
        }
    }
    for (msg, cmd, args, said) in [
        (
            power::Msg::ChargeLimit("60".into()),
            "set_charge_limit",
            json!({ "pct": 60 }),
            "Charge limit set to 60%",
        ),
        (
            power::Msg::Kbd("2".into()),
            "set_kbd_backlight",
            json!({ "value": 2 }),
            "Applied",
        ),
        (
            power::Msg::Profile("performance".into()),
            "set_power_profile",
            json!({ "profile": "performance" }),
            "Applied",
        ),
    ] {
        tap.take();
        run.send(&mut a, &core, pw(msg));
        run.settle(&mut a, &core, SOON);
        assert_eq!(names(&tap), [&[cmd][..], &READ].concat(), "{cmd}");
        assert_eq!(tap.of(cmd)[0], args);
        assert_eq!(a.cx.said.as_deref(), Some(said));
    }
    // a refused write: the banner, nothing read again
    tap.take();
    tap.answer(
        "set_charge_limit",
        Err("no charge-ceiling control on this machine".into()),
    );
    run.send(&mut a, &core, pw(power::Msg::ChargeLimit("100".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(names(&tap), ["set_charge_limit"]);
    assert_eq!(a.cx.error, "no charge-ceiling control on this machine");
}

#[test]
fn game_mode_and_the_power_preferences() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Power);
    tap.take();
    // dev-mock's game_status says off unless ?game=on: the read-back says on
    let mut on = a.pages.power.game.clone();
    if let power::Game::Status(v) = &mut on {
        v["on"] = json!(true);
        tap.answer("game_status", Ok(v.clone()));
    }
    run.send(&mut a, &core, pw(power::Msg::Game(true)));
    assert!(a.pages.power.game_busy);
    run.settle(&mut a, &core, SOON);
    assert_eq!(names(&tap), [&["game_set"][..], &READ].concat());
    assert_eq!(tap.of("game_set")[0], json!({ "on": true }));
    assert_eq!(a.cx.said.as_deref(), Some("Game mode on"));
    assert!(!a.pages.power.game_busy);
    {
        // Auto on a laptop runs Balanced
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("On, Balanced, while a game runs"));
    }
    // the preferences, as setPrefs sends them
    // the preferences, as setPrefs sends them
    for (msg, patch) in [
        (power::Msg::Lid, json!({ "lidDockedSuspend": true })),
        (power::Msg::LowPower, json!({ "lowPowerEnabled": false })),
        (power::Msg::LowPower, json!({ "lowPowerEnabled": true })),
        (power::Msg::Lid, json!({ "lidDockedSuspend": false })),
    ] {
        tap.take();
        run.send(&mut a, &core, pw(msg));
        run.settle(&mut a, &core, SOON);
        assert_eq!(tap.of("write_prefs"), [json!({ "patch": patch })]);
        assert!(tap.of("set_conf").is_empty());
    }
    // every game setting is its own `ewe-conf set`, never the prefs
    for (msg, key, value) in [
        (
            power::Msg::GameLevel("balanced".into()),
            "level",
            json!("balanced"),
        ),
        (power::Msg::GameAuto, "auto", json!(false)),
        (power::Msg::GameCloseApps, "close_apps", json!(false)),
        (power::Msg::GameAuto, "auto", json!(true)),
    ] {
        tap.take();
        run.send(&mut a, &core, pw(msg));
        run.settle(&mut a, &core, SOON);
        assert_eq!(
            tap.of("set_conf"),
            [json!({ "key": format!("desktop.game.{key}"), "value": value })]
        );
        assert!(tap.of("write_prefs").is_empty(), "{key}");
        assert_eq!(names(&tap), [&["set_conf"][..], &READ].concat(), "{key}");
    }
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text(
        "Quiet banners, no window effects and GameMode's CPU boost, without the louder fan curve"
    ));
}

/// What opening Power reads: the power state, game mode, `[desktop.game]`
/// (this ewe-game knows its keys) and the power limits.
const READ: [&str; 4] = ["power_info", "game_status", "conf_get", "power_limits"];

#[test]
fn where_and_how_games_open_go_to_ewe_conf_and_read_back() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Power);
    assert_eq!(tap.of("conf_get"), [json!({ "key": "desktop.game" })]);
    // each control is one `ewe-conf set desktop.game.<key>`, then the page
    // reads ewe-game's resolved values again; no prefs, no other write
    for (msg, key, value, words) in [
        (
            power::Msg::GameFps("60".into()),
            "fps_cap",
            json!(60),
            "60 does not divide this display's 100 Hz evenly: 50 looks smoother",
        ),
        (
            power::Msg::GameFps("50".into()),
            "fps_cap",
            json!(50),
            "50 divides this display's 100 Hz evenly: smooth and steady",
        ),
        (
            power::Msg::GameFps("auto".into()),
            "fps_cap",
            json!("auto"),
            "Auto holds 50, half of this display's 100 Hz: steadier than 55–75",
        ),
        (
            power::Msg::GameDisplay("eDP-1".into()),
            "display",
            json!("eDP-1"),
            "Auto: no cap, as variable refresh keeps any rate smooth",
        ),
        (
            power::Msg::GameFps("off".into()),
            "fps_cap",
            json!("off"),
            "Variable refresh is on here: no cap needed",
        ),
        (
            power::Msg::GameFullscreen(false),
            "fullscreen",
            json!(false),
            "Always this display while it is connected",
        ),
        (
            power::Msg::GameDisplay("auto".into()),
            "display",
            json!("auto"),
            "Now Samsung S60D: the largest external display when one is on, else the built-in one",
        ),
    ] {
        tap.take();
        run.send(&mut a, &core, pw(msg));
        run.settle(&mut a, &core, SOON);
        assert_eq!(names(&tap), [&["set_conf"][..], &READ].concat(), "{key}");
        assert_eq!(
            tap.of("set_conf"),
            [json!({ "key": format!("desktop.game.{key}"), "value": value })]
        );
        assert_eq!(a.pages.power.conf[key], value, "{key}: read back");
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text(words), "{words}");
    }
    // the level too: `ewe-conf set desktop.game.level`, like the rest
    tap.take();
    run.send(&mut a, &core, pw(power::Msg::GameLevel("ultra".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("set_conf"),
        [json!({ "key": "desktop.game.level", "value": "ultra" })]
    );
    assert!(tap.of("write_prefs").is_empty());
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text(
        "Also the Performance power profile and ewe's background apps closed. Louder on a laptop"
    ));
}

#[test]
fn the_level_comes_from_ewe_game_not_a_stale_pref() {
    // user-theme.json still holds the old default "ultra"; ewe.conf says
    // nothing, so ewe-game runs Auto (Balanced on this laptop)
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    tap.answer(
        "read_prefs",
        Ok(
            json!({ "accent": "#eeb407", "gameLevel": "ultra", "gameAuto": true,
            "gameCloseApps": true, "gameFpsCap": "off" }),
        ),
    );
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Power);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Balanced on this laptop: quiet, no performance fan curve"));
        assert!(!ui.has_text(
            "Also the Performance power profile and ewe's background apps closed. Louder on a laptop"
        ));
    }
    // an unrelated preference sends only itself (and the back end's absorb
    // leaves the game keys out: settings-core's shell tests)
    tap.take();
    run.send(&mut a, &core, pw(power::Msg::Lid));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("write_prefs"),
        [json!({ "patch": { "lidDockedSuspend": true } })]
    );
    assert!(tap.of("set_conf").is_empty());
}

#[test]
fn two_quick_game_writes_land_in_order_and_read_back_once() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Power);
    tap.take();
    run.send(&mut a, &core, pw(power::Msg::GameFps("60".into())));
    run.send(&mut a, &core, pw(power::Msg::GameFps("auto".into())));
    // both shown at once, the last one wins
    assert_eq!(a.pages.power.conf["fps_cap"], json!("auto"));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("set_conf"),
        [
            json!({ "key": "desktop.game.fps_cap", "value": 60 }),
            json!({ "key": "desktop.game.fps_cap", "value": "auto" })
        ]
    );
    // one read, after the last write
    assert_eq!(names(&tap), [&["set_conf", "set_conf"][..], &READ].concat());
    assert_eq!(a.pages.power.saving, 0);
    assert_eq!(a.pages.power.conf["fps_cap"], json!("auto"));
    // a refused write: the banner, then the truth read back
    tap.take();
    tap.answer(
        "set_conf",
        Err("ewe-conf set desktop.game.fps_cap failed: desktop.game.fps_cap must be off, auto or 30-360".into()),
    );
    run.send(&mut a, &core, pw(power::Msg::GameFps("20".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(names(&tap), [&["set_conf"][..], &READ].concat());
    assert!(a.cx.error.contains("must be off, auto or 30-360"));
    assert_eq!(a.pages.power.conf["fps_cap"], json!("auto"));
}

#[test]
fn a_cap_waiting_for_steam_stays_changeable() {
    // a cap of 50 chosen while Steam runs: ewe-game says Steam must restart
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("power-gaming-restart", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Power);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Restart Steam to start the frame cap"));
    }
    let power::Game::Status(g) = &a.pages.power.game else {
        panic!("no game status");
    };
    assert!(
        !power::cap_locked(g),
        "the cap is dimmed while it only waits for Steam"
    );
    // and it can be turned off
    tap.take();
    run.send(&mut a, &core, pw(power::Msg::GameFps("off".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("set_conf"),
        [json!({ "key": "desktop.game.fps_cap", "value": "off" })]
    );
}

#[test]
fn quiet_power_limits_go_through_ewe_power_not_ewe_conf() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Power);
    tap.take();
    run.send(&mut a, &core, pw(power::Msg::Limits(false)));
    assert!(a.pages.power.limits_busy);
    // a second press while ewe-power works is ignored
    run.send(&mut a, &core, pw(power::Msg::Limits(false)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(names(&tap), [&["set_power_limits"][..], &READ].concat());
    assert_eq!(tap.of("set_power_limits"), [json!({ "on": false })]);
    assert!(tap.of("set_conf").is_empty() && tap.of("write_prefs").is_empty());
    assert_eq!(a.cx.said.as_deref(), Some("Quiet power limits off"));
    assert!(!a.pages.power.limits_busy);
    {
        // off: ewe-power's own words, no watts
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Off: the firmware's own limits apply"));
    }
    tap.take();
    run.send(&mut a, &core, pw(power::Msg::Limits(true)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("set_power_limits"), [json!({ "on": true })]);
    assert_eq!(a.cx.said.as_deref(), Some("Quiet power limits on"));
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Balanced holds the processor at 17 W, like Windows"));
    }
    // a tool that failed: the banner, the switch free again, read again
    tap.take();
    tap.answer("set_power_limits", Err("ewe-power did not answer".into()));
    run.send(&mut a, &core, pw(power::Msg::Limits(false)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(names(&tap), [&["set_power_limits"][..], &READ].concat());
    assert_eq!(a.cx.error, "ewe-power did not answer");
    assert!(!a.pages.power.limits_busy);
}

#[test]
fn a_refused_set_is_said_plainly_and_read_back() {
    // polkit refuses the system side after ewe-power saved the choice
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("power-limits-refused", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Power);
    tap.take();
    run.send(&mut a, &core, pw(power::Msg::Limits(false)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        a.cx.error,
        "Saved, but the system refused to apply it. Only the person signed in at this computer can change power limits."
    );
    assert_ne!(a.cx.said.as_deref(), Some("Quiet power limits off"));
    // saved: read again, and the line says the system has not followed
    assert_eq!(names(&tap), [&["set_power_limits"][..], &READ].concat());
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("Saved as off, but the system side has not followed yet (ewe-power sync)"));
}

#[test]
fn chosen_limits_that_ewe_does_not_hold_say_why_not_watts() {
    // thermald owns the limits: the switch shows the choice (on), the line
    // says why ewe stays out, and no "17 W"
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("power-limits-thermald", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Power);
    let power::Limits::Status(v) = &a.pages.power.limits else {
        panic!("no ewe-power status");
    };
    assert_eq!(v["mode"], "auto");
    assert_eq!(v["on"], false);
    let mut ui = test::app(&a, &core);
    assert!(
        ui.has_text("thermald sets the power limits on this computer, so ewe stays out of the way")
    );
    assert!(!ui.has_text("Balanced holds the processor at 17 W, like Windows"));
    assert!(!ui.has_text("Balanced holds the processor at 37 W, like Windows"));
}

#[test]
fn an_older_ewe_keeps_the_gaming_rows_it_had() {
    // an ewe-game from before the display and cap keys, no ewe-power
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("power-gaming-old", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    tap.take();
    go(&mut a, &core, &mut run, PageId::Power);
    assert_eq!(names(&tap), ["power_info", "game_status", "power_limits"]);
    let mut ui = test::app(&a, &core);
    for w in [
        "Game mode level",
        "Turn on while a game runs",
        "Close background apps",
    ] {
        assert!(ui.has_text(w), "{w}");
    }
    assert!(ui.has_text(
        "Also the Performance power profile and ewe's background apps closed. Louder on a laptop"
    ));
    for w in [
        "Games open on",
        "Open games fullscreen",
        "Frame rate cap",
        "Quiet power limits",
    ] {
        assert!(!ui.has_text(w), "{w} on an older ewe");
    }
}

#[test]
fn a_desktop_on_this_ewe_runs_ultra_and_needs_no_cap_with_variable_refresh() {
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("power-gaming-desktop", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Power);
    let mut ui = test::app(&a, &core);
    for w in [
        "Ultra on this computer: the Performance power profile, nothing in the background",
        "Now LG 27GP850: the largest external display when one is on, else the built-in one",
        "Auto: no cap, as variable refresh keeps any rate smooth",
    ] {
        assert!(ui.has_text(w), "{w}");
    }
    // nothing to quiet on a desktop
    assert!(!ui.has_text("Quiet power limits"));
}

#[test]
fn what_is_missing_is_said_not_offered() {
    // no MangoHud, the chosen display unplugged, locked power limits
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("power-gaming-missing", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Power);
    let mut ui = test::app(&a, &core);
    for w in [
        "MangoHud is not installed (Komble → mangohud)",
        "Not connected now: games open on Samsung S60D until it is",
        "Quiet power limits",
        "This processor's firmware locks its power limits",
        "Not available",
    ] {
        assert!(ui.has_text(w), "{w}");
    }
    assert!(!ui.has_text("Balanced holds the processor at 17 W, like Windows"));
}

#[test]
fn power_on_a_desktop() {
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("power-desktop", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Power);
    let mut ui = test::app(&a, &core);
    for w in [
        "No battery",
        "This computer runs on mains power.",
        "Not available",
        "Install power-profiles-daemon from Komble to choose one",
        "Comes with ewe 0.42. Update ewe from Komble to get it.",
    ] {
        assert!(ui.has_text(w), "{w}");
    }
    assert!(!ui.has_text("Keyboard backlight"));
}

// ---------------------------------------------------------------------------
// Screensaver
// ---------------------------------------------------------------------------

#[test]
fn a_screensaver_change_saves_writes_hypridle_conf_and_restarts_hypridle() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Saver);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Lock at 5 min and suspend at 15 min on battery."));
        assert!(ui.has_text(
            "On battery every step comes sooner. Playing media, a fullscreen window or Insomnia holds it all off."
        ));
    }
    tap.take();
    run.send(
        &mut a,
        &core,
        sv(saver::Msg::Change(Val::from_pairs([(
            "enabled",
            Val::Bool(true),
        )]))),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        names(&tap),
        ["write_prefs", "write_config", "restart_hypridle"]
    );
    let next =
        json!({ "enabled": true, "min": 5, "style": "clock", "lock": false, "lockAfterMin": 5 });
    assert_eq!(
        tap.of("write_prefs")[0],
        json!({ "patch": { "saver": next } })
    );
    assert_eq!(
        tap.of("write_config")[0],
        json!({ "rel": "hypr/generated/hypridle.conf",
            "content": hypridle_conf_text(&Val::from_value(&next), false) })
    );
    assert_eq!(a.cx.said.as_deref(), Some("Applied"));
    {
        let mut ui = test::app(&a, &core);
        assert!(
            ui.has_text("Screensaver at 5 min, lock at 10 min and suspend at 15 min on battery.")
        );
    }
    // Start after: on release, rounded; held until the prefs come back
    tap.take();
    run.send(&mut a, &core, sv(saver::Msg::MinMoved(12.0)));
    run.send(&mut a, &core, sv(saver::Msg::MinReleased));
    assert!(a.pages.saver.min.committed.is_some());
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("write_prefs")[0]["patch"]["saver"]["min"], json!(12));
    assert!(a.pages.saver.min.committed.is_none());
    assert!(
        tap.of("write_config")[0]["content"]
            .as_str()
            .unwrap()
            .contains("timeout    = 720\n    on-timeout = qs ipc call saver show")
    );
    // a refused prefs write stops there
    tap.take();
    tap.answer(
        "write_prefs",
        Err("ewe-conf: user-theme is not writable".into()),
    );
    run.send(
        &mut a,
        &core,
        sv(saver::Msg::Change(Val::from_pairs([(
            "lock",
            Val::Bool(true),
        )]))),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(names(&tap), ["write_prefs"]);
    assert_eq!(a.cx.error, "ewe-conf: user-theme is not writable");
}

#[test]
fn preview_asks_the_shell_and_a_missing_hypridle_is_said() {
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("saver-nohypridle", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    go(&mut a, &core, &mut run, PageId::Saver);
    assert!(a.pages.saver.no_hypridle);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("The idle service isn't installed"));
        assert!(ui.has_text("Preview"));
    }
    tap.take();
    run.send(&mut a, &core, sv(saver::Msg::Preview));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("qs_ipc"),
        [json!({ "target": "saver", "func": "show", "arg": null })]
    );
}

#[test]
fn the_saver_scenes_set_the_prefs_they_show() {
    for (scene, words) in [
        (
            "saver-on",
            "Screensaver at 5 min, lock at 10 min and suspend at 15 min on battery.",
        ),
        (
            "saver-lock",
            "Lock at 10 min and suspend at 15 min on battery.",
        ),
    ] {
        let (tap, core, mut run) = (
            Tap::new(Demo::for_scene(scene, true)),
            core(),
            Runner::new(),
        );
        let mut a = started(&tap, &core, &mut run);
        go(&mut a, &core, &mut run, PageId::Saver);
        let t = a.pages.scene(PageId::Saver, &mut a.cx, scene);
        run.push(t);
        run.settle(&mut a, &core, Duration::from_millis(200));
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text(words), "{scene}");
    }
}

// ---------------------------------------------------------------------------
// Find a setting
// ---------------------------------------------------------------------------

#[test]
fn every_row_find_a_setting_names_is_on_its_page() {
    // Typing in other languages on, a touchpad, a laptop: every row shows
    let (tap, core, mut run) = (
        Tap::new(Demo::for_scene("input-ime", true)),
        core(),
        Runner::new(),
    );
    let mut a = started(&tap, &core, &mut run);
    for p in [PageId::Input, PageId::Power, PageId::Saver] {
        go(&mut a, &core, &mut run, p);
        let mut ui = test::app(&a, &core);
        for row in settings_core::search::rows_of(p.id()) {
            assert!(ui.has_text(row.label), "{}: {}", p.id(), row.label);
            if !row.section.is_empty() {
                assert!(ui.has_text(row.section), "{}: {}", p.id(), row.section);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Review fixes (phase 3)
// ---------------------------------------------------------------------------

#[test]
fn a_late_live_apply_never_writes_the_page_shown_again() {
    let (tap, core, mut run, mut a) = window(Demo::new(true), Some(Ok(layouts_batch())), None);
    let overrides = json!({ "logitech-mx-master-3": { "sensitivity": -0.4 } });
    tap.answer("read_config", Ok(json!(overrides.to_string())));
    go(&mut a, &core, &mut run, PageId::Input);
    let old = a.pages.input.seq;
    // a switch flipped; its `hyprctl eval` answers only after the page was
    // left and shown again (a fresh state: the defaults, no overrides yet)
    go(&mut a, &core, &mut run, PageId::Power);
    go(&mut a, &core, &mut run, PageId::Input);
    assert_ne!(a.pages.input.seq, old);
    assert!(a.pages.input.loaded);
    tap.take();
    let late = ewe_settings::cx::Ran {
        data: Some(false),
        ..Default::default()
    };
    run.send(
        &mut a,
        &core,
        inp(input::Msg::Evaluated(old, Box::new(late))),
    );
    run.settle(&mut a, &core, SOON);
    assert!(
        tap.of("set_conf").is_empty(),
        "a late answer wrote {:?}",
        tap.of("set_conf")
    );
}

#[test]
fn overrides_that_cannot_be_read_keep_the_page_from_writing() {
    let (tap, core, mut run, mut a) = window(Demo::new(true), Some(Ok(layouts_batch())), None);
    tap.answer("read_config", Err("permission denied".into()));
    go(&mut a, &core, &mut run, PageId::Input);
    assert!(
        !a.pages.input.loaded,
        "the page went live without its overrides"
    );
    assert_eq!(a.cx.error, "permission denied");
    tap.take();
    // nothing on screen to press, but a message that still arrives (a key,
    // a stale click) writes nothing either
    run.send(&mut a, &core, inp(input::Msg::Numlock));
    run.settle(&mut a, &core, SOON);
    assert!(writes(&tap).is_empty(), "wrote {:?}", writes(&tap));
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("Reading the input settings…"));
}

#[test]
fn the_per_window_switch_waits_for_the_daemon() {
    let (tap, core, mut run, mut a) = window(Demo::new(true), Some(Ok(layouts_batch())), None);
    go(&mut a, &core, &mut run, PageId::Input);
    tap.hang("per_window_kb");
    tap.take();
    run.send(&mut a, &core, inp(input::Msg::PerWindow(true)));
    run.send(&mut a, &core, inp(input::Msg::PerWindow(true)));
    run.settle(&mut a, &core, Duration::from_millis(300));
    assert_eq!(tap.of("per_window_kb").len(), 1);
}
