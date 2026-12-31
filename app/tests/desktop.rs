//! The Desktop pages (Layout, Window rules, Displays, Startup apps, Keyboard
//! shortcuts) run the way the window runs them (every task driven,
//! tests/common's Runner) against the demo's answers with every call written
//! down: what each control asks of the back end, in order, and the exact
//! files — the same `ewe-conf` keys, the same JSON, the same monitors.lua
//! (the shell's `luaArgs`), the same live statements as 0.27.1. Opening a
//! page writes nothing.

mod common;

use std::time::{Duration, Instant};

use common::{Runner, SOON, Tap, core, started};
use ewe::iced::Point;
use ewe::test;
use ewe_settings::Message;
use ewe_settings::cx::{Found, Hit};
use ewe_settings::demo::Demo;
use ewe_settings::pages::{PageId, PageMsg, displays, layout, shortcuts, startup, windowrules};
use serde_json::{Value, json};
use settings_core::hypr::displays::{lua_args, monitors_lua_text, snapshot};
use settings_core::js::Val;
use settings_core::overrides::{Layout, gaps_statements};

fn lay(m: layout::Msg) -> Message {
    Message::Page(PageMsg::Layout(m))
}
fn rules(m: windowrules::Msg) -> Message {
    Message::Page(PageMsg::WindowRules(m))
}
fn disp(m: displays::Msg) -> Message {
    Message::Page(PageMsg::Displays(m))
}
fn apps(m: startup::Msg) -> Message {
    Message::Page(PageMsg::Startup(m))
}

/// The commands that change something.
const WRITES: [&str; 12] = [
    "set_conf",
    "write_prefs",
    "write_config",
    "remove_config",
    "run_evals",
    "apply_colorscheme",
    "hyprctl_reload",
    "wallpaper_reapply",
    "restart_shell",
    "dpms_on",
    "poke_shell",
    "open_addons",
];

fn writes(tap: &Tap) -> Vec<String> {
    tap.names()
        .into_iter()
        .filter(|c| WRITES.contains(&c.as_str()))
        .collect()
}

/// The window on the demo, `page` shown and its reads in.
fn on(page: PageId, tap: &std::sync::Arc<Tap>) -> (ewe_settings::Settings, ewe::app::Core, Runner) {
    let (core, mut run) = (core(), Runner::new());
    let mut a = started(tap, &core, &mut run);
    run.send(&mut a, &core, Message::Go(page));
    run.settle(&mut a, &core, SOON);
    (a, core, run)
}

#[test]
fn opening_the_desktop_pages_reads_and_writes_nothing() {
    let (tap, core, mut run) = (Tap::new(Demo::new(true)), core(), Runner::new());
    let mut a = started(&tap, &core, &mut run);
    tap.take();
    for p in [
        PageId::Layout,
        PageId::WindowRules,
        PageId::Displays,
        PageId::Startup,
        PageId::Shortcuts,
    ] {
        run.send(&mut a, &core, Message::Go(p));
        run.settle(&mut a, &core, SOON);
    }
    assert!(writes(&tap).is_empty(), "opening wrote {:?}", writes(&tap));
    let reads: Vec<(String, Value)> = tap.calls();
    let has = |cmd: &str, args: Value| reads.iter().any(|(c, a)| c == cmd && *a == args);
    // Layout: the live gaps (loadLayout) and the plugins (loadAddons)
    assert!(
        reads
            .iter()
            .any(|(c, a)| c == "hyprctl_query" && a["args"][0] == "--batch")
    );
    assert!(has("addons_state", json!({ "refresh": false })));
    assert!(has(
        "read_config",
        json!({ "rel": "quickshell/window-rules.json" })
    ));
    assert!(has(
        "read_config",
        json!({ "rel": "quickshell/startup-apps.json" })
    ));
    assert!(has(
        "read_config",
        json!({ "rel": "quickshell/display-profiles.json" })
    ));
    assert!(has("read_config", json!({ "rel": "hypr/SHORTCUTS.md" })));
    assert!(has(
        "hyprctl_query",
        json!({ "args": ["monitors", "all", "-j"] })
    ));
    assert!(has("vrr_caps", json!({})));
    assert_eq!(
        tap.of("desktop_apps").len(),
        2,
        "Window rules and Startup apps"
    );
    // the order Displays asked in: the displays and the profiles, then VRR
    let names: Vec<String> = tap.names();
    let at = |c: &str| names.iter().position(|n| n == c).unwrap();
    assert!(at("vrr_caps") > at("hyprctl_query"));
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

#[test]
fn a_gap_is_written_on_release_live_first_then_kept() {
    let tap = Tap::new(Demo::new(true));
    let (mut a, core, mut run) = on(PageId::Layout, &tap);
    assert!(
        a.cx.stores.layout_loaded,
        "the live gaps were read on mount"
    );
    tap.take();
    run.send(
        &mut a,
        &core,
        lay(layout::Msg::GapMoved(layout::Gap::In, 9.4)),
    );
    assert!(tap.names().is_empty(), "nothing while dragging");
    run.send(
        &mut a,
        &core,
        lay(layout::Msg::GapReleased(layout::Gap::In)),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["run_evals", "set_conf"]);
    let want = Layout {
        gaps_in: 9.0,
        ..Layout::default()
    };
    assert_eq!(
        tap.of("run_evals")[0],
        json!({ "stmts": gaps_statements(&want) })
    );
    assert_eq!(
        tap.of("set_conf")[0],
        json!({ "key": "desktop.layout", "value": { "gaps_in": 9, "gaps_out": 14, "border_size": 1,
            "rounding": 12, "mode": "dwindle", "column_width": 0.5 } })
    );
    assert_eq!(a.cx.said.as_deref(), Some("Applied"));
    assert_eq!(a.cx.stores.layout.gaps_in, 9.0);
}

#[test]
fn tiling_style_and_the_scrolling_column_width() {
    let tap = Tap::new(Demo::new(true));
    let (mut a, core, mut run) = on(PageId::Layout, &tap);
    tap.take();
    // the style in use does nothing
    run.send(&mut a, &core, lay(layout::Msg::Mode("dwindle")));
    run.settle(&mut a, &core, SOON);
    assert!(tap.names().is_empty());
    run.send(&mut a, &core, lay(layout::Msg::Mode("scrolling")));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["run_evals", "set_conf"]);
    assert_eq!(
        tap.of("run_evals")[0]["stmts"],
        json!([
            "hl.config({ general = { layout = \"scrolling\" } })",
            "hl.config({ scrolling = { column_width = 0.5, follow_focus = true, fullscreen_on_one_column = true } })"
        ])
    );
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Column width"));
        assert!(ui.has_text("Windows sit on an endless strip that scrolls sideways. Super+Alt+[ and ] move along it."));
    }
    tap.take();
    run.send(&mut a, &core, lay(layout::Msg::ColumnMoved(64.6)));
    run.send(&mut a, &core, lay(layout::Msg::ColumnReleased));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("run_evals")[0]["stmts"],
        json!(["hl.config({ scrolling = { column_width = 0.65 } })"])
    );
    assert_eq!(tap.of("set_conf")[0]["value"]["column_width"], json!(0.65));
}

