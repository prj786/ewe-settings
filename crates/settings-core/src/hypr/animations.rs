//! hypr.js, the animations part: the fallback speed-multiplier block for
//! user.lua (`ANIM_BASE`, `animLuaLines`) and Settings → Animations' own
//! `generated/animations.lua` (`ANIM_CURVES` … `animationsLuaText`).
//!
//! The state is `~/.config/quickshell/animations.json` as JavaScript held it
//! — a [`Val`], because what the page wrote back is `JSON.stringify(state,
//! null, 2)` and a hand-edited file may carry anything. Every function takes
//! the same liberties with odd values the JavaScript took (a missing `ms`
//! prints `NaN`, a string `ms` is a number), so the parity test can feed both
//! the same broken file.

use crate::hypr::bool_lua;
use crate::js::{self, Val};

// ── user.lua's fallback block (ANIM_BASE, animLuaLines) ──────────────────────

/// One line of hyprland.lua's shipped animation block (the 0.8 "snappy"
/// defaults): leaf, speed, bezier, style.
pub struct BaseAnim {
    pub leaf: &'static str,
    pub s: f64,
    pub bz: &'static str,
    pub style: &'static str,
}

/// `ANIM_BASE`.
pub const ANIM_BASE: [BaseAnim; 7] = [
    BaseAnim {
        leaf: "global",
        s: 3.0,
        bz: "snap",
        style: "",
    },
    BaseAnim {
        leaf: "border",
        s: 3.0,
        bz: "easeOutQuint",
        style: "",
    },
    BaseAnim {
        leaf: "windows",
        s: 2.8,
        bz: "snap",
        style: "popin 92%",
    },
    BaseAnim {
        leaf: "windowsOut",
        s: 1.8,
        bz: "quick",
        style: "popin 92%",
    },
    BaseAnim {
        leaf: "fade",
        s: 1.8,
        bz: "quick",
        style: "",
    },
    BaseAnim {
        leaf: "layers",
        s: 2.0,
        bz: "quick",
        style: "fade",
    },
    BaseAnim {
        leaf: "workspaces",
        s: 2.8,
        bz: "snap",
        style: "slide",
    },
];

/// `animLuaLines(m)`: the speed multiplier as live statements.
pub fn anim_lua_lines(m: f64) -> Vec<String> {
    let mut l = Vec::new();
    if m <= 0.0 {
        l.push("hl.config({ animations = { enabled = false } })".to_string());
        return l;
    }
    l.push("hl.config({ animations = { enabled = true } })".to_string());
    for a in &ANIM_BASE {
        let sp = js::to_fixed(a.s / m, 2);
        let mut s = format!(
            "hl.animation({{ leaf = \"{}\", enabled = true, speed = {sp}",
            a.leaf
        );
        if !a.bz.is_empty() {
            s.push_str(&format!(", bezier = \"{}\"", a.bz));
        }
        if !a.style.is_empty() {
            s.push_str(&format!(", style = \"{}\"", a.style));
        }
        l.push(s + " })");
    }
    l
}

// ── Settings → Animations (ANIM_CURVES … animationsLuaText) ─────────────────

/// A curve: a cubic bezier's two points, or a critically damped spring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Bezier([[f64; 2]; 2]),
    Spring {
        mass: f64,
        stiffness: f64,
        dampening: f64,
    },
}

/// One of `ANIM_CURVES`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curve {
    pub id: &'static str,
    pub label: &'static str,
    pub shape: Shape,
}

/// `ANIM_CURVES`: no overshoot anywhere (the design system's Motion), the
/// spring critically damped. In lockstep with ewe-conf's ANIM_CURVES.
pub const ANIM_CURVES: [Curve; 6] = [
    Curve {
        id: "snap",
        label: "Snap",
        shape: Shape::Bezier([[0.16, 1.0], [0.3, 1.0]]),
    },
    Curve {
        id: "easeOutQuint",
        label: "Ease out",
        shape: Shape::Bezier([[0.23, 1.0], [0.32, 1.0]]),
    },
    Curve {
        id: "quick",
        label: "Quick",
        shape: Shape::Bezier([[0.15, 0.0], [0.1, 1.0]]),
    },
    Curve {
        id: "easeInOutCubic",
        label: "Smooth",
        shape: Shape::Bezier([[0.65, 0.05], [0.36, 1.0]]),
    },
    Curve {
        id: "linear",
        label: "Linear",
        shape: Shape::Bezier([[0.0, 0.0], [1.0, 1.0]]),
    },
    Curve {
        id: "spring",
        label: "Spring",
        shape: Shape::Spring {
            mass: 1.0,
            stiffness: 71.2633,
            dampening: 16.8835186,
        },
    },
];

