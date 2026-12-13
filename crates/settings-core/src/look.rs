//! The Look group's pure logic: `stores.js` (the effective accent, the theme
//! key), `theme.js` (what `ewe-theme show` answers), and the rules the
//! Appearance, Accessibility and Accent picker pages computed in their
//! `<script>`s — Glass, the solid modes, the accent's moved roles, a
//! swatch's ink.
//!
//! The page shows what `ewe-theme show` last built from (`theme.input`,
//! `theme.accessibility`, `theme.accent_presets`), never a copy of its own:
//! every write is followed by a fresh `show`.

use serde_json::Value;

use crate::js::{self, Val};

/// `effectiveAccent`: the accent the person picked; "" when they never did
/// (the default accent then stands instead of an invented colour).
pub fn effective_accent(prefs: &Value) -> String {
    match prefs.get("accent").map(Val::from_value) {
        Some(v) if v.truthy() => v.to_js_string(),
        _ => String::new(),
    }
}

/// `themeKey`: everything `ewe-theme` derives the token set from, as one
/// string — the look is fetched again whenever it moves.
pub fn theme_key(prefs: &Value) -> String {
    let s = |k: &str| match prefs.get(k).map(Val::from_value) {
        Some(v) if v.truthy() => v.to_js_string(),
        _ => String::new(),
    };
    let tint = match prefs.get("neutralTint") {
        None => String::new(),
        Some(v) => Val::from_value(v).to_js_string(),
    };
    [
        s("accent"),
        s("themeCorner"),
        s("themeDensity"),
        s("themeStroke"),
        tint,
    ]
    .join("|")
}

/// Appearance's `truthy`: the same reading as ewe-theme / ewe-conf
/// (`_truthy` / `_on`). A missing key reads as "undefined": false.
pub fn conf_truthy(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(true)) => true,
        None => false,
        Some(v) => {
            let s = js::lower(js::trim(&Val::from_value(v).to_js_string()));
            !["0", "0.0", "false", "no", "off", "", "undefined", "null"].contains(&s.as_str())
        }
    }
}

/// Accessibility's `truthy`: `true` or the string "true".
pub fn a11y_truthy(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(true)) => true,
        None => false,
        Some(v) => js::lower(&Val::from_value(v).to_js_string()) == "true",
    }
}

/// `theme.input` (what ewe-theme built from: scheme, accent, presets, Glass…).
pub fn input(theme: Option<&Value>) -> Value {
    theme
        .and_then(|t| t.get("input"))
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or(Value::Object(Default::default()))
}

/// `theme.accessibility`.
pub fn accessibility(theme: Option<&Value>) -> Value {
    theme
        .and_then(|t| t.get("accessibility"))
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or(Value::Object(Default::default()))
}

/// One accent preset (`theme.accent_presets[]`: `{ name, hex, ink? }`).
#[derive(Debug, Clone, PartialEq)]
pub struct AccentPreset {
    pub name: String,
    pub hex: String,
    /// The generator's ink for the check (black or white); computed when absent.
    pub ink: Option<String>,
}