#[test]
fn tiling_off_reloads_and_the_bar_rows_write_prefs() {
    let tap = Tap::new(Demo::new(true));
    let (mut a, core, mut run) = on(PageId::Layout, &tap);
    tap.take();
    run.send(&mut a, &core, lay(layout::Msg::Tiling(false)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["write_prefs", "set_conf", "hyprctl_reload"]);
    assert_eq!(
        tap.of("write_prefs")[0],
        json!({ "patch": { "tilingEnabled": false } })
    );
    assert_eq!(a.cx.said.as_deref(), Some("New windows will float"));
    tap.take();
    run.send(
        &mut a,
        &core,
        lay(layout::Msg::Prefs(json!({ "barLayout": "merged" }))),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["write_prefs"]);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("One full-width bar at the bottom, like Windows: the dock's apps and workspaces on the left, status and clock on the right"));
        assert!(ui.has_text("The merged bar is 48\u{a0}px tall, 56\u{a0}px with large icons"));
    }
    // a status row switch: the whole barShow object
    tap.take();
    run.send(
        &mut a,
        &core,
        lay(layout::Msg::Prefs(json!({ "barShow": { "sound": false } }))),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("write_prefs")[0],
        json!({ "patch": { "barShow": { "sound": false } } })
    );
    // the bar off dims its rows
    run.send(
        &mut a,
        &core,
        lay(layout::Msg::Prefs(json!({ "barEnabled": false }))),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.stores.prefs["barEnabled"], json!(false));
}

#[test]
fn bar_icons_go_through_ewe_conf_and_the_look_is_read_again() {
    let tap = Tap::new(Demo::new(true));
    let (mut a, core, mut run) = on(PageId::Layout, &tap);
    tap.take();
    run.send(&mut a, &core, lay(layout::Msg::BarIcons("normal")));
    run.settle(&mut a, &core, SOON);
    assert!(tap.names().is_empty(), "the size in use");
    run.send(&mut a, &core, lay(layout::Msg::BarIcons("large")));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["set_conf", "theme_tokens"]);
    assert_eq!(
        tap.of("set_conf")[0],
        json!({ "key": "desktop.bar.icon_size", "value": "large" })
    );
    tap.answer("set_conf", Err("ewe-conf: refused".into()));
    run.send(&mut a, &core, lay(layout::Msg::BarIcons("small")));
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.error, "ewe-conf: refused");
}

#[test]
fn the_dock_row_follows_the_plugin_and_komble_missing_is_the_banner() {
    let _pin = test::dark();
    let tap = Tap::new(Demo::new(true));
    let (mut a, core, mut run) = on(PageId::Layout, &tap);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Pinned apps, the launcher and your workspaces at the bottom of the screen. It's a plugin you add in Komble."));
        assert!(!ui.has_text("Dock settings"));
    }
    // installed but off
    a.cx.addons.state["installed"]["ewe.dock"] = json!(false);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("The Dock plugin is installed but turned off. Turn it on in Komble."));
        assert!(ui.has_text("Dock settings"));
    }
    a.cx.addons.state["installed"]["ewe.dock"] = json!(true);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text(
            "Auto-hide, icon size and which displays show it are the Dock plugin's own settings"
        ));
    }
    tap.take();
    run.send(&mut a, &core, lay(layout::Msg::DockOptions));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("open_addons")[0], json!({ "options": "ewe.dock" }));
    assert!(a.cx.error.is_empty());
    tap.answer("open_addons", Ok(json!(false)));
    run.send(&mut a, &core, lay(layout::Msg::Komble));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.of("open_addons")[1], json!({ "options": null }));
    assert_eq!(
        a.cx.error,
        "Error: Komble isn't installed, so there is nowhere to browse plugins."
    );
    run.send(&mut a, &core, lay(layout::Msg::DockOptions));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        a.cx.error,
        "Error: Komble isn't installed, so there is nowhere to change plugin settings."
    );
}

