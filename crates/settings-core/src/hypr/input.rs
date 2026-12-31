//! hypr.js, the input part (Keyboard and mouse): `INPUT_DEFAULTS`,
//! `INPUT_OPTIONS`, `parseInputBlocks` (hyprctl's `--batch getoption`
//! answer: `int:`, `float:`, `bool:`, `str:` with `[[EMPTY]]`), `inputLua`,
//! `deviceLua`, `isTouchpadName`, `KB_VARIANTS`, `GRP_OPTIONS`,
//! `KB_PRESETS`, `kbActiveList` — and the little logic Input.svelte keeps
//! beside them (the layout list as `kb_layout`/`kb_variant`, the `grp:`
//! token of `kb_options`, the variants and names a layout row offers, the
//! Add a keyboard layout list).
//!
//! The input object is a [`Val`]: the page holds whatever hyprctl answered
//! (`int: 1` for a switch is the number 1, and `inputLua` prints it as
//! `true` through `boolLua`), so the types stay JavaScript's. Numbers go
//! through [`crate::js::parse_int`] / [`crate::js::parse_float`]; the batch
//! answer splits on `/\n\s*\n/` as [`crate::overrides::split_blocks`] does.
//! `tests/hypr_parity.rs` holds all of it to hypr.js byte for byte, but for
//! a number that is none: input-devices.json is made from the synced ewe.conf,
//! and its text was live Lua ([`super::lua_num`]).

use serde_json::Value;

use super::{bool_lua, lua_esc, lua_num};
use crate::js::{self, Val};

/// `INPUT_DEFAULTS`, in hypr.js' key order.
pub fn input_defaults() -> Val {
    Val::from_pairs([
        ("kb_layout", Val::from("us")),
        ("kb_variant", Val::from("")),
        ("kb_options", Val::from("")),
        ("repeat_rate", Val::Num(25.0)),
        ("repeat_delay", Val::Num(600.0)),
        ("numlock_by_default", Val::Bool(false)),
        ("sensitivity", Val::Num(0.0)),
        ("accel_profile", Val::from("")),
        ("natural_scroll", Val::Bool(false)),
        ("left_handed", Val::Bool(false)),
        ("scroll_factor", Val::Num(1.0)),
        ("tp_natural_scroll", Val::Bool(true)),
        ("tp_tap", Val::Bool(true)),
        ("tp_dwt", Val::Bool(true)),
        ("tp_clickfinger", Val::Bool(false)),
        ("tp_scroll_factor", Val::Num(1.0)),
        ("tp_mbe", Val::Bool(false)),
        ("tp_drag_lock", Val::Bool(false)),
        ("tp_tap_drag", Val::Bool(true)),
    ])
}

/// `INPUT_OPTIONS`: [hyprland option under `input:`, our key] — the order
/// matters: the `--batch` reply's blocks come back in command order.
pub const INPUT_OPTIONS: [(&str, &str); 19] = [
    ("kb_layout", "kb_layout"),
    ("kb_variant", "kb_variant"),
    ("kb_options", "kb_options"),
    ("repeat_rate", "repeat_rate"),
    ("repeat_delay", "repeat_delay"),
    ("numlock_by_default", "numlock_by_default"),
    ("sensitivity", "sensitivity"),
    ("accel_profile", "accel_profile"),
    ("natural_scroll", "natural_scroll"),
    ("left_handed", "left_handed"),
    ("scroll_factor", "scroll_factor"),
    ("touchpad:natural_scroll", "tp_natural_scroll"),
    ("touchpad:tap-to-click", "tp_tap"),
    ("touchpad:disable_while_typing", "tp_dwt"),
    ("touchpad:clickfinger_behavior", "tp_clickfinger"),
    ("touchpad:scroll_factor", "tp_scroll_factor"),
    ("touchpad:middle_button_emulation", "tp_mbe"),
    ("touchpad:drag_lock", "tp_drag_lock"),
    ("touchpad:tap-and-drag", "tp_tap_drag"),
];