/// Curves a saved state may still name that no longer exist (ewe-conf's
/// RETIRED_CURVES): such a state reads as the default preset.
pub const RETIRED_CURVES: [&str; 1] = ["overshoot"];

/// `isSpringCurve(id)`: strict — only the string "spring".
fn is_spring_curve(id: Option<&Val>) -> bool {
    ANIM_CURVES
        .iter()
        .find(|c| id.and_then(Val::as_str) == Some(c.id))
        .is_some_and(|c| matches!(c.shape, Shape::Spring { .. }))
}

/// The label a curve id reads as (`curveName` on the page): the id itself
/// when it is none of ours.
pub fn curve_label(id: &str) -> &str {
    ANIM_CURVES
        .iter()
        .find(|c| c.id == id)
        .map_or(id, |c| c.label)
}

/// `ANIM_STYLE_LABELS`.
pub fn style_label(style: &str) -> Option<&'static str> {
    Some(match style {
        "" => "Plain",
        "popin" => "Pop in",
        "slide" => "Slide",
        "slidevert" => "Slide vertical",
        "fade" => "Fade",
        _ => return None,
    })
}

/// One row of Fine-tune (`ANIM_LEAVES`): the Hyprland leaf, its label, and the
/// styles it offers (`None`: no style row).
pub struct Leaf {
    pub leaf: &'static str,
    pub label: &'static str,
    pub styles: Option<&'static [&'static str]>,
}

/// `ANIM_LEAVES`, in the page's order.
pub const ANIM_LEAVES: [Leaf; 6] = [
    Leaf {
        leaf: "windows",
        label: "Window open",
        styles: Some(&["popin", "slide", ""]),
    },
    Leaf {
        leaf: "windowsOut",
        label: "Window close",
        styles: Some(&["popin", "slide", ""]),
    },
    Leaf {
        leaf: "fade",
        label: "Window fade",
        styles: None,
    },
    Leaf {
        leaf: "workspaces",
        label: "Workspace switch",
        styles: Some(&["slide", "slidevert", "fade"]),
    },
    Leaf {
        leaf: "layers",
        label: "Panels and popups",
        styles: Some(&["fade", "slide", "popin"]),
    },
    Leaf {
        leaf: "border",
        label: "Border color",
        styles: None,
    },
];

/// A preset's per-leaf line: on, ms, curve, style (`None`: the leaf has no
/// style key), pop-in percent (`None`: no `pct` key).
pub struct PresetLeaf {
    pub ms: f64,
    pub curve: &'static str,
    pub style: Option<&'static str>,
    pub pct: Option<f64>,
}

/// A complete per-leaf table plus the `global` fallback line.
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub sub: &'static str,
    pub global: (f64, &'static str),
    /// windows, windowsOut, fade, workspaces, layers, border
    pub anims: [PresetLeaf; 6],
}

const fn pl(
    ms: f64,
    curve: &'static str,
    style: Option<&'static str>,
    pct: Option<f64>,
) -> PresetLeaf {
    PresetLeaf {
        ms,
        curve,
        style,
        pct,
    }
}

