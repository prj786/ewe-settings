//! hypr.js, the displays part (HyprMon.qml) — **the desktop slice ports it**:
//! `specFromMonitor`, `matchId`, `keyFor`, `modeRes`, `modeHz`, `snapshot`,
//! `luaArgs`, `monitorsLuaText`, `verifyAgainst`, `modeMapFor`, `scaleValid`,
//! `nearestValidScale`, `scaleOptions`, `specW`, `specH`.
//!
//! Byte-identical output is the contract (monitors.lua is also written by the
//! shell): numbers through [`crate::js::num`] / [`crate::js::to_fixed`],
//! `Math.round` as [`crate::js::round`], strings through
//! [`super::lua_esc`], `Object.keys(..).sort()` as [`crate::js::cmp_utf16`].
//! Add a parity case per function (`tests/parity/README.md`).
//!
//! A spec is a JavaScript object here ([`Val`]), as it was in the page: the
//! profiles come from a file people (and the shell) write, and
//! display-profiles.json is written back in the order its keys came in.
//!
//! **[`lua_args`] follows the shell, not hypr.js** (the lead's decision,
//! `docs/SETTINGS-LIBEWE.md`): since ewe `89da8ea` (2026-12-05) the shell's
//! `HyprMon.qml luaArgs` says `disabled = false`, the transform and
//! `mirror = ""` out loud on every enabled output — Hyprland 0.57's
//! `hl.monitor()` merges into the rule it holds, so a key left out kept a
//! lid-blanked panel dark, a rotation or a mirror. 0.27.1's hypr.js left them
//! out, so it and the shell wrote different monitors.lua for the same
//! profiles. The Rust writes what the shell writes (fixture-tested against
//! HyprMon.qml below, and against the QML's own function under node when an
//! ewe checkout is beside this repo); every other function here stays
//! byte-identical to hypr.js (tests/hypr_parity.rs).

use crate::js::{self, Val};

use super::{lua_esc, lua_num};

/// `a || b`: `a` when truthy, else `b`.
fn or(v: Option<&Val>, fallback: Val) -> Val {
    match v {
        Some(x) if x.truthy() => x.clone(),
        _ => fallback,
    }
}

/// `String(x).replace(/Hz$/i, "")`.
fn strip_hz(s: &str) -> String {
    let n = s.len();
    if n >= 2 && s.is_char_boundary(n - 2) && s[n - 2..].eq_ignore_ascii_case("hz") {
        s[..n - 2].to_string()
    } else {
        s.to_string()
    }
}

/// `specFromMonitor(m)`: one `hyprctl monitors all -j` entry as a spec
/// (`{ desc, name, mode, x, y, scale, transform, vrr, bitdepth, disabled,
/// mirror, primary }`). A disabled output reports 0×0@0: its first advertised
/// mode (or "preferred") stands in, so turning it on never sends a bad mode.
pub fn spec_from_monitor(m: &Val) -> Val {
    let g = |k: &str| m.get(k);
    let mut mode = format!(
        "{}x{}@{}",
        or(g("width"), Val::Num(0.0)).to_js_string(),
        or(g("height"), Val::Num(0.0)).to_js_string(),
        js::to_fixed(or(g("refreshRate"), Val::Num(60.0)).to_number(), 2)
    );
    // `!(m.width > 0)`: NaN (no width) counts as not positive
    let positive = |v: f64| v > 0.0;
    if !positive(js::number_of(g("width"))) || !positive(js::number_of(g("height"))) {
        mode = match or(g("availableModes"), Val::Arr(Vec::new())) {
            Val::Arr(a) if !a.is_empty() => strip_hz(&a[0].to_js_string()),
            Val::Str(s) if !s.is_empty() => strip_hz(&String::from_utf16_lossy(
                &s.encode_utf16().take(1).collect::<Vec<_>>(),
            )),
            _ => "preferred".into(),
        };
    }
    let mut o = Val::from_pairs([("desc", or(g("description"), Val::Str(String::new())))]);
    // `name: m.name` — an undefined value never reaches JSON
    if let Some(n) = g("name") {
        o.set("name", n.clone());
    }
    let fmt = or(g("currentFormat"), Val::Str(String::new())).to_js_string();
    let mirror = match g("mirrorOf") {
        Some(v) if v.truthy() && !v.strict_eq(&Val::Str("none".into())) => v.clone(),
        _ => Val::Str(String::new()),
    };
    for (k, v) in [
        ("mode", Val::Str(mode)),
        ("x", or(g("x"), Val::Num(0.0))),
        ("y", or(g("y"), Val::Num(0.0))),
        (
            "scale",
            Val::Num(js::round(or(g("scale"), Val::Num(1.0)).to_number() * 10000.0) / 10000.0),
        ),
        ("transform", or(g("transform"), Val::Num(0.0))),
        ("vrr", Val::Bool(js::truthy_of(g("vrr")))),
        (
            "bitdepth",
            Val::Num(if fmt.contains("2101010") { 10.0 } else { 8.0 }),
        ),
        ("disabled", Val::Bool(js::truthy_of(g("disabled")))),
        ("mirror", mirror),
        ("primary", Val::Bool(false)),
    ] {
        o.set(k, v);
    }
    o
}