/// `theme.accent_presets`, or none (an older ewe: only the custom swatch).
pub fn accent_presets(theme: Option<&Value>) -> Vec<AccentPreset> {
    let Some(list) = theme
        .and_then(|t| t.get("accent_presets"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    list.iter()
        .map(|p| AccentPreset {
            name: p
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            hex: p
                .get("hex")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            ink: p
                .get("ink")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(String::from),
        })
        .collect()
}

/// The ink a swatch's check is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    /// `var(--black)`.
    Black,
    /// `var(--neutral-0)`.
    White,
}

/// AccentPicker's `ink(hex)`: the ink with more contrast on this colour
/// (relative luminance, WCAG); black for anything that is not a hex colour.
pub fn ink(hex: &str) -> Ink {
    let h = hex.replacen('#', "", 1);
    if h.chars().count() < 6 {
        return Ink::Black;
    }
    let lin = |i: usize| {
        let c = js::parse_int(&format!("0x{}", h.get(i..i + 2).unwrap_or("")));
        let c = if c.is_nan() { 0.0 } else { c } / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let l = 0.2126 * lin(0) + 0.7152 * lin(2) + 0.0722 * lin(4);
    if (l + 0.05) / 0.05 > 1.05 / (l + 0.05) {
        Ink::Black
    } else {
        Ink::White
    }
}

/// The Glass preset's opacity (`opacity-glass`).
pub const GLASS: f64 = 80.0;
/// Below this ewe-conf turns the bar's blur off (`BAR_BLUR_MIN`): the slider
/// starts here instead of offering a Glass that does nothing Glass does.
pub const GLASS_MIN: f64 = 10.0;

/// `glassPct`: the bar opacity, 100 = Glass off.
pub fn glass_pct(input: &Value) -> f64 {
    let v = match input.get("bar_opacity") {
        None | Some(Value::Null) => 100.0,
        Some(v) => Val::from_value(v).to_number(),
    };
    js::round(v)
}

/// What the Glass switch writes (`toggleGlass`): off is 100; on returns to
/// the last opacity the person chose (`last`, remembered on this machine),
/// else 80, never below the blur's floor or at 100.
pub fn toggle_glass(glass_pct: f64, last: Option<f64>) -> f64 {
    if glass_pct < 100.0 {
        return 100.0;
    }
    let last = last.filter(|v| *v != 0.0 && !v.is_nan()).unwrap_or(GLASS);
    99f64.min(GLASS_MIN.max(js::round(last)))
}

/// Whether an opacity is one to remember for the switch (`GLASS_MIN` … 99).
pub fn remembers(glass_pct: f64) -> bool {
    (GLASS_MIN..100.0).contains(&glass_pct)
}

/// The opacity slider's write on release: `Math.min(99, Math.round(v))`.
pub fn glass_write(v: f64) -> f64 {
    99f64.min(js::round(v))
}

/// `windowsSolid`: Reduce transparency makes every window solid too.
pub fn windows_solid(input: &Value) -> bool {
    conf_truthy(input.get("reduce_transparency"))
}

/// `solidBy`: the mode that keeps the bar and the dock solid, or "".
pub fn solid_by(input: &Value) -> &'static str {
    if windows_solid(input) {
        "Reduce transparency"
    } else if conf_truthy(input.get("increase_contrast")) {
        "Increase contrast"
    } else {
        ""
    }
}

/// The Corners segment's value (`"round"` reads as large; medium by default).
pub fn corner(input: &Value) -> String {
    match input.get("corner").map(Val::from_value) {
        Some(Val::Str(s)) if s == "round" => "large".into(),
        Some(v) if v.truthy() => v.to_js_string(),
        _ => "medium".into(),
    }
}

/// `input[key] || fallback` as a string.
pub fn input_or(input: &Value, key: &str, fallback: &str) -> String {
    match input.get(key).map(Val::from_value) {
        Some(v) if v.truthy() => v.to_js_string(),
        _ => fallback.into(),
    }
}

/// The accent shown: `String(input.accent || currentScheme.accent ||
/// accentDefault()).toLowerCase()`.
pub fn accent_value(input: &Value, scheme_accent: Option<&str>, default_accent: &str) -> String {
    let from_input = input
        .get("accent")
        .map(Val::from_value)
        .filter(Val::truthy)
        .map(|v| v.to_js_string());
    let pick = from_input
        .or_else(|| scheme_accent.filter(|s| !s.is_empty()).map(String::from))
        .unwrap_or_else(|| default_accent.to_string());
    js::lower(&pick)
}

/// The accent roles the generator may move to keep contrast, in words.
pub const ROLE_WORDS: [(&str, &str); 6] = [
    ("accent-text", "accent text"),
    ("focus-ring", "the focus ring"),
    ("on-accent", "text on the accent"),
    ("accent-hover", "the hover color"),
    ("accent-pressed", "the pressed color"),
    ("glass-accent", "the Glass tint"),
];

/// The Accent color group's note: "Adjusted to stay readable: …." for the
/// accent roles the current scheme's `adjusted` list moved; `None` for none.
pub fn accent_moves_text(adjusted_roles: &[String]) -> Option<String> {
    let words: Vec<&str> = adjusted_roles
        .iter()
        .filter_map(|r| ROLE_WORDS.iter().find(|(k, _)| k == r).map(|(_, w)| *w))
        .collect();
    (!words.is_empty()).then(|| format!("Adjusted to stay readable: {}.", words.join(", ")))
}

/// SchemeCard's tooltip for the Adjusted badge: "Two colors were nudged to
/// keep text readable." (the roles counted once each).
pub fn adjusted_text(moved: usize) -> String {
    const COUNT: [&str; 11] = [
        "No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten",
    ];
    let n = COUNT
        .get(moved)
        .map_or_else(|| moved.to_string(), |s| s.to_string());
    format!(
        "{n} {} nudged to keep text readable.",
        if moved == 1 {
            "color was"
        } else {
            "colors were"
        }
    )
}

/// The roles a scheme's `adjusted` list names, each once, in order.
pub fn moved_roles(adjusted: &[Value]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for a in adjusted {
        if let Some(r) = a.get("role").map(Val::from_value) {
            let r = r.to_js_string();
            if !out.contains(&r) {
                out.push(r);
            }
        }
    }
    out
}

/// The Wallpaper page's Fit hint (`fitHint[mode]`).
pub fn fit_hint(mode: &str) -> &'static str {
    match mode {
        "fill" => "Covers the screen, cropping the edges",
        "fit" => "Shows the whole picture, with bars if needed",
        "center" => "At its own size, in the middle",
        "tile" => "Repeated across the screen",
        _ => "",
    }
}