/// The `hyprctl --batch` the page reads the input settings with
/// (`INPUT_OPTIONS.map((o) => "getoption input:" + o[0]).join("; ")`).
pub fn input_query() -> String {
    INPUT_OPTIONS
        .iter()
        .map(|(o, _)| format!("getoption input:{o}"))
        .collect::<Vec<_>>()
        .join("; ")
}

/// A line terminator to `.` (it matches none of them).
fn line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `line.match(/^(int|float|bool|str):\s?(.*)$/)`: the type and the value.
fn typed(line: &str) -> Option<(&str, &str)> {
    let (kind, rest) = line.split_once(':')?;
    if !matches!(kind, "int" | "float" | "bool" | "str") {
        return None;
    }
    // `\s?` is greedy: one white space taken when the rest still matches
    // `.*$` after it (no line terminator), else none
    let tail = match rest.chars().next() {
        Some(c) if js::is_space(c) => &rest[c.len_utf8()..],
        _ => rest,
    };
    (!tail.chars().any(line_terminator)).then_some((kind, tail))
}

/// `parseInputBlocks(text, current)`: hyprctl's batch answer over the
/// current values; a block that does not parse (or a NaN) keeps the value.
pub fn parse_input_blocks(text: &str, current: &Val) -> Val {
    let blocks = crate::overrides::split_blocks(text);
    let mut p = Val::spread(&[current]);
    for (i, block) in blocks.iter().enumerate().take(INPUT_OPTIONS.len()) {
        let first = block.split('\n').next().unwrap_or("");
        let Some((kind, raw)) = typed(first) else {
            continue;
        };
        let v = match kind {
            "int" => Val::Num(js::parse_int(raw)),
            "float" => Val::Num(js::parse_float(raw)),
            "bool" => {
                let b = js::trim(raw);
                Val::Bool(b == "true" || b == "1")
            }
            _ => Val::from(if raw == "[[EMPTY]]" { "" } else { raw }),
        };
        if matches!(v, Val::Num(n) if n.is_nan()) {
            continue;
        }
        p.set(INPUT_OPTIONS[i].1, v);
    }
    p
}

/// `${p.key}` in a template literal.
fn t(p: &Val, key: &str) -> String {
    js::string_of(p.get(key))
}

/// `luaEsc(p.key)`.
fn esc(p: &Val, key: &str) -> String {
    lua_esc(&t(p, key))
}

/// `p.key` as a number, the field's default when it is none.
fn n(p: &Val, key: &str, default: f64) -> String {
    js::num(lua_num(p.get(key), default))
}

/// `boolLua(p.key)`.
fn b(p: &Val, key: &str) -> &'static str {
    bool_lua(js::truthy_of(p.get(key)))
}

/// `inputLua(p)`: the whole `input` block as one live `hl.config` statement.
pub fn input_lua(p: &Val) -> String {
    let mut s = format!(
        "hl.config({{ input = {{ kb_layout = \"{}\", kb_variant = \"{}\", kb_options = \"{}\"",
        esc(p, "kb_layout"),
        esc(p, "kb_variant"),
        esc(p, "kb_options")
    );
    s += &format!(
        ", repeat_rate = {}, repeat_delay = {}",
        n(p, "repeat_rate", 25.0),
        n(p, "repeat_delay", 600.0)
    );
    s += &format!(", numlock_by_default = {}", b(p, "numlock_by_default"));
    s += &format!(", sensitivity = {}", n(p, "sensitivity", 0.0));
    // `p.accel_profile !== ""`: anything but the empty string is written
    if !matches!(p.get("accel_profile"), Some(Val::Str(a)) if a.is_empty()) {
        s += &format!(", accel_profile = \"{}\"", esc(p, "accel_profile"));
    }
    s += &format!(
        ", natural_scroll = {}, left_handed = {}",
        b(p, "natural_scroll"),
        b(p, "left_handed")
    );
    s += &format!(", scroll_factor = {}", n(p, "scroll_factor", 1.0));
    s += &format!(
        ", touchpad = {{ natural_scroll = {}, tap_to_click = {}",
        b(p, "tp_natural_scroll"),
        b(p, "tp_tap")
    );
    s += &format!(
        ", disable_while_typing = {}, clickfinger_behavior = {}",
        b(p, "tp_dwt"),
        b(p, "tp_clickfinger")
    );
    s += &format!(
        ", scroll_factor = {}, middle_button_emulation = {}",
        n(p, "tp_scroll_factor", 1.0),
        b(p, "tp_mbe")
    );
    s += &format!(
        ", drag_lock = {}, tap_and_drag = {} }} }} }})",
        b(p, "tp_drag_lock"),
        b(p, "tp_tap_drag")
    );
    s
}