// ---------------------------------------------------------------------------
// Window rules
// ---------------------------------------------------------------------------

const THREE_RULES: &str = r#"{"rules":[{"name":"Helium","class":"helium","workspace":2,"mode":""},{"name":"kitty","class":"kitty","workspace":0,"mode":"float"},{"name":"Files","class":"org.gnome.Nautilus","workspace":3,"mode":"tile"}]}"#;

fn rules_tap(file: &str) -> std::sync::Arc<Tap> {
    let tap = Tap::new(Demo::new(true));
    tap.answer("read_config", Ok(json!(file)));
    tap
}

#[test]
fn a_rules_workspace_and_mode_rewrite_the_file_then_reload() {
    let _pin = test::dark();
    let tap = rules_tap(THREE_RULES);
    let (mut a, core, mut run) = on(PageId::WindowRules, &tap);
    assert_eq!(a.pages.windowrules.rules.len(), 3);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Workspace 2"));
        assert!(ui.has_text("Floating"));
        assert!(ui.has_text("org.gnome.Nautilus"));
    }
    tap.take();
    run.send(
        &mut a,
        &core,
        rules(windowrules::Msg::Menu(Some((
            0,
            windowrules::Which::Workspace,
        )))),
    );
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Workspace 8"), "the list is open");
    }
    run.send(&mut a, &core, rules(windowrules::Msg::Workspace(0, 5)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["write_config", "hyprctl_reload"]);
    let want = Val::parse(THREE_RULES).unwrap();
    let mut list = match want.get("rules") {
        Some(Val::Arr(l)) => l.clone(),
        _ => unreachable!(),
    };
    list[0].set("workspace", Val::Num(5.0));
    assert_eq!(
        tap.of("write_config")[0],
        json!({ "rel": "quickshell/window-rules.json",
            "content": Val::from_pairs([("rules", Val::Arr(list.clone()))]).stringify(2) })
    );
    assert_eq!(
        a.cx.said.as_deref(),
        Some("Saved. Applies when the app next opens.")
    );
    assert!(a.pages.windowrules.menu.is_none());
    tap.take();
    run.send(&mut a, &core, rules(windowrules::Msg::Mode(1, "tile")));
    run.settle(&mut a, &core, SOON);
    list[1].set("mode", Val::from("tile"));
    assert_eq!(
        tap.of("write_config")[0]["content"],
        json!(Val::from_pairs([("rules", Val::Arr(list))]).stringify(2))
    );
}

#[test]
fn a_rules_class_is_edited_under_its_name() {
    let tap = rules_tap(THREE_RULES);
    let (mut a, core, mut run) = on(PageId::WindowRules, &tap);
    tap.take();
    run.send(&mut a, &core, rules(windowrules::Msg::Edit(0)));
    run.send(
        &mut a,
        &core,
        rules(windowrules::Msg::ClassInput(" Helium-Browser ".into())),
    );
    assert!(tap.names().is_empty(), "nothing while typing");
    run.send(&mut a, &core, rules(windowrules::Msg::ClassSubmit));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["write_config", "hyprctl_reload"]);
    assert_eq!(
        a.pages.windowrules.rules[0].get("class"),
        Some(&Val::from("Helium-Browser"))
    );
    // emptied: the class it had
    tap.take();
    run.send(&mut a, &core, rules(windowrules::Msg::Edit(1)));
    run.send(
        &mut a,
        &core,
        rules(windowrules::Msg::ClassInput("  ".into())),
    );
    run.send(&mut a, &core, rules(windowrules::Msg::ClassFocused(false)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        a.pages.windowrules.rules[1].get("class"),
        Some(&Val::from("kitty"))
    );
    // blank (or the class it had, spaces around it) writes nothing, reloads
    // nothing
    assert!(
        tap.names().is_empty(),
        "a blank edit saved {:?}",
        tap.names()
    );
    run.send(&mut a, &core, rules(windowrules::Msg::Edit(1)));
    run.send(
        &mut a,
        &core,
        rules(windowrules::Msg::ClassInput(" kitty ".into())),
    );
    run.send(&mut a, &core, rules(windowrules::Msg::ClassSubmit));
    run.settle(&mut a, &core, SOON);
    assert!(
        tap.names().is_empty(),
        "the same class saved {:?}",
        tap.names()
    );
    // unchanged: no change event, no write
    tap.take();
    run.send(&mut a, &core, rules(windowrules::Msg::Edit(2)));
    run.send(&mut a, &core, rules(windowrules::Msg::ClassSubmit));
    run.settle(&mut a, &core, SOON);
    assert!(tap.names().is_empty());
    // an edit in progress is kept before the click that ended it (remove)
    run.send(&mut a, &core, rules(windowrules::Msg::Edit(2)));
    run.send(
        &mut a,
        &core,
        rules(windowrules::Msg::ClassInput("nemo".into())),
    );
    run.send(&mut a, &core, rules(windowrules::Msg::Remove(0)));
    run.settle(&mut a, &core, SOON);
    let r = &a.pages.windowrules.rules;
    assert_eq!(r.len(), 2);
    assert_eq!(r[1].get("class"), Some(&Val::from("nemo")));
    assert_eq!(
        tap.of("write_config").len(),
        2,
        "the class, then the removal"
    );
}