/// `matchId(s)`: the description, or the connector name when there is none
/// (`None`: undefined).
pub fn match_id(s: &Val) -> Option<Val> {
    match s.get("desc") {
        Some(Val::Str(d)) if d.is_empty() => s.get("name").cloned(),
        d => d.cloned(),
    }
}

/// `matchId(a) === matchId(b)`.
pub fn same_display(a: &Val, b: &Val) -> bool {
    js::strict_eq_of(match_id(a).as_ref(), match_id(b).as_ref())
}

/// `keyFor(specs)`: the sorted match ids joined by " || " (a profile's key).
pub fn key_for(specs: &[Val]) -> String {
    let mut ids: Vec<Option<Val>> = specs.iter().map(match_id).collect();
    // Array.prototype.sort(): undefined last, the rest by String(x) in UTF-16
    ids.sort_by(|a, b| match (a, b) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, _) => std::cmp::Ordering::Greater,
        (_, None) => std::cmp::Ordering::Less,
        (Some(a), Some(b)) => js::cmp_utf16(&a.to_js_string(), &b.to_js_string()),
    });
    ids.iter()
        .map(|v| match v {
            None | Some(Val::Null) => String::new(),
            Some(v) => v.to_js_string(),
        })
        .collect::<Vec<_>>()
        .join(" || ")
}

/// `modeRes(mode)`: "2880x1800@120.00" → "2880x1800".
pub fn mode_res(mode: &str) -> String {
    mode.split('@').next().unwrap_or("").to_string()
}

/// `modeHz(mode)`: the refresh rate, 60 when the mode names none.
pub fn mode_hz(mode: &str) -> f64 {
    let p: Vec<&str> = mode.split('@').collect();
    if p.len() > 1 {
        js::parse_float(p[1])
    } else {
        60.0
    }
}

/// `String(s.mode)` (undefined → "undefined").
fn mode_of(s: &Val) -> String {
    js::string_of(s.get("mode"))
}

/// `snapshot(monitors, profiles)`: the live state as specs, the primary flag
/// carried over from the saved profile of this set of displays (the first
/// display when none is).
pub fn snapshot(monitors: &[Val], profiles: &Val) -> Vec<Val> {
    let mut out: Vec<Val> = monitors.iter().map(spec_from_monitor).collect();
    if let Some(Val::Arr(prof)) = profiles.get(&key_for(&out)) {
        for s in &mut out {
            if let Some(p) = prof.iter().find(|p| same_display(p, s)) {
                s.set("primary", Val::Bool(js::truthy_of(p.get("primary"))));
            }
        }
    }
    if !out.iter().any(|s| js::truthy_of(s.get("primary"))) {
        if let Some(first) = out.first_mut() {
            first.set("primary", Val::Bool(true));
        }
    }
    out
}

/// `luaMode(m)`, the shell's: a mode only when it reads like one, else
/// `preferred` —
/// `(\d{1,5}x\d{1,5}(@\d{1,4}(\.\d{1,6})?(Hz)?)?|preferred|highres|highrr|maxwidth)`.
fn lua_mode(m: &str) -> &str {
    let digits = |s: &str, most: usize| {
        (1..=most).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
    };
    let rate = |hz: &str| {
        let hz = hz.strip_suffix("Hz").unwrap_or(hz);
        match hz.split_once('.') {
            Some((whole, part)) => digits(whole, 4) && digits(part, 6),
            None => digits(hz, 4),
        }
    };
    let (res, hz) = match m.split_once('@') {
        Some((res, hz)) => (res, Some(hz)),
        None => (m, None),
    };
    let named = matches!(m, "preferred" | "highres" | "highrr" | "maxwidth");
    let sized = res
        .split_once('x')
        .is_some_and(|(w, h)| digits(w, 5) && digits(h, 5) && hz.is_none_or(rate));
    if named || sized {
        m
    } else {
        "preferred"
    }
}