/// `deviceLua(name, o)`: one device's overrides (only the keys it has).
pub fn device_lua(name: &str, o: &Val) -> String {
    let mut l = format!("hl.device({{ name = \"{}\"", lua_esc(name));
    // `o.x !== undefined`: a key that is there, null included
    if o.get("sensitivity").is_some() {
        l += &format!(", sensitivity = {}", n(o, "sensitivity", 0.0));
    }
    if o.get("natural_scroll").is_some() {
        l += &format!(", natural_scroll = {}", b(o, "natural_scroll"));
    }
    if o.get("left_handed").is_some() {
        l += &format!(", left_handed = {}", b(o, "left_handed"));
    }
    match o.get("accel_profile") {
        None => {}
        Some(Val::Str(a)) if a.is_empty() => {}
        Some(_) => l += &format!(", accel_profile = \"{}\"", esc(o, "accel_profile")),
    }
    l + " })"
}

/// `isTouchpadName(n)`: `/touchpad|glidepoint|bcm5974|trackpad/i` (ASCII
/// case only, as a regex without the `u` flag folds).
pub fn is_touchpad_name(n: &str) -> bool {
    let n = n.to_ascii_lowercase();
    ["touchpad", "glidepoint", "bcm5974", "trackpad"]
        .iter()
        .any(|w| n.contains(w))
}

/// `KB_VARIANTS`: curated XKB variants per layout ("" = the default).
pub const KB_VARIANTS: [(&str, &[&str]); 49] = [
    ("us", &["", "intl", "dvorak", "colemak", "mac"]),
    ("gb", &["", "extd", "intl", "dvorak", "mac"]),
    ("ge", &["", "qwerty", "mess", "ru"]),
    ("ru", &["", "phonetic", "typewriter", "mac"]),
    ("ua", &["", "phonetic", "typewriter"]),
    ("de", &["", "nodeadkeys", "neo", "mac"]),
    ("at", &["", "nodeadkeys"]),
    ("ch", &["", "de_nodeadkeys", "fr"]),
    ("fr", &["", "bepo", "oss", "mac"]),
    ("be", &["", "oss"]),
    ("ca", &["", "fr", "multix", "eng"]),
    ("es", &["", "nodeadkeys", "winkeys", "mac"]),
    ("latam", &["", "nodeadkeys"]),
    ("it", &["", "nodeadkeys", "mac"]),
    ("pt", &["", "nodeadkeys", "mac"]),
    ("br", &["", "nodeadkeys", "thinkpad"]),
    ("nl", &["", "mac"]),
    ("tr", &["", "f", "alt"]),
    ("gr", &["", "polytonic", "extended"]),
    ("pl", &["", "qwertz", "dvorak"]),
    ("cz", &["", "qwerty", "qwerty_bksl"]),
    ("sk", &["", "qwerty"]),
    ("hu", &["", "standard", "nodeadkeys"]),
    ("ro", &["", "std"]),
    ("bg", &["", "phonetic", "bas_phonetic"]),
    ("se", &["", "nodeadkeys", "dvorak", "mac"]),
    ("no", &["", "nodeadkeys", "dvorak", "mac"]),
    ("fi", &["", "nodeadkeys", "mac"]),
    ("dk", &["", "nodeadkeys", "mac"]),
    ("is", &["", "mac"]),
    ("lt", &["", "std"]),
    ("lv", &["", "apostrophe"]),
    ("ee", &["", "nodeadkeys"]),
    ("rs", &["", "latin", "yz"]),
    ("hr", &["", "unicode"]),
    ("si", &[""]),
    ("by", &["", "latin"]),
    ("kz", &["", "latin"]),
    ("am", &["", "phonetic"]),
    ("az", &["", "cyrillic"]),
    ("il", &["", "phonetic", "biblical"]),
    ("ara", &["", "azerty", "qwerty"]),
    ("ir", &["", "pes_keypad"]),
    ("in", &["", "eng", "tam", "ben"]),
    ("jp", &["", "kana", "mac"]),
    ("kr", &["", "kr104"]),
    ("cn", &["", "altgr-pinyin"]),
    ("th", &["", "pat"]),
    ("vn", &[""]),
];