/// `ANIM_PRESETS`: Snappy (the default), Smooth, Minimal.
pub const ANIM_PRESETS: [Preset; 3] = [
    Preset {
        id: "snappy",
        name: "Snappy",
        sub: "Short and sharp — the ewe default.",
        global: (300.0, "snap"),
        anims: [
            pl(280.0, "snap", Some("popin"), Some(92.0)),
            pl(180.0, "quick", Some("popin"), Some(92.0)),
            pl(180.0, "quick", None, None),
            pl(280.0, "snap", Some("slide"), None),
            pl(200.0, "quick", Some("fade"), None),
            pl(300.0, "easeOutQuint", None, None),
        ],
    },
    Preset {
        id: "smooth",
        name: "Smooth",
        sub: "Slower and softer. Windows settle without bouncing.",
        global: (900.0, "easeOutQuint"),
        anims: [
            pl(500.0, "spring", Some("popin"), Some(88.0)),
            pl(300.0, "linear", Some("popin"), Some(88.0)),
            pl(350.0, "quick", None, None),
            pl(500.0, "easeOutQuint", Some("slide"), None),
            pl(400.0, "easeOutQuint", Some("fade"), None),
            pl(540.0, "easeOutQuint", None, None),
        ],
    },
    Preset {
        id: "minimal",
        name: "Minimal",
        sub: "Just quick fades, barely there.",
        global: (150.0, "quick"),
        anims: [
            pl(160.0, "quick", Some(""), None),
            pl(140.0, "quick", Some(""), None),
            pl(160.0, "quick", None, None),
            pl(200.0, "quick", Some("fade"), None),
            pl(160.0, "quick", Some("fade"), None),
            pl(150.0, "linear", None, None),
        ],
    },
];

impl Preset {
    /// The preset as an object, key for key as hypr.js wrote it:
    /// `{ on, ms, curve, style?, pct? }` per leaf.
    fn anims_val(&self) -> Val {
        Val::from_pairs(ANIM_LEAVES.iter().zip(&self.anims).map(|(l, a)| {
            let mut o = Val::from_pairs([
                ("on", Val::Bool(true)),
                ("ms", Val::Num(a.ms)),
                ("curve", Val::from(a.curve)),
            ]);
            if let Some(s) = a.style {
                o.set("style", Val::from(s));
            }
            if let Some(p) = a.pct {
                o.set("pct", Val::Num(p));
            }
            (l.leaf, o)
        }))
    }

    fn global_val(&self) -> Val {
        Val::from_pairs([
            ("ms", Val::Num(self.global.0)),
            ("curve", Val::from(self.global.1)),
        ])
    }
}

/// The preset with this id.
pub fn preset(id: &str) -> Option<&'static Preset> {
    ANIM_PRESETS.iter().find(|p| p.id == id)
}

/// `animStateFromPreset(p)`: a full state, always enabled.
pub fn anim_state_from_preset(p: &Preset) -> Val {
    Val::from_pairs([
        ("enabled", Val::Bool(true)),
        ("global", p.global_val()),
        ("anims", p.anims_val()),
    ])
}

/// `defaultAnimState()`: the shipped Snappy preset, enabled.
pub fn default_anim_state() -> Val {
    anim_state_from_preset(&ANIM_PRESETS[0])
}

/// `mergeAnimState(st)`: a stored state over the defaults, so new leaves and
/// keys pick up sane values; a state naming a retired curve becomes the
/// default preset, keeping whether animations are on.
pub fn merge_anim_state(st: Option<&Val>) -> Val {
    let d = default_anim_state();
    let Some(st) = st.filter(|v| v.truthy() && matches!(v, Val::Obj(_) | Val::Arr(_))) else {
        return d;
    };
    let or_empty = |v: Option<&Val>| v.filter(|x| x.truthy()).cloned().unwrap_or_else(Val::obj);
    let global = or_empty(st.get("global"));
    let mut curves: Vec<Option<Val>> = vec![global.get("curve").cloned()];
    for a in or_empty(st.get("anims")).values() {
        let a = if a.truthy() { a } else { Val::obj() };
        curves.push(a.get("curve").cloned());
    }
    let enabled = !matches!(st.get("enabled"), Some(Val::Bool(false)));
    if curves
        .iter()
        .any(|c| matches!(c, Some(Val::Str(s)) if RETIRED_CURVES.contains(&s.as_str())))
    {
        let mut out = d;
        out.set("enabled", Val::Bool(enabled));
        return out;
    }
    let mut anims = d.get("anims").cloned().unwrap_or_else(Val::obj);
    let st_anims = st.get("anims");
    for l in &ANIM_LEAVES {
        if let Some(sa) = st_anims.and_then(|a| a.get(l.leaf)).filter(|v| v.truthy()) {
            let base = anims.get(l.leaf).cloned().unwrap_or_else(Val::obj);
            anims.set(l.leaf, Val::spread(&[&base, sa]));
        }
    }
    let dg = d.get("global").cloned().unwrap_or_else(Val::obj);
    Val::from_pairs([
        ("enabled", Val::Bool(enabled)),
        ("global", Val::spread(&[&dg, &global])),
        ("anims", anims),
    ])
}