#[test]
fn adding_a_rule_from_the_sheet_and_the_empty_state() {
    let _pin = test::dark();
    let tap = Tap::new(Demo::new(true));
    let (mut a, core, mut run) = on(PageId::WindowRules, &tap);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("No rules yet"));
        assert!(ui.has_text(
            "Add one to always open an app on a chosen workspace, or make it float or tile."
        ));
    }
    run.send(&mut a, &core, rules(windowrules::Msg::ShowAdd));
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Add a rule for…"));
        assert!(ui.has_text("Your files"));
    }
    run.send(&mut a, &core, rules(windowrules::Msg::Query("fil".into())));
    assert_eq!(windowrules::candidates(&a.pages.windowrules).len(), 1);
    tap.take();
    run.send(&mut a, &core, rules(windowrules::Msg::Pick(0)));
    run.settle(&mut a, &core, SOON);
    assert!(!a.pages.windowrules.show_add);
    assert_eq!(
        tap.of("write_config")[0]["content"],
        json!(
            "{\n  \"rules\": [\n    {\n      \"name\": \"Files\",\n      \"class\": \"org.gnome.Nautilus\",\n      \"workspace\": 0,\n      \"mode\": \"\"\n    }\n  ]\n}"
        )
    );
    // every app with a rule: the sheet says so
    run.send(&mut a, &core, rules(windowrules::Msg::Pick(0)));
    run.send(&mut a, &core, rules(windowrules::Msg::ShowAdd));
    run.send(&mut a, &core, rules(windowrules::Msg::Pick(0)));
    run.send(&mut a, &core, rules(windowrules::Msg::ShowAdd));
    run.send(&mut a, &core, rules(windowrules::Msg::Pick(0)));
    run.settle(&mut a, &core, SOON);
    run.send(&mut a, &core, rules(windowrules::Msg::ShowAdd));
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("Every app already has a rule."));
    drop(ui);
    // a failed write is the banner
    tap.answer(
        "write_config",
        Err("ewe-conf set desktop.window_rules failed".into()),
    );
    run.send(&mut a, &core, rules(windowrules::Msg::Remove(0)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(a.cx.error, "ewe-conf set desktop.window_rules failed");
}

// ---------------------------------------------------------------------------
// Startup apps
// ---------------------------------------------------------------------------

#[test]
fn startup_apps_add_toggle_and_remove_write_the_whole_list() {
    let _pin = test::dark();
    let tap = Tap::new(Demo::new(true));
    let (mut a, core, mut run) = on(PageId::Startup, &tap);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Nothing starts by itself"));
    }
    run.send(&mut a, &core, apps(startup::Msg::ShowAdd));
    tap.take();
    run.send(&mut a, &core, apps(startup::Msg::Pick(0)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["write_config"]);
    assert_eq!(
        tap.of("write_config")[0],
        json!({ "rel": "quickshell/startup-apps.json",
            "content": "{\n  \"apps\": [\n    {\n      \"name\": \"Helium\",\n      \"exec\": \"helium\",\n      \"icon\": \"helium\",\n      \"enabled\": true\n    }\n  ]\n}" })
    );
    assert_eq!(
        a.cx.said.as_deref(),
        Some("Saved. Applies the next time you sign in.")
    );
    // Helium is not offered again
    assert!(
        startup::candidates(&a.pages.startup)
            .iter()
            .all(|x| x["name"] != "Helium")
    );
    tap.take();
    run.send(&mut a, &core, apps(startup::Msg::Toggle(0)));
    run.settle(&mut a, &core, SOON);
    assert!(
        tap.of("write_config")[0]["content"]
            .as_str()
            .unwrap()
            .contains("\"enabled\": false")
    );
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Won't open at sign-in"));
    }
    run.send(&mut a, &core, apps(startup::Msg::Remove(0)));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.of("write_config").last().unwrap()["content"],
        json!("{\n  \"apps\": []\n}")
    );
    // a search that finds nothing says so
    run.send(&mut a, &core, apps(startup::Msg::ShowAdd));
    run.send(&mut a, &core, apps(startup::Msg::Query("zzqx ".into())));
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("Nothing matches “zzqx”."));
}

#[test]
fn a_startup_command_from_another_computer_says_what_it_runs() {
    let _pin = test::dark();
    let tap = Tap::new(Demo::new(true));
    // a line break, padding and a right-to-left mark hide nothing of it
    tap.answer(
        "read_config",
        Ok(json!(
            json!({ "apps": [
                { "name": "Helium", "exec": "helium\n   \t --x \u{202e}; evil", "icon": "helium",
                  "enabled": false, "held": true },
                { "name": "kitty", "exec": "kitty", "icon": "kitty", "enabled": false }
            ] })
            .to_string()
        )),
    );
    let (mut a, core, mut run) = on(PageId::Startup, &tap);
    let says = "Added on another computer. Runs: helium --x ; evil";
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text(says));
        // the other one is off because somebody switched it off
        assert!(ui.has_text("Won't open at sign-in"));
    }
    tap.take();
    // the switch is the yes; the record goes back as it came, with its mark
    run.send(&mut a, &core, apps(startup::Msg::Toggle(0)));
    run.settle(&mut a, &core, SOON);
    let sent: serde_json::Value =
        serde_json::from_str(tap.of("write_config")[0]["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        sent["apps"][0],
        json!({ "name": "Helium", "exec": "helium\n   \t --x \u{202e}; evil", "icon": "helium",
            "enabled": true, "held": true })
    );
    let mut ui = test::app(&a, &core);
    assert!(!ui.has_text(says));
}