/// The curated variants of `code` (`KB_VARIANTS[code]`).
pub fn kb_variants(code: &str) -> Option<&'static [&'static str]> {
    KB_VARIANTS
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, v)| *v)
}

/// `GRP_OPTIONS`: the layout-switch shortcuts (`kb_options` `grp:*`), as
/// (label, value). Super+Space is the desktop's own bind and always works.
pub const GRP_OPTIONS: [(&str, &str); 6] = [
    ("Super+Space only", ""),
    ("Alt+Shift", "grp:alt_shift_toggle"),
    ("Ctrl+Alt", "grp:ctrl_alt_toggle"),
    ("Ctrl+Shift", "grp:ctrl_shift_toggle"),
    ("Win+Space", "grp:win_space_toggle"),
    ("Caps Lock", "grp:caps_toggle"),
];

/// `KB_PRESETS`: (code, name), what the page offers without the system's
/// XKB registry.
pub const KB_PRESETS: [(&str, &str); 49] = [
    ("us", "English (US)"),
    ("gb", "English (UK)"),
    ("ge", "Georgian"),
    ("ru", "Russian"),
    ("ua", "Ukrainian"),
    ("de", "German"),
    ("at", "German (Austria)"),
    ("ch", "Swiss"),
    ("fr", "French"),
    ("be", "Belgian"),
    ("ca", "French (Canada)"),
    ("es", "Spanish"),
    ("latam", "Spanish (Latin America)"),
    ("it", "Italian"),
    ("pt", "Portuguese"),
    ("br", "Portuguese (Brazil)"),
    ("nl", "Dutch"),
    ("tr", "Turkish"),
    ("gr", "Greek"),
    ("pl", "Polish"),
    ("cz", "Czech"),
    ("sk", "Slovak"),
    ("hu", "Hungarian"),
    ("ro", "Romanian"),
    ("bg", "Bulgarian"),
    ("se", "Swedish"),
    ("no", "Norwegian"),
    ("fi", "Finnish"),
    ("dk", "Danish"),
    ("is", "Icelandic"),
    ("lt", "Lithuanian"),
    ("lv", "Latvian"),
    ("ee", "Estonian"),
    ("rs", "Serbian"),
    ("hr", "Croatian"),
    ("si", "Slovenian"),
    ("by", "Belarusian"),
    ("kz", "Kazakh"),
    ("am", "Armenian"),
    ("az", "Azerbaijani"),
    ("il", "Hebrew"),
    ("ara", "Arabic"),
    ("ir", "Persian"),
    ("in", "Indian"),
    ("jp", "Japanese"),
    ("kr", "Korean"),
    ("cn", "Chinese"),
    ("th", "Thai"),
    ("vn", "Vietnamese"),
];

/// One active keyboard layout (`kbActiveList`'s `{ code, variant }`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KbLayout {
    pub code: String,
    pub variant: String,
}

/// `kbActiveList(inp)`: `kb_layout` and `kb_variant` are parallel lists.
pub fn kb_active_list(inp: &Val) -> Vec<KbLayout> {
    let layouts = t(inp, "kb_layout");
    let variants = t(inp, "kb_variant");
    let vars: Vec<&str> = variants.split(',').collect();
    layouts
        .split(',')
        .map(js::trim)
        .filter(|x| !x.is_empty())
        .enumerate()
        .map(|(i, c)| KbLayout {
            code: c.to_string(),
            variant: js::trim(vars.get(i).copied().unwrap_or("")).to_string(),
        })
        .collect()
}

