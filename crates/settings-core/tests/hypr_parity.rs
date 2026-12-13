//! The hypr parity harness: the old page's JavaScript (ewe Settings 0.27.1,
//! `src/lib/{hypr,overrides,animations,search,pages}.js`) and the Rust port
//! answer the same cases, and the answers must be the same bytes.
//!
//! - With node and `src/lib` present (until the switch), `tests/parity/run.mjs`
//!   runs the JavaScript live; its answers must also equal
//!   `tests/parity/expected.json` (`PARITY_UPDATE=1 cargo test -p settings-core
//!   --test hypr_parity` rewrites it after adding cases).
//! - Without them (CI without node, after the switch) the Rust is held to
//!   `expected.json`, the JavaScript's recorded answers.
//!
//! How to add a case: `tests/parity/README.md`.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use settings_core::api::{Api, Recorder};
use settings_core::flow::{Effects, Stores};
use settings_core::hypr::{self, animations as ha, wallpapers};
use settings_core::js::{self, Val};
use settings_core::{animations, overrides, pages, search};

// ---------------------------------------------------------------------------
// The cases
// ---------------------------------------------------------------------------

/// A state file a person may have: custom, odd, or broken in the ways a
/// hand-edited animations.json gets broken.
fn odd_states() -> Vec<(&'static str, Value)> {
    vec![
        (
            "custom",
            json!({ "enabled": true, "global": { "ms": 420, "curve": "linear" }, "anims": {
            "windows": { "on": true, "ms": 340, "curve": "spring", "style": "popin", "pct": 71.5 },
            "windowsOut": { "on": false, "ms": 180, "curve": "quick", "style": "slide" },
            "fade": { "on": true, "ms": 125, "curve": "easeInOutCubic" },
            "workspaces": { "on": true, "ms": 280, "curve": "snap", "style": "slidevert" },
            "layers": { "on": true, "ms": 200, "curve": "quick", "style": "popin" },
            "border": { "on": true, "ms": 12.5, "curve": "easeOutQuint" } } }),
        ),
        (
            "off",
            json!({ "enabled": false, "global": { "ms": 300, "curve": "snap" } }),
        ),
        (
            "retired",
            json!({ "enabled": true, "anims": { "windows": { "curve": "overshoot" } } }),
        ),
        (
            "retired-off",
            json!({ "enabled": false, "global": { "curve": "overshoot" } }),
        ),
        (
            "partial",
            json!({ "anims": { "fade": { "ms": 400, "extra": "kept" }, "nope": { "on": true } } }),
        ),
        (
            "strings",
            json!({ "enabled": "yes", "global": { "ms": "280", "curve": 5 }, "anims": {
            "windows": { "on": 1, "ms": "300", "curve": "snap", "style": "popin", "pct": "90" },
            "fade": "quick", "border": { "on": true, "ms": null, "curve": null } } }),
        ),
        (
            "missing",
            json!({ "global": {}, "anims": { "windows": { "on": true, "curve": "spring", "style": 7 } } }),
        ),
        ("array", json!([1, 2])),
        ("string-global", json!({ "global": "ab" })),
        (
            "smooth-copy",
            json!({ "enabled": true, "global": { "ms": 900, "curve": "easeOutQuint" }, "anims": {
            "windows": { "on": true, "ms": 500, "curve": "spring", "style": "popin", "pct": 88 },
            "windowsOut": { "on": true, "ms": 300, "curve": "linear", "style": "popin", "pct": 88 },
            "fade": { "on": true, "ms": 350, "curve": "quick" },
            "workspaces": { "on": true, "ms": 500, "curve": "easeOutQuint", "style": "slide" },
            "layers": { "on": true, "ms": 400, "curve": "easeOutQuint", "style": "fade" },
            "border": { "on": true, "ms": 540, "curve": "easeOutQuint" } } }),
        ),
    ]
}

const MULTS: [f64; 7] = [1.0, 0.6, 2.0, 0.8, 3.0, 0.0, -1.0];

/// The hyprctl `--batch getoption` answers the layout store is seeded from.
fn batch_answers() -> Vec<(&'static str, &'static str)> {
    vec![
        ("plain", "int: 5\nset: true\n\ncustom type: 10 10 10 10\nset: true\n\nint: 2\nset: true\n\nint: 8\nset: true\n\nstr: scrolling\nset: true\n\nfloat: 0.600000\nset: true\n"),
        ("crlf-gaps", "int: 4\r\n \t\n\nint: -3\n\n\nint: 1\n \nint: 0\n\nstr:   master\n\nfloat: .\n"),
        ("short", "int: 7\n"),
        ("empty", ""),
        ("words", "no such option\n\nstr: \n\nfloat: x\n"),
    ]
}