#[test]
fn startup_reads_its_file_and_a_missing_app_list_is_the_banner() {
    let tap = Tap::new(Demo::new(true));
    tap.answer(
        "read_config",
        Ok(json!(
            r#"{"apps":[{"name":"kitty","exec":"kitty","icon":"kitty","enabled":false}]}"#
        )),
    );
    tap.answer("desktop_apps", Err("no applications folder".into()));
    let (a, _core, _run) = on(PageId::Startup, &tap);
    assert_eq!(a.pages.startup.apps.len(), 1);
    assert_eq!(a.cx.error, "no applications folder");
}

// ---------------------------------------------------------------------------
// Keyboard shortcuts
// ---------------------------------------------------------------------------

#[test]
fn shortcuts_group_by_heading_and_hide_plugins_that_are_off() {
    let _pin = test::dark();
    let tap = Tap::new(Demo::new(true));
    tap.answer("read_config", Ok(json!(shortcuts::MOCK_MD)));
    let (a, core, _run) = on(PageId::Shortcuts, &tap);
    {
        let mut ui = test::app(&a, &core);
        for w in [
            "Windows",
            "Workspaces",
            "Close the window",
            "Move the window there",
            "Super",
            "1 … 9",
        ] {
            assert!(ui.has_text(w), "{w}");
        }
    }
    let tap = Tap::new(Demo::new(true));
    tap.answer("read_config", Ok(json!(shortcuts::REAL_MD)));
    let (mut a, core, _run) = on(PageId::Shortcuts, &tap);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Launching apps"));
        assert!(!ui.has_text("Screenshot of the focused window (ewe.screenshot)"));
    }
    // an older ewe: every plugin counts as on
    a.cx.addons.state = json!({ "legacy": true });
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("Screenshot of the focused window (ewe.screenshot)"));
    drop(ui);
    // the plain demo answers dev-mock's two groups (the page opens filled)
    let tap = Tap::new(Demo::new(true));
    let (a, core, _run) = on(PageId::Shortcuts, &tap);
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Close the window"));
    }
    // no file: the empty state
    let tap = Tap::new(Demo::new(true));
    tap.answer("read_config", Ok(json!("")));
    let (a, core, _run) = on(PageId::Shortcuts, &tap);
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("No shortcuts to show"));
}

// ---------------------------------------------------------------------------
// Displays
// ---------------------------------------------------------------------------

/// `hyprctl monitors all -j` as the demo answers it.
fn demo_monitors() -> Value {
    let v = settings_core::api::Fake::invoke(
        &Demo::new(true),
        "hyprctl_query",
        &json!({ "args": ["monitors", "all", "-j"] }),
    )
    .unwrap();
    serde_json::from_str(v.as_str().unwrap()).unwrap()
}

/// The demo's displays as the page holds them.
fn specs_of(a: &ewe_settings::Settings) -> Vec<Val> {
    a.pages.displays.specs()
}

#[test]
fn a_risky_change_asks_and_keeping_it_saves_whats_live() {
    let _pin = test::dark();
    let tap = Tap::new(Demo::new(true));
    let (mut a, core, mut run) = on(PageId::Displays, &tap);
    {
        let mut ui = test::app(&a, &core);
        for w in [
            "Built-in display",
            "eDP-1 · BOE NE160QDM",
            "Dell U2724D",
            "DP-1",
            "Arrangement",
            "Separate or shared",
            "Only the sizes this resolution divides into evenly",
            "1440, 0",
        ] {
            assert!(ui.has_text(w), "{w}");
        }
        // VRR: the built-in display cannot
        assert!(ui.has_text("This display can't change its refresh rate on the fly"));
    }
    let before = specs_of(&a);
    tap.take();
    run.send(
        &mut a,
        &core,
        disp(displays::Msg::Risky(
            "eDP-1".into(),
            Val::from_pairs([("scale", Val::Num(1.5))]),
        )),
    );
    run.run(&mut a, &core, SOON, |a| a.pages.displays.revert.is_some());
    let mut want = before.clone();
    want[0].set("scale", Val::Num(1.5));
    assert_eq!(
        tap.of("run_evals")[0],
        json!({ "stmts": want.iter().map(|s| format!("hl.monitor({})", lua_args(s))).collect::<Vec<_>>() })
    );
    assert!(
        tap.of("run_evals")[0]["stmts"][0]
            .as_str()
            .unwrap()
            .contains("disabled = false, mode = \"2880x1800@120.00\", position = \"0x0\", scale = 1.5, transform = 0, vrr = 0, bitdepth = 8, mirror = \"\"")
    );
    {
        let mut ui = test::app(&a, &core);
        assert!(ui.has_text("Keep these display settings?"));
        assert!(ui.has_text("The previous settings come back in 10\u{a0}s."));
        assert!(ui.has_text("Revert"));
        assert!(ui.has_text("Keep settings"));
    }
    tap.take();
    run.send(&mut a, &core, disp(displays::Msg::Keep));
    run.settle(&mut a, &core, SOON);
    assert!(a.pages.displays.revert.is_none());
    // (the re-read 600 ms after the apply may come after them)
    assert_eq!(
        &tap.names()[..4],
        [
            "hyprctl_query",
            "write_config",
            "write_config",
            "poke_shell"
        ]
    );
    // what is live (the demo kept 2×), not what was asked for
    let live = snapshot(&a.pages.displays.monitors, &Val::obj());
    let key = "BOE NE160QDM || Dell U2724D";
    let profiles = Val::from_pairs([(key, Val::Arr(live))]);
    let doc = Val::from_pairs([
        ("version", Val::Num(1.0)),
        ("lastKey", Val::from(key)),
        ("profiles", profiles.clone()),
    ]);
    assert_eq!(
        tap.of("write_config")[0],
        json!({ "rel": "quickshell/display-profiles.json", "content": doc.stringify(2) })
    );
    assert_eq!(
        tap.of("write_config")[1],
        json!({ "rel": "hypr/generated/monitors.lua", "content": monitors_lua_text(&profiles, key) })
    );
    assert!(
        tap.of("write_config")[1]["content"]
            .as_str()
            .unwrap()
            .contains("disabled = false"),
        "the shell's luaArgs"
    );
    assert_eq!(a.cx.said.as_deref(), Some("Saved"));
    assert_eq!(a.pages.displays.last_key, key);
}