/// `applyLayouts(list)`'s patch: `kb_layout` joined, and `kb_variant` joined
/// only when some layout has a variant (else ""). `None` for an empty list
/// (the page never writes one).
pub fn layouts_patch(list: &[KbLayout]) -> Option<Val> {
    if list.is_empty() {
        return None;
    }
    let any_var = list.iter().any(|l| !l.variant.is_empty());
    let join = |f: fn(&KbLayout) -> &str| list.iter().map(f).collect::<Vec<_>>().join(",");
    Some(Val::from_pairs([
        ("kb_layout", Val::from(join(|l| &l.code))),
        (
            "kb_variant",
            Val::from(if any_var {
                join(|l| &l.variant)
            } else {
                String::new()
            }),
        ),
    ]))
}

/// `String(inp.kb_options || "")`.
fn kb_options(inp: &Val) -> String {
    match inp.get("kb_options") {
        Some(v) if v.truthy() => v.to_js_string(),
        _ => String::new(),
    }
}

/// `kbOptToken(prefix)`: the `kb_options` token starting with `prefix`, "".
pub fn kb_opt_token(inp: &Val, prefix: &str) -> String {
    kb_options(inp)
        .split(',')
        .find(|t| t.starts_with(prefix))
        .unwrap_or("")
        .to_string()
}

/// `setKbOptPrefix(prefix, token)`'s new `kb_options`: every other token
/// kept, the one with `prefix` replaced by `token` (or dropped for "").
pub fn kb_opts_with(inp: &Val, prefix: &str, token: &str) -> String {
    let opts = kb_options(inp);
    let mut toks: Vec<&str> = opts
        .split(',')
        .filter(|t| !t.is_empty() && !t.starts_with(prefix))
        .collect();
    if !token.is_empty() {
        toks.push(token);
    }
    toks.join(",")
}

/// A layout the person can add: the system's XKB registry entry (`{c, n,
/// variants: [{c, n}]}`) or a curated preset (no variants).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    pub code: String,
    pub name: String,
    /// (code, name) — empty for a curated preset.
    pub variants: Vec<(String, String)>,
}

/// The layouts on offer: the registry when it answered with a non-empty
/// list (`Array.isArray(r) && r.length`), else `KB_PRESETS`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Presets {
    /// The system's registry (None: the curated presets stand in).
    pub registry: Option<Vec<Preset>>,
}

impl Presets {
    /// `xkb_registry`'s answer; anything but a non-empty array is "no
    /// registry".
    pub fn from_registry(v: &Value) -> Presets {
        let Some(a) = v.as_array().filter(|a| !a.is_empty()) else {
            return Presets::default();
        };
        let s = |v: &Value| {
            v.as_str()
                .map_or_else(|| Val::from_value(v).to_js_string(), String::from)
        };
        let list = a
            .iter()
            .map(|p| Preset {
                code: s(&p["c"]),
                name: s(&p["n"]),
                variants: p["variants"]
                    .as_array()
                    .map(|vs| vs.iter().map(|v| (s(&v["c"]), s(&v["n"]))).collect())
                    .unwrap_or_default(),
            })
            .collect();
        Presets {
            registry: Some(list),
        }
    }

    /// `presets` (registry || KB_PRESETS), as (code, name).
    pub fn list(&self) -> Vec<(String, String)> {
        match &self.registry {
            Some(r) => r.iter().map(|p| (p.code.clone(), p.name.clone())).collect(),
            None => KB_PRESETS
                .iter()
                .map(|(c, n)| (c.to_string(), n.to_string()))
                .collect(),
        }
    }