fn cases() -> Vec<Value> {
    let mut c: Vec<Value> = Vec::new();
    let mut add = |v: Value| c.push(v);

    // ── helpers and tables ──────────────────────────────────────────────
    for (i, s) in [r#"a\b"c"#, "plain", "", r#"\\"#, "ქართული \"q\""]
        .iter()
        .enumerate()
    {
        add(json!({ "name": format!("luaEsc-{i}"), "fn": "hypr.luaEsc", "args": [s] }));
    }
    for (i, s) in ["#3584e4", "#ff3584e4", "3584e4", "##ab", "", "#12345678x"]
        .iter()
        .enumerate()
    {
        add(json!({ "name": format!("hex6-{i}"), "fn": "hypr.hex6", "args": [s] }));
    }
    for k in [
        "ANIM_CURVES",
        "ANIM_LEAVES",
        "ANIM_PRESETS",
        "ANIM_STYLE_LABELS",
        "ANIM_BASE",
    ] {
        add(json!({ "name": format!("const-{k}"), "const": format!("hypr.{k}") }));
    }
    add(json!({ "name": "const-PAGES", "const": "pages.PAGES" }));

    // ── animations ──────────────────────────────────────────────────────
    for m in MULTS.iter().chain(&[0.3, 7.0, 1.6, 2.5]) {
        add(json!({ "name": format!("animLuaLines-{m}"), "fn": "hypr.animLuaLines", "args": [m] }));
    }
    add(json!({ "name": "defaultAnimState", "fn": "hypr.defaultAnimState", "args": [] }));
    for p in ["snappy", "smooth", "minimal"] {
        add(
            json!({ "name": format!("fromPreset-{p}"), "fn": "hypr.animStateFromPreset", "args": [{ "$preset": p }] }),
        );
        add(
            json!({ "name": format!("match-preset-{p}"), "fn": "hypr.animPresetMatch", "args": [{ "$preset-state": p }] }),
        );
    }
    add(json!({ "name": "merge-null", "fn": "hypr.mergeAnimState", "args": [null] }));
    add(json!({ "name": "merge-number", "fn": "hypr.mergeAnimState", "args": [5] }));
    for (n, st) in odd_states() {
        add(json!({ "name": format!("merge-{n}"), "fn": "hypr.mergeAnimState", "args": [st] }));
        add(
            json!({ "name": format!("match-{n}"), "fn": "hypr.animPresetMatch", "args": [{ "$merged": st }] }),
        );
        for m in MULTS {
            add(
                json!({ "name": format!("lines-{n}-{m}"), "fn": "hypr.animationsLuaLines", "args": [{ "$merged": st }, m] }),
            );
        }
        add(
            json!({ "name": format!("text-{n}"), "fn": "hypr.animationsLuaText", "args": [{ "$merged": st }, 1] }),
        );
    }
    for (i, a) in [
        json!({ "on": true, "ms": 280, "curve": "snap", "style": "popin", "pct": 92 }),
        json!({ "on": true, "ms": 45, "curve": "spring" }),
        json!({ "on": false, "ms": 280, "curve": "snap" }),
        json!({ "on": true, "ms": 125, "curve": "linear", "style": "popin", "pct": 88.5 }),
        json!({ "on": true, "ms": 999, "curve": "custom", "style": "slide" }),
        json!({ "on": "x", "curve": "quick" }),
    ]
    .into_iter()
    .enumerate()
    {
        for m in [1.0, 0.6, 0.0] {
            add(
                json!({ "name": format!("leaf-{i}-{m}"), "fn": "hypr.animLeafLua", "args": ["windows", a, m] }),
            );
        }
        add(json!({ "name": format!("style-{i}"), "fn": "hypr.animStyleStr", "args": [a] }));
    }

    // ── wallpapers ──────────────────────────────────────────────────────
    let confs = [
        "# AUTO-GENERATED by Settings → Wallpaper. Do not edit by hand.\nmode=fit\nmute=0\n*=/a b/c.png\nDP-1=/d.mp4\n",
        "mode=tile\nmute=1\nbackend=swaybg\neDP-1=\n=x\nnoequals\nHDMI-A-1=/x=y.jpg\n#c\n\n",
        "",
        "mute=true\r\nmode=center\r\nz=1\nA=2\nä=3\n𝔸=4\n\u{e000}=5\n",
    ];
    for (i, t) in confs.iter().enumerate() {
        add(
            json!({ "name": format!("parseWall-{i}"), "fn": "hypr.parseWallpapersConf", "args": [t] }),
        );
    }
    add(
        json!({ "name": "wallText-0", "fn": "hypr.wallpapersConfText", "args": ["fill", true, {}] }),
    );
    add(
        json!({ "name": "wallText-1", "fn": "hypr.wallpapersConfText",
        "args": ["fit", false, { "DP-1": "/b.png", "*": "/a.png", "eDP-1": "/c.webm", "Z": "/z", "ä": "/u", "𝔸": "/m", "\u{e000}": "/p" }] }),
    );
    for (i, p) in [
        "/x/a.MP4",
        "/x/a.webm",
        "/x/a.gif",
        "/x/a.GIF",
        "/x/a.png",
        "/x/mp4",
        "/x/a.m4v",
        "/x/a.mov.png",
    ]
    .iter()
    .enumerate()
    {
        add(json!({ "name": format!("isVideo-{i}"), "fn": "hypr.isVideo", "args": [p] }));
        add(json!({ "name": format!("isGif-{i}"), "fn": "hypr.isGif", "args": [p] }));
    }

    // ── Find a setting (over the rows this crate has) ───────────────────
    for q in [
        "dark",
        "wi",
        "glass",
        "anim",
        "contrast",
        "Accent",
        "speed",
        "  ",
        "zzzz",
        "fine tune",
        "window",
        "opacity",
        "tint",
        "sound",
        "text size",
        "motion",
        "wall",
        "fit",
        "a11y",
        "Frappé",
        "ewe dark",
        "from wallpaper",
        "border",
        "bluetooth",
        "network",
        "look",
        "pop",
        "mute video",
        "co",
        "e",
    ] {
        add(json!({ "name": format!("search-{q}"), "search": q }));
    }

    // ── the flows (overrides.js, animations.js) ─────────────────────────
    let file = json!({ "accent": "#eeb407", "tintBorders": true, "colorScheme": "light" });
    let answers = |batch: &str| json!({ "write_prefs": "$merge_prefs", "hyprctl_query": batch, "read_config": "" });
    for (bn, batch) in batch_answers() {
        add(
            json!({ "name": format!("flow-loadLayout-{bn}"), "steps": [{ "flow": "overrides.loadLayout" }],
            "prefs": file, "file": file, "answers": answers(batch) }),
        );
        add(
            json!({ "name": format!("flow-applyGaps-{bn}"), "steps": [{ "flow": "overrides.applyGaps" }],
            "prefs": file, "file": file, "answers": answers(batch) }),
        );
    }
    let plain = batch_answers()[0].1;
    let flows: Vec<(&str, Value, Value)> = vec![
        (
            "setAccent",
            json!([{ "flow": "overrides.setAccent", "args": ["#3584e4"] }]),
            file.clone(),
        ),
        (
            "setAccent-notint",
            json!([{ "flow": "overrides.setAccent", "args": ["#ff3584e4"] }]),
            json!({ "accent": "#eeb407" }),
        ),
        (
            "setAccent-twice",
            json!([{ "flow": "overrides.setAccent", "args": ["#3584e4"] }, { "flow": "overrides.setAccent", "args": ["#e01b24"] }]),
            json!({ "tintBorders": 1 }),
        ),
        (
            "applyBorder",
            json!([{ "flow": "overrides.applyBorder" }]),
            file.clone(),
        ),
        (
            "applyBorder-noaccent",
            json!([{ "flow": "overrides.applyBorder" }]),
            json!({ "tintBorders": true }),
        ),
        (
            "tint-then-border",
            json!([{ "flow": "overrides.setPrefs", "args": [{ "tintBorders": true }] }, { "flow": "overrides.applyBorder" }]),
            json!({ "accent": "#26a269" }),
        ),
        (
            "setTransparency-on",
            json!([{ "flow": "overrides.setTransparency", "args": [true] }]),
            file.clone(),
        ),
        (
            "setTransparency-off",
            json!([{ "flow": "overrides.setTransparency", "args": [false] }]),
            file.clone(),
        ),
        (
            "setAnimationSpeed-legacy",
            json!([{ "flow": "overrides.setAnimationSpeed", "args": [2] }]),
            file.clone(),
        ),
        (
            "setAnimationSpeed-slow",
            json!([{ "flow": "overrides.setAnimationSpeed", "args": [0.6] }]),
            file.clone(),
        ),
        (
            "setLayoutMode-scrolling",
            json!([{ "flow": "overrides.setLayoutMode", "args": ["scrolling"] }]),
            file.clone(),
        ),
        (
            "setLayoutMode-master",
            json!([{ "flow": "overrides.setLayoutMode", "args": ["master"] }]),
            file.clone(),
        ),
        (
            "setColumnWidth",
            json!([{ "flow": "overrides.setColumnWidth", "args": [0.75] }]),
            file.clone(),
        ),
        (
            "setTiling-off",
            json!([{ "flow": "overrides.setTiling", "args": [false] }]),
            file.clone(),
        ),
        (
            "setCursor",
            json!([{ "flow": "overrides.setCursor", "args": [{ "cursorSize": 32, "cursorColor": "black" }] }]),
            file.clone(),
        ),
        (
            "setColorScheme",
            json!([{ "flow": "overrides.setColorScheme", "args": ["dark"] }]),
            json!({}),
        ),
        (
            "loadAnim-none",
            json!([{ "flow": "animations.loadAnim" }]),
            file.clone(),
        ),
        (
            "applyAnim-preset",
            json!([{ "flow": "animations.loadAnim" }, { "flow": "animations.applyAnim", "args": [{ "$preset-state": "smooth" }, "Smooth applied"] }]),
            file.clone(),
        ),
        (
            "patchLeaf",
            json!([{ "flow": "animations.loadAnim" }, { "flow": "animations.patchLeaf", "args": ["fade", { "ms": 400 }] }, { "flow": "animations.patchLeaf", "args": ["windows", { "style": "slide" }] }]),
            file.clone(),
        ),
        (
            "speed-after-owned",
            json!([{ "flow": "animations.loadAnim" }, { "flow": "animations.patchLeaf", "args": ["border", { "on": false }] }, { "flow": "overrides.setAnimationSpeed", "args": [0.6] }]),
            file.clone(),
        ),
        (
            "reapply-unowned",
            json!([{ "flow": "animations.reapplyForSpeed" }]),
            json!({ "animationSpeed": 2 }),
        ),
    ];
    for (n, steps, prefs) in flows {
        add(
            json!({ "name": format!("flow-{n}"), "steps": steps, "prefs": prefs, "file": prefs, "answers": answers(plain) }),
        );
    }
    // a file on disk: the page owns animations (read_config answers it)
    let custom = odd_states()[0].1.to_string();
    let a_owned =
        json!({ "write_prefs": "$merge_prefs", "hyprctl_query": plain, "read_config": custom });
    for (n, steps) in [
        ("owned-load", json!([{ "flow": "animations.loadAnim" }])),
        (
            "owned-speed",
            json!([{ "flow": "overrides.setAnimationSpeed", "args": [2] }]),
        ),
        (
            "owned-reapply",
            json!([{ "flow": "animations.reapplyForSpeed" }]),
        ),
        (
            "owned-patch",
            json!([{ "flow": "animations.loadAnim" }, { "flow": "animations.patchLeaf", "args": ["windows", { "pct": 60 }] }]),
        ),
    ] {
        add(
            json!({ "name": format!("flow-{n}"), "steps": steps, "prefs": file, "file": file, "answers": a_owned }),
        );
    }
    // failures: what reaches the banner, what throws
    let fail = |cmd: &str| {
        let mut a = answers(plain);
        a[cmd] = json!({ "$error": format!("{cmd} said no") });
        a
    };
    for (n, steps, cmd) in [
        (
            "evals-fail",
            json!([{ "flow": "overrides.applyGaps" }]),
            "run_evals",
        ),
        (
            "conf-fail",
            json!([{ "flow": "overrides.applyGaps" }]),
            "set_conf",
        ),
        (
            "prefs-fail",
            json!([{ "flow": "overrides.setAccent", "args": ["#3584e4"] }]),
            "write_prefs",
        ),
        (
            "colorscheme-fail",
            json!([{ "flow": "overrides.setAccent", "args": ["#3584e4"] }]),
            "apply_colorscheme",
        ),
        (
            "hyprctl-fail",
            json!([{ "flow": "overrides.applyBorder" }]),
            "hyprctl_query",
        ),
        (
            "write-fail",
            json!([{ "flow": "animations.loadAnim" }, { "flow": "animations.patchLeaf", "args": ["fade", { "on": false }] }]),
            "write_config",
        ),
        (
            "poke-fail",
            json!([{ "flow": "animations.loadAnim" }, { "flow": "animations.applyAnim", "args": [{ "$preset-state": "minimal" }, "Minimal applied"] }]),
            "poke_shell",
        ),
        (
            "read-fail",
            json!([{ "flow": "animations.reapplyForSpeed" }]),
            "read_config",
        ),
        (
            "reload-fail",
            json!([{ "flow": "overrides.setTiling", "args": [true] }]),
            "hyprctl_reload",
        ),
    ] {
        add(
            json!({ "name": format!("flow-{n}"), "steps": steps, "prefs": file, "file": file, "answers": fail(cmd) }),
        );
    }
    c.extend(cases_desktop());
    c.extend(cases_net());
    c.extend(cases_devices());
    c.extend(cases_system());
    c
}

// The phase-2 slices' cases, one function each (so their branches never edit
// the same lines): append `json!` cases as above, then give the Rust its arm
// in the slice's `call_*` / `constant_*` / `flow_*` below.

/// desktop: displays (monitors.lua follows the shell's HyprMon.qml — the lead's
/// decision), window rules, shortcuts, cleanExec, the layout flows.
fn cases_desktop() -> Vec<Value> {
    vec![]
}

/// net: Network and Bluetooth have no hypr.js part (their logic lived in the
/// components: `settings_core::net`, unit-tested there); Find a setting's
/// answers over their rows.
fn cases_net() -> Vec<Value> {
    [
        "wifi",
        "wi-fi",
        "wireless",
        "ethernet",
        "vpn",
        "wireguard",
        "hostname",
        "rename",
        "ssh",
        "dns",
        "mtu",
        "ip",
        "bt",
        "pair",
        "headphones",
        "discoverable",
        "visible",
        "scan",
        "nearby",
        "connect",
        "this computer",
    ]
    .iter()
    .map(|q| json!({ "name": format!("search-net-{q}"), "search": q }))
    .collect()
}

/// devices: input (parseInputBlocks, inputLua, deviceLua, KB_*), hypridle.
fn cases_devices() -> Vec<Value> {
    let mut c: Vec<Value> = Vec::new();
    let mut add = |v: Value| c.push(v);
    for k in [
        "INPUT_DEFAULTS",
        "INPUT_OPTIONS",
        "KB_VARIANTS",
        "GRP_OPTIONS",
        "KB_PRESETS",
    ] {
        add(json!({ "name": format!("devices-const-{k}"), "const": format!("hypr.{k}") }));
    }

    // ── the input settings: hyprctl's --batch answer over the current values
    let defaults = json!({ "kb_layout": "us", "kb_variant": "", "kb_options": "", "repeat_rate": 25,
        "repeat_delay": 600, "numlock_by_default": false, "sensitivity": 0, "accel_profile": "",
        "natural_scroll": false, "left_handed": false, "scroll_factor": 1, "tp_natural_scroll": true,
        "tp_tap": true, "tp_dwt": true, "tp_clickfinger": false, "tp_scroll_factor": 1, "tp_mbe": false,
        "tp_drag_lock": false, "tp_tap_drag": true });
    let set = |b: &[&str]| {
        b.iter()
            .map(|x| format!("{x}\nset: true"))
            .collect::<Vec<_>>()
            .join("\n\n")
    };
    // mock-shots.sh's input-layouts answer, and the same with odd blocks
    let shots = set(&[
        "str: us,ge",
        "str: ,ergonomic",
        "str: grp:alt_shift_toggle",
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
    ]);
    let batches: Vec<(&str, String)> = vec![
        ("shots", shots.clone()),
        ("empty", String::new()),
        ("blank-lines", "\n\n  \n\t\n".into()),
        ("short", "str: de\nset: true\n".into()),
        ("negative", set(&["str: fr", "str: ", "str: caps:escape,grp:win_space_toggle", "int: -5",
            "int: 0x1F4", "bool: true", "float: -0.75", "str: flat", "bool: 1", "bool:  false ",
            "float: 2.500000e+00", "int: 12abc", "float: .5", "int: ", "float: NaN", "float: Infinity",
            "int: 1e3", "bool: yes", "custom type: 1"])),
        ("crlf", "str: us\r\nset: true\r\n\r\nint:\r40\n\nint: 25\r\n\nstr: [[EMPTY]]\n".into()),
        ("words", "no such option\n\nset: false\n\nerror: 'input:kb_options' no such option\n\nstr:\tgb\n".into()),
        ("locale", set(&["str: ქართული", "str: \u{a0}x", "str: grp:caps_toggle", "int: \u{3000}44",
            "int: ٣", "bool: \u{a0}true", "float: 0,5"])),
        ("extra-blocks", format!("{shots}\n\nint: 99\nset: true\n\nint: 98")),
        ("separators", "str: ge\n \t \n \nint: 30\n\n\n\nint: 200\n\u{2028}\nint: 1".into()),
    ];
    for (n, text) in &batches {
        for (cn, cur) in [
            ("defaults", defaults.clone()),
            ("none", json!({})),
            ("null", Value::Null),
        ] {
            add(
                json!({ "name": format!("parseInputBlocks-{n}-{cn}"), "fn": "hypr.parseInputBlocks", "args": [text, cur] }),
            );
        }
    }
    // inputLua: the values as the page holds them, hyprctl's types, odd ones
    let mut inputs = vec![
        ("defaults", defaults.clone()),
        (
            "shots",
            json!({ "kb_layout": "us,ge", "kb_variant": ",ergonomic", "kb_options": "grp:alt_shift_toggle",
            "repeat_rate": 35, "repeat_delay": 300, "numlock_by_default": 1, "sensitivity": 0.2, "accel_profile": "",
            "natural_scroll": 0, "left_handed": 0, "scroll_factor": 1, "tp_natural_scroll": 1, "tp_tap": 1,
            "tp_dwt": 1, "tp_clickfinger": 0, "tp_scroll_factor": 1, "tp_mbe": 0, "tp_drag_lock": 0, "tp_tap_drag": 1 }),
        ),
        (
            "flat",
            json!({ "kb_layout": "de", "kb_variant": "nodeadkeys", "kb_options": "", "repeat_rate": 80,
            "repeat_delay": 150, "numlock_by_default": true, "sensitivity": -0.35, "accel_profile": "flat",
            "natural_scroll": true, "left_handed": true, "scroll_factor": 0.30000000000000004,
            "tp_natural_scroll": false, "tp_tap": false, "tp_dwt": false, "tp_clickfinger": true,
            "tp_scroll_factor": 2.9, "tp_mbe": true, "tp_drag_lock": true, "tp_tap_drag": false }),
        ),
        (
            "quotes",
            json!({ "kb_layout": "us\"x", "kb_variant": "a\\b", "kb_options": "grp:\"q\"",
            "accel_profile": "ad\"aptive", "sensitivity": "0.5", "repeat_rate": "25", "scroll_factor": 1e-7 }),
        ),
        ("missing", json!({})),
        (
            "types",
            json!({ "kb_layout": 5, "kb_variant": null, "kb_options": [1, 2], "repeat_rate": 1e21,
            "repeat_delay": 600.5, "accel_profile": 0, "sensitivity": -0.0, "numlock_by_default": "false",
            "scroll_factor": 123456789012345680000.0, "tp_scroll_factor": 0.1 }),
        ),
        (
            "null-accel",
            json!({ "accel_profile": null, "kb_layout": "ქართული" }),
        ),
    ];
    inputs.push(("big", json!({ "repeat_rate": 1e-7, "repeat_delay": 9007199254740993.0, "sensitivity": 1.0000000000000002 })));
    for (n, p) in &inputs {
        add(json!({ "name": format!("inputLua-{n}"), "fn": "hypr.inputLua", "args": [p] }));
        add(json!({ "name": format!("kbActiveList-{n}"), "fn": "hypr.kbActiveList", "args": [p] }));
    }
    for (n, inp) in [
        (
            "spaces",
            json!({ "kb_layout": " us , ge ,, ru", "kb_variant": " , ergonomic,phonetic, x" }),
        ),
        ("empty", json!({ "kb_layout": "", "kb_variant": "" })),
        (
            "commas",
            json!({ "kb_layout": ",,", "kb_variant": "a,b,c" }),
        ),
        (
            "more-variants",
            json!({ "kb_layout": "us", "kb_variant": "intl,dvorak" }),
        ),
        (
            "unicode-space",
            json!({ "kb_layout": "\u{a0}us\u{3000},ge", "kb_variant": "\u{feff}" }),
        ),
    ] {
        add(
            json!({ "name": format!("kbActiveList-{n}"), "fn": "hypr.kbActiveList", "args": [inp] }),
        );
    }
    // deviceLua: one device's overrides, only the keys it has
    for (i, (name, o)) in [
        ("logitech-mx-master-3", json!({ "sensitivity": -0.4 })),
        ("logitech-mx-master-3", json!({ "sensitivity": 0.25, "natural_scroll": true, "left_handed": false, "accel_profile": "flat" })),
        ("elan \"touchpad\"", json!({ "accel_profile": "" })),
        ("a\\b", json!({ "natural_scroll": 0, "left_handed": 1, "accel_profile": "adaptive" })),
        ("x", json!({})),
        ("x", json!({ "sensitivity": null, "natural_scroll": null, "accel_profile": null })),
        ("x", json!({ "sensitivity": "0.5", "accel_profile": 7, "extra": true })),
        ("ქართული", json!({ "sensitivity": 1e-7 })),
    ]
    .into_iter()
    .enumerate()
    {
        add(json!({ "name": format!("deviceLua-{i}"), "fn": "hypr.deviceLua", "args": [name, o] }));
    }
    for (i, n) in [
        "elan-touchpad",
        "SynPS/2 Synaptics TouchPad",
        "logitech-mx-master-3",
        "bcm5974",
        "Apple Inc. Magic Trackpad",
        "alps-glidepoint",
        "TOUCHPADX",
        "",
        "touch pad",
        "ſynaptics trackpad",
        "ΤOUCHPAD",
    ]
    .iter()
    .enumerate()
    {
        add(
            json!({ "name": format!("isTouchpadName-{i}"), "fn": "hypr.isTouchpadName", "args": [n] }),
        );
    }

    // ── the idle timeline: what the page sends, and what a hand-edited
    // user-theme.json can hold
    let savers = vec![
        (
            "off",
            json!({ "enabled": false, "min": 5, "style": "clock", "lock": false, "lockAfterMin": 5 }),
        ),
        (
            "on",
            json!({ "enabled": true, "min": 5, "style": "clock", "lock": false, "lockAfterMin": 5 }),
        ),
        (
            "lock",
            json!({ "enabled": true, "min": 10, "style": "clock", "lock": true, "lockAfterMin": 5 }),
        ),
        (
            "never",
            json!({ "enabled": true, "min": 15, "style": "blank", "lock": false, "lockAfterMin": 0 }),
        ),
        (
            "one",
            json!({ "enabled": true, "min": 1, "style": "clock", "lock": false, "lockAfterMin": 1 }),
        ),
        (
            "sixty",
            json!({ "enabled": true, "min": 60, "style": "clock", "lock": false, "lockAfterMin": 30 }),
        ),
        (
            "odd-min",
            json!({ "enabled": true, "min": 0.75, "lock": false, "lockAfterMin": 2.5 }),
        ),
        ("tiny", json!({ "enabled": true, "min": 0.1, "lock": true })),
        (
            "strings",
            json!({ "enabled": "yes", "min": "7", "lock": "", "lockAfterMin": "3" }),
        ),
        (
            "string-both",
            json!({ "enabled": 1, "min": "5", "lockAfterMin": "5" }),
        ),
        ("missing", json!({ "enabled": true })),
        ("empty", json!({})),
        (
            "negative",
            json!({ "enabled": true, "min": -3, "lockAfterMin": -1 }),
        ),
        (
            "null",
            json!({ "enabled": true, "min": null, "lockAfterMin": null }),
        ),
        (
            "array",
            json!({ "enabled": true, "min": [4], "lockAfterMin": [2] }),
        ),
        (
            "object",
            json!({ "enabled": true, "min": {}, "lockAfterMin": 5 }),
        ),
        (
            "bool",
            json!({ "enabled": true, "min": true, "lockAfterMin": false }),
        ),
    ];
    for (n, sv) in &savers {
        for low in [false, true] {
            let l = if low { "battery" } else { "ac" };
            add(
                json!({ "name": format!("hypridleConfText-{n}-{l}"), "fn": "hypr.hypridleConfText", "args": [sv, low] }),
            );
            add(
                json!({ "name": format!("idlePolicyText-{n}-{l}"), "fn": "hypr.idlePolicyText", "args": [sv, low] }),
            );
        }
    }

    // ── the flows the pages share (overrides.js): the cursor, the prefs
    let theme = json!({ "accent": "#eeb407", "colorScheme": "light", "saver": { "enabled": false, "min": 5, "extra": 1 } });
    for (n, steps, answers) in [
        (
            "cursor-size",
            json!([{ "flow": "overrides.setCursor", "args": [{ "cursorSize": 36 }] }]),
            json!({ "write_prefs": "$merge_prefs" }),
        ),
        (
            "cursor-color",
            json!([{ "flow": "overrides.setCursor", "args": [{ "cursorColor": "white" }] }]),
            json!({ "write_prefs": "$merge_prefs" }),
        ),
        (
            "cursor-refused",
            json!([{ "flow": "overrides.setCursor", "args": [{ "cursorSize": 60 }] }]),
            json!({ "write_prefs": { "$error": "ewe-conf: cursor size 60 is not one Mocu draws" } }),
        ),
        (
            "cursor-script-fails",
            json!([{ "flow": "overrides.setCursor", "args": [{ "cursorSize": 48 }] }]),
            json!({ "write_prefs": "$merge_prefs", "apply_colorscheme": { "$error": "accent must be a hex colour" } }),
        ),
        (
            "power-prefs",
            json!([
            { "flow": "overrides.setPrefs", "args": [{ "lidDockedSuspend": true }] },
            { "flow": "overrides.setPrefs", "args": [{ "gameLevel": "balanced" }] },
            { "flow": "overrides.setPrefs", "args": [{ "gameAuto": false }] },
            { "flow": "overrides.setPrefs", "args": [{ "lowPowerEnabled": false }] }]),
            json!({ "write_prefs": "$merge_prefs" }),
        ),
        (
            "saver-prefs",
            json!([{ "flow": "overrides.setPrefs", "args": [{ "saver": { "enabled": true, "min": 5, "extra": 1, "style": "clock", "lock": false, "lockAfterMin": 5 } }] }]),
            json!({ "write_prefs": "$merge_prefs" }),
        ),
    ] {
        add(
            json!({ "name": format!("flow-devices-{n}"), "steps": steps, "prefs": theme, "file": theme, "answers": answers }),
        );
    }

    // ── Find a setting over the three pages' rows
    for q in [
        "keyboard",
        "scroll",
        "natural scrolling",
        "touchpad",
        "battery",
        "lock",
        "game",
        "中文",
        "pinyin",
        "screensaver",
        "preview",
        "cursor",
        "mouse speed",
        "charge limit",
        "idle",
        "power",
        "layout",
        "caps",
    ] {
        add(json!({ "name": format!("search-devices-{q}"), "search": q }));
    }
    c
}

/// system: APP_CATS and what Default apps, Time and place, Language and User
/// compute.
///
/// The pages' own functions (tidy, optionsFor, cityName, bcp47, inBrowser,
/// rowSub, fmtBytes, kernelText, the Intl calls) live in their Svelte
/// components, out of run.mjs' reach: the app's unit tests hold them to
/// what node answers. Here: the table, every back-end call the five pages
/// make (the command and its argument object, as api.js sends it), the
/// shape write, and Find a setting over their rows.
fn cases_system() -> Vec<Value> {
    let mut c = vec![json!({ "name": "const-APP_CATS", "const": "hypr.APP_CATS" })];
    let calls: Vec<(&str, Value)> = vec![
        ("mimeDefault", json!(["x-scheme-handler/https"])),
        ("mimeApps", json!(["text/plain"])),
        ("appNames", json!([["helium.desktop", "zen.desktop"]])),
        (
            "setMimeDefault",
            json!([
                "helium.desktop",
                [
                    "x-scheme-handler/https",
                    "x-scheme-handler/http",
                    "text/html"
                ],
                true
            ]),
        ),
        (
            "setMimeDefault",
            json!(["mpv.desktop", ["video/mp4"], false]),
        ),
        ("timeInfo", json!([])),
        ("listTimezones", json!([])),
        ("setTimezone", json!(["Europe/Berlin"])),
        ("setAutoTimezone", json!([true])),
        ("setAutoTimezone", json!([false])),
        ("setNtp", json!([false])),
        ("formatsInfo", json!([])),
        ("setFormats", json!(["de_DE.UTF-8"])),
        ("setFormats", json!([""])),
        ("localeInfo", json!([])),
        ("setLocale", json!(["ka_GE.UTF-8"])),
        ("languagePacks", json!(["ka_GE.UTF-8"])),
        (
            "installPackages",
            json!([["firefox-i18n-ka", "hunspell-de"]]),
        ),
        ("spellInfo", json!([])),
        ("kombleSearch", json!(["hunspell-ka"])),
        (
            "setConf",
            json!(["desktop.language.spellcheck", ["ka_GE", "en_US"]]),
        ),
        ("setConf", json!(["desktop.language.check_spelling", false])),
        ("syncAppInstalled", json!([])),
        ("openSyncApp", json!([])),
        ("userInfo", json!([])),
        ("qsIpc", json!(["cloud", "status"])),
        ("qsIpc", json!(["google", "status"])),
        ("googleClientInfo", json!([])),
        ("saveAvatar", json!(["iVBORw0KGgo="])),
        ("setRealName", json!(["Nino Beridze"])),
        ("diagnostics", json!([])),
        ("addonsState", json!([false])),
        ("openAddons", json!([])),
    ];
    for (i, (f, args)) in calls.into_iter().enumerate() {
        c.push(json!({ "name": format!("flow-system-{i}-{f}"),
            "steps": [{ "flow": format!("api.{f}"), "args": args }], "prefs": {}, "answers": {} }));
    }
    for shape in ["rounded", "square", "circle"] {
        c.push(json!({ "name": format!("flow-system-shape-{shape}"),
            "steps": [{ "flow": "overrides.setPrefs", "args": [{ "avatarShape": shape }] }],
            "prefs": { "accent": "#eeb407" }, "file": { "accent": "#eeb407" },
            "answers": { "write_prefs": "$merge_prefs" } }));
    }
    for q in [
        "browser",
        "mail",
        "pdf",
        "timezone",
        "ntp",
        "clock",
        "formats",
        "24-hour",
        "language",
        "spelling",
        "dictionary",
        "avatar",
        "name",
        "nextcloud",
        "sync",
        "gmail",
        "version",
        "ram",
        "portal",
        "restart",
        "about",
        "komble",
    ] {
        c.push(json!({ "name": format!("search-system-{q}"), "search": q }));
    }
    c
}

/// The slices' functions (`None`: not theirs).
fn call_desktop(_name: &str, _args: &[Value]) -> Option<Val> {
    None
}
fn call_net(_name: &str, _args: &[Value]) -> Option<Val> {
    None
}
fn call_devices(name: &str, args: &[Value]) -> Option<Val> {
    use settings_core::hypr::{idle, input};
    let a = |i: usize| args.get(i).map(arg).unwrap_or(Val::Null);
    Some(match name {
        "hypr.parseInputBlocks" => input::parse_input_blocks(&a(0).to_js_string(), &a(1)),
        "hypr.inputLua" => s(input::input_lua(&a(0))),
        "hypr.deviceLua" => s(input::device_lua(&a(0).to_js_string(), &a(1))),
        "hypr.isTouchpadName" => Val::Bool(input::is_touchpad_name(&a(0).to_js_string())),
        "hypr.kbActiveList" => Val::Arr(
            input::kb_active_list(&a(0))
                .into_iter()
                .map(|l| Val::from_pairs([("code", s(l.code)), ("variant", s(l.variant))]))
                .collect(),
        ),
        "hypr.hypridleConfText" => s(idle::hypridle_conf_text(&a(0), a(1).truthy())),
        "hypr.idlePolicyText" => s(idle::idle_policy_text(&a(0), a(1).truthy())),
        _ => return None,
    })
}
fn call_system(_name: &str, _args: &[Value]) -> Option<Val> {
    None
}

/// The slices' tables (`None`: not theirs).
fn constant_desktop(_name: &str) -> Option<Val> {
    None
}
fn constant_net(_name: &str) -> Option<Val> {
    None
}
fn constant_devices(name: &str) -> Option<Val> {
    use settings_core::hypr::input;
    let strs = |l: &[&str]| Val::Arr(l.iter().map(|x| s(*x)).collect());
    Some(match name {
        "hypr.INPUT_DEFAULTS" => input::input_defaults(),
        "hypr.INPUT_OPTIONS" => Val::Arr(
            input::INPUT_OPTIONS
                .iter()
                .map(|(o, k)| strs(&[o, k]))
                .collect(),
        ),
        "hypr.KB_VARIANTS" => {
            Val::from_pairs(input::KB_VARIANTS.iter().map(|(c, v)| (*c, strs(v))))
        }
        "hypr.GRP_OPTIONS" => Val::Arr(
            input::GRP_OPTIONS
                .iter()
                .map(|(l, v)| Val::from_pairs([("label", s(*l)), ("value", s(*v))]))
                .collect(),
        ),
        "hypr.KB_PRESETS" => Val::Arr(
            input::KB_PRESETS
                .iter()
                .map(|(c, n)| Val::from_pairs([("c", s(*c)), ("n", s(*n))]))
                .collect(),
        ),
        _ => return None,
    })
}
fn constant_system(name: &str) -> Option<Val> {
    use settings_core::hypr::apps::APP_CATS;
    match name {
        "hypr.APP_CATS" => Some(Val::Arr(
            APP_CATS
                .iter()
                .map(|c| {
                    Val::from_pairs([
                        ("key", s(c.key)),
                        ("mime", s(c.mime)),
                        ("mimes", Val::Arr(c.mimes.iter().map(|m| s(*m)).collect())),
                    ])
                })
                .collect(),
        )),
        _ => None,
    }
}

/// The slices' flows: `Some(result)` when the flow is theirs.
async fn flow_desktop(
    _flow: &str,
    _args: &[Value],
    _api: &Api,
    _st: &mut Stores,
    _fx: &mut Effects,
) -> Option<Result<(), String>> {
    None
}
async fn flow_net(
    _flow: &str,
    _args: &[Value],
    _api: &Api,
    _st: &mut Stores,
    _fx: &mut Effects,
) -> Option<Result<(), String>> {
    None
}
async fn flow_devices(
    _flow: &str,
    _args: &[Value],
    _api: &Api,
    _st: &mut Stores,
    _fx: &mut Effects,
) -> Option<Result<(), String>> {
    None
}
async fn flow_system(
    flow: &str,
    args: &[Value],
    api: &Api,
    _st: &mut Stores,
    _fx: &mut Effects,
) -> Option<Result<(), String>> {
    // api.js' calls: what reaches the back end is compared; the answers
    // (null here) are not the point, so they are let go
    let st = |i: usize| {
        args.get(i)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let b = |i: usize| args.get(i).and_then(Value::as_bool).unwrap_or(false);
    let list = |i: usize| -> Vec<String> {
        args.get(i)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    };
    match flow {
        "api.mimeDefault" => drop(api.mime_default(st(0)).await),
        "api.mimeApps" => drop(api.mime_apps(st(0)).await),
        "api.appNames" => drop(api.app_names(list(0)).await),
        "api.setMimeDefault" => drop(api.set_mime_default(st(0), list(1), b(2)).await),
        "api.timeInfo" => drop(api.time_info().await),
        "api.listTimezones" => drop(api.list_timezones().await),
        "api.setTimezone" => drop(api.set_timezone(st(0)).await),
        "api.setAutoTimezone" => drop(api.set_auto_timezone(b(0)).await),
        "api.setNtp" => drop(api.set_ntp(b(0)).await),
        "api.formatsInfo" => drop(api.formats_info().await),
        "api.setFormats" => drop(api.set_formats(st(0)).await),
        "api.localeInfo" => drop(api.locale_info().await),
        "api.setLocale" => drop(api.set_locale(st(0)).await),
        "api.languagePacks" => drop(api.language_packs(st(0)).await),
        "api.installPackages" => drop(api.install_packages(list(0)).await),
        "api.spellInfo" => drop(api.spell_info().await),
        "api.kombleSearch" => drop(api.komble_search(st(0)).await),
        "api.setConf" => drop(
            api.set_conf(st(0), args.get(1).cloned().unwrap_or_default())
                .await,
        ),
        "api.syncAppInstalled" => drop(api.sync_app_installed().await),
        "api.openSyncApp" => drop(api.open_sync_app().await),
        "api.userInfo" => drop(api.user_info().await),
        "api.qsIpc" => drop(api.qs_ipc(st(0), st(1), None).await),
        "api.googleClientInfo" => drop(api.google_client_info().await),
        "api.saveAvatar" => drop(api.save_avatar(st(0)).await),
        "api.setRealName" => drop(api.set_real_name(st(0)).await),
        "api.diagnostics" => drop(api.diagnostics().await),
        "api.addonsState" => drop(api.addons_state(Some(b(0))).await),
        "api.openAddons" => drop(api.open_addons(None).await),
        _ => return None,
    }
    Some(Ok(()))
}

// ---------------------------------------------------------------------------
// The Rust side
// ---------------------------------------------------------------------------

/// The case's argument sugar, as run.mjs resolves it.
fn arg(a: &Value) -> Val {
    if let Some(p) = a.get("$preset-state").and_then(Value::as_str) {
        return ha::anim_state_from_preset(ha::preset(p).unwrap());
    }
    if let Some(st) = a.get("$merged") {
        return ha::merge_anim_state(Some(&Val::from_value(st)));
    }
    Val::from_value(a)
}

fn s(v: impl Into<String>) -> Val {
    Val::Str(v.into())
}

fn lines(l: Vec<String>) -> Val {
    Val::Arr(l.into_iter().map(Val::Str).collect())
}

fn curve_val(c: &ha::Curve) -> Val {
    let mut o = Val::from_pairs([("id", s(c.id)), ("label", s(c.label))]);
    match c.shape {
        ha::Shape::Bezier(p) => o.set(
            "pts",
            Val::Arr(
                p.iter()
                    .map(|xy| Val::Arr(vec![Val::Num(xy[0]), Val::Num(xy[1])]))
                    .collect(),
            ),
        ),
        ha::Shape::Spring {
            mass,
            stiffness,
            dampening,
        } => o.set(
            "spring",
            Val::from_pairs([
                ("mass", Val::Num(mass)),
                ("stiffness", Val::Num(stiffness)),
                ("dampening", Val::Num(dampening)),
            ]),
        ),
    }
    o
}

/// icons.js' names for the rail's icons → the Lucide names pages.rs uses
/// (the codepoints are the same glyphs).
const JS_ICONS: [(&str, &str); 19] = [
    ("palette", "palette"),
    ("image", "image"),
    ("gauge", "gauge"),
    ("accessibility", "accessibility"),
    ("layout", "layout-dashboard"),
    ("windowRules", "layout-grid"),
    ("monitor", "monitor"),
    ("rocket", "rocket"),
    ("command", "command"),
    ("wifi", "wifi"),
    ("bluetooth", "bluetooth"),
    ("keyboard", "keyboard"),
    ("power", "power"),
    ("saver", "moon-star"),
    ("apps", "app-window"),
    ("globe", "globe"),
    ("languages", "languages"),
    ("user", "user"),
    ("cpu", "cpu"),
];

fn constant(name: &str) -> Val {
    match name {
        "hypr.ANIM_CURVES" => Val::Arr(ha::ANIM_CURVES.iter().map(curve_val).collect()),
        "hypr.ANIM_LEAVES" => Val::Arr(
            ha::ANIM_LEAVES
                .iter()
                .map(|l| {
                    Val::from_pairs([
                        ("leaf", s(l.leaf)),
                        ("label", s(l.label)),
                        (
                            "styles",
                            l.styles.map_or(Val::Null, |st| {
                                Val::Arr(st.iter().map(|x| s(*x)).collect())
                            }),
                        ),
                    ])
                })
                .collect(),
        ),
        "hypr.ANIM_PRESETS" => Val::Arr(
            ha::ANIM_PRESETS
                .iter()
                .map(|p| {
                    let st = ha::anim_state_from_preset(p);
                    Val::from_pairs([
                        ("id", s(p.id)),
                        ("name", s(p.name)),
                        ("sub", s(p.sub)),
                        ("global", st.get("global").unwrap().clone()),
                        ("anims", st.get("anims").unwrap().clone()),
                    ])
                })
                .collect(),
        ),
        "hypr.ANIM_STYLE_LABELS" => Val::from_pairs(
            ["", "popin", "slide", "slidevert", "fade"]
                .map(|k| (k, s(ha::style_label(k).unwrap()))),
        ),
        "hypr.ANIM_BASE" => Val::Arr(
            ha::ANIM_BASE
                .iter()
                .map(|a| {
                    let mut o = Val::from_pairs([
                        ("leaf", s(a.leaf)),
                        ("s", Val::Num(a.s)),
                        ("bz", s(a.bz)),
                    ]);
                    if !a.style.is_empty() {
                        o.set("style", s(a.style));
                    }
                    o
                })
                .collect(),
        ),
        "pages.PAGES" => Val::Arr(
            pages::PAGES
                .iter()
                .map(|p| {
                    let icon = JS_ICONS
                        .iter()
                        .find(|(_, l)| *l == p.icon)
                        .map_or("?", |(j, _)| j);
                    Val::from_pairs([
                        ("id", s(p.id)),
                        ("label", s(p.label)),
                        ("icon", s(icon)),
                        ("group", s(p.group)),
                    ])
                })
                .collect(),
        ),
        other => constant_desktop(other)
            .or_else(|| constant_net(other))
            .or_else(|| constant_devices(other))
            .or_else(|| constant_system(other))
            .unwrap_or_else(|| panic!("no constant {other}")),
    }
}

fn call(name: &str, args: &[Value]) -> Val {
    let a = |i: usize| args.get(i).map(arg).unwrap_or(Val::Null);
    let n = |i: usize| a(i).to_number();
    match name {
        "hypr.luaEsc" => s(hypr::lua_esc(&a(0).to_js_string())),
        "hypr.hex6" => s(hypr::hex6(&a(0).to_js_string())),
        "hypr.animLuaLines" => lines(ha::anim_lua_lines(n(0))),
        "hypr.defaultAnimState" => ha::default_anim_state(),
        "hypr.animStateFromPreset" => {
            let id = args[0]["$preset"].as_str().unwrap();
            ha::anim_state_from_preset(ha::preset(id).unwrap())
        }
        "hypr.mergeAnimState" => {
            let st = a(0);
            ha::merge_anim_state(if matches!(st, Val::Null) {
                None
            } else {
                Some(&st)
            })
        }
        "hypr.animPresetMatch" => s(ha::anim_preset_match(&a(0))),
        "hypr.animationsLuaLines" => lines(ha::animations_lua_lines(&a(0), n(1))),
        "hypr.animationsLuaText" => s(ha::animations_lua_text(&a(0), n(1))),
        "hypr.animLeafLua" => s(ha::anim_leaf_lua(&a(0).to_js_string(), &a(1), n(2))),
        "hypr.animStyleStr" => ha::anim_style_str(&a(0)),
        "hypr.parseWallpapersConf" => {
            let c = wallpapers::parse_wallpapers_conf(&a(0).to_js_string());
            Val::from_pairs([
                (
                    "map",
                    Val::from_pairs(c.map.into_iter().map(|(k, v)| (k, Val::Str(v)))),
                ),
                ("mode", s(c.mode)),
                ("mute", Val::Bool(c.mute)),
            ])
        }
        "hypr.wallpapersConfText" => {
            let map: Vec<(String, String)> = a(2)
                .entries()
                .into_iter()
                .map(|(k, v)| (k, v.to_js_string()))
                .collect();
            s(wallpapers::wallpapers_conf_text(
                &a(0).to_js_string(),
                a(1).truthy(),
                &map,
            ))
        }
        "hypr.isVideo" => Val::Bool(wallpapers::is_video(&a(0).to_js_string())),
        "hypr.isGif" => Val::Bool(wallpapers::is_gif(&a(0).to_js_string())),
        other => call_desktop(other, args)
            .or_else(|| call_net(other, args))
            .or_else(|| call_devices(other, args))
            .or_else(|| call_system(other, args))
            .unwrap_or_else(|| panic!("no function {other} in the Rust dispatch — add its arm")),
    }
}

/// A steps case through the Rust flows, on a recorder answering as run.mjs'
/// stand-in does.
fn flows(case: &Value) -> Value {
    let rec = Recorder::new();
    let file = Arc::new(Mutex::new(case["file"].clone()));
    if let Some(answers) = case["answers"].as_object() {
        for (cmd, ans) in answers {
            if ans == "$merge_prefs" {
                let file = file.clone();
                rec.answer_with(cmd, move |args| {
                    let mut f = file.lock().unwrap();
                    if let (Some(o), Some(p)) = (f.as_object_mut(), args["patch"].as_object()) {
                        for (k, v) in p {
                            o.insert(k.clone(), v.clone());
                        }
                    }
                    Ok(f.clone())
                });
            } else if let Some(e) = ans.get("$error").and_then(Value::as_str) {
                rec.fail(cmd, e);
            } else {
                rec.answer(cmd, ans.clone());
            }
        }
    }
    let api = Api::fake(rec.clone());
    let mut st = Stores::default();
    st.set_prefs(case["prefs"].clone());
    let mut fx = Effects::default();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        for step in case["steps"].as_array().unwrap() {
            let args: Vec<Value> = step["args"].as_array().cloned().unwrap_or_default();
            let flow = step["flow"].as_str().unwrap();
            let r: Result<(), String> = match flow {
                "overrides.loadLayout" => {
                    overrides::load_layout(&api, &mut st).await;
                    Ok(())
                }
                "overrides.applyGaps" => overrides::apply_gaps(&api, &mut st, &mut fx).await,
                "overrides.applyBorder" => overrides::apply_border(&api, &mut st, &mut fx).await,
                "overrides.writeUserLua" => overrides::write_user_lua(&api, &mut st).await,
                "overrides.setPrefs" => overrides::set_prefs(&api, &mut st, args[0].clone()).await,
                "overrides.setAccent" => {
                    overrides::set_accent(&api, &mut st, &mut fx, args[0].as_str().unwrap()).await
                }
                "overrides.setTransparency" => {
                    overrides::set_transparency(&api, &mut st, arg(&args[0]).truthy()).await
                }
                "overrides.setAnimationSpeed" => {
                    overrides::set_animation_speed(
                        &api,
                        &mut st,
                        &mut fx,
                        arg(&args[0]).to_number(),
                    )
                    .await
                }
                "overrides.setLayoutMode" => {
                    overrides::set_layout_mode(&api, &mut st, &mut fx, args[0].as_str().unwrap())
                        .await
                }
                "overrides.setColumnWidth" => {
                    overrides::set_column_width(&api, &mut st, &mut fx, arg(&args[0]).to_number())
                        .await
                }
                "overrides.setTiling" => {
                    overrides::set_tiling(&api, &mut st, &mut fx, arg(&args[0]).truthy()).await
                }
                "overrides.setCursor" => {
                    overrides::set_cursor(&api, &mut st, &mut fx, args[0].clone()).await
                }
                "overrides.setColorScheme" => {
                    overrides::set_color_scheme(&api, &mut st, &mut fx, args[0].as_str().unwrap())
                        .await
                }
                "animations.loadAnim" => {
                    animations::load_anim(&api, &mut st).await;
                    Ok(())
                }
                "animations.applyAnim" => {
                    let msg = args.get(1).and_then(Value::as_str).unwrap_or("Applied");
                    animations::apply_anim(&api, &mut st, &mut fx, arg(&args[0]), msg).await;
                    Ok(())
                }
                "animations.patchLeaf" => {
                    animations::patch_leaf(
                        &api,
                        &mut st,
                        &mut fx,
                        args[0].as_str().unwrap(),
                        &arg(&args[1]),
                    )
                    .await;
                    Ok(())
                }
                "animations.reapplyForSpeed" => {
                    animations::reapply_for_speed(&api, &mut st, &mut fx).await;
                    Ok(())
                }
                other => {
                    let mut r = flow_desktop(other, &args, &api, &mut st, &mut fx).await;
                    if r.is_none() {
                        r = flow_net(other, &args, &api, &mut st, &mut fx).await;
                    }
                    if r.is_none() {
                        r = flow_devices(other, &args, &api, &mut st, &mut fx).await;
                    }
                    if r.is_none() {
                        r = flow_system(other, &args, &api, &mut st, &mut fx).await;
                    }
                    r.unwrap_or_else(|| {
                        panic!("no flow {other} in the Rust dispatch — add its arm")
                    })
                }
            };
            if let Err(e) = r {
                fx.errors.push(format!("throw: {e}"));
            }
        }
    });
    let l = &st.layout;
    json!({
        "calls": rec.calls().into_iter().map(|(c, a)| json!([c, a])).collect::<Vec<_>>(),
        "prefs": st.prefs,
        "layout": { "gapsIn": js::num_json(l.gaps_in), "gapsOut": js::num_json(l.gaps_out),
            "borderSize": js::num_json(l.border_size), "rounding": js::num_json(l.rounding),
            "mode": l.mode, "columnWidth": js::num_json(l.column_width) },
        "anim_json": st.anim.as_ref().map_or_else(|| "null".to_string(), |v| v.stringify(0)),
        "toasts": fx.said.iter().map(|t| json!({ "message": t.message, "tone": t.tone.name() })).collect::<Vec<_>>(),
        "errors": fx.errors,
    })
}