/// `luaArgs(s)` — **the shell's** (`HyprMon.qml`, ewe `89da8ea`): the
/// argument table of `hl.monitor{}`, for the live apply and monitors.lua.
/// An enabled output always says `disabled = false`, its `transform` and its
/// `mirror` ("" ends one): Hyprland 0.57 merges into the rule it holds.
/// The saved layouts sync, so nothing in a spec is written as it stands: the
/// numbers through [`lua_num`], the mode through [`lua_mode`].
pub fn lua_args(s: &Val) -> String {
    let out = match s.get("desc") {
        Some(Val::Str(d)) if d.is_empty() => js::string_of(s.get("name")),
        d => format!("desc:{}", js::string_of(d)),
    };
    let mut l = format!("{{ output = \"{}\"", lua_esc(&out));
    if js::truthy_of(s.get("disabled")) {
        return l + ", disabled = true }";
    }
    let number = |k: &str, default: f64| lua_num(s.get(k), default);
    let scale = number("scale", 1.0);
    l += &format!(
        ", disabled = false, mode = \"{}\", position = \"{}x{}\", scale = {}",
        lua_mode(&mode_of(s)),
        js::num(number("x", 0.0)),
        js::num(number("y", 0.0)),
        js::num(if scale > 0.0 { scale } else { 1.0 })
    );
    l += &format!(", transform = {}", js::num(number("transform", 0.0)));
    l += &format!(
        ", vrr = {}",
        if js::truthy_of(s.get("vrr")) { 1 } else { 0 }
    );
    // always explicit: omitting bitdepth would leave a live 10-bit output at 10
    let ten = s
        .get("bitdepth")
        .is_some_and(|b| b.strict_eq(&Val::Num(10.0)));
    l += &format!(", bitdepth = {}", if ten { 10 } else { 8 });
    // always said: "" clears a mirror (verified in the nest, Hyprland 0.57)
    l += &format!(
        ", mirror = \"{}\"",
        lua_esc(&or(s.get("mirror"), Val::Str(String::new())).to_js_string())
    );
    l + " }"
}

/// `monitorsLuaText(profiles, lastKey)`: generated/monitors.lua — every
/// profile, then the last committed one asserted, then the one matching the
/// connected set (the same text as the shell's `_writeMonitorsLua`).
pub fn monitors_lua_text(profiles: &Val, last_key: &str) -> String {
    let mut s = String::from(
        "-- AUTO-GENERATED by Settings → Displays (Quickshell). Do not edit by hand.\n\
         -- Source of truth: ~/.config/quickshell/display-profiles.json — one profile\n\
         -- per connected-monitor set, keyed by the sorted output descriptions.\n\
         local profiles = {}\n",
    );
    let mut keys: Vec<(String, Val)> = profiles.entries();
    keys.sort_by(|a, b| js::cmp_utf16(&a.0, &b.0));
    for (key, specs) in keys {
        s += &format!("profiles[\"{}\"] = {{\n", lua_esc(&key));
        if let Val::Arr(list) = specs {
            for spec in &list {
                s += &format!("    {},\n", lua_args(spec));
            }
        }
        s += "}\n";
    }
    s += "\n-- Fallback: at boot the monitor list may not be populated yet, so first\n\
          -- assert the last-committed profile unconditionally (desc: rules only bind\n\
          -- to outputs that are actually present)…\n";
    s += &format!("local last = profiles[\"{}\"]\n", lua_esc(last_key));
    s += "if last then for _, m in ipairs(last) do hl.monitor(m) end end\n\
          \n-- …then, when the connected set is known and a different profile matches it\n\
          -- (e.g. reload while undocked), let that profile win.\n\
          local names = {}\n\
          for _, m in ipairs(hl.get_monitors()) do\n    \
          local d = m.description\n    \
          if d == nil or d == \"\" then d = m.name end\n    \
          names[#names + 1] = d\n\
          end\n\
          table.sort(names)\n\
          local prof = profiles[table.concat(names, \" || \")]\n\
          if prof and prof ~= last then for _, m in ipairs(prof) do hl.monitor(m) end end\n";
    s
}