/// `animPresetMatch(state)`: the preset the state matches exactly, or ""
/// for a custom mix.
pub fn anim_preset_match(state: &Val) -> &'static str {
    let anims = state.get("anims");
    for p in &ANIM_PRESETS {
        let pa = p.anims_val();
        let hit = ANIM_LEAVES.iter().all(|l| {
            let a = anims.and_then(|x| x.get(l.leaf)).filter(|v| v.truthy());
            let Some(a) = a else { return false };
            let b = pa.get(l.leaf);
            let field = |o: Option<&Val>, k: &str| o.and_then(|o| o.get(k)).cloned();
            let style = |o: Option<&Val>| {
                field(o, "style")
                    .filter(Val::truthy)
                    .unwrap_or_else(|| Val::from(""))
            };
            let pct =
                |o: Option<&Val>| js::or_nullish(o.and_then(|o| o.get("pct")), Val::Num(88.0));
            js::strict_eq_of(a.get("on"), field(b, "on").as_ref())
                && js::strict_eq_of(a.get("ms"), field(b, "ms").as_ref())
                && js::strict_eq_of(a.get("curve"), field(b, "curve").as_ref())
                && style(Some(a)).strict_eq(&style(b))
                && (!style(Some(a)).strict_eq(&Val::from("popin"))
                    || pct(Some(a)).strict_eq(&pct(b)))
        });
        if hit {
            return p.id;
        }
    }
    ""
}

/// `animCurveLua(c)`.
pub fn anim_curve_lua(c: &Curve) -> String {
    match c.shape {
        Shape::Spring {
            mass,
            stiffness,
            dampening,
        } => format!(
            "hl.curve(\"{}\", {{ type = \"spring\", mass = {}, stiffness = {}, dampening = {} }})",
            c.id,
            js::num(mass),
            js::num(stiffness),
            js::num(dampening)
        ),
        Shape::Bezier(p) => format!(
            "hl.curve(\"{}\", {{ type = \"bezier\", points = {{ {{{}, {}}}, {{{}, {}}} }} }})",
            c.id,
            js::num(p[0][0]),
            js::num(p[0][1]),
            js::num(p[1][0]),
            js::num(p[1][1])
        ),
    }
}

/// `animStyleStr(a)`: "" (no style), `popin N%`, or the style as it is.
pub fn anim_style_str(a: &Val) -> Val {
    match a.get("style") {
        Some(s) if s.truthy() => {
            if s.strict_eq(&Val::from("popin")) {
                let pct = js::or_nullish(a.get("pct"), Val::Num(88.0)).to_number();
                Val::Str(format!("popin {}%", js::num(js::round(pct))))
            } else {
                s.clone()
            }
        }
        _ => Val::from(""),
    }
}

/// `animLeafLua(leaf, a, mult)`.
pub fn anim_leaf_lua(leaf: &str, a: &Val, mult: f64) -> String {
    if !js::truthy_of(a.get("on")) {
        return format!("hl.animation({{ leaf = \"{leaf}\", enabled = false }})");
    }
    let ms = js::number_of(a.get("ms"));
    let sp = js::to_fixed(
        js_max(0.1, ms / 100.0 / if mult > 0.0 { mult } else { 1.0 }),
        2,
    );
    let mut s = format!("hl.animation({{ leaf = \"{leaf}\", enabled = true, speed = {sp}");
    let curve = js::string_of(a.get("curve"));
    if is_spring_curve(a.get("curve")) {
        s.push_str(&format!(", spring = \"{curve}\""));
    } else {
        s.push_str(&format!(", bezier = \"{curve}\""));
    }
    let st = anim_style_str(a);
    if st.truthy() {
        s.push_str(&format!(", style = \"{}\"", st.to_js_string()));
    }
    s + " })"
}

