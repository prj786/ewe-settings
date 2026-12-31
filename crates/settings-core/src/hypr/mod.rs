//! `src/lib/hypr.js` in Rust: the pure generation and parsing logic, "ported
//! line-for-line from the shell's Settings.qml + HyprMon.qml so both writers
//! emit byte-identical files". Nothing here touches the system.
//!
//! The port is held to the JavaScript by `tests/hypr_parity.rs`, which runs
//! the old `hypr.js` under node and the Rust on the same inputs and compares
//! the output byte for byte (`tests/parity/README.md`: how to add a case).
//!
//! One module per part of hypr.js; the phase-2 slices port theirs:
//!
//! | module | hypr.js | who |
//! |---|---|---|
//! | (here) | `luaEsc`, `boolLua`, `hex6` | phase 1 |
//! | [`animations`] | `ANIM_*`, `mergeAnimState`, `animPresetMatch`, `animationsLuaLines/Text`, `animLuaLines` | phase 1 (Look) |
//! | [`wallpapers`] | `isVideo`, `isGif`, `parseWallpapersConf`, `wallpapersConfText` | phase 1 (Look) |
//! | [`displays`] | `specFromMonitor` … `monitorsLuaText`, `verifyAgainst`, scales | desktop |
//! | [`rules`] | `regexEsc`, `windowRulesLuaText` | desktop |
//! | [`shortcuts`] | `shortcutsModel` | desktop |
//! | [`apps`] | `APP_CATS`, `cleanExec` | system (Default apps) and desktop (Startup apps) |
//! | [`input`] | `INPUT_*`, `parseInputBlocks`, `inputLua`, `deviceLua`, `KB_*`, `GRP_OPTIONS` | devices |
//! | [`idle`] | `hypridleConfText`, `idlePolicyText` | devices (Screensaver) |
//!
//! Numbers in generated text go through [`crate::js::num`] (a template
//! literal's `${x}`) and [`crate::js::to_fixed`]; strings through
//! [`lua_esc`]. Never `format!("{}", f64)` — `1.0` would print as `1` there
//! too, but `0.1 + 0.2` and the exponent forms would not match.
//!
//! **What a page holds may come from another computer.** ewe.conf syncs, the
//! JSON files the pages read are made from it, and Hyprland RUNS this text: a
//! `sensitivity` of `0 }) hl.dispatch(…` was code on every signed-in computer
//! (2026-12-31). So a value out of a file is written as a number only through
//! [`lua_num`], as a string only through [`lua_esc`], and a name (a curve, a
//! mode) only when it is a known one. Good values print as they always did;
//! where that parts from hypr.js, `tests/hypr_parity.rs` lists it (`SAFER`).

pub mod animations;
pub mod apps;
pub mod displays;
pub mod idle;
pub mod input;
pub mod rules;
pub mod shortcuts;
pub mod wallpapers;

use crate::js::Val;

/// `luaEsc(s)`, as the shell's HyprMon.qml has it: no control characters (a
/// line break ends a Lua string, and with it the statement), backslashes,
/// then double quotes.
pub fn lua_esc(s: &str) -> String {
    s.replace(|c: char| c.is_ascii_control(), "")
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

/// `luaNum(v, dflt)`, the shell's: what `Number(v)` makes of a value when
/// that is a finite number, else the default. Never the text that stood in
/// the file.
pub fn lua_num(v: Option<&Val>, default: f64) -> f64 {
    match v {
        None | Some(Val::Null) => default,
        Some(Val::Str(s)) if s.is_empty() => default,
        Some(v) => finite(v.to_number(), default),
    }
}

/// `x`, or the default when it is NaN or infinite (neither is Lua).
pub fn finite(x: f64, default: f64) -> f64 {
    if x.is_finite() {
        x
    } else {
        default
    }
}

/// `boolLua(b)`.
pub fn bool_lua(b: bool) -> &'static str {
    if b {
        "true"
    } else {
        "false"
    }
}

/// ewe's own accent: what a colour that is none becomes (ewe-conf's `_hex6`).
const GOLD: &str = "eeb407";

/// `hex6(c)`: the first `#` goes; an 8-digit `aarrggbb` loses its alpha.
/// Six hex digits come out, whatever went in.
pub fn hex6(c: &str) -> String {
    let s = c.replacen('#', "", 1);
    if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return GOLD.into();
    }
    match s.len() {
        6 => s,
        8 => s[2..].into(),
        _ => GOLD.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers() {
        assert_eq!(lua_esc(r#"a\b"c"#), r#"a\\b\"c"#);
        assert_eq!(hex6("#3584e4"), "3584e4");
        assert_eq!(hex6("#ff3584e4"), "3584e4");
        assert_eq!(hex6("3584e4"), "3584e4");
        assert_eq!(bool_lua(true), "true");
    }

    #[test]
    fn a_colour_is_six_hex_digits_or_ewes_own() {
        for c in [
            "",
            "##ab",
            "#fff",
            "#3584e4ff0",
            "ff)\" }",
            "გგგგგგ",
            "00000\n",
        ] {
            assert_eq!(hex6(c), GOLD, "{c:?}");
        }
    }

    #[test]
    fn no_control_character_reaches_a_lua_string() {
        assert_eq!(lua_esc("a\nb\rc\0d\te\u{1b}f\u{7f}g"), "abcdefg");
        assert_eq!(lua_esc("\\\n\""), r#"\\\""#);
        // letters outside ASCII are text, not control characters
        assert_eq!(lua_esc("ქართული 😀"), "ქართული 😀");
    }

    #[test]
    fn a_number_is_a_number_or_the_default() {
        let n = |v: serde_json::Value| lua_num(Some(&Val::from_value(&v)), 7.0);
        assert_eq!(n(serde_json::json!(0.5)), 0.5);
        assert_eq!(n(serde_json::json!("12")), 12.0);
        assert_eq!(n(serde_json::json!(0)), 0.0);
        for v in [
            serde_json::json!("1 }) hl.dispatch(hl.dsp.exec_cmd(\"x\")) --"),
            serde_json::json!("1\nos.execute('x')"),
            serde_json::json!("Infinity"),
            serde_json::json!("nan"),
            serde_json::json!(""),
            serde_json::json!(null),
            serde_json::json!({ "a": 1 }),
            serde_json::json!([1, 2]),
        ] {
            assert_eq!(n(v.clone()), 7.0, "{v}");
        }
        assert_eq!(lua_num(None, 7.0), 7.0);
        assert_eq!(finite(f64::NAN, 1.0), 1.0);
        assert_eq!(finite(f64::NEG_INFINITY, 1.0), 1.0);
    }
}