/// `verifyAgainst(specs, monitors)`: what the live state does not match of
/// the committed intent, " · " between; "" when all is well.
pub fn verify_against(specs: &[Val], monitors: &[Val]) -> String {
    let mut bad: Vec<String> = Vec::new();
    for s in specs {
        let Some(m) = monitors
            .iter()
            .find(|x| same_display(&spec_from_monitor(x), s))
        else {
            let id = match match_id(s) {
                None => "undefined".to_string(),
                Some(v) => v.to_js_string(),
            };
            bad.push(format!("{id}: not present"));
            continue;
        };
        let name = js::string_of(m.get("name"));
        if js::truthy_of(s.get("disabled")) {
            if !js::truthy_of(m.get("disabled")) {
                bad.push(format!("{name}: should be disabled"));
            }
            continue;
        }
        if js::truthy_of(m.get("disabled")) {
            bad.push(format!("{name}: is disabled"));
            continue;
        }
        let live = spec_from_monitor(m);
        let mirror = s.get("mirror");
        if !mirror.is_some_and(|v| v.strict_eq(&Val::Str(String::new()))) {
            if !js::strict_eq_of(live.get("mirror"), mirror) {
                bad.push(format!("{name}: mirror not active"));
            }
            continue;
        }
        let (lm, sm) = (mode_of(&live), mode_of(s));
        if mode_res(&lm) != mode_res(&sm) {
            bad.push(format!(
                "{name}: mode is {}, wanted {}",
                mode_res(&lm),
                mode_res(&sm)
            ));
        } else if (mode_hz(&lm) - mode_hz(&sm)).abs() > 0.6 {
            bad.push(format!(
                "{name}: {}Hz, wanted {}Hz",
                js::to_fixed(mode_hz(&lm), 0),
                js::to_fixed(mode_hz(&sm), 0)
            ));
        }
        if !js::strict_eq_of(live.get("x"), s.get("x"))
            || !js::strict_eq_of(live.get("y"), s.get("y"))
        {
            bad.push(format!(
                "{name}: position {},{}, wanted {},{}",
                js::string_of(live.get("x")),
                js::string_of(live.get("y")),
                js::string_of(s.get("x")),
                js::string_of(s.get("y"))
            ));
        }
        let (ls, ss) = (
            js::number_of(live.get("scale")),
            js::number_of(s.get("scale")),
        );
        if (ls - ss).abs() > 0.011 {
            bad.push(format!(
                "{name}: scale {}, wanted {}",
                js::string_of(live.get("scale")),
                js::string_of(s.get("scale"))
            ));
        }
        if !js::strict_eq_of(live.get("transform"), s.get("transform")) {
            bad.push(format!("{name}: rotation not applied"));
        }
    }
    bad.join(" · ")
}

/// One refresh rate of a resolution (`modeMapFor`'s `{ hz, mode, label }`).
#[derive(Debug, Clone, PartialEq)]
pub struct Rate {
    pub hz: f64,
    /// "2880x1800@120.00"
    pub mode: String,
    /// "120 Hz"
    pub label: String,
}

/// `modeMapFor(m, spec)`: the resolutions (largest first) and each one's
/// refresh rates (fastest first), the current mode seeded in front.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModeMap {
    pub res_list: Vec<String>,
    /// `byRes`, in the order its keys were added.
    pub by_res: Vec<(String, Vec<Rate>)>,
}

impl ModeMap {
    /// `byRes[res] || []`.
    pub fn rates(&self, res: &str) -> &[Rate] {
        self.by_res
            .iter()
            .find(|(r, _)| r == res)
            .map_or(&[], |(_, v)| v.as_slice())
    }

    /// As JavaScript holds it (`{ resList, byRes }`).
    pub fn to_val(&self) -> Val {
        Val::from_pairs([
            (
                "resList",
                Val::Arr(self.res_list.iter().cloned().map(Val::Str).collect()),
            ),
            (
                "byRes",
                Val::from_pairs(self.by_res.iter().map(|(r, rates)| {
                    (
                        r.clone(),
                        Val::Arr(
                            rates
                                .iter()
                                .map(|o| {
                                    Val::from_pairs([
                                        ("hz", Val::Num(o.hz)),
                                        ("mode", Val::Str(o.mode.clone())),
                                        ("label", Val::Str(o.label.clone())),
                                    ])
                                })
                                .collect(),
                        ),
                    )
                })),
            ),
        ])
    }
}

/// A comparator's answer the way Array.prototype.sort takes it (NaN = equal).
fn by_sign(d: f64) -> std::cmp::Ordering {
    if d < 0.0 {
        std::cmp::Ordering::Less
    } else if d > 0.0 {
        std::cmp::Ordering::Greater
    } else {
        std::cmp::Ordering::Equal
    }
}