/// `Math.max(a, b)`: NaN wins.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

/// `animationsLuaLines(state, mult)`: every statement animations.lua carries,
/// which is also the live-apply list.
pub fn animations_lua_lines(state: &Val, mult: f64) -> Vec<String> {
    let mut l: Vec<String> = ANIM_CURVES.iter().map(anim_curve_lua).collect();
    let on = js::truthy_of(state.get("enabled")) && mult > 0.0;
    l.push(format!(
        "hl.config({{ animations = {{ enabled = {} }} }})",
        bool_lua(on)
    ));
    if !on {
        return l;
    }
    let global = state.get("global");
    let mut g = Val::from_pairs([("on", Val::Bool(true))]);
    // `{ on: true, ms: state.global.ms, curve: state.global.curve }`: a missing
    // key is `undefined`, which is what `get` answers for a missing key here
    for k in ["ms", "curve"] {
        if let Some(v) = global.and_then(|x| x.get(k)) {
            g.set(k, v.clone());
        }
    }
    l.push(anim_leaf_lua("global", &g, mult));
    let empty = Val::obj();
    for leaf in &ANIM_LEAVES {
        let a = state
            .get("anims")
            .and_then(|x| x.get(leaf.leaf))
            .unwrap_or(&empty);
        l.push(anim_leaf_lua(leaf.leaf, a, mult));
    }
    l
}

/// `animationsLuaText(state, mult)`: generated/animations.lua.
pub fn animations_lua_text(state: &Val, mult: f64) -> String {
    let mut s = String::from(
        "-- AUTO-GENERATED by ewe Settings → Animations. Do not edit by hand.\n\
         -- Sourced after user.lua, so these win over the fallback speed-multiplier block.\n",
    );
    s.push_str(&animations_lua_lines(state, mult).join("\n"));
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_state_is_snappy_and_matches_it() {
        let d = default_anim_state();
        assert_eq!(anim_preset_match(&d), "snappy");
        assert_eq!(
            d.stringify(0),
            r#"{"enabled":true,"global":{"ms":300,"curve":"snap"},"anims":{"windows":{"on":true,"ms":280,"curve":"snap","style":"popin","pct":92},"windowsOut":{"on":true,"ms":180,"curve":"quick","style":"popin","pct":92},"fade":{"on":true,"ms":180,"curve":"quick"},"workspaces":{"on":true,"ms":280,"curve":"snap","style":"slide"},"layers":{"on":true,"ms":200,"curve":"quick","style":"fade"},"border":{"on":true,"ms":300,"curve":"easeOutQuint"}}}"#
        );
    }

    #[test]
    fn a_retired_curve_reads_as_the_default_keeping_off() {
        let st = Val::parse(r#"{"enabled": false, "anims": {"windows": {"curve": "overshoot"}}}"#)
            .unwrap();
        let m = merge_anim_state(Some(&st));
        assert_eq!(m.get("enabled"), Some(&Val::Bool(false)));
        assert_eq!(anim_preset_match(&m), "snappy");
    }

    #[test]
    fn leaf_lines() {
        let a =
            Val::parse(r#"{"on": true, "ms": 280, "curve": "snap", "style": "popin", "pct": 92}"#)
                .unwrap();
        assert_eq!(
            anim_leaf_lua("windows", &a, 1.0),
            r#"hl.animation({ leaf = "windows", enabled = true, speed = 2.80, bezier = "snap", style = "popin 92%" })"#
        );
        let s = Val::parse(r#"{"on": true, "ms": 500, "curve": "spring"}"#).unwrap();
        assert_eq!(
            anim_leaf_lua("windows", &s, 2.0),
            r#"hl.animation({ leaf = "windows", enabled = true, speed = 2.50, spring = "spring" })"#
        );
        assert_eq!(
            anim_curve_lua(&ANIM_CURVES[5]),
            r#"hl.curve("spring", { type = "spring", mass = 1, stiffness = 71.2633, dampening = 16.8835186 })"#
        );
        assert_eq!(
            anim_lua_lines(0.0),
            vec!["hl.config({ animations = { enabled = false } })"]
        );
    }
}