/// What the Rust answers a case, as the JSON text run.mjs would print.
fn rust(case: &Value) -> String {
    if let Some(f) = case["fn"].as_str() {
        let args = case["args"].as_array().cloned().unwrap_or_default();
        return call(f, &args).stringify(0);
    }
    if let Some(k) = case["const"].as_str() {
        return constant(k).stringify(0);
    }
    if let Some(q) = case["search"].as_str() {
        let r: Vec<Value> = search::find(q, 40)
            .iter()
            .map(|e| json!([e.key, e.place]))
            .collect();
        return Value::Array(r).to_string();
    }
    flows(case).to_string()
}

// ---------------------------------------------------------------------------
// The harness
// ---------------------------------------------------------------------------

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The old page's logic, while it is in the tree.
fn js_lib() -> Option<PathBuf> {
    let lib = here().join("../../src/lib");
    lib.join("hypr.js").is_file().then_some(lib)
}

/// The JavaScript's answers, live (`None` without node or src/lib).
fn run_node(cases: &[Value]) -> Option<Vec<(String, String)>> {
    let lib = js_lib()?;
    let mut child = Command::new("node")
        .arg(here().join("tests/parity/run.mjs"))
        .arg(&lib)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .ok()?;
    {
        use std::io::Write;
        let mut stdin = child.stdin.take().unwrap();
        stdin
            .write_all(Value::Array(cases.to_vec()).to_string().as_bytes())
            .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "run.mjs failed");
    let v: Value = serde_json::from_slice(&out.stdout).expect("run.mjs prints JSON");
    Some(
        v.as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r["name"].as_str().unwrap().to_string(),
                    r["json"].as_str().unwrap().to_string(),
                )
            })
            .collect(),
    )
}