/// `modeMapFor(m, spec)`.
pub fn mode_map_for(m: Option<&Val>, spec: Option<&Val>) -> ModeMap {
    let mut am: Vec<Val> = match m.and_then(|m| m.get("availableModes")) {
        Some(Val::Arr(a)) => a.clone(),
        // a string's `slice()` is the string: `for…of` walks its characters
        Some(Val::Str(t)) => t.chars().map(|c| Val::Str(c.to_string())).collect(),
        _ => Vec::new(),
    };
    if let Some(mode) = spec.and_then(|s| s.get("mode")).filter(|v| v.truthy()) {
        am.insert(0, mode.clone());
    }
    let mut map = ModeMap::default();
    for raw in &am {
        let s = strip_hz(&raw.to_js_string());
        let parts: Vec<&str> = s.split('@').collect();
        let res = parts[0].to_string();
        let hz = js::parse_float(
            parts
                .get(1)
                .copied()
                .filter(|h| !h.is_empty())
                .unwrap_or("60"),
        );
        let i = match map.by_res.iter().position(|(r, _)| *r == res) {
            Some(i) => i,
            None => {
                map.by_res.push((res.clone(), Vec::new()));
                map.res_list.push(res.clone());
                map.by_res.len() - 1
            }
        };
        let rates = &mut map.by_res[i].1;
        if !rates.iter().any(|o| js::round(o.hz) == js::round(hz)) {
            rates.push(Rate {
                hz,
                mode: format!("{res}@{}", js::to_fixed(hz, 2)),
                label: format!("{} Hz", js::num(js::round(hz))),
            });
        }
    }
    let area = |r: &str| {
        let p: Vec<&str> = r.split('x').collect();
        let n = |i: usize| {
            p.get(i)
                .map_or(f64::NAN, |v| Val::Str(v.to_string()).to_number())
        };
        n(0) * n(1)
    };
    map.res_list.sort_by(|a, b| by_sign(area(b) - area(a)));
    for (_, rates) in &mut map.by_res {
        rates.sort_by(|a, b| by_sign(b.hz - a.hz));
    }
    map
}

/// `scaleValid(w, h, scale)`: Hyprland keeps a scale only when the logical
/// size it leaves is whole in both directions (exact, as the compositor
/// compares).
pub fn scale_valid(w: f64, h: f64, scale: f64) -> bool {
    let positive = |v: f64| v > 0.0;
    if !positive(scale) || !positive(w) || !positive(h) {
        return false;
    }
    let (lw, lh) = (w / scale, h / scale);
    lw == js::round(lw) && lh == js::round(lh)
}

/// `nearestValidScale(w, h, scale)`: the scale Hyprland applies when asked
/// for `scale` (it walks a 1/120 grid outwards; 1 when nothing fits).
pub fn nearest_valid_scale(w: f64, h: f64, scale: f64) -> f64 {
    if scale_valid(w, h, scale) {
        return scale;
    }
    let base = js::round(scale * 120.0);
    if scale_valid(w, h, base / 120.0) {
        return base / 120.0;
    }
    for i in 1..90 {
        let i = f64::from(i);
        let (up, down) = ((base + i) / 120.0, (base - i) / 120.0);
        if scale_valid(w, h, up) {
            return up;
        }
        if down > 0.0 && scale_valid(w, h, down) {
            return down;
        }
    }
    1.0
}

/// The round-number scales the picker offers (where they are valid).
pub const NICE_SCALES: [f64; 16] = [
    1.0, 1.1, 1.2, 1.25, 1.3, 1.4, 1.5, 1.6, 1.7, 1.75, 1.8, 1.9, 2.0, 2.25, 2.5, 3.0,
];

/// A scale the picker offers (`{ label: "125%", value: 1.25 }`).
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleOption {
    pub label: String,
    pub value: f64,
}

/// `[w, h] = String(res).split("x").map(Number)`.
pub fn res_size(res: &str) -> (f64, f64) {
    let p: Vec<&str> = res.split('x').collect();
    let n = |i: usize| {
        p.get(i)
            .map_or(f64::NAN, |v| Val::Str(v.to_string()).to_number())
    };
    (n(0), n(1))
}

/// `scaleOptions(res, current)`: the valid round-number scales of a
/// resolution, plus the current one when it is something else (the row never
/// lies about what is live), ascending.
pub fn scale_options(res: &str, current: f64) -> Vec<ScaleOption> {
    let (w, h) = res_size(res);
    let mut vals: Vec<f64> = NICE_SCALES
        .iter()
        .copied()
        .filter(|v| scale_valid(w, h, *v))
        .collect();
    if current > 0.0 && !vals.iter().any(|v| (v - current).abs() < 0.001) {
        vals.push(current);
    }
    vals.sort_by(|a, b| by_sign(a - b));
    vals.into_iter()
        .map(|v| ScaleOption {
            label: format!("{}%", js::num(js::round(v * 100.0))),
            value: v,
        })
        .collect()
}

/// `Math.max(1, Math.round(x / scale))` with JavaScript's NaN.
fn logical(px: Option<&str>, scale: f64) -> f64 {
    let px = px.map_or(f64::NAN, |v| Val::Str(v.to_string()).to_number());
    let r = js::round(px / scale);
    if r.is_nan() {
        f64::NAN
    } else {
        r.max(1.0)
    }
}

/// `s.transform % 2` is truthy: the output is turned a quarter.
fn quarter(s: &Val) -> bool {
    let t = js::number_of(s.get("transform")) % 2.0;
    t != 0.0 && !t.is_nan()
}