#[test]
fn revert_esc_or_the_timer_put_the_previous_settings_back() {
    let tap = Tap::new(Demo::new(true));
    let (mut a, core, mut run) = on(PageId::Displays, &tap);
    let before = specs_of(&a);
    for end in ["revert", "timer"] {
        tap.take();
        run.send(
            &mut a,
            &core,
            disp(displays::Msg::Risky(
                "DP-1".into(),
                Val::from_pairs([("transform", Val::Num(1.0))]),
            )),
        );
        run.run(&mut a, &core, SOON, |a| a.pages.displays.revert.is_some());
        match end {
            "revert" => run.send(&mut a, &core, disp(displays::Msg::Revert)),
            _ => {
                // a tick before the end counts down; the tick at 10 s reverts
                run.send(
                    &mut a,
                    &core,
                    disp(displays::Msg::Tick(
                        Instant::now() + Duration::from_millis(3200),
                    )),
                );
                assert_eq!(a.pages.displays.revert.as_ref().unwrap().left, 7);
                run.send(
                    &mut a,
                    &core,
                    disp(displays::Msg::Tick(
                        Instant::now() + Duration::from_secs(11),
                    )),
                );
            }
        }
        assert!(a.pages.displays.revert.is_none());
        run.settle(&mut a, &core, SOON);
        let evals = tap.of("run_evals");
        assert_eq!(
            evals.len(),
            2,
            "{end}: the change, then the previous settings"
        );
        assert_eq!(
            evals[1],
            json!({ "stmts": before.iter().map(|s| format!("hl.monitor({})", lua_args(s))).collect::<Vec<_>>() })
        );
        // re-read 600 ms later; nothing kept
        assert_eq!(
            tap.names().last().map(String::as_str),
            Some("hyprctl_query")
        );
        assert!(tap.of("write_config").is_empty());
    }
}

#[test]
fn never_every_display_off_and_a_refused_apply_goes_back() {
    let tap = Tap::new(Demo::new(true));
    let one = json!([{ "name": "eDP-1", "description": "BOE NE160QDM", "width": 2880, "height": 1800, "refreshRate": 120,
        "x": 0, "y": 0, "scale": 2, "transform": 0, "vrr": false, "currentFormat": "XRGB8888", "disabled": false,
        "mirrorOf": "none", "availableModes": ["2880x1800@120.00Hz"] }]);
    tap.answer("hyprctl_query", Ok(json!(one.to_string())));
    let (mut a, core, mut run) = on(PageId::Displays, &tap);
    {
        let mut ui = test::app(&a, &core);
        assert!(!ui.has_text("Arrangement"), "one display: no arrangement");
        assert!(!ui.has_text("Mirror"));
        assert!(!ui.has_text("Turn off this display"));
    }
    tap.take();
    run.send(
        &mut a,
        &core,
        disp(displays::Msg::Risky(
            "eDP-1".into(),
            Val::from_pairs([("disabled", Val::Bool(true))]),
        )),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        a.cx.error,
        "Not applied: that would turn off every display."
    );
    // the previous settings applied again; no question
    assert_eq!(tap.names(), ["run_evals"]);
    assert!(a.pages.displays.revert.is_none());
    // Hyprland refusing a statement: the banner, the previous settings
    a.cx.error.clear();
    tap.take();
    tap.answer("run_evals", Err("hl.monitor: invalid mode".into()));
    run.send(
        &mut a,
        &core,
        disp(displays::Msg::Risky(
            "eDP-1".into(),
            Val::from_pairs([("mode", Val::from("1x1@1.00"))]),
        )),
    );
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["run_evals", "run_evals"]);
    assert_eq!(a.cx.error, "hl.monitor: invalid mode");
}