fn expected_path() -> PathBuf {
    here().join("tests/parity/expected.json")
}

fn read_expected() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(expected_path()).unwrap_or_else(|_| "{}".into());
    let v: Value = serde_json::from_str(&text).expect("expected.json is JSON");
    v.as_object()
        .map(|o| {
            o.iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// Null-valued keys out (JavaScript's `undefined` never reached the bridge;
/// the Rust json! writes `None` as null) — what both sides sent is the same.
fn strip_nulls(v: &mut Value) {
    match v {
        Value::Object(o) => {
            o.retain(|_, x| !x.is_null());
            o.values_mut().for_each(strip_nulls);
        }
        Value::Array(a) => a.iter_mut().for_each(strip_nulls),
        _ => {}
    }
}

#[test]
fn rust_matches_the_old_javascript() {
    let cases = cases();
    let names: Vec<String> = cases
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect();
    let mut seen = std::collections::HashSet::new();
    for n in &names {
        assert!(seen.insert(n), "case {n} twice");
    }
    // the search cases carry the rows the Rust index has (run.mjs filters the
    // JavaScript's to them)
    let keep: Vec<String> = search::index().iter().map(|e| e.key.clone()).collect();
    let cases: Vec<Value> = cases
        .into_iter()
        .map(|mut c| {
            if c.get("search").is_some() {
                c["keep"] = json!(keep);
            }
            c
        })
        .collect();

    let live = run_node(&cases);
    let mut expected = read_expected();
    match &live {
        Some(js) if std::env::var_os("PARITY_UPDATE").is_some() => {
            let o: serde_json::Map<String, Value> = js
                .iter()
                .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                .collect();
            let text = serde_json::to_string_pretty(&Value::Object(o)).unwrap() + "\n";
            std::fs::write(expected_path(), text).unwrap();
            expected = js.clone();
        }
        Some(js) => {
            let stale: Vec<&String> = js
                .iter()
                .filter(|(k, v)| expected.iter().find(|(e, _)| e == k).map(|(_, ev)| ev) != Some(v))
                .map(|(k, _)| k)
                .collect();
            assert!(
                stale.is_empty(),
                "tests/parity/expected.json is behind the JavaScript for {} cases (first: {:?}) — run \
                 PARITY_UPDATE=1 cargo test -p settings-core --test hypr_parity",
                stale.len(),
                stale.first()
            );
        }
        None => eprintln!("hypr_parity: no node or no src/lib — holding the Rust to expected.json"),
    }
    let truth = live.unwrap_or(expected);

    let mut failures = Vec::new();
    for case in &cases {
        let name = case["name"].as_str().unwrap();
        let Some((_, js)) = truth.iter().find(|(n, _)| n == name) else {
            failures.push(format!(
                "{name}: no JavaScript answer (PARITY_UPDATE=1 with node)"
            ));
            continue;
        };
        let ours = rust(case);
        let same = if case.get("steps").is_some() {
            let (mut a, mut b): (Value, Value) = (
                serde_json::from_str(js).unwrap(),
                serde_json::from_str(&ours).unwrap(),
            );
            strip_nulls(&mut a);
            strip_nulls(&mut b);
            a == b
        } else {
            *js == ours
        };
        if !same {
            failures.push(format!("{name}:\n  js:   {js}\n  rust: {ours}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}