/// A folder by its name, not its path (`dir.replace(/\/+$/, "").split("/").pop()`).
pub fn folder_name(dir: &str) -> String {
    dir.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_string()
}

/// What `wallpaper.sh --backend` says: `img=<x> video=<y>` (`none` = none);
/// `/img=(\S+)\s+video=(\S+)/` as the page matched it.
pub fn wallpaper_backends(out: &str) -> (String, String) {
    let run = |s: &str, space: bool| -> usize {
        s.chars()
            .take_while(|c| js::is_space(*c) == space)
            .map(char::len_utf8)
            .sum()
    };
    let mut from = 0;
    while let Some(at) = out[from..].find("img=") {
        let rest = &out[from + at + 4..];
        let i_len = run(rest, false);
        let after = &rest[i_len..];
        let ws = run(after, true);
        if i_len > 0 && ws > 0 {
            if let Some(v) = after[ws..].strip_prefix("video=") {
                let v_len = run(v, false);
                if v_len > 0 {
                    let none = |x: &str| {
                        if x == "none" {
                            String::new()
                        } else {
                            x.to_string()
                        }
                    };
                    return (none(&rest[..i_len]), none(&v[..v_len]));
                }
            }
        }
        from += at + 1;
    }
    (String::new(), String::new())
}

/// What `wallpaper.sh --reapply` said, for the page: the first `error:` line
/// for the banner, else the first line (a `note:`) or "Wallpaper applied".
pub fn reapply_outcome(out: &str) -> Result<String, String> {
    let out = js::trim(out);
    if out.contains("error:") {
        let line = out.split('\n').find(|l| l.contains("error:")).unwrap_or("");
        let line = line
            .strip_prefix("error:")
            .map_or(line, |l| l.trim_start_matches(js::is_space));
        return Err(line.to_string());
    }
    if out.is_empty() {
        return Ok("Wallpaper applied".into());
    }
    let first = out.split('\n').next().unwrap_or("");
    Ok(first
        .strip_prefix("note:")
        .map_or(first, |l| l.trim_start_matches(js::is_space))
        .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn accent_and_key() {
        assert_eq!(effective_accent(&json!({})), "");
        assert_eq!(effective_accent(&json!({ "accent": "#eeb407" })), "#eeb407");
        assert_eq!(
            theme_key(&json!({ "accent": "#a", "neutralTint": 0 })),
            "#a||||0"
        );
        assert_eq!(
            accent_value(&json!({}), Some("#ABCDEF"), "#3584e4"),
            "#abcdef"
        );
        assert_eq!(
            accent_value(&json!({ "accent": "#EEB407" }), Some("#abcdef"), ""),
            "#eeb407"
        );
    }

    #[test]
    fn truthiness_as_ewe_conf_reads_it() {
        assert!(conf_truthy(Some(&json!(true))));
        assert!(conf_truthy(Some(&json!("yes"))));
        assert!(!conf_truthy(Some(&json!(" Off "))));
        assert!(!conf_truthy(Some(&json!(0))));
        assert!(!conf_truthy(None));
        assert!(a11y_truthy(Some(&json!("TRUE"))));
        assert!(!a11y_truthy(Some(&json!(1))));
    }

    #[test]
    fn glass() {
        assert_eq!(glass_pct(&json!({})), 100.0);
        assert_eq!(glass_pct(&json!({ "bar_opacity": 79.6 })), 80.0);
        assert_eq!(toggle_glass(85.0, None), 100.0);
        assert_eq!(toggle_glass(100.0, None), 80.0);
        assert_eq!(toggle_glass(100.0, Some(4.0)), 10.0);
        assert_eq!(toggle_glass(100.0, Some(100.0)), 99.0);
        assert_eq!(glass_write(99.6), 99.0);
        assert_eq!(
            solid_by(&json!({ "increase_contrast": "true" })),
            "Increase contrast"
        );
        assert_eq!(
            solid_by(&json!({ "increase_contrast": true, "reduce_transparency": 1 })),
            "Reduce transparency"
        );
    }

    #[test]
    fn swatch_ink_and_words() {
        assert_eq!(ink("#eeb407"), Ink::Black);
        assert_eq!(ink("#1c71d8"), Ink::White);
        assert_eq!(ink("#abc"), Ink::Black);
        assert_eq!(
            adjusted_text(1),
            "One color was nudged to keep text readable."
        );
        assert_eq!(
            adjusted_text(2),
            "Two colors were nudged to keep text readable."
        );
        assert_eq!(
            accent_moves_text(&[
                "accent-text".into(),
                "surface-base".into(),
                "on-accent".into()
            ])
            .as_deref(),
            Some("Adjusted to stay readable: accent text, text on the accent.")
        );
        assert_eq!(accent_moves_text(&[]), None);
    }

    #[test]
    fn wallpaper_words() {
        assert_eq!(
            wallpaper_backends("img=awww video=mpvpaper\n"),
            ("awww".into(), "mpvpaper".into())
        );
        assert_eq!(
            wallpaper_backends("img=swaybg video=none"),
            ("swaybg".into(), String::new())
        );
        assert_eq!(
            wallpaper_backends("nothing"),
            (String::new(), String::new())
        );
        assert_eq!(reapply_outcome(""), Ok("Wallpaper applied".into()));
        assert_eq!(
            reapply_outcome("note: GIF stays still\nmore"),
            Ok("GIF stays still".into())
        );
        assert_eq!(
            reapply_outcome("x\nerror: no such file\n"),
            Err("no such file".into())
        );
        assert_eq!(
            folder_name("/usr/share/ewe/system/branding/wallpapers/"),
            "wallpapers"
        );
        assert_eq!(
            fit_hint("fit"),
            "Shows the whole picture, with bars if needed"
        );
    }
}