/// `specW(s)`: the logical width (scaled, rotation-aware).
pub fn spec_w(s: &Val) -> f64 {
    let res = mode_res(&mode_of(s));
    let p: Vec<&str> = res.split('x').collect();
    let w = if quarter(s) { p.get(1) } else { p.first() };
    logical(w.copied(), js::number_of(s.get("scale")))
}

/// `specH(s)`: the logical height.
pub fn spec_h(s: &Val) -> f64 {
    let res = mode_res(&mode_of(s));
    let p: Vec<&str> = res.split('x').collect();
    let h = if quarter(s) { p.first() } else { p.get(1) };
    logical(h.copied(), js::number_of(s.get("scale")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(v: serde_json::Value) -> Val {
        Val::from_value(&v)
    }

    /// The shell's luaArgs, on the cases its comment names: every enabled
    /// output says `disabled = false`, its transform (0 too) and its mirror
    /// ("" too); a disabled one only that it is.
    #[test]
    fn lua_args_is_the_shells() {
        let edp = spec(
            serde_json::json!({ "desc": "BOE NE160QDM", "name": "eDP-1", "mode": "2880x1800@120.00",
            "x": 0, "y": 0, "scale": 2, "transform": 0, "vrr": false, "bitdepth": 8, "disabled": false, "mirror": "", "primary": true }),
        );
        assert_eq!(
            lua_args(&edp),
            r#"{ output = "desc:BOE NE160QDM", disabled = false, mode = "2880x1800@120.00", position = "0x0", scale = 2, transform = 0, vrr = 0, bitdepth = 8, mirror = "" }"#
        );
        let dp = spec(
            serde_json::json!({ "desc": "", "name": "DP-1", "mode": "2560x1440@59.95",
            "x": 1440, "y": -120, "scale": 1.25, "transform": 1, "vrr": true, "bitdepth": 10, "disabled": false, "mirror": "eDP-1", "primary": false }),
        );
        assert_eq!(
            lua_args(&dp),
            r#"{ output = "DP-1", disabled = false, mode = "2560x1440@59.95", position = "1440x-120", scale = 1.25, transform = 1, vrr = 1, bitdepth = 10, mirror = "eDP-1" }"#
        );
        let off = spec(
            serde_json::json!({ "desc": "Dell \"U2724D\"", "name": "DP-2", "disabled": true }),
        );
        assert_eq!(
            lua_args(&off),
            r#"{ output = "desc:Dell \"U2724D\"", disabled = true }"#
        );
        // a hand-made spec with keys missing: the QML's `|| 0` and `|| ""`
        let bare = spec(
            serde_json::json!({ "desc": "", "name": "HDMI-A-1", "mode": "1920x1080@60.00",
            "x": 0, "y": 0, "scale": 1, "bitdepth": "10" }),
        );
        assert_eq!(
            lua_args(&bare),
            r#"{ output = "HDMI-A-1", disabled = false, mode = "1920x1080@60.00", position = "0x0", scale = 1, transform = 0, vrr = 0, bitdepth = 8, mirror = "" }"#
        );
    }

    #[test]
    fn monitors_lua_has_every_profile_sorted_then_the_fallbacks() {
        let profiles = spec(serde_json::json!({
            "Dell U2724D || BOE NE160QDM": [
                { "desc": "BOE NE160QDM", "name": "eDP-1", "mode": "2880x1800@120.00", "x": 0, "y": 0, "scale": 2,
                  "transform": 0, "vrr": false, "bitdepth": 8, "disabled": false, "mirror": "", "primary": true }],
            "BOE NE160QDM": [
                { "desc": "BOE NE160QDM", "name": "eDP-1", "disabled": true }]
        }));
        let text = monitors_lua_text(&profiles, "BOE NE160QDM");
        let want = "-- AUTO-GENERATED by Settings → Displays (Quickshell). Do not edit by hand.\n\
-- Source of truth: ~/.config/quickshell/display-profiles.json — one profile\n\
-- per connected-monitor set, keyed by the sorted output descriptions.\n\
local profiles = {}\n\
profiles[\"BOE NE160QDM\"] = {\n    { output = \"desc:BOE NE160QDM\", disabled = true },\n}\n\
profiles[\"Dell U2724D || BOE NE160QDM\"] = {\n    { output = \"desc:BOE NE160QDM\", disabled = false, mode = \"2880x1800@120.00\", position = \"0x0\", scale = 2, transform = 0, vrr = 0, bitdepth = 8, mirror = \"\" },\n}\n\
\n-- Fallback: at boot the monitor list may not be populated yet, so first\n\
-- assert the last-committed profile unconditionally (desc: rules only bind\n\
-- to outputs that are actually present)…\n\
local last = profiles[\"BOE NE160QDM\"]\n\
if last then for _, m in ipairs(last) do hl.monitor(m) end end\n\
\n-- …then, when the connected set is known and a different profile matches it\n\
-- (e.g. reload while undocked), let that profile win.\n\
local names = {}\n\
for _, m in ipairs(hl.get_monitors()) do\n    local d = m.description\n    if d == nil or d == \"\" then d = m.name end\n    names[#names + 1] = d\nend\n\
table.sort(names)\n\
local prof = profiles[table.concat(names, \" || \")]\n\
if prof and prof ~= last then for _, m in ipairs(prof) do hl.monitor(m) end end\n";
        assert_eq!(text, want);
    }

    /// A layout as somebody who can write the account's ewe.conf would save
    /// it: every place in the statement that takes a word of theirs.
    fn hostile_specs() -> Vec<serde_json::Value> {
        let evil = "1 }) hl.dispatch(hl.dsp.exec_cmd(\"evil\")) --";
        vec![
            serde_json::json!({ "desc": "", "name": "DP-1", "mode": evil, "x": evil, "y": evil, "scale": evil,
                "transform": evil, "vrr": evil, "bitdepth": evil, "disabled": false, "mirror": "" }),
            serde_json::json!({ "desc": "a\" }) os.exit() --", "name": "x", "mode": "1920x1080@60\n", "x": "1e999", "y": "Infinity",
                "scale": 0, "transform": null, "mirror": "\\\" }\r\nos.exit()" }),
            serde_json::json!({ "desc": "line\nbreak\u{0}\u{7f}", "name": "x", "disabled": true }),
            serde_json::json!({ "desc": "", "name": "DP-2", "mode": "123456x1@1", "x": {}, "y": [1, 2], "scale": -2,
                "transform": "", "vrr": 0, "bitdepth": 10, "mirror": 0 }),
            serde_json::json!({ "desc": "", "name": "DP-3", "mode": "1920x1080@60.00\", x = os.exit() }", "x": "0x10", "y": "-7",
                "scale": "1.5", "transform": true, "vrr": 1, "bitdepth": 8 }),
            serde_json::json!({ "desc": "", "name": "DP-4" }),
        ]
    }

    #[test]
    fn a_hostile_layout_is_numbers_and_strings() {
        let got: Vec<String> = hostile_specs()
            .iter()
            .map(|s| lua_args(&Val::from_value(s)))
            .collect();
        assert_eq!(
            got,
            [
                r#"{ output = "DP-1", disabled = false, mode = "preferred", position = "0x0", scale = 1, transform = 0, vrr = 1, bitdepth = 8, mirror = "" }"#,
                r#"{ output = "desc:a\" }) os.exit() --", disabled = false, mode = "preferred", position = "0x0", scale = 1, transform = 0, vrr = 0, bitdepth = 8, mirror = "\\\" }os.exit()" }"#,
                r#"{ output = "desc:linebreak", disabled = true }"#,
                r#"{ output = "DP-2", disabled = false, mode = "preferred", position = "0x0", scale = 1, transform = 0, vrr = 0, bitdepth = 10, mirror = "" }"#,
                r#"{ output = "DP-3", disabled = false, mode = "preferred", position = "16x-7", scale = 1.5, transform = 1, vrr = 1, bitdepth = 8, mirror = "" }"#,
                r#"{ output = "DP-4", disabled = false, mode = "preferred", position = "0x0", scale = 1, transform = 0, vrr = 0, bitdepth = 8, mirror = "" }"#,
            ]
        );
        // a profile's key and the last one are strings too, on one line each
        let key = "a\"] = nil\nos.exit() --";
        let text = monitors_lua_text(&Val::from_pairs([(key, Val::Arr(Vec::new()))]), key);
        assert!(text.contains("profiles[\"a\\\"] = nilos.exit() --\"] = {\n"));
        assert!(text.contains("local last = profiles[\"a\\\"] = nilos.exit() --\"]\n"));
        assert!(!text.lines().any(|l| l.starts_with("os.exit")));
    }

    #[test]
    fn a_mode_reads_like_one() {
        for m in [
            "2880x1800@120.00",
            "1920x1080",
            "2560x1440@59.95Hz",
            "3840x2160@60",
            "preferred",
            "highres",
            "highrr",
            "maxwidth",
        ] {
            assert_eq!(lua_mode(m), m);
        }
        for m in [
            "",
            "x",
            "1920x",
            "1920x1080@",
            "1920x1080@60.",
            "1920x1080@60.00\n",
            "1920x1080@60\"",
            "1920X1080",
            "1920x1080@60hz",
            "٣x٣",
            "1920x1080@60@60",
            "1x1x1",
            "auto",
            "undefined",
        ] {
            assert_eq!(lua_mode(m), "preferred", "{m:?}");
        }
    }

    /// The QML's own `luaEsc` + `luaArgs` (ewe's HyprMon.qml, plain
    /// JavaScript) under node, beside the Rust — when an ewe checkout and
    /// node are there (`EWE_DIR`, or `ewe/` next to this repo or its
    /// worktree folder); otherwise the fixtures above stand. An ewe from
    /// before `luaNum` agrees on every good layout; the hostile ones are
    /// compared with one that has it.
    #[test]
    fn lua_args_matches_hyprmon_qml_when_ewe_is_beside_this_repo() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut cands: Vec<std::path::PathBuf> = Vec::new();
        if let Some(d) = std::env::var_os("EWE_DIR") {
            cands.push(d.into());
        }
        cands.push(root.join("../ewe"));
        cands.push(root.join("../../ewe"));
        let Some(qml) = cands
            .iter()
            .map(|d| d.join("dotfiles/quickshell/HyprMon.qml"))
            .find(|p| p.is_file())
        else {
            eprintln!("no ewe checkout beside this repo: HyprMon.qml not compared");
            return;
        };
        let src = std::fs::read_to_string(&qml).unwrap();
        // a QML function by its lines: a one-liner, or every line up to the
        // closing brace at its own indentation (the bodies hold braces in
        // strings and quotes in regexes, so no brace counting)
        let find = |name: &str| -> Option<String> {
            let lines: Vec<&str> = src.lines().collect();
            let first = lines
                .iter()
                .position(|l| l.trim_start().starts_with(&format!("function {name}(")))?;
            let head = lines[first];
            if head.trim_end().ends_with('}') {
                return Some(head.to_string());
            }
            let indent = &head[..head.len() - head.trim_start().len()];
            let close = format!("{indent}}}");
            let last = (first + 1..lines.len())
                .find(|&i| lines[i].trim_end() == close)
                .unwrap_or_else(|| panic!("{name} never closes"));
            Some(lines[first..=last].join("\n"))
        };
        let func = |name: &str| find(name).unwrap_or_else(|| panic!("HyprMon.qml has no {name}"));
        let mut cases = serde_json::json!([
            { "desc": "BOE NE160QDM", "name": "eDP-1", "mode": "2880x1800@120.00", "x": 0, "y": 0, "scale": 2,
              "transform": 0, "vrr": false, "bitdepth": 8, "disabled": false, "mirror": "", "primary": true },
            { "desc": "", "name": "DP-1", "mode": "2560x1440@59.95", "x": 1440, "y": -120, "scale": 1.25,
              "transform": 3, "vrr": true, "bitdepth": 10, "disabled": false, "mirror": "eDP-1", "primary": false },
            { "desc": "Dell \"U\\2724D\"", "name": "DP-2", "disabled": true },
            { "desc": "", "name": "HDMI-A-1", "mode": "1920x1080@60.00", "x": 0, "y": 0, "scale": 1, "bitdepth": "10" },
            { "desc": "ქართული", "name": "DP-3", "mode": "preferred", "x": "12", "y": 0, "scale": 1.0667,
              "transform": 2, "vrr": 1, "bitdepth": 10, "mirror": null }
        ]);
        let mut helpers = String::new();
        if let Some(num) = find("luaNum") {
            helpers = format!("{num}\n{}\n", func("luaMode"));
            cases.as_array_mut().unwrap().extend(hostile_specs());
        } else {
            eprintln!(
                "{} has no luaNum: the hostile layouts not compared",
                qml.display()
            );
        }
        let script = format!(
            "{}\n{helpers}{}\nconst cases = {};\nprocess.stdout.write(JSON.stringify(cases.map(luaArgs)));\n",
            func("luaEsc"),
            func("luaArgs"),
            cases
        );
        let out = match std::process::Command::new("node")
            .arg("-e")
            .arg(&script)
            .output()
        {
            Ok(o) if o.status.success() => o.stdout,
            Ok(o) => panic!(
                "HyprMon.qml's luaArgs did not run under node: {}",
                String::from_utf8_lossy(&o.stderr)
            ),
            Err(_) => {
                eprintln!("no node: HyprMon.qml not compared");
                return;
            }
        };
        let js: Vec<String> = serde_json::from_slice(&out).unwrap();
        let rust: Vec<String> = cases
            .as_array()
            .unwrap()
            .iter()
            .map(|c| lua_args(&Val::from_value(c)))
            .collect();
        assert_eq!(rust, js, "lua_args drifted from {}", qml.display());
    }
}