#[test]
fn vrr_is_checked_after_700_ms_and_withdrawn_when_refused() {
    let tap = Tap::new(Demo::new(true));
    let (mut a, core, mut run) = on(PageId::Displays, &tap);
    let before = specs_of(&a);
    tap.take();
    run.send(
        &mut a,
        &core,
        disp(displays::Msg::Direct(
            "DP-1".into(),
            Val::from_pairs([("vrr", Val::Bool(true))]),
        )),
    );
    run.settle(&mut a, &core, SOON);
    // the demo's displays never change: refused
    assert_eq!(
        a.cx.error,
        "DP-1: the display did not accept this change (unsupported by the hardware)"
    );
    let names = tap.names();
    assert_eq!(&names[..3], ["run_evals", "hyprctl_query", "run_evals"]);
    assert_eq!(
        tap.of("run_evals")[1],
        json!({ "stmts": before.iter().map(|s| format!("hl.monitor({})", lua_args(s))).collect::<Vec<_>>() })
    );
    assert!(tap.of("write_config").is_empty());
    // a display that takes it: kept, "Applied"
    let mut live = demo_monitors();
    live[1]["vrr"] = json!(true);
    tap.answer("hyprctl_query", Ok(json!(live.to_string())));
    a.cx.error.clear();
    tap.take();
    run.send(
        &mut a,
        &core,
        disp(displays::Msg::Direct(
            "DP-1".into(),
            Val::from_pairs([("vrr", Val::Bool(true))]),
        )),
    );
    run.settle(&mut a, &core, SOON);
    assert!(a.cx.error.is_empty(), "{}", a.cx.error);
    assert_eq!(
        tap.names(),
        [
            "run_evals",
            "hyprctl_query",
            "write_config",
            "write_config",
            "poke_shell"
        ]
    );
    assert_eq!(a.cx.said.as_deref(), Some("Applied"));
}

#[test]
fn primary_arrange_reset_and_workspaces() {
    let tap = Tap::new(Demo::new(true));
    let (mut a, core, mut run) = on(PageId::Displays, &tap);
    tap.take();
    run.send(&mut a, &core, disp(displays::Msg::Primary("DP-1".into())));
    run.settle(&mut a, &core, SOON);
    assert_eq!(tap.names(), ["write_config", "write_config", "poke_shell"]);
    assert_eq!(a.cx.said.as_deref(), Some("Primary display saved"));
    let specs = specs_of(&a);
    assert!(
        specs[1].get("primary") == Some(&Val::Bool(true)),
        "carried over from the profile"
    );
    // arrange: the primary at 0,0
    tap.take();
    run.send(&mut a, &core, disp(displays::Msg::Arrange));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        &tap.names()[..4],
        ["run_evals", "write_config", "write_config", "poke_shell"]
    );
    let stmts = tap.of("run_evals")[0]["stmts"].clone();
    assert!(
        stmts[1].as_str().unwrap().contains("position = \"0x0\""),
        "{stmts}"
    );
    assert!(
        stmts[0].as_str().unwrap().contains("position = \"2560x0\""),
        "{stmts}"
    );
    assert_eq!(a.cx.said.as_deref(), Some("Layout saved"));
    assert_eq!(
        tap.names().last().map(String::as_str),
        Some("hyprctl_query"),
        "re-read"
    );
    // reset: dpms on, the saved profile, the wallpaper
    tap.take();
    run.send(&mut a, &core, disp(displays::Msg::Reset));
    run.settle(&mut a, &core, SOON);
    assert_eq!(
        tap.names(),
        [
            "dpms_on",
            "hyprctl_query",
            "run_evals",
            "wallpaper_reapply",
            "hyprctl_query"
        ]
    );
    assert_eq!(a.cx.said.as_deref(), Some("Displays reset"));
    // workspaces: ewe-conf, then the prefs read again
    tap.take();
    run.send(&mut a, &core, disp(displays::Msg::Workspaces("separate")));
    run.settle(&mut a, &core, SOON);
    assert!(tap.names().is_empty(), "the mode in use");
    run.send(&mut a, &core, disp(displays::Msg::Workspaces("shared")));
    assert!(a.pages.displays.ws_busy);
    run.settle(&mut a, &core, SOON);
    assert!(!a.pages.displays.ws_busy);
    assert_eq!(tap.names(), ["set_conf", "read_prefs"]);
    assert_eq!(
        tap.of("set_conf")[0],
        json!({ "key": "desktop.workspaces.mode", "value": "shared" })
    );
    assert_eq!(a.cx.said.as_deref(), Some("Saved"));
}

#[test]
fn a_nested_session_never_keeps_anything() {
    let tap = Tap::new(Demo::new(true));
    let nest = json!([
        { "name": "WAYLAND-1", "description": "", "width": 1280, "height": 720, "refreshRate": 60, "x": 0, "y": 0, "scale": 1 },
        { "name": "WAYLAND-2", "description": "", "width": 1280, "height": 720, "refreshRate": 60, "x": 1280, "y": 0, "scale": 1 }
    ]);
    tap.answer("hyprctl_query", Ok(json!(nest.to_string())));
    let (mut a, core, mut run) = on(PageId::Displays, &tap);
    tap.take();
    run.send(
        &mut a,
        &core,
        disp(displays::Msg::Primary("WAYLAND-2".into())),
    );
    run.send(&mut a, &core, disp(displays::Msg::Keep));
    run.settle(&mut a, &core, SOON);
    assert!(tap.of("write_config").is_empty());
    assert!(tap.of("poke_shell").is_empty());
}