    /// `nameOf(code)`: the layout's name, or its code.
    pub fn name_of(&self, code: &str) -> String {
        self.list()
            .into_iter()
            .find(|(c, _)| c == code)
            .map(|(_, n)| n)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| code.to_string())
    }

    /// `variantOpts(code)`: (value, label) — the registry's variants after
    /// "Default", or the curated ones (`[""]` for a layout it does not list).
    pub fn variant_options(&self, code: &str) -> Vec<(String, String)> {
        if let Some(entry) = self
            .registry
            .as_ref()
            .and_then(|r| r.iter().find(|p| p.code == code))
        {
            let mut v = vec![(String::new(), "Default".to_string())];
            v.extend(entry.variants.iter().map(|(c, n)| (c.clone(), n.clone())));
            return v;
        }
        kb_variants(code)
            .unwrap_or(&[""])
            .iter()
            .map(|v| {
                (
                    v.to_string(),
                    if v.is_empty() { "Default" } else { v }.to_string(),
                )
            })
            .collect()
    }

    /// The trigger's words for a row's variant: its label, else the variant
    /// itself, else "Default".
    pub fn variant_label(&self, code: &str, variant: &str) -> String {
        self.variant_options(code)
            .into_iter()
            .find(|(v, _)| v == variant)
            .map(|(_, l)| l)
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| {
                if variant.is_empty() {
                    "Default".into()
                } else {
                    variant.to_string()
                }
            })
    }

    /// `addCandidates`: the layouts not active yet whose name holds the
    /// query (any case) or whose code holds it lower-cased.
    pub fn add_candidates(&self, active: &[KbLayout], query: &str) -> Vec<(String, String)> {
        let q = js::lower(js::trim(query));
        self.list()
            .into_iter()
            .filter(|(c, n)| {
                !active.iter().any(|l| l.code == *c)
                    && (q.is_empty() || js::lower(n).contains(&q) || c.contains(&q))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_are_hypr_js() {
        // the same 49 codes as KB_PRESETS, in the same order
        for ((v, _), (p, _)) in KB_VARIANTS.iter().zip(KB_PRESETS.iter()) {
            assert_eq!(v, p);
        }
        assert_eq!(kb_variants("ge"), Some(&["", "qwerty", "mess", "ru"][..]));
        assert_eq!(kb_variants(""), None);
        assert!(input_query().starts_with("getoption input:kb_layout; getoption input:kb_variant"));
    }

    #[test]
    fn the_batch_answer_parses_like_the_page() {
        let text = "str: us,ge\nset: true\n\nstr: ,ergonomic\nset: true\n\nstr: grp:alt_shift_toggle\n\nint: 35\n\nint: 300\n\nint: 1\n\nfloat: 0.200000\n\nstr: [[EMPTY]]";
        let p = parse_input_blocks(text, &input_defaults());
        assert_eq!(p.get("kb_layout"), Some(&Val::from("us,ge")));
        assert_eq!(p.get("repeat_rate"), Some(&Val::Num(35.0)));
        assert_eq!(p.get("numlock_by_default"), Some(&Val::Num(1.0)));
        assert_eq!(p.get("sensitivity"), Some(&Val::Num(0.2)));
        assert_eq!(p.get("accel_profile"), Some(&Val::from("")));
        assert_eq!(
            kb_active_list(&p),
            vec![
                KbLayout {
                    code: "us".into(),
                    variant: "".into()
                },
                KbLayout {
                    code: "ge".into(),
                    variant: "ergonomic".into()
                }
            ]
        );
        assert_eq!(kb_opt_token(&p, "grp:"), "grp:alt_shift_toggle");
        assert_eq!(
            kb_opts_with(&p, "grp:", "grp:caps_toggle"),
            "grp:caps_toggle"
        );
        assert_eq!(kb_opts_with(&p, "grp:", ""), "");
        // a line ending in \r does not match `(.*)$`; `\s?` may take one
        assert_eq!(typed("int: 4\r"), None);
        assert_eq!(typed("int:\r5"), Some(("int", "5")));
        assert_eq!(typed("int:  5"), Some(("int", " 5")));
        assert_eq!(typed("custom type: 1"), None);
    }

    /// input-devices.json comes out of the synced ewe.conf, and a change to
    /// that device ran its line: one device, one statement, whatever it holds.
    #[test]
    fn a_hostile_device_is_numbers_and_strings() {
        let evil = "0 }) hl.dispatch(hl.dsp.exec_cmd(\"evil\")) --";
        let o = Val::from_value(
            &serde_json::json!({ "sensitivity": evil, "natural_scroll": evil,
            "left_handed": 0, "accel_profile": "flat\" })\nos.exit() --" }),
        );
        assert_eq!(
            device_lua("mouse\" })\r\nos.exit() --", &o),
            r#"hl.device({ name = "mouse\" })os.exit() --", sensitivity = 0, natural_scroll = true, left_handed = false, accel_profile = "flat\" })os.exit() --" })"#
        );
        let mut p = input_defaults();
        for (_, k) in INPUT_OPTIONS {
            p.set(k, Val::from(evil));
        }
        let quoted = lua_esc(evil);
        assert_eq!(
            input_lua(&p),
            format!(
                "hl.config({{ input = {{ kb_layout = \"{quoted}\", kb_variant = \"{quoted}\", kb_options = \"{quoted}\", \
                 repeat_rate = 25, repeat_delay = 600, numlock_by_default = true, sensitivity = 0, accel_profile = \"{quoted}\", \
                 natural_scroll = true, left_handed = true, scroll_factor = 1, touchpad = {{ natural_scroll = true, tap_to_click = true, \
                 disable_while_typing = true, clickfinger_behavior = true, scroll_factor = 1, middle_button_emulation = true, \
                 drag_lock = true, tap_and_drag = true }} }} }})"
            )
        );
        // hyprctl's own words are read as numbers too ("inf" would be a name)
        let inf = parse_input_blocks(
            "\nfloat: 1\n\nstr: x",
            &Val::from_pairs([("sensitivity", Val::Num(f64::INFINITY))]),
        );
        assert!(input_lua(&inf).contains(", sensitivity = 0,"));
    }

    #[test]
    fn layouts_join_their_variants_only_when_one_has_one() {
        let l = |c: &str, v: &str| KbLayout {
            code: c.into(),
            variant: v.into(),
        };
        assert_eq!(layouts_patch(&[]), None);
        assert_eq!(
            layouts_patch(&[l("us", ""), l("ge", "")])
                .unwrap()
                .stringify(0),
            r#"{"kb_layout":"us,ge","kb_variant":""}"#
        );
        assert_eq!(
            layouts_patch(&[l("us", ""), l("ge", "ergonomic")])
                .unwrap()
                .stringify(0),
            r#"{"kb_layout":"us,ge","kb_variant":",ergonomic"}"#
        );
    }

    #[test]
    fn presets_fall_back_to_the_curated_list() {
        let p = Presets::from_registry(&Value::String(String::new()));
        assert_eq!(p.name_of("ge"), "Georgian");
        assert_eq!(p.name_of("xx"), "xx");
        assert_eq!(p.variant_options("si"), vec![("".into(), "Default".into())]);
        assert_eq!(p.variant_options("zz"), vec![("".into(), "Default".into())]);
        assert_eq!(p.variant_label("ge", "ergonomic"), "ergonomic");
        assert_eq!(p.variant_label("ge", "mess"), "mess");
        let us = [KbLayout {
            code: "us".into(),
            variant: "".into(),
        }];
        let c = p.add_candidates(&us, "");
        assert_eq!(c.first().map(|x| x.0.as_str()), Some("gb"));
        assert_eq!(p.add_candidates(&us, " GEO ").len(), 1);
        let ge: Vec<String> = p
            .add_candidates(&us, "ge")
            .into_iter()
            .map(|x| x.0)
            .collect();
        assert_eq!(&ge[..3], ["ge", "de", "at"]); // "German" holds "ge" too
        let reg = Presets::from_registry(&serde_json::json!([
            { "c": "ge", "n": "Georgian", "variants": [{ "c": "ergonomic", "n": "Georgian (ergonomic)" }] }
        ]));
        assert_eq!(reg.variant_label("ge", "ergonomic"), "Georgian (ergonomic)");
        assert_eq!(reg.variant_options("ge").len(), 2);
        assert_eq!(reg.name_of("us"), "us");
    }
}
