//! `src/lib/overrides.js`: the write-through glue the Appearance and Layout
//! pages share. Both feed the same generated/user.lua (gaps, border,
//! rounding, tinted border, window transparency, animation overrides, tiling
//! rule) — since RFC-001 Phase 4 an `ewe-conf` build artifact: this sends the
//! layout numbers as `desktop.layout`, the rest flows in from their own
//! domains (`setPrefs` lands them first).
//!
//! Every flow is the JavaScript's, call for call (`tests/hypr_parity.rs`
//! compares the calls each makes with what the old page invoked).

use serde_json::{json, Value};

use crate::api::Api;
use crate::flow::{Effects, Stores};
use crate::hypr::{animations, finite, hex6, lua_esc};
use crate::js::{self, Val};

/// The layout store: gaps, border, rounding, the window layout and the
/// scrolling layout's column width.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub gaps_in: f64,
    pub gaps_out: f64,
    pub border_size: f64,
    pub rounding: f64,
    /// dwindle · master · scrolling · monocle
    pub mode: String,
    pub column_width: f64,
}

impl Default for Layout {
    /// The compiled-in defaults (never written before the compositor answered).
    fn default() -> Self {
        Layout {
            gaps_in: 6.0,
            gaps_out: 14.0,
            border_size: 1.0,
            rounding: 12.0,
            mode: "dwindle".into(),
            column_width: 0.5,
        }
    }
}

/// The `hyprctl --batch` that seeds the layout store (`loadLayout`).
pub const LAYOUT_QUERY: &str = "getoption general:gaps_in; getoption general:gaps_out; getoption general:border_size; getoption decoration:rounding; getoption general:layout; getoption scrolling:column_width";