#[test]
fn dragging_a_display_snaps_it_and_asks() {
    let _pin = test::dark();
    let tap = Tap::new(Demo::new(true));
    let (mut a, core, mut run) = on(PageId::Displays, &tap);
    // the view lays the canvas out (its frame)
    drop(test::app(&a, &core));
    let f = a.pages.displays.frame.get().expect("the canvas was drawn");
    tap.take();
    let p0 = Point::new(400.0, 100.0);
    run.send(
        &mut a,
        &core,
        disp(displays::Msg::DragStart("DP-1".into(), p0)),
    );
    assert!(a.pages.displays.drag.is_some());
    // a small move is not a drag
    run.send(
        &mut a,
        &core,
        disp(displays::Msg::DragMove(Point::new(400.5, 100.0))),
    );
    assert!(!a.pages.displays.drag.as_ref().unwrap().moved);
    // to the left of the built-in display
    let dx = -(4100.0 * f.k) as f32;
    run.send(
        &mut a,
        &core,
        disp(displays::Msg::DragMove(Point::new(400.0 + dx, 105.0))),
    );
    run.send(&mut a, &core, disp(displays::Msg::DragEnd));
    run.run(&mut a, &core, SOON, |a| a.pages.displays.revert.is_some());
    let stmts = tap.of("run_evals")[0]["stmts"].clone();
    assert!(
        stmts[1].as_str().unwrap().contains("position = \"0x0\""),
        "{stmts}"
    );
    assert!(
        stmts[0].as_str().unwrap().contains("position = \"2560x0\""),
        "{stmts}"
    );
    // while asking, no drag starts
    run.send(
        &mut a,
        &core,
        disp(displays::Msg::DragStart("DP-1".into(), p0)),
    );
    assert!(a.pages.displays.drag.is_none());
}

#[test]
fn the_displays_states_words() {
    let _pin = test::dark();
    let tap = Tap::new(Demo::new(true));
    tap.answer("hyprctl_query", Ok(json!("[]")));
    let (a, core, _run) = on(PageId::Displays, &tap);
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("No displays reported"));
    drop(ui);
    let tap = Tap::new(Demo::new(true));
    let mut mons = demo_monitors();
    mons[1]["disabled"] = json!(true);
    tap.answer("hyprctl_query", Ok(json!(mons.to_string())));
    let (a, core, _run) = on(PageId::Displays, &tap);
    let mut ui = test::app(&a, &core);
    assert!(ui.has_text("Turned off"));
    assert!(ui.has_text("Turn it on to use it again"));
    assert!(!ui.has_text("Arrangement"));
}

// ---------------------------------------------------------------------------
// Find a setting finds every row of the Desktop pages
// ---------------------------------------------------------------------------

#[test]
fn every_desktop_search_row_is_on_its_page() {
    let _pin = test::dark();
    for (page, id) in [
        (PageId::Layout, "layout"),
        (PageId::WindowRules, "windowrules"),
        (PageId::Displays, "displays"),
        (PageId::Startup, "startup"),
    ] {
        let tap = Tap::new(Demo::new(true));
        let (mut a, core, _run) = on(page, &tap);
        if page == PageId::Layout {
            // the Column width row shows with the Scrolling style
            a.cx.stores.layout.mode = "scrolling".into();
        }
        for row in settings_core::search::rows_of(id) {
            a.cx.found = Some(Found {
                page,
                label: row.label,
                section: row.section,
                is_page: false,
                seq: 1,
                hit: Some(Hit::Row),
                marked: None,
            });
            let mut ui = test::app(&a, &core);
            assert!(
                ui.raw().find(ewe_settings::parts::found_id()).is_ok(),
                "{id}: no row {:?} in {:?}",
                row.label,
                row.section
            );
        }
    }
}

#[test]
fn the_revert_countdown_keeps_the_window_on_displays() {
    let tap = Tap::new(Demo::new(true));
    let (mut a, core, mut run) = on(PageId::Displays, &tap);
    run.send(
        &mut a,
        &core,
        disp(displays::Msg::Risky(
            "DP-1".into(),
            Val::from_pairs([("transform", Val::Num(1.0))]),
        )),
    );
    run.run(&mut a, &core, SOON, |a| a.pages.displays.revert.is_some());
    // the rail, Ctrl+2, a Find result, `ewe-settings --page network`
    run.send(&mut a, &core, Message::Go(PageId::Network));
    run.send(&mut a, &core, Message::Shortcut(PageId::Wallpaper));
    run.send(
        &mut a,
        &core,
        Message::Find(ewe_settings::find::FindMsg::Query("wifi".into())),
    );
    run.send(
        &mut a,
        &core,
        Message::Find(ewe_settings::find::FindMsg::Submit),
    );
    let l = ewe_settings::launch::Launch {
        page: Some(PageId::Network),
        ..Default::default()
    };
    run.send(&mut a, &core, Message::Activated(Box::new(l)));
    assert_eq!(a.cx.page, PageId::Displays);
    assert!(a.pages.displays.revert.is_some(), "the dialog stays up");
    // the countdown still reverts at 0, then the window may leave
    tap.take();
    run.send(
        &mut a,
        &core,
        disp(displays::Msg::Tick(
            Instant::now() + Duration::from_secs(11),
        )),
    );
    assert!(a.pages.displays.revert.is_none());
    run.settle(&mut a, &core, SOON);
    assert!(!tap.of("run_evals").is_empty(), "reverted");
    run.send(&mut a, &core, Message::Go(PageId::Network));
    assert_eq!(a.cx.page, PageId::Network);
}
