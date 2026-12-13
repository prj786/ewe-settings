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

pub mod animations;
pub mod apps;
pub mod displays;
pub mod idle;
pub mod input;
pub mod rules;
pub mod shortcuts;
pub mod wallpapers;

/// `luaEsc(s)`: backslashes, then double quotes.
pub fn lua_esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// `boolLua(b)`.
pub fn bool_lua(b: bool) -> &'static str {
    if b {
        "true"
    } else {
        "false"
    }
}

/// `hex6(c)`: the first `#` goes; an 8-digit `aarrggbb` loses its alpha.
pub fn hex6(c: &str) -> String {
    let s = c.replacen('#', "", 1);
    // JavaScript's length counts UTF-16 units; a colour is ASCII
    if s.encode_utf16().count() == 8 {
        let units: Vec<u16> = s.encode_utf16().skip(2).collect();
        String::from_utf16_lossy(&units)
    } else {
        s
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
        assert_eq!(hex6("##ab"), "#ab");
        assert_eq!(bool_lua(true), "true");
    }
}