/// `text.split(/\n\s*\n/).filter((b) => b.trim() !== "")`: hyprctl's
/// `--batch` answer, one block per command.
pub fn split_blocks(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    let b = text.as_bytes();
    while i < b.len() {
        if b[i] == b'\n' {
            // the longest run of white space after it that ends in a newline
            let mut end = None;
            for (off, c) in text[i + 1..].char_indices() {
                if !js::is_space(c) {
                    break;
                }
                if c == '\n' {
                    end = Some(i + 1 + off);
                }
            }
            if let Some(j) = end {
                out.push(&text[start..i]);
                start = j + 1;
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out.push(&text[start..]);
    out.into_iter()
        .filter(|s| !js::trim(s).is_empty())
        .collect()
}

/// `firstInt(block)`: the first `-?\d+`, as `parseInt`.
fn first_int(block: &str) -> Option<f64> {
    let b = block.as_bytes();
    for i in 0..b.len() {
        let digit_at = |k: usize| b.get(k).is_some_and(u8::is_ascii_digit);
        if digit_at(i) || (b[i] == b'-' && digit_at(i + 1)) {
            // only the match (`m[0]`): "0x10" is "0", not parseInt's hex 16
            let start = if b[i] == b'-' { i + 1 } else { i };
            let end = (start..b.len()).find(|&k| !digit_at(k)).unwrap_or(b.len());
            return Some(js::parse_int(&block[i..end]));
        }
    }
    None
}

/// The first capture of `/<tag>:\s*(<class>+)/` in `s`.
fn capture<'a>(s: &'a str, tag: &str, class: impl Fn(char) -> bool) -> Option<&'a str> {
    let mut from = 0;
    while let Some(at) = s[from..].find(tag) {
        let after = from + at + tag.len();
        let rest = s[after..].trim_start_matches(js::is_space);
        let n: usize = rest
            .chars()
            .take_while(|c| class(*c))
            .map(char::len_utf8)
            .sum();
        if n > 0 {
            return Some(&rest[..n]);
        }
        from = from + at + 1;
    }
    None
}

/// `loadLayout`'s parse of the batch answer over the current store.
pub fn parse_layout(text: &str, current: &Layout) -> Layout {
    let blocks = split_blocks(text);
    let n = |i: usize| blocks.get(i).and_then(|b| first_int(b));
    let mode = capture(blocks.get(4).copied().unwrap_or(""), "str:", |c| {
        c.is_ascii_alphanumeric() || c == '_'
    });
    let cw = capture(blocks.get(5).copied().unwrap_or(""), "float:", |c| {
        c.is_ascii_digit() || c == '.'
    });
    Layout {
        gaps_in: n(0).unwrap_or(current.gaps_in),
        gaps_out: n(1).unwrap_or(current.gaps_out),
        border_size: n(2).unwrap_or(current.border_size),
        rounding: n(3).unwrap_or(current.rounding),
        mode: mode.map_or_else(|| current.mode.clone(), String::from),
        column_width: cw.map_or(current.column_width, js::parse_float),
    }
}

/// `loadLayout()`: seed the layout store from the live compositor. A failed
/// query leaves the store (and `layoutLoaded`) as they were.
pub async fn load_layout(api: &Api, st: &mut Stores) {
    match api
        .hyprctl_query(vec!["--batch".into(), LAYOUT_QUERY.into()])
        .await
    {
        Ok(text) => {
            let l = parse_layout(&text, &st.layout);
            st.set_layout(l);
            st.layout_loaded = true;
        }
        Err(e) => eprintln!("ewe-settings: loadLayout: {e}"),
    }
}

/// The `desktop.layout` value `writeUserLua` sends.
pub fn layout_value(l: &Layout) -> Value {
    json!({
        "gaps_in": js::num_json(l.gaps_in),
        "gaps_out": js::num_json(l.gaps_out),
        "border_size": js::num_json(l.border_size),
        "rounding": js::num_json(l.rounding),
        "mode": if l.mode.is_empty() { "dwindle" } else { l.mode.as_str() },
        "column_width": js::num_json(l.column_width),
    })
}

/// `writeUserLua()`: the four layout numbers (and the mode and column width)
/// as `desktop.layout`, after seeding the store from the compositor once.
pub async fn write_user_lua(api: &Api, st: &mut Stores) -> Result<(), String> {
    if !st.layout_loaded {
        load_layout(api, st).await;
    }
    api.set_conf("desktop.layout".into(), layout_value(&st.layout))
        .await
}

/// `evals(stmts)`: live statements; "Applied", or the error in the banner.
pub async fn evals(api: &Api, fx: &mut Effects, stmts: Vec<String>) {
    match api.run_evals(stmts).await {
        Ok(()) => fx.applied("Applied"),
        Err(e) => fx.error(e),
    }
}

/// `setPrefs(patch)`: user-theme.json through ewe-conf; the store takes what
/// the back end answers (the whole merged object).
pub async fn set_prefs(api: &Api, st: &mut Stores, patch: Value) -> Result<(), String> {
    let v = api.write_prefs(patch).await?;
    st.set_prefs(v);
    Ok(())
}

/// The gaps statements `applyGaps` evaluates.
pub fn gaps_statements(l: &Layout) -> Vec<String> {
    let d = Layout::default();
    let num = |x: f64, default: f64| js::num(finite(x, default));
    vec![
        format!(
            "hl.config({{ general = {{ gaps_in = {}, gaps_out = {}, border_size = {} }} }})",
            num(l.gaps_in, d.gaps_in),
            num(l.gaps_out, d.gaps_out),
            num(l.border_size, d.border_size)
        ),
        format!(
            "hl.config({{ decoration = {{ rounding = {} }} }})",
            num(l.rounding, d.rounding)
        ),
    ]
}

/// A column width in a statement.
fn column_width(x: f64) -> String {
    js::num(finite(x, Layout::default().column_width))
}

/// `applyGaps()`: gaps, border and rounding, live and persisted.
pub async fn apply_gaps(api: &Api, st: &mut Stores, fx: &mut Effects) -> Result<(), String> {
    evals(api, fx, gaps_statements(&st.layout)).await;
    write_user_lua(api, st).await
}

/// `setLayoutMode(mode)`: dwindle · master · scrolling · monocle.
pub async fn set_layout_mode(
    api: &Api,
    st: &mut Stores,
    fx: &mut Effects,
    mode: &str,
) -> Result<(), String> {
    let mut l = st.layout.clone();
    l.mode = mode.to_string();
    st.set_layout(l);
    let mut stmts = vec![format!(
        "hl.config({{ general = {{ layout = \"{}\" }} }})",
        lua_esc(mode)
    )];
    if mode == "scrolling" {
        stmts.push(format!(
            "hl.config({{ scrolling = {{ column_width = {}, follow_focus = true, fullscreen_on_one_column = true }} }})",
            column_width(st.layout.column_width)
        ));
    }
    evals(api, fx, stmts).await;
    write_user_lua(api, st).await
}

/// `setColumnWidth(v)`.
pub async fn set_column_width(
    api: &Api,
    st: &mut Stores,
    fx: &mut Effects,
    v: f64,
) -> Result<(), String> {
    let mut l = st.layout.clone();
    l.column_width = v;
    st.set_layout(l);
    evals(
        api,
        fx,
        vec![format!(
            "hl.config({{ scrolling = {{ column_width = {} }} }})",
            column_width(v)
        )],
    )
    .await;
    write_user_lua(api, st).await
}

/// `setAnimationSpeed(m)`: the multiplier into prefs and user.lua; once the
/// Animations page owns animations.lua the multiplier is baked into it, so
/// that file is generated and applied again; only a page-less install still
/// evaluates the fallback block.
pub async fn set_animation_speed(
    api: &Api,
    st: &mut Stores,
    fx: &mut Effects,
    m: f64,
) -> Result<(), String> {
    set_prefs(api, st, json!({ "animationSpeed": js::num_json(m) })).await?;
    write_user_lua(api, st).await?;
    if !crate::animations::reapply_for_speed(api, st, fx).await {
        evals(api, fx, animations::anim_lua_lines(m)).await;
    }
    Ok(())
}

/// `setTransparency(on)`: one `ewe-conf set`, as Bar opacity and App blur.
pub async fn set_transparency(api: &Api, st: &mut Stores, on: bool) -> Result<(), String> {
    api.set_conf("desktop.theme.window_transparency".into(), json!(on))
        .await?;
    st.patch_prefs("windowTransparency", json!(on));
    Ok(())
}

/// `setTiling(on)`: a window rule cannot be withdrawn at runtime, so both
/// directions reload.
pub async fn set_tiling(
    api: &Api,
    st: &mut Stores,
    fx: &mut Effects,
    on: bool,
) -> Result<(), String> {
    set_prefs(api, st, json!({ "tilingEnabled": on })).await?;
    write_user_lua(api, st).await?;
    api.hyprctl_reload().await?;
    fx.applied(if on {
        "Tiling on"
    } else {
        "New windows will float"
    });
    Ok(())
}

/// The border statement `applyBorder` evaluates when borders follow the accent.
pub fn border_statement(accent: &str) -> String {
    format!(
        "hl.config({{ general = {{ col = {{ active_border = \"rgba({}ff)\" }} }} }})",
        hex6(accent)
    )
}

/// `applyBorder()`.
pub async fn apply_border(api: &Api, st: &mut Stores, fx: &mut Effects) -> Result<(), String> {
    let tint = st
        .prefs
        .get("tintBorders")
        .map(|v| Val::from_value(v).truthy())
        .unwrap_or(false);
    if tint {
        evals(api, fx, vec![border_statement(&st.effective_accent())]).await;
    }
    write_user_lua(api, st).await
}

/// `p.colorScheme || "dark"`.
fn color_scheme(prefs: &Value) -> String {
    match prefs.get("colorScheme").map(Val::from_value) {
        Some(v) if v.truthy() => v.to_js_string(),
        _ => "dark".into(),
    }
}

/// The accent as `apply_colorscheme` takes it. Tauri's invoke refused
/// anything but a string, so a number in a hand-edited user-theme.json
/// (`"accent": 123456`) never reached colorscheme.sh — `String(v)` must not
/// smuggle it through as "123456" here either.
fn accent_arg(st: &Stores) -> Result<String, String> {
    match st.prefs.get("accent") {
        Some(v) if !v.is_string() && Val::from_value(v).truthy() => {
            Err("accent must be a hex colour".into())
        }
        _ => Ok(st.effective_accent()),
    }
}

/// `setAccent(hex)`: prefs, the border tint, then GTK/Qt (colorscheme.sh).
pub async fn set_accent(
    api: &Api,
    st: &mut Stores,
    fx: &mut Effects,
    hex: &str,
) -> Result<(), String> {
    set_prefs(api, st, json!({ "accent": hex })).await?;
    apply_border(api, st, fx).await?;
    api.apply_colorscheme(color_scheme(&st.prefs), accent_arg(st)?)
        .await
}

/// `setCursor(patch)`: saved with the prefs, then colorscheme.sh (the one
/// writer of every toolkit's cursor).
pub async fn set_cursor(
    api: &Api,
    st: &mut Stores,
    fx: &mut Effects,
    patch: Value,
) -> Result<(), String> {
    set_prefs(api, st, patch).await?;
    api.apply_colorscheme(color_scheme(&st.prefs), accent_arg(st)?)
        .await?;
    fx.applied("Cursor changed");
    Ok(())
}

/// The pointer's click effect (`desktop.cursor.click_effect`, ewe 0.60): the
/// shell plays it and watches the prefs, so saving them is all there is to do
/// — no colorscheme.sh, the cursor itself stays as it is.
pub async fn set_cursor_click(
    api: &Api,
    st: &mut Stores,
    fx: &mut Effects,
    on: bool,
) -> Result<(), String> {
    set_prefs(api, st, json!({ "cursorClick": on })).await?;
    fx.applied(if on {
        "Click effect on"
    } else {
        "Click effect off"
    });
    Ok(())
}

/// `setColorScheme(mode)`.
pub async fn set_color_scheme(
    api: &Api,
    st: &mut Stores,
    fx: &mut Effects,
    mode: &str,
) -> Result<(), String> {
    set_prefs(api, st, json!({ "colorScheme": mode })).await?;
    api.apply_colorscheme(mode.to_string(), accent_arg(st)?)
        .await?;
    fx.applied("Applied to GTK/Qt apps");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_batch_answer_splits_and_parses() {
        let text = "int: 5\nset: true\n\nint: 10\nset: true\n\n  \nint: 2\nset: true\n\nint: 8\n\nstr: scrolling\nset: true\n\nfloat: 0.600000\nset: true\n";
        assert_eq!(split_blocks(text).len(), 6);
        let l = parse_layout(text, &Layout::default());
        assert_eq!(
            l,
            Layout {
                gaps_in: 5.0,
                gaps_out: 10.0,
                border_size: 2.0,
                rounding: 8.0,
                mode: "scrolling".into(),
                column_width: 0.6
            }
        );
        // nothing answered: the store as it was
        assert_eq!(parse_layout("", &Layout::default()), Layout::default());
        assert_eq!(first_int("custom type: -3"), Some(-3.0));
        // the match only (`/-?\d+/`): parseInt would read "0x10" as 16
        assert_eq!(first_int("int: 0x10"), Some(0.0));
        assert_eq!(first_int("int: -0x10"), Some(-0.0));
        assert_eq!(
            layout_value(&l).to_string(),
            r#"{"border_size":2,"column_width":0.6,"gaps_in":5,"gaps_out":10,"mode":"scrolling","rounding":8}"#
        );
    }

    #[test]
    fn a_number_for_an_accent_never_reaches_colorscheme() {
        let mut st = Stores::default();
        st.set_prefs(json!({ "accent": 123456 }));
        assert!(accent_arg(&st).is_err());
        st.set_prefs(json!({ "accent": "#3584e4" }));
        assert_eq!(accent_arg(&st).unwrap(), "#3584e4");
        st.set_prefs(json!({ "accent": 0 }));
        assert_eq!(accent_arg(&st).unwrap(), "");
    }

    #[test]
    fn statements() {
        assert_eq!(
            border_statement("#3584e4"),
            r#"hl.config({ general = { col = { active_border = "rgba(3584e4ff)" } } })"#
        );
        assert_eq!(
            gaps_statements(&Layout::default())[0],
            "hl.config({ general = { gaps_in = 6, gaps_out = 14, border_size = 1 } })"
        );
        // the accent comes out of the synced ewe.conf; no number is no word
        assert_eq!(
            border_statement("ff)\" } } }) hl.dispatch(evil) --"),
            r#"hl.config({ general = { col = { active_border = "rgba(eeb407ff)" } } })"#
        );
        let odd = Layout {
            gaps_in: f64::NAN,
            rounding: f64::INFINITY,
            ..Layout::default()
        };
        assert_eq!(gaps_statements(&odd), gaps_statements(&Layout::default()));
        assert_eq!(column_width(f64::NAN), "0.5");
    }
}
