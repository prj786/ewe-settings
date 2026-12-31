//! Everything the panes need from the system, kept deliberately narrow.
//!
//! The frontend owns ALL generation logic (Lua/conf text, profile shapes) —
//! ported line-for-line from the shell's Settings.qml so both writers emit
//! identical files. This module only:
//!   * reads/writes files under an explicit allowlist (atomically),
//!   * runs `hyprctl` with validated argument shapes,
//!   * runs a fixed set of named probes/actions (no free-form shell).
//!
//! Nothing here is privileged. The one sysfs write (charge ceiling) relies on
//! the udev rule install.sh ships; when it is absent the attribute simply is
//! not writable and the UI says so.

use std::path::PathBuf;
use std::process::Stdio;

use serde_json::{json, Value};
use tokio::process::Command;

use crate::util::estr;

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/".into()))
}

// ── RFC-001: route state-file writes through ewe-conf ───────────────────────
// The one file (~/.config/ewe/ewe.conf) has ONE writer, ewe-conf; this app
// persists through it and the runtime JSONs the shell reads become build
// artifacts. Unmatched paths (generated lua/conf, app caches) keep the direct
// atomic write until RFC Phase 4 moves the generators too. When ewe-conf is
// absent (a pre-0.9 DE) we fall back to the direct write, so this app keeps
// working against older desktops.

pub(crate) fn ewe_conf_bin_pub() -> Option<PathBuf> {
    ewe_conf_bin()
}

/// Direct `ewe-conf set` for the domains whose generators moved INTO
/// ewe-conf (RFC-001 Phase 4 — desktop.input first): the pane sends its
/// state object, ewe-conf derives every artifact. Key shape is validated
/// so the frontend can't reach arbitrary keys by accident.
pub async fn set_conf(key: String, value: Value) -> Result<(), String> {
    if !key
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
    {
        return Err(format!("bad conf key: {key}"));
    }
    let Some(bin) = ewe_conf_bin() else {
        return Err("ewe-conf not installed".into());
    };
    let out = Command::new(bin)
        .args(["set", "--no-hooks", &key])
        .arg(value.to_string())
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(estr)?;
    if !out.status.success() {
        return Err(format!(
            "ewe-conf set {key} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    // `--no-hooks` exists for the SHELL, which live-applies itself; this app
    // is another process, so the two pokes the hooks would have sent are its
    // job: the shell re-reads theme-tokens.json + its state, and Hyprland
    // re-sources generated/user.lua (the bar/dock blur rule, corners, gaps).
    // Without them Glass, Bar opacity, Corners/Density/Outlines, App blur and
    // every Accessibility mode persisted but repainted nothing until the next
    // login (2026-09-20). desktop.input is applied live by its pane through
    // `hyprctl eval`, so it skips the compositor reload.
    crate::shell::reload_shell().await?;
    // desktop.language (spelling) is read by the apps themselves — nothing
    // in Hyprland changes, so no compositor reload either. Nor for
    // desktop.game: ewe-game reads it when a game starts, and a reload while
    // game mode is on would bring back the animations, blur and shadows it
    // turned off at runtime.
    if !key.starts_with("desktop.input")
        && !key.starts_with("desktop.language")
        && !key.starts_with("desktop.game")
    {
        let _ = Command::new("hyprctl")
            .arg("reload")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await;
    }
    crate::shell::poke_sync();
    Ok(())
}

fn ewe_conf_bin() -> Option<PathBuf> {
    ewe_tool("ewe-conf")
}

/// `ewe-conf get <key>`: the value as JSON (a table is an object; a string
/// comes back as one), or null when the key is not in ewe.conf or there is
/// no ewe-conf — the caller's defaults stand.
pub async fn conf_get(key: String) -> Result<Value, String> {
    if !key
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
    {
        return Err(format!("bad conf key: {key}"));
    }
    let Some(bin) = ewe_conf_bin() else {
        return Ok(Value::Null);
    };
    let out = Command::new(bin)
        .args(["get", &key])
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(estr)?;
    if !out.status.success() {
        return Ok(Value::Null);
    }
    Ok(conf_value(&String::from_utf8_lossy(&out.stdout)))
}

/// What `ewe-conf get` printed, as a value: JSON for tables, lists, numbers
/// and booleans; a bare string is printed as it is.
fn conf_value(text: &str) -> Value {
    let t = text.trim();
    serde_json::from_str(t).unwrap_or_else(|_| Value::String(t.to_string()))
}

/// One of the DE's CLI tools (ewe-conf, ewe-mail, ewe-plugin, …): the
/// deployed payload first (the symlink farm's `bin/`), then the packaged copy.
pub(crate) fn ewe_tool(name: &str) -> Option<PathBuf> {
    let farm = home().join(format!(".config/quickshell/../../bin/{name}"));
    if farm.exists() {
        return Some(farm);
    }
    let usr = PathBuf::from(format!("/usr/bin/{name}"));
    if usr.exists() {
        return Some(usr);
    }
    None
}

/// rel → (ewe.conf key, JSON pluck) for the state files ewe-conf owns.
fn conf_route(rel: &str) -> Option<(&'static str, Option<&'static str>)> {
    match rel {
        "quickshell/pinned-apps.json" => Some(("apps.pinned", None)),
        "quickshell/places.json" => Some(("apps.places", None)),
        "quickshell/startup-apps.json" => Some(("apps.startup", Some("apps"))),
        "quickshell/animations.json" => Some(("desktop.animations.detail", None)),
        "quickshell/display-profiles.json" => Some(("desktop.displays", None)),
        "quickshell/window-rules.json" => Some(("desktop.window_rules", Some("rules"))),
        _ => None,
    }
}

fn parse_wallpapers(text: &str) -> Value {
    let mut outputs = serde_json::Map::new();
    let mut w = serde_json::Map::new();
    w.insert("mode".into(), "fill".into());
    w.insert("mute".into(), Value::Bool(true));
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k {
            "mode" => {
                w.insert("mode".into(), v.into());
            }
            "mute" => {
                w.insert("mute".into(), Value::Bool(v != "0" && v != "false"));
            }
            "backend" => {
                w.insert("backend".into(), v.into());
            }
            "*" => {
                w.insert("default".into(), v.into());
            }
            _ => {
                outputs.insert(k.into(), v.into());
            }
        }
    }
    w.insert("outputs".into(), Value::Object(outputs));
    Value::Object(w)
}

async fn write_via_ewe_conf(rel: &str, content: &str) -> Option<Result<(), String>> {
    let bin_probe = ewe_conf_bin();
    if rel == "hypr/generated/wallpapers.conf" {
        let bin = bin_probe?;
        let out = Command::new(bin)
            .args(["set", "--no-hooks", "desktop.wallpapers"])
            .arg(parse_wallpapers(content).to_string())
            .stdin(Stdio::null())
            .output()
            .await;
        return match out {
            Ok(o) if o.status.success() => Some(Ok(())),
            Ok(o) => Some(Err(format!(
                "ewe-conf set desktop.wallpapers failed: {}",
                String::from_utf8_lossy(&o.stderr)
            ))),
            Err(_) => None,
        };
    }
    let (key, pluck) = conf_route(rel)?;
    let bin = bin_probe?;
    let mut val: Value = match serde_json::from_str(content) {
        Ok(v) => v,
        Err(e) => return Some(Err(format!("{rel}: not JSON: {e}"))),
    };
    if let Some(field) = pluck {
        val = val.get(field).cloned().unwrap_or(Value::Array(vec![]));
    }
    let out = Command::new(bin)
        .args(["set", "--no-hooks", key])
        .arg(val.to_string())
        .stdin(Stdio::null())
        .output()
        .await;
    match out {
        Ok(o) if o.status.success() => Some(Ok(())),
        Ok(o) => Some(Err(format!(
            "ewe-conf set {key} failed: {}",
            String::from_utf8_lossy(&o.stderr)
        ))),
        // exec failure (binary vanished between the check and the call):
        // let the caller fall back to the direct write
        Err(_) => None,
    }
}

// ── config file access (allowlisted, atomic) ────────────────────────────────
// Paths are relative to ~/.config. The allowlist is prefix+suffix based: the
// generated dirs plus the shell's own JSON state. Nothing outside ever.

fn is_allowed_read(rel: &str) -> bool {
    rel == "hypr/SHORTCUTS.md"
        || rel.starts_with("hypr/generated/")
        || (rel.starts_with("quickshell/") && rel.ends_with(".json"))
}

fn is_allowed_write(rel: &str) -> bool {
    rel.starts_with("hypr/generated/") || (rel.starts_with("quickshell/") && rel.ends_with(".json"))
}

fn config_path(rel: &str) -> Result<PathBuf, String> {
    if rel.contains("..") || rel.starts_with('/') {
        return Err("invalid path".into());
    }
    Ok(home().join(".config").join(rel))
}

pub async fn read_config(rel: String) -> Result<String, String> {
    if !is_allowed_read(&rel) {
        return Err(format!("read not allowed: {rel}"));
    }
    // A missing file is "nothing configured yet", same as the shell treats it.
    Ok(std::fs::read_to_string(config_path(&rel)?).unwrap_or_default())
}

pub async fn write_config(rel: String, content: String) -> Result<(), String> {
    if !is_allowed_write(&rel) {
        return Err(format!("write not allowed: {rel}"));
    }
    // RFC-001: state files ewe-conf owns persist through it instead
    if let Some(res) = write_via_ewe_conf(&rel, &content).await {
        res?;
        crate::shell::poke_sync();
        return Ok(());
    }
    let path = config_path(&rel)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(estr)?;
    }
    // temp + rename: the shell either sees the old file or the new one.
    // The shell's own atomic writer (HyprMon.atomicWrite) emits content + "\n"
    // via its heredoc; match it exactly so alternating writers never churn the
    // file by a trailing byte.
    let mut body = content;
    body.push('\n');
    let tmp = path.with_extension("hs-tmp");
    std::fs::write(&tmp, body.as_bytes()).map_err(estr)?;
    std::fs::rename(&tmp, &path).map_err(estr)?;
    crate::shell::poke_sync();
    Ok(())
}

pub async fn remove_config(rel: String) -> Result<(), String> {
    if !is_allowed_write(&rel) {
        return Err(format!("remove not allowed: {rel}"));
    }
    let _ = std::fs::remove_file(config_path(&rel)?);
    crate::shell::poke_sync();
    Ok(())
}

// ── hyprctl ─────────────────────────────────────────────────────────────────

pub(crate) async fn run_out(bin: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(bin)
        .args(args)
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(estr)?;
    let mut s = String::from_utf8_lossy(&out.stdout).to_string();
    s.push_str(&String::from_utf8_lossy(&out.stderr));
    Ok(s)
}

/// Read-only hyprctl queries the panes need. First argument gates the shape.
pub async fn hyprctl_query(args: Vec<String>) -> Result<String, String> {
    let ok = match args.first().map(String::as_str) {
        Some("monitors") | Some("devices") | Some("getoption") => true,
        // --batch is only ever a series of getoption calls
        Some("--batch") => args
            .get(1)
            .map(|b| b.split(';').all(|c| c.trim().starts_with("getoption ")))
            .unwrap_or(false),
        _ => false,
    };
    if !ok {
        return Err("hyprctl arguments not allowed".into());
    }
    let v: Vec<&str> = args.iter().map(String::as_str).collect();
    run_out("hyprctl", &v).await
}

/// One `hl.…` statement on one line. No control character at all, not only
/// \n: \r ends a line in Lua too.
fn one_statement(t: &str) -> bool {
    t.starts_with("hl.") && !t.contains(|c: char| c.is_ascii_control())
}

/// The one eval runner (mirrors HyprMon.runEvals): each statement is a single
/// `hl.…` Lua line; any non-`ok` reply is an error the UI must surface.
pub async fn run_evals(stmts: Vec<String>) -> Result<(), String> {
    let mut errs: Vec<String> = Vec::new();
    for s in &stmts {
        let t = s.trim();
        if !one_statement(t) {
            return Err("only single-line hl.* statements are allowed".into());
        }
        let out = run_out("hyprctl", &["eval", t]).await?;
        if !out.trim_start().starts_with("ok") {
            errs.push(
                out.lines()
                    .next()
                    .unwrap_or("hyprctl eval failed")
                    .to_string(),
            );
        }
    }
    if errs.is_empty() {
        Ok(())
    } else {
        Err(errs.remove(0))
    }
}

/// The escape hatch for a black screen: wake dpms, then the frontend re-applies
/// the saved profile. The dispatch arg must be Lua on this Hyprland.
pub async fn dpms_on() -> Result<(), String> {
    let _ = run_out("hyprctl", &["dispatch", "hl.dsp.dpms(\"on\")"]).await?;
    Ok(())
}

/// Full config reload — needed when a change can only land via re-sourcing the
/// files (a window rule cannot be withdrawn at runtime, only added).
pub async fn hyprctl_reload() -> Result<(), String> {
    let _ = run_out("hyprctl", &["reload"]).await?;
    Ok(())
}

/// Which connectors can do adaptive sync at all, from
/// /sys/class/drm/card*-<connector>/vrr_capable. Hyprland silently ignores a
/// vrr rule the hardware can't honour, so the UI needs this to dim the toggle
/// instead of claiming "Applied" for a no-op. Missing node → not capable.
pub async fn vrr_caps() -> Result<serde_json::Value, String> {
    let mut map = serde_json::Map::new();
    if let Ok(rd) = std::fs::read_dir("/sys/class/drm") {
        for e in rd.flatten() {
            let fname = e.file_name().to_string_lossy().to_string();
            let Some((_, conn)) = fname.split_once('-') else {
                continue;
            };
            let cap = std::fs::read_to_string(e.path().join("vrr_capable"))
                .map(|s| s.trim() == "1")
                .unwrap_or(false);
            map.insert(conn.to_string(), serde_json::Value::Bool(cap));
        }
    }
    Ok(serde_json::Value::Object(map))
}

/// The system xkb registry (/usr/share/X11/xkb/rules/base.lst): every layout
/// and every variant xkeyboard-config ships — the same list other distros'
/// settings UIs offer (~250 layouts, ~900 variants). Returned in the UI's
/// {c, n} idiom; the curated KB_PRESETS array stays only as a fallback for
/// the day the file is missing.
pub async fn xkb_registry() -> Result<serde_json::Value, String> {
    let text =
        std::fs::read_to_string("/usr/share/X11/xkb/rules/base.lst").map_err(|e| e.to_string())?;
    let mut layouts: Vec<(String, String, Vec<serde_json::Value>)> = Vec::new();
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut section = String::new();
    for line in text.lines() {
        let t = line.trim();
        if let Some(s) = t.strip_prefix('!') {
            section = s.trim().to_string();
            continue;
        }
        if t.is_empty() {
            continue;
        }
        match section.as_str() {
            "layout" => {
                if let Some((code, name)) = t.split_once(char::is_whitespace) {
                    index.insert(code.to_string(), layouts.len());
                    layouts.push((code.to_string(), name.trim().to_string(), Vec::new()));
                }
            }
            "variant" => {
                // "  intl            us: English (US, intl., with dead keys)"
                if let Some((code, rest)) = t.split_once(char::is_whitespace) {
                    if let Some((layout, desc)) = rest.trim().split_once(':') {
                        if let Some(&i) = index.get(layout.trim()) {
                            layouts[i].2.push(serde_json::json!({
                                "c": code, "n": desc.trim()
                            }));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let arr: Vec<serde_json::Value> = layouts
        .into_iter()
        .map(|(c, n, variants)| serde_json::json!({ "c": c, "n": n, "variants": variants }))
        .collect();
    Ok(serde_json::Value::Array(arr))
}

// ── Time & Place ────────────────────────────────────────────────────────────
// The auto-timezone dispatcher (system/networkmanager/60-ewe-auto-timezone)
// honours two root-owned flag files: /etc/ewe/manual-timezone ("a human chose
// this zone, never touch it") and /etc/ewe/no-auto-timezone (kill switch).
// This pane is the ONLY writer of the latch; zone/NTP changes go through
// timedatectl, whose polkit policy prompts via the DE's own agent when needed.

pub async fn time_info() -> Result<Value, String> {
    let show = run_out("timedatectl", &["show"]).await?;
    let mut tz = String::new();
    let mut ntp = false;
    let mut synced = false;
    for line in show.lines() {
        if let Some(v) = line.strip_prefix("Timezone=") {
            tz = v.into();
        } else if let Some(v) = line.strip_prefix("NTP=") {
            ntp = v == "yes";
        } else if let Some(v) = line.strip_prefix("NTPSynchronized=") {
            synced = v == "yes";
        }
    }
    Ok(json!({
        "timezone": tz,
        "ntp": ntp,
        "ntpSynced": synced,
        "auto": !std::path::Path::new("/etc/ewe/manual-timezone").exists(),
        "killSwitch": std::path::Path::new("/etc/ewe/no-auto-timezone").exists(),
    }))
}

pub async fn list_timezones() -> Result<Vec<String>, String> {
    Ok(run_out("timedatectl", &["list-timezones"])
        .await?
        .lines()
        .map(String::from)
        .collect())
}

/// A manual pick sets the zone AND drops the latch, so auto-detect never
/// fights the human's choice (the dispatcher checks the latch first).
pub async fn set_timezone(tz: String) -> Result<(), String> {
    let ok_charset = tz
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "/_+-".contains(c));
    if !ok_charset || !std::path::Path::new(&format!("/usr/share/zoneinfo/{tz}")).exists() {
        return Err(format!("unknown timezone: {tz}"));
    }
    run_out("timedatectl", &["set-timezone", &tz]).await?;
    let _ = run_out(
        "pkexec",
        &[
            "sh",
            "-c",
            "mkdir -p /etc/ewe && touch /etc/ewe/manual-timezone",
        ],
    )
    .await;
    Ok(())
}

/// Auto on: remove the latch, clear the flap-throttle stamp, and give the
/// dispatcher an immediate shot instead of waiting for the next network
/// event. Auto off: latch the current zone as the human's choice.
pub async fn set_auto_timezone(on: bool) -> Result<(), String> {
    let script = if on {
        "rm -f /etc/ewe/manual-timezone /run/ewe-auto-timezone.stamp; \
         [ -x /etc/NetworkManager/dispatcher.d/60-ewe-auto-timezone ] && \
         exec /etc/NetworkManager/dispatcher.d/60-ewe-auto-timezone settings up || true"
    } else {
        "mkdir -p /etc/ewe && touch /etc/ewe/manual-timezone"
    };
    run_out("pkexec", &["sh", "-c", script]).await?;
    Ok(())
}

pub async fn set_ntp(on: bool) -> Result<(), String> {
    run_out(
        "timedatectl",
        &["set-ntp", if on { "true" } else { "false" }],
    )
    .await?;
    Ok(())
}

// ── Language / locale ───────────────────────────────────────────────────────
// The list source is glibc's /usr/share/i18n/SUPPORTED, UTF-8 entries only —
// the same parse the ewe-os installer uses (installer/src-tauri/src/lib.rs
// `locales`), so a machine offers the identical choices before and after
// install. Which of them are actually generated comes from localectl; picking
// an ungenerated one has to uncomment it in /etc/locale.gen and run
// locale-gen, which is root work — one pkexec prompt for the whole thing.

/// Only the locale shapes glibc itself accepts: "ll_CC.UTF-8", "C.UTF-8",
/// "sr_RS.UTF-8@latin". Anything else never reaches the shell script below.
pub(crate) fn valid_locale(l: &str) -> bool {
    !l.is_empty()
        && l.len() <= 64
        && l.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.@-".contains(c))
}

/// SUPPORTED lines look like "en_US.UTF-8 UTF-8" (and a few "aa_ER UTF-8");
/// the charset column is what decides, the first column is the LANG value.
pub(crate) fn supported_locales() -> Vec<String> {
    std::fs::read_to_string("/usr/share/i18n/SUPPORTED")
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let code = it.next()?;
            let charset = it.next().unwrap_or("");
            (charset == "UTF-8" || (charset.is_empty() && code.ends_with(".UTF-8")))
                .then(|| code.to_string())
        })
        .filter(|c| valid_locale(c))
        .collect()
}

/// Human label from the code: "ka_GE.UTF-8" → "Georgian (Georgia)". The maps
/// cover what people actually pick; the rest fall back to the raw code, which
/// is still searchable. Not a translation layer — English names on purpose,
/// like the installer, so the list sorts and searches predictably.
pub(crate) fn locale_label(code: &str) -> String {
    if code == "C.UTF-8" || code == "C" || code == "POSIX" {
        return "None (C / POSIX)".into();
    }
    // "sr_RS.UTF-8@latin" → modifier "latin", then charset off, then
    // "sr_RS" → ("sr", "RS")
    let (rest, modifier) = match code.split_once('@') {
        Some((b, m)) => (b, Some(m)),
        None => (code, None),
    };
    let base = rest.split('.').next().unwrap_or(rest);
    let (lang, region) = match base.split_once('_') {
        Some((l, r)) => (l, Some(r)),
        None => (base, None),
    };
    let lang_name = LANG_NAMES
        .iter()
        .find(|(c, _)| *c == lang)
        .map(|(_, n)| (*n).to_string())
        .unwrap_or_else(|| lang.to_string());
    let mut out = lang_name;
    if let Some(r) = region {
        let rn = REGION_NAMES
            .iter()
            .find(|(c, _)| *c == r)
            .map(|(_, n)| *n)
            .unwrap_or(r);
        out.push_str(&format!(" ({rn})"));
    }
    if let Some(m) = modifier {
        let mn = match m {
            "latin" => "Latin script",
            "cyrillic" => "Cyrillic script",
            "devanagari" => "Devanagari script",
            "euro" => "Euro",
            "valencia" => "Valencian",
            "abegede" => "Abegede",
            "saaho" => "Saaho",
            "iqtelif" => "İQTElif",
            other => other,
        };
        out.push_str(&format!(", {mn}"));
    }
    out
}

const LANG_NAMES: &[(&str, &str)] = &[
    ("aa", "Afar"),
    ("af", "Afrikaans"),
    ("am", "Amharic"),
    ("ar", "Arabic"),
    ("as", "Assamese"),
    ("az", "Azerbaijani"),
    ("be", "Belarusian"),
    ("bg", "Bulgarian"),
    ("bn", "Bengali"),
    ("br", "Breton"),
    ("bs", "Bosnian"),
    ("ca", "Catalan"),
    ("cs", "Czech"),
    ("cy", "Welsh"),
    ("da", "Danish"),
    ("de", "German"),
    ("el", "Greek"),
    ("en", "English"),
    ("eo", "Esperanto"),
    ("es", "Spanish"),
    ("et", "Estonian"),
    ("eu", "Basque"),
    ("fa", "Persian"),
    ("fi", "Finnish"),
    ("fil", "Filipino"),
    ("fo", "Faroese"),
    ("fr", "French"),
    ("fy", "Frisian"),
    ("ga", "Irish"),
    ("gd", "Scottish Gaelic"),
    ("gl", "Galician"),
    ("gu", "Gujarati"),
    ("he", "Hebrew"),
    ("hi", "Hindi"),
    ("hr", "Croatian"),
    ("hu", "Hungarian"),
    ("hy", "Armenian"),
    ("id", "Indonesian"),
    ("is", "Icelandic"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("ka", "Georgian"),
    ("kk", "Kazakh"),
    ("km", "Khmer"),
    ("kn", "Kannada"),
    ("ko", "Korean"),
    ("ku", "Kurdish"),
    ("ky", "Kyrgyz"),
    ("lb", "Luxembourgish"),
    ("lo", "Lao"),
    ("lt", "Lithuanian"),
    ("lv", "Latvian"),
    ("mg", "Malagasy"),
    ("mk", "Macedonian"),
    ("ml", "Malayalam"),
    ("mn", "Mongolian"),
    ("mr", "Marathi"),
    ("ms", "Malay"),
    ("mt", "Maltese"),
    ("my", "Burmese"),
    ("nb", "Norwegian Bokmål"),
    ("ne", "Nepali"),
    ("nl", "Dutch"),
    ("nn", "Norwegian Nynorsk"),
    ("oc", "Occitan"),
    ("or", "Odia"),
    ("pa", "Punjabi"),
    ("pl", "Polish"),
    ("ps", "Pashto"),
    ("pt", "Portuguese"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("si", "Sinhala"),
    ("sk", "Slovak"),
    ("sl", "Slovenian"),
    ("sq", "Albanian"),
    ("sr", "Serbian"),
    ("sv", "Swedish"),
    ("sw", "Swahili"),
    ("ta", "Tamil"),
    ("te", "Telugu"),
    ("tg", "Tajik"),
    ("th", "Thai"),
    ("tk", "Turkmen"),
    ("tl", "Tagalog"),
    ("tr", "Turkish"),
    ("tt", "Tatar"),
    ("ug", "Uyghur"),
    ("uk", "Ukrainian"),
    ("ur", "Urdu"),
    ("uz", "Uzbek"),
    ("vi", "Vietnamese"),
    ("wa", "Walloon"),
    ("yi", "Yiddish"),
    ("zh", "Chinese"),
    ("zu", "Zulu"),
];

const REGION_NAMES: &[(&str, &str)] = &[
    ("AE", "United Arab Emirates"),
    ("AR", "Argentina"),
    ("AT", "Austria"),
    ("AU", "Australia"),
    ("AZ", "Azerbaijan"),
    ("BA", "Bosnia and Herzegovina"),
    ("BD", "Bangladesh"),
    ("BE", "Belgium"),
    ("BG", "Bulgaria"),
    ("BO", "Bolivia"),
    ("BR", "Brazil"),
    ("BY", "Belarus"),
    ("CA", "Canada"),
    ("CH", "Switzerland"),
    ("CL", "Chile"),
    ("CN", "China"),
    ("CO", "Colombia"),
    ("CR", "Costa Rica"),
    ("CU", "Cuba"),
    ("CY", "Cyprus"),
    ("CZ", "Czechia"),
    ("DE", "Germany"),
    ("DK", "Denmark"),
    ("DO", "Dominican Republic"),
    ("DZ", "Algeria"),
    ("EC", "Ecuador"),
    ("EE", "Estonia"),
    ("EG", "Egypt"),
    ("ES", "Spain"),
    ("FI", "Finland"),
    ("FO", "Faroe Islands"),
    ("FR", "France"),
    ("GB", "United Kingdom"),
    ("GE", "Georgia"),
    ("GR", "Greece"),
    ("GT", "Guatemala"),
    ("HK", "Hong Kong"),
    ("HN", "Honduras"),
    ("HR", "Croatia"),
    ("HU", "Hungary"),
    ("ID", "Indonesia"),
    ("IE", "Ireland"),
    ("IL", "Israel"),
    ("IN", "India"),
    ("IQ", "Iraq"),
    ("IR", "Iran"),
    ("IS", "Iceland"),
    ("IT", "Italy"),
    ("JO", "Jordan"),
    ("JP", "Japan"),
    ("KE", "Kenya"),
    ("KG", "Kyrgyzstan"),
    ("KH", "Cambodia"),
    ("KR", "South Korea"),
    ("KW", "Kuwait"),
    ("KZ", "Kazakhstan"),
    ("LA", "Laos"),
    ("LB", "Lebanon"),
    ("LK", "Sri Lanka"),
    ("LT", "Lithuania"),
    ("LU", "Luxembourg"),
    ("LV", "Latvia"),
    ("LY", "Libya"),
    ("MA", "Morocco"),
    ("ME", "Montenegro"),
    ("MG", "Madagascar"),
    ("MK", "North Macedonia"),
    ("MM", "Myanmar"),
    ("MN", "Mongolia"),
    ("MT", "Malta"),
    ("MX", "Mexico"),
    ("MY", "Malaysia"),
    ("NG", "Nigeria"),
    ("NI", "Nicaragua"),
    ("NL", "Netherlands"),
    ("NO", "Norway"),
    ("NP", "Nepal"),
    ("NZ", "New Zealand"),
    ("OM", "Oman"),
    ("PA", "Panama"),
    ("PE", "Peru"),
    ("PH", "Philippines"),
    ("PK", "Pakistan"),
    ("PL", "Poland"),
    ("PR", "Puerto Rico"),
    ("PT", "Portugal"),
    ("PY", "Paraguay"),
    ("QA", "Qatar"),
    ("RO", "Romania"),
    ("RS", "Serbia"),
    ("RU", "Russia"),
    ("SA", "Saudi Arabia"),
    ("SE", "Sweden"),
    ("SG", "Singapore"),
    ("SI", "Slovenia"),
    ("SK", "Slovakia"),
    ("SV", "El Salvador"),
    ("SY", "Syria"),
    ("TH", "Thailand"),
    ("TJ", "Tajikistan"),
    ("TM", "Turkmenistan"),
    ("TN", "Tunisia"),
    ("TR", "Türkiye"),
    ("TW", "Taiwan"),
    ("TZ", "Tanzania"),
    ("UA", "Ukraine"),
    ("UG", "Uganda"),
    ("US", "United States"),
    ("UY", "Uruguay"),
    ("UZ", "Uzbekistan"),
    ("VE", "Venezuela"),
    ("VN", "Vietnam"),
    ("YE", "Yemen"),
    ("ZA", "South Africa"),
    ("ZW", "Zimbabwe"),
];

/// Current LANG plus every choice. localectl is the authority (it is what
/// `set-locale` writes through); /etc/locale.conf is the fallback for a
/// session where localed is not reachable.
pub async fn locale_info() -> Result<Value, String> {
    let mut current = String::new();
    for line in run_out("localectl", &["status"])
        .await
        .unwrap_or_default()
        .lines()
    {
        // "   System Locale: LANG=en_US.UTF-8" — later lines carry LC_* only
        if let Some(v) = line.trim().strip_prefix("System Locale: LANG=") {
            current = v.split_whitespace().next().unwrap_or("").to_string();
        }
    }
    if current.is_empty() {
        current = std::fs::read_to_string("/etc/locale.conf")
            .unwrap_or_default()
            .lines()
            .find_map(|l| {
                l.trim()
                    .strip_prefix("LANG=")
                    .map(|v| v.trim_matches('"').to_string())
            })
            .unwrap_or_default();
    }
    let generated: std::collections::HashSet<String> = run_out("localectl", &["list-locales"])
        .await
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    let mut choices: Vec<Value> = supported_locales()
        .into_iter()
        .map(|c| {
            json!({
                "code": c,
                "label": locale_label(&c),
                "generated": generated.contains(&c),
            })
        })
        .collect();
    // Generated (ready-to-use) locales first, then alphabetical by label —
    // the ones you can switch to without a locale-gen wait float to the top.
    choices.sort_by(|a, b| {
        let ga = a["generated"].as_bool().unwrap_or(false);
        let gb = b["generated"].as_bool().unwrap_or(false);
        gb.cmp(&ga).then_with(|| {
            a["label"]
                .as_str()
                .unwrap_or("")
                .cmp(b["label"].as_str().unwrap_or(""))
        })
    });
    Ok(json!({
        "current": current,
        "currentLabel": locale_label(&current),
        "generated": generated.contains(&current),
        "choices": choices,
    }))
}

/// The system locale as localectl reports it (`LANG=…` and any `LC_*=…`),
/// /etc/locale.conf when localed is not reachable. Order kept, LANG first.
pub(crate) async fn system_locale_vars() -> Vec<(String, String)> {
    let mut vars =
        parse_locale_status(&run_out("localectl", &["status"]).await.unwrap_or_default());
    if vars.is_empty() {
        vars = parse_locale_conf(&std::fs::read_to_string("/etc/locale.conf").unwrap_or_default());
    }
    vars
}

/// "   System Locale: LANG=en_US.UTF-8\n                  LC_TIME=de_DE.UTF-8\n
///  VC Keymap: …" → [("LANG", …), ("LC_TIME", …)]
pub(crate) fn parse_locale_status(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        let t = line.trim();
        let assignment = if let Some(rest) = t.strip_prefix("System Locale:") {
            inside = true;
            rest.trim()
        } else if inside && !t.contains(": ") {
            t
        } else {
            inside = false;
            continue;
        };
        if let Some((k, v)) = assignment.split_once('=') {
            if locale_var_ok(k) && !v.is_empty() {
                out.push((k.to_string(), v.trim_matches('"').to_string()));
            }
        }
    }
    out
}

fn parse_locale_conf(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.trim().split_once('='))
        .filter(|(k, v)| locale_var_ok(k) && !v.is_empty())
        .map(|(k, v)| (k.to_string(), v.trim_matches('"').to_string()))
        .collect()
}

/// LANG, LANGUAGE and the LC_* categories (never LC_ALL: localectl refuses it)
pub(crate) fn locale_var_ok(k: &str) -> bool {
    k == "LANG"
        || k == "LANGUAGE"
        || (k.starts_with("LC_")
            && k != "LC_ALL"
            && k.len() > 3
            && k[3..].chars().all(|c| c.is_ascii_uppercase()))
}

/// A value safe inside the root script's single quotes: a locale, or for
/// LANGUAGE a ':'-separated list of them.
pub(crate) fn locale_value_ok(k: &str, v: &str) -> bool {
    if k == "LANGUAGE" {
        !v.is_empty() && v.len() <= 256 && v.split(':').all(valid_locale)
    } else {
        valid_locale(v)
    }
}

/// The root script's head when `l` is not generated yet: uncomment (or
/// append) its row in /etc/locale.gen and run locale-gen. "" when it is.
pub(crate) async fn locale_gen_part(l: &str) -> String {
    let generated = run_out("localectl", &["list-locales"])
        .await
        .unwrap_or_default()
        .lines()
        .any(|x| x.trim() == l);
    if generated {
        return String::new();
    }
    // "en_US.UTF-8 UTF-8" is the locale.gen row shape; a locale missing
    // from the file entirely (a trimmed template) gets appended.
    format!(
        "if grep -q '^{l} ' /etc/locale.gen; then :; \
         elif grep -q '^#{l} ' /etc/locale.gen; then sed -i 's|^#{l} |{l} |' /etc/locale.gen; \
         else printf '%s UTF-8\\n' '{l}' >> /etc/locale.gen; fi && \
         locale-gen >/dev/null && "
    )
}

/// `localectl set-locale` with EVERY variable named — it replaces the whole
/// set, so a LANG change without the LC_* would drop the regional formats
/// (and a formats change without LANG the language). The fallback writes
/// the same lines to /etc/locale.conf. Callers validated every pair.
pub(crate) fn set_locale_script(gen_part: &str, vars: &[(String, String)]) -> String {
    let args: Vec<String> = vars.iter().map(|(k, v)| format!("'{k}={v}'")).collect();
    let lines: Vec<String> = vars.iter().map(|(k, v)| format!("{k}={v}")).collect();
    format!(
        "{gen_part}( localectl set-locale {} || printf '%s\\n' {} > /etc/locale.conf )",
        args.join(" "),
        lines
            .iter()
            .map(|l| format!("'{l}'"))
            .collect::<Vec<_>>()
            .join(" ")
    )
}

/// Run a root script behind ONE polkit prompt; a cancelled or refused prompt
/// is an error the pane shows (it must never report a change it did not make).
pub(crate) async fn pkexec_script(script: &str, what: &str) -> Result<(), String> {
    let out = Command::new("pkexec")
        .args(["sh", "-c", script])
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(estr)?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err
            .lines()
            .rev()
            .find(|x| !x.trim().is_empty())
            .unwrap_or("not authorised")
            .trim();
        return Err(format!("could not {what}: {line}"));
    }
    Ok(())
}

/// One pkexec prompt does everything: uncomment (or append) the entry in
/// /etc/locale.gen, generate it if it is not already, then set LANG through
/// localectl (which as root needs no second polkit round-trip). An already
/// generated locale skips locale-gen — it takes seconds per entry and there
/// is nothing to build. The locale must come from SUPPORTED: the charset
/// check above is what keeps the string shell-safe inside the script. The
/// regional formats (LC_*, Time and place → Formats) are kept as they are.
pub async fn set_locale(locale: String) -> Result<(), String> {
    let l = locale.trim().to_string();
    if !valid_locale(&l) || !supported_locales().contains(&l) {
        return Err(format!("unknown locale: {l}"));
    }
    let mut vars = vec![("LANG".to_string(), l.clone())];
    vars.extend(
        system_locale_vars()
            .await
            .into_iter()
            .filter(|(k, v)| k != "LANG" && locale_value_ok(k, v)),
    );
    let script = set_locale_script(&locale_gen_part(&l).await, &vars);
    pkexec_script(&script, "set locale").await
}

// ── On-demand installs (the wave contract) ──────────────────────────────────
// ONE pattern for everything Settings installs when asked (spelling
// dictionaries, apps' language packs, input methods): official-repo packages
// only, names held to an allow-list of families, `pkexec pacman -S --needed
// --noconfirm` — one polkit prompt — and JSON back. Never in common.list:
// these are per-language and per-person.

/// The families this app may install: spelling dictionaries, the apps'
/// language packs, input methods (fcitx5 + engines).
pub(crate) fn install_name_ok(n: &str) -> bool {
    const FAMILIES: &[&str] = &[
        "hunspell-",
        "firefox-i18n-",
        "thunderbird-i18n-",
        "libreoffice-fresh-",
        "libreoffice-still-",
        "fcitx5-",
    ];
    let tail = if n == "fcitx5" {
        Some("x")
    } else {
        FAMILIES.iter().find_map(|f| n.strip_prefix(f))
    };
    n.len() <= 64
        && tail.is_some_and(|t| {
            !t.is_empty()
                && !t.starts_with('-')
                && t.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        })
}

/// "error: target not found: x" / "error: package 'x' was not found" → x
fn pacman_missing(stderr: &str) -> Vec<String> {
    stderr
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            l.strip_prefix("error: target not found: ")
                .map(|x| x.trim().to_string())
                .or_else(|| {
                    l.strip_prefix("error: package '")
                        .and_then(|r| r.split_once('\''))
                        .map(|(x, _)| x.to_string())
                })
        })
        .collect()
}

pub async fn install_packages(names: Vec<String>) -> Result<Value, String> {
    let mut want: Vec<String> = Vec::new();
    for n in names.iter().map(|n| n.trim()) {
        if !install_name_ok(n) {
            return Err(format!("not something Settings installs: {n}"));
        }
        if !want.iter().any(|w| w == n) {
            want.push(n.to_string());
        }
    }
    if want.is_empty() || want.len() > 32 {
        return Err("nothing to install".into());
    }
    // Komble (or a terminal) in the middle of a transaction: say so before
    // asking for a password that would only end in "unable to lock database"
    if std::path::Path::new("/var/lib/pacman/db.lck").exists() {
        return Err(
            "Another installation is running (Komble?). Try again when it has finished.".into(),
        );
    }
    // only what the sync databases carry: an AUR-only or mistyped name is
    // refused here, not halfway through a root pacman run
    let probe = Command::new("pacman")
        .args(["-Sp", "--print-format", "%n", "--"])
        .args(&want)
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(estr)?;
    if !probe.status.success() {
        let missing = pacman_missing(&String::from_utf8_lossy(&probe.stderr));
        return Err(if missing.is_empty() {
            "the package lists could not be read".into()
        } else {
            format!("not in the official repositories: {}", missing.join(", "))
        });
    }
    // already installed → nothing to ask a password for
    let q = Command::new("pacman")
        .args(["-Q", "--"])
        .args(&want)
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(estr)?;
    let absent = pacman_missing(&String::from_utf8_lossy(&q.stderr));
    let todo: Vec<String> = want
        .iter()
        .filter(|n| absent.contains(n))
        .cloned()
        .collect();
    if todo.is_empty() {
        return Ok(json!({ "ok": true, "installed": [], "already": want }));
    }
    let out = Command::new("pkexec")
        .args(["pacman", "-S", "--needed", "--noconfirm", "--"])
        .args(&todo)
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(estr)?;
    if !out.status.success() {
        // 126/127: the prompt was dismissed or refused
        if matches!(out.status.code(), Some(126) | Some(127)) {
            return Err("Not installed: the password prompt was cancelled.".into());
        }
        let all = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        if all.contains("unable to lock database") {
            return Err("Another install is running. Try again when it has finished.".into());
        }
        let line = all
            .lines()
            .rev()
            .find(|x| !x.trim().is_empty())
            .unwrap_or("not authorised")
            .trim()
            .to_string();
        return Err(format!("could not install: {line}"));
    }
    Ok(json!({ "ok": true, "installed": todo }))
}

// ── typing in other languages (ewe-ime — fcitx5, on demand) ────────────────
// The tool owns everything: [desktop.ime] through ewe-conf, fcitx5's
// profile, the session environment, the process. This only passes a fixed
// verb and a checked input method name.

fn valid_im(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
}

pub async fn ime(args: Vec<String>) -> Result<Value, String> {
    let verb = args.first().map(String::as_str).unwrap_or("");
    let rest: &[String] = args.get(1..).unwrap_or(&[]);
    let ok = match verb {
        "status" | "catalog" | "sizes" | "current" | "enable" | "disable" | "apply"
        | "configure" => rest.is_empty(),
        "add" | "remove" => rest.len() == 1 && valid_im(&rest[0]),
        _ => false,
    };
    if !ok {
        return Err(format!("ewe-ime: refused {args:?}"));
    }
    let Some(bin) = ewe_tool("ewe-ime") else {
        return Err("Typing in other languages needs ewe 0.46 or newer".into());
    };
    let out = Command::new("python3")
        .arg(bin)
        .args(&args)
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(estr)?;
    let text = String::from_utf8_lossy(&out.stdout);
    let v: Value = serde_json::from_str(text.trim())
        .map_err(|_| format!("ewe-ime: unreadable reply: {}", text.trim()))?;
    if v.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(v)
    } else {
        Err(v
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("typing in other languages: something went wrong")
            .to_string())
    }
}

// ── named actions (fixed scripts, no free-form shell from the frontend) ─────

async fn run_sh(script: &str) -> Result<String, String> {
    let out = Command::new("sh")
        .args(["-c", script])
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(estr)?;
    let mut s = String::from_utf8_lossy(&out.stdout).to_string();
    s.push_str(&String::from_utf8_lossy(&out.stderr));
    Ok(s)
}

/// wallpaper.sh is the single authority on backends; ask it.
pub async fn wallpaper_backend() -> Result<String, String> {
    run_sh("\"$HOME/.config/hypr/scripts/wallpaper.sh\" --backend 2>/dev/null").await
}

/// Re-apply wallpapers; error:/note: lines come back for the banner.
pub async fn wallpaper_reapply() -> Result<String, String> {
    run_sh("\"$HOME/.config/hypr/scripts/wallpaper.sh\" --reapply 2>&1").await
}

/// Restart hypridle on the generated config (Screensaver pane). The sleep lets
/// the atomic temp+rename land before hypridle reads the file.
pub async fn restart_hypridle() -> Result<(), String> {
    let _ = run_sh(
        "pkill -x hypridle; sleep 0.6; setsid hypridle -c \"$HOME/.config/hypr/generated/hypridle.conf\" >/dev/null 2>&1 &",
    )
    .await;
    Ok(())
}

/// The shell as a whole (ewe.service: bar, dock, panels). Windows stay open —
/// only Quickshell restarts. The fallback for a change that did not apply
/// live, and for an update that replaced the shell's files under a running qs.
pub async fn restart_shell() -> Result<(), String> {
    let out = Command::new("systemctl")
        .args(["--user", "restart", "ewe.service"])
        .output()
        .await
        .map_err(estr)?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Per-window keyboard-layout daemon control. The [k] pattern trick keeps
/// pgrep/pkill from matching the wrapping `sh -c` itself.
pub async fn per_window_kb(action: String) -> Result<bool, String> {
    match action.as_str() {
        "status" => {}
        "on" => {
            let _ = run_sh("rm -f \"$HOME/.config/hypr/generated/kb-per-window.disabled\"; pgrep -f \"[k]b-per-window.py\" >/dev/null || setsid python3 \"$HOME/.config/hypr/scripts/kb-per-window.py\" >/dev/null 2>&1 &").await;
        }
        "off" => {
            let _ = run_sh("mkdir -p \"$HOME/.config/hypr/generated\"; touch \"$HOME/.config/hypr/generated/kb-per-window.disabled\"; pkill -f \"[k]b-per-window.py\"").await;
        }
        "restart" => {
            let _ = run_sh("pgrep -f \"[k]b-per-window.py\" >/dev/null && { pkill -f \"[k]b-per-window.py\"; sleep 0.3; setsid python3 \"$HOME/.config/hypr/scripts/kb-per-window.py\" >/dev/null 2>&1 & }; true").await;
        }
        _ => return Err("unknown action".into()),
    }
    if action == "on" || action == "off" {
        crate::shell::poke_sync(); // the disabled-flag file travels in the sync bundle
    }
    // settle, then report the live truth
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let out = run_sh("pgrep -f \"[k]b-per-window.py\" >/dev/null && echo yes || echo no").await?;
    Ok(out.trim() == "yes")
}

/// GTK/Qt/icon/cursor theming in one pass — colorscheme.sh is the single
/// authority (same script the shell runs at startup).
pub async fn apply_colorscheme(scheme: String, accent: String) -> Result<(), String> {
    if scheme != "dark" && scheme != "light" {
        return Err("scheme must be dark|light".into());
    }
    let acc = accent.trim_start_matches('#').to_string();
    if !acc.chars().all(|c| c.is_ascii_hexdigit()) || (acc.len() != 6 && acc.len() != 8) {
        return Err("accent must be a hex colour".into());
    }
    let _ = run_sh(&format!(
        "\"$HOME/.config/quickshell/scripts/colorscheme.sh\" {scheme} {acc} >/dev/null 2>&1 &"
    ))
    .await;
    crate::shell::poke_sync();
    Ok(())
}

/// The `ewe-theme scheme` verbs that write ewe.conf. `list`, `show` and
/// `export` only read it, so they must never ask for a sync.
fn scheme_verb_writes(verb: &str) -> bool {
    matches!(
        verb,
        "apply" | "import" | "duplicate" | "remove" | "set" | "from-wallpaper"
    )
}

/// `ewe-theme scheme <verb> …` — the palette side of Appearance. Verbs and
/// arguments are checked here (argv, never a shell); ewe-theme writes
/// ewe.conf through ewe-conf, whose hooks repaint the shell and the
/// toolkits, so nothing else in this app has to run for a scheme change.
pub async fn theme_scheme(args: Vec<String>) -> Result<Value, String> {
    const VERBS: &[&str] = &[
        "list",
        "show",
        "apply",
        "import",
        "duplicate",
        "remove",
        "export",
        "set",
        "from-wallpaper",
    ];
    let Some(verb) = args.first() else {
        return Err("no verb".into());
    };
    if !VERBS.contains(&verb.as_str()) {
        return Err(format!("unknown scheme verb {verb:?}"));
    }
    for a in &args[1..] {
        if a.len() > 512 || a.contains('\0') {
            return Err("bad argument".into());
        }
    }
    let Some(bin) = ewe_tool("ewe-theme") else {
        return Err("ewe-theme not installed".into());
    };
    let out = Command::new("python3")
        .arg(bin)
        .arg("scheme")
        .args(&args)
        .output()
        .await
        .map_err(estr)?;
    // Only a verb that changed ewe.conf has anything to sync. Opening
    // Appearance runs `list` plus one `show` per scheme, and each of those
    // used to poke the shell's sync as if something had been saved.
    if scheme_verb_writes(verb) {
        crate::shell::poke_sync();
    }
    if verb == "export" {
        return Ok(
            json!({ "ok": out.status.success(), "yaml": String::from_utf8_lossy(&out.stdout) }),
        );
    }
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| {
        format!(
            "ewe-theme: unreadable reply: {}",
            String::from_utf8_lossy(&out.stderr)
        )
    })?;
    if v.get("ok") == Some(&Value::Bool(false)) {
        return Err(v
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("scheme command failed")
            .to_string());
    }
    Ok(v)
}

// ── wallpapers ──────────────────────────────────────────────────────────────

const WP_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "gif", "mp4", "webm", "mkv", "mov", "m4v",
];

pub async fn default_wallpaper_dir() -> Result<String, String> {
    let h = home();
    // the shipped ewe set first (config-farm resolution finds the checkout's
    // copy; /usr/share/ewe covers packaged installs), then the user's folders
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(farm) = std::fs::canonicalize(h.join(".config/quickshell")) {
        if let Some(root) = farm.parent().and_then(|p| p.parent()) {
            dirs.push(root.join("system/branding/wallpapers"));
        }
    }
    dirs.push(PathBuf::from("/usr/share/ewe/system/branding/wallpapers"));
    dirs.extend([h.join("Pictures/Wallpapers"), h.join("Pictures"), h.clone()]);
    for d in dirs {
        if d.is_dir() {
            return Ok(d.to_string_lossy().to_string());
        }
    }
    Ok(h.to_string_lossy().to_string())
}

/// Image/video files directly inside `dir` (no recursion — same as the shell).
pub async fn list_wallpapers(dir: String) -> Result<Vec<String>, String> {
    let p = PathBuf::from(&dir);
    if !p.is_absolute() || !p.starts_with(home()) {
        return Err("directory must be inside your home".into());
    }
    let mut out: Vec<String> = Vec::new();
    let rd = match std::fs::read_dir(&p) {
        Ok(r) => r,
        Err(_) => return Ok(out),
    };
    for e in rd.flatten() {
        let path = e.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        if WP_EXTS.contains(&ext.as_str()) {
            out.push(path.to_string_lossy().to_string());
        }
    }
    out.sort();
    Ok(out)
}

// ── startup pane: installed applications ────────────────────────────────────

fn parse_desktop_file(path: &std::path::Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut name = String::new();
    let mut exec = String::new();
    let mut icon = String::new();
    let mut comment = String::new();
    let mut wm_class = String::new();
    let mut in_entry = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_entry = l == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some((k, v)) = l.split_once('=') {
            match k {
                "NoDisplay" | "Hidden" if v.trim() == "true" => return None,
                "Type" if v.trim() != "Application" => return None,
                "Name" if name.is_empty() => name = v.trim().to_string(),
                "Exec" if exec.is_empty() => exec = v.trim().to_string(),
                "Icon" if icon.is_empty() => icon = v.trim().to_string(),
                "Comment" if comment.is_empty() => comment = v.trim().to_string(),
                // window class for rule matching (Window Rules pane); absent
                // for most Wayland apps, whose app-id equals the desktop id
                "StartupWMClass" if wm_class.is_empty() => wm_class = v.trim().to_string(),
                _ => {}
            }
        }
    }
    if name.is_empty() || exec.is_empty() {
        return None;
    }
    let id = path.file_stem()?.to_str()?.to_string();
    Some(
        json!({ "id": id, "name": name, "exec": exec, "icon": icon, "comment": comment, "wmClass": wm_class }),
    )
}

/// Launchable applications, for the Startup pane's picker.
pub async fn desktop_apps() -> Result<Vec<Value>, String> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        home().join(".local/share/applications"),
    ];
    if let Ok(x) = std::env::var("XDG_DATA_DIRS") {
        for d in x.split(':') {
            let p = PathBuf::from(d).join("applications");
            if !dirs.contains(&p) {
                dirs.push(p);
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<Value> = Vec::new();
    for dir in dirs {
        let rd = match std::fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) != Some("desktop") {
                continue;
            }
            let id = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            if id.is_empty() || !seen.insert(id) {
                continue; // earlier dir wins, same as the desktop's lookup order
            }
            if let Some(v) = parse_desktop_file(&p) {
                out.push(v);
            }
        }
    }
    out.sort_by(|a, b| {
        a["name"]
            .as_str()
            .unwrap_or("")
            .to_lowercase()
            .cmp(&b["name"].as_str().unwrap_or("").to_lowercase())
    });
    Ok(out)
}

/// The applications directories, in the desktop's lookup order (the user's
/// own first, then XDG_DATA_DIRS, then the usual system places).
fn application_dirs() -> Vec<PathBuf> {
    let data_home = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/share"));
    let mut dirs = vec![data_home.join("applications")];
    let sys = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    for d in sys.split(':').filter(|d| !d.is_empty()) {
        dirs.push(PathBuf::from(d).join("applications"));
    }
    for d in ["/usr/local/share/applications", "/usr/share/applications"] {
        dirs.push(PathBuf::from(d));
    }
    let mut seen = std::collections::HashSet::new();
    dirs.retain(|d| seen.insert(d.clone()));
    dirs
}

/// The untranslated `Name=` of a desktop entry's [Desktop Entry] group.
/// Unlike the app picker, a hidden entry (NoDisplay, like kitty-open) still
/// has a name worth showing: it can be someone's default app.
fn desktop_entry_name(text: &str) -> Option<String> {
    let mut in_entry = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_entry = l == "[Desktop Entry]";
            continue;
        }
        if in_entry {
            if let Some(v) = l.strip_prefix("Name=") {
                let v = v.trim();
                if !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

/// "brave-browser.desktop" (or the bare id) → "Brave Web Browser", looked up
/// in `dirs` in order; None when no readable entry names it.
fn desktop_name_in(dirs: &[PathBuf], id: &str) -> Option<String> {
    let id = id.trim();
    let id = id.strip_suffix(".desktop").unwrap_or(id);
    if !valid_desktop_id(id) {
        return None;
    }
    dirs.iter().find_map(|d| {
        std::fs::read_to_string(d.join(format!("{id}.desktop")))
            .ok()
            .and_then(|t| desktop_entry_name(&t))
    })
}

/// Display names for desktop ids (Default apps, the default browser):
/// `{ "brave-browser.desktop": "Brave Web Browser", … }`. An id with no
/// readable entry is left out, and the page falls back to a tidied id.
pub async fn app_names(ids: Vec<String>) -> Result<Value, String> {
    let dirs = application_dirs();
    let mut map = serde_json::Map::new();
    for id in ids.iter().take(256) {
        if let Some(n) = desktop_name_in(&dirs, id) {
            map.insert(id.clone(), Value::String(n));
        }
    }
    Ok(Value::Object(map))
}

// ── default apps (xdg-mime / gio) ───────────────────────────────────────────

fn valid_desktop_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '@' | '+'))
}

fn valid_mime(m: &str) -> bool {
    !m.is_empty()
        && m.len() <= 128
        && m.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '+'))
}

pub async fn mime_default(mime: String) -> Result<String, String> {
    if !valid_mime(&mime) {
        return Err("invalid mime".into());
    }
    Ok(run_out("xdg-mime", &["query", "default", &mime])
        .await?
        .trim()
        .to_string())
}

/// Apps that can handle a mime type — `gio mime` recommended, falling back to
/// registered (same as the shell's probe).
pub async fn mime_apps(mime: String) -> Result<Vec<String>, String> {
    if !valid_mime(&mime) {
        return Err("invalid mime".into());
    }
    let text = run_out("gio", &["mime", &mime]).await.unwrap_or_default();
    let mut rec: Vec<String> = Vec::new();
    let mut reg: Vec<String> = Vec::new();
    let mut mode = 0;
    for line in text.lines() {
        if line.starts_with("Recommended applications:") {
            mode = 1;
            continue;
        }
        if line.starts_with("Registered applications:") {
            mode = 2;
            continue;
        }
        if !line.starts_with('\t') && !line.starts_with(' ') {
            mode = 0;
            continue;
        }
        let id = line.trim().to_string();
        if id.is_empty() {
            continue;
        }
        if mode == 1 {
            rec.push(id);
        } else if mode == 2 {
            reg.push(id);
        }
    }
    Ok(if rec.is_empty() { reg } else { rec })
}

pub async fn set_mime_default(
    desktop_id: String,
    mimes: Vec<String>,
    set_browser: bool,
) -> Result<(), String> {
    if !valid_desktop_id(&desktop_id) {
        return Err("invalid desktop id".into());
    }
    for m in &mimes {
        if !valid_mime(m) {
            return Err("invalid mime".into());
        }
        let _ = run_out("xdg-mime", &["default", &desktop_id, m]).await?;
    }
    if set_browser {
        let _ = run_out("xdg-settings", &["set", "default-web-browser", &desktop_id]).await?;
    }
    crate::shell::poke_sync(); // mimeapps.list travels in the sync bundle
    Ok(())
}

// ── system diagnostics (System pane) ────────────────────────────────────────

pub async fn diagnostics() -> Result<Value, String> {
    let text = run_sh(concat!(
        "echo \"gsession=$(systemctl --user is-active graphical-session.target 2>/dev/null)\";",
        "echo \"portal=$(systemctl --user is-active xdg-desktop-portal 2>/dev/null)\";",
        "echo \"portal_hypr=$(systemctl --user is-active xdg-desktop-portal-hyprland 2>/dev/null)\";",
        "echo \"portal_gtk=$(systemctl --user is-active xdg-desktop-portal-gtk 2>/dev/null)\";",
        // the Open and Save windows (ewe RFC-011): ewe's picker when the portal
        // routes files to ewe-portal (started on demand), GTK's on an older ewe
        "echo \"portal_files=$(ewe-portal status 2>/dev/null | grep -q 'ewe.: true' && echo active || systemctl --user is-active xdg-desktop-portal-gtk 2>/dev/null)\";",
        "echo \"browser=$(xdg-settings get default-web-browser 2>/dev/null)\";",
        "echo \"gpu=$(lspci -k 2>/dev/null | grep -A3 -iE 'VGA|Display|3D' | grep -i 'driver in use' | head -1 | sed 's/.*use: //')\";",
        "echo \"mem=$(free -b 2>/dev/null | awk '/Mem:/{print $3\" \"$2}')\";",
        "echo \"disk=$(df -B1 / 2>/dev/null | awk 'NR==2{print $3\" \"$2}')\";",
        "echo \"kernel=$(uname -r)\";",
        "echo \"hypr=$(hyprctl version 2>/dev/null | head -1)\";",
        "echo \"hypridle=$(command -v hypridle >/dev/null && echo yes || echo no)\"",
    ))
    .await?;
    let mut map = serde_json::Map::new();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            map.insert(k.to_string(), Value::String(v.to_string()));
        }
    }
    // Said the way people read them: "Hyprland 0.57.0", "12.0 GB of 30.8 GB
    // in use", not the build banner and raw byte counts. The raw text stays
    // under *_raw for a tooltip.
    let get = |k: &str| map.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let (hypr, mem, disk) = (get("hypr"), get("mem"), get("disk"));
    map.insert("hypr_raw".into(), Value::String(hypr.clone()));
    map.insert(
        "hypr".into(),
        Value::String(hypr_version(&hypr).unwrap_or_default()),
    );
    map.insert(
        "mem".into(),
        Value::String(used_of(&mem, "in use").unwrap_or_default()),
    );
    map.insert(
        "disk".into(),
        Value::String(used_of(&disk, "used").unwrap_or_default()),
    );
    Ok(Value::Object(map))
}

/// The version out of `hyprctl version`'s first line, which has read
/// "Hyprland 0.57.0 built from branch v0.57.0 at commit 0aa6745f… clean
/// (VERSION: bump to 0.57.0)" and, on older builds, "Hyprland, built from
/// branch  at commit …" (no number). → "0.57.0", or None.
fn hypr_version(line: &str) -> Option<String> {
    let is_ver = |s: &str| {
        let s = s.trim_start_matches('v');
        let parts: Vec<&str> = s.split('.').collect();
        parts.len() >= 2
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    };
    let words: Vec<&str> = line
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | ':'))
        .map(|w| w.trim_end_matches('.'))
        .filter(|w| !w.is_empty())
        .collect();
    // "Hyprland 0.57.0", then "branch v0.57.0", then "bump to 0.57.0"
    let after = |key: &str| {
        words
            .windows(2)
            .find(|w| w[0] == key && is_ver(w[1]))
            .map(|w| w[1].trim_start_matches('v').to_string())
    };
    after("Hyprland").or_else(|| after("branch")).or_else(|| {
        words
            .iter()
            .find(|w| is_ver(w))
            .map(|w| w.trim_start_matches('v').to_string())
    })
}

/// Bytes the way the desktop shows sizes: 1024-based, one decimal under 100.
fn human_bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 || v >= 100.0 {
        format!("{} {}", v.round() as u64, UNITS[i])
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

/// "<used> <total>" in bytes → "12.0 GB of 30.8 GB in use".
fn used_of(pair: &str, word: &str) -> Option<String> {
    let mut it = pair.split_whitespace().map(|s| s.parse::<u64>().ok());
    let (used, total) = (it.next()??, it.next()??);
    if total == 0 {
        return None;
    }
    Some(format!(
        "{} of {} {word}",
        human_bytes(used),
        human_bytes(total)
    ))
}

// ── power ───────────────────────────────────────────────────────────────────

fn read_sys(p: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(p)
        .ok()
        .map(|s| s.trim().to_string())
}

fn read_sys_i64(p: &std::path::Path) -> Option<i64> {
    read_sys(p)?.parse().ok()
}

pub async fn power_info() -> Result<Value, String> {
    let mut bat = json!(null);
    if let Ok(rd) = std::fs::read_dir("/sys/class/power_supply") {
        for e in rd.flatten() {
            let p = e.path();
            let typ = read_sys(&p.join("type")).unwrap_or_default();
            if typ != "Battery" {
                continue;
            }
            let full = read_sys_i64(&p.join("charge_full"))
                .or_else(|| read_sys_i64(&p.join("energy_full")));
            let design = read_sys_i64(&p.join("charge_full_design"))
                .or_else(|| read_sys_i64(&p.join("energy_full_design")));
            let health = match (full, design) {
                (Some(f), Some(d)) if d > 0 => json!(f as f64 / d as f64),
                _ => json!(null),
            };
            let chg_path = p.join("charge_control_end_threshold");
            let chg = read_sys_i64(&chg_path);
            let writable = chg.is_some()
                && std::fs::OpenOptions::new()
                    .append(true)
                    .open(&chg_path)
                    .is_ok();
            bat = json!({
                "capacity": read_sys_i64(&p.join("capacity")),
                "status": read_sys(&p.join("status")),
                "cycles": read_sys_i64(&p.join("cycle_count")),
                "health": health,
                "chargeLimit": chg,
                "chargeLimitWritable": writable,
                "chargePath": chg_path.to_string_lossy(),
            });
            break;
        }
    }
    let ppd = run_out("powerprofilesctl", &["get"])
        .await
        .unwrap_or_default();
    let ppd_list = run_out("powerprofilesctl", &["list"])
        .await
        .unwrap_or_default();
    let profiles: Vec<String> = ppd_list
        .lines()
        .filter_map(|l| {
            let t = l.trim().trim_start_matches("* ");
            t.strip_suffix(':').map(|s| s.to_string())
        })
        .collect();
    // keyboard backlight via brightnessctl (no logind D-Bus from here)
    let kbd = run_out("brightnessctl", &["-m", "-d", "*::kbd_backlight", "info"])
        .await
        .unwrap_or_default();
    let kf: Vec<&str> = kbd.trim().split(',').collect();
    let kbd_val = json!({
        "present": kf.len() >= 5,
        "value": kf.get(2).and_then(|s| s.parse::<i64>().ok()),
        "max": kf.get(4).and_then(|s| s.parse::<i64>().ok()),
    });
    Ok(json!({
        "battery": bat,
        "profile": ppd.trim(),
        "profiles": profiles,
        "kbdBacklight": kbd_val,
    }))
}

pub async fn set_power_profile(profile: String) -> Result<(), String> {
    if !["power-saver", "balanced", "performance"].contains(&profile.as_str()) {
        return Err("unknown profile".into());
    }
    let out = run_out("powerprofilesctl", &["set", &profile]).await?;
    if out.to_lowercase().contains("error") {
        return Err(out);
    }
    Ok(())
}

/// One of ewe's JSON tools (`ewe-game`, `ewe-power`): it prints one JSON
/// object and exits 0, `{"ok": false, "error": …}` when something failed.
/// `null` means this ewe has no such tool yet, and the page says so (or
/// leaves the row out) instead of failing. `failed` names the failure when
/// the tool gave no words of its own.
async fn ewe_json(tool: &str, args: &[&str], failed: &str) -> Result<Value, String> {
    let Some(bin) = ewe_tool(tool) else {
        return Ok(Value::Null);
    };
    let out = tokio::time::timeout(
        std::time::Duration::from_secs(30),
        Command::new(bin).args(args).stdin(Stdio::null()).output(),
    )
    .await
    .map_err(|_| format!("{tool} did not answer"))?
    .map_err(estr)?;
    let v: Value =
        serde_json::from_slice(&out.stdout).map_err(|_| format!("{tool} gave no answer"))?;
    if v.get("ok") == Some(&Value::Bool(false)) {
        return Err(v
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or(failed)
            .to_string());
    }
    Ok(v)
}

/// Game mode (ewe 0.42): everything goes through the DE's `ewe-game`, which
/// owns the state the Quick settings tile, Shaun and GameMode's hooks share.
async fn ewe_game(args: &[&str]) -> Result<Value, String> {
    ewe_json("ewe-game", args, "game mode failed").await
}

pub async fn game_status() -> Result<Value, String> {
    ewe_game(&["status"]).await
}

pub async fn game_set(on: bool) -> Result<Value, String> {
    ewe_game(&[if on { "on" } else { "off" }]).await
}

/// Quiet power limits (`[system.power] limits`): `ewe-power status` —
/// `{ok, supported, reason, on, mode, mechanism, profile, base_w, pl1_w,
/// pl2_w, firmware_pl1_w, firmware_pl2_w, laptop}`; null on an ewe without it.
pub async fn power_limits() -> Result<Value, String> {
    ewe_json(
        "ewe-power",
        &["status"],
        "the power limits could not be read",
    )
    .await
}

/// `ewe-power set auto|off`. The tool writes ewe.conf through ewe-conf
/// itself and tells the system side, so this never calls ewe-conf for it.
/// Its answer comes back as it is, `{"ok": false, "code": …}` included: a
/// `not-applied` set was SAVED but the system side refused it, and the page
/// says so in plain words (and reads the state again) rather than only
/// showing the tool's error.
pub async fn set_power_limits(on: bool) -> Result<Value, String> {
    let Some(bin) = ewe_tool("ewe-power") else {
        return Ok(Value::Null);
    };
    let out = tokio::time::timeout(
        std::time::Duration::from_secs(45),
        Command::new(bin)
            .args(["set", if on { "auto" } else { "off" }])
            .stdin(Stdio::null())
            .output(),
    )
    .await
    .map_err(|_| "ewe-power did not answer".to_string())?
    .map_err(estr)?;
    serde_json::from_slice(&out.stdout).map_err(|_| "ewe-power gave no answer".to_string())
}

/// Charge ceiling: the kernel attribute is group-writable only when the udev
/// rule from install.sh is present — otherwise this errors and the UI says why.
pub async fn set_charge_limit(pct: i64) -> Result<(), String> {
    let v = pct.clamp(20, 100);
    if let Ok(rd) = std::fs::read_dir("/sys/class/power_supply") {
        for e in rd.flatten() {
            let p = e.path().join("charge_control_end_threshold");
            if p.exists() {
                return std::fs::write(&p, v.to_string()).map_err(estr);
            }
        }
    }
    Err("no charge-ceiling control on this machine".into())
}

pub async fn set_kbd_backlight(value: i64) -> Result<(), String> {
    let _ = run_out(
        "brightnessctl",
        &["-d", "*::kbd_backlight", "s", &value.max(0).to_string()],
    )
    .await?;
    Ok(())
}

// ── qs ipc (allowlisted verbs only) ─────────────────────────────────────────
// The Google account and the screensaver preview live in the SHELL — the app
// only sends verbs and reads the status snapshot. Tokens never cross here.

pub async fn qs_ipc(target: String, func: String, arg: Option<String>) -> Result<String, String> {
    // RFC-005: the account is the shell's Cloud singleton (target "cloud");
    // Google is the optional mail/Drive client; Mail is its own target.
    const ALLOWED: &[(&str, &[&str])] = &[
        (
            "cloud",
            &[
                "signIn",
                "cancelSignIn",
                "signOut",
                "keyringReset",
                "openLoginUrl",
                "copyLoginUrl",
                "logOut",
                "syncNow",
                "backUpNow",
                "pushForce",
                "requestRestore",
                "applyRestore",
                "cancelRestore",
                "refresh",
                "setAutoSync",
                "status",
            ],
        ),
        (
            "google",
            &[
                "signIn",
                "cancelSignIn",
                "signOut",
                "keyringReset",
                "openConsentUrl",
                "copyConsentUrl",
                "logOut",
                "refresh",
                "status",
            ],
        ),
        ("mail", &["refresh", "fetch", "setNotify", "status"]),
        ("saver", &["show"]),
    ];
    let ok = ALLOWED
        .iter()
        .any(|(t, fs)| *t == target && fs.contains(&func.as_str()));
    if !ok {
        return Err(format!("ipc not allowed: {target} {func}"));
    }
    if let Some(a) = &arg {
        let is_bool = a == "true" || a == "false";
        // the one string argument: the Nextcloud server for cloud.signIn —
        // an https URL and nothing that could be read as another argument
        let is_server = target == "cloud"
            && func == "signIn"
            && a.starts_with("https://")
            && a.len() <= 200
            && a.chars().all(|c| {
                c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/' | ':' | '~' | '%')
            });
        if !is_bool && !is_server {
            return Err("ipc argument not allowed".into());
        }
    }
    let mut args = vec![target.as_str(), func.as_str()];
    if let Some(a) = &arg {
        args.push(a.as_str());
    }
    let out = crate::shell::qs_call(&args).await.map_err(estr)?;
    // Targets owned by an add-on since ewe 0.25 (`mail` is the ewe.mail
    // plugin's legacy alias). Without the add-on the target does not exist
    // and qs exits non-zero — that is not an error for the user, it means
    // "nothing to show": log it and hand the pane an empty reply, which it
    // already reads as absent. `google` and `cloud` stay core and keep their
    // full reply.
    const ADDON_TARGETS: &[&str] = &["mail"];
    if !out.status.success() && ADDON_TARGETS.contains(&target.as_str()) {
        eprintln!(
            "qs ipc {target} {func}: no such target (add-on not installed, or the shell is down) — ignored: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
        return Ok(String::new());
    }
    // The reply is stdout alone. Appending stderr (a qs warning, a log line)
    // turned a perfectly good `status` JSON into something the pane could
    // not parse — which it reported as "the shell isn't running".
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if why.is_empty() {
            format!("the shell did not answer {target} {func}")
        } else {
            why
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Whether the compositor blurs behind translucent layers here. ewe's
/// start-hyprland.sh exports EWE_NO_BLUR=1 on virtual machines and NVIDIA,
/// and this process inherits the session's environment; Appearance uses it
/// to suggest 90% or more when Glass can't blur (Glass card).
pub fn blur_available() -> bool {
    std::env::var("EWE_NO_BLUR")
        .map(|v| v.trim() != "1")
        .unwrap_or(true)
}

/// The generated theme tokens for one look, from `ewe-theme show` — which
/// reads ewe-theme.conf, the single source of truth for every colour and shape
/// in ewe. tokens.css is compiled in as the fallback; this is what lets an
/// edit to the conf recolour the app WITHOUT rebuilding it. The generator is
/// reused rather than reimplemented, so the mapping lives in one place.
pub async fn theme_tokens(theme: String) -> Result<Value, String> {
    if theme.is_empty()
        || theme.len() > 64
        || !theme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("bad theme name".into());
    }
    let Some(bin) = ewe_tool("ewe-theme") else {
        return Err("ewe-theme not installed".into());
    };
    let out = Command::new("python3")
        .arg(bin)
        .args(["show", theme.as_str()])
        .output()
        .await
        .map_err(estr)?;
    serde_json::from_slice(&out.stdout).map_err(|_| "ewe-theme: unreadable reply".to_string())
}

// ── the optional Google client file (RFC-005: ewe ships none) ───────────────

/// {path, exists, valid}: the personal OAuth client the Google card needs.
pub async fn google_client_info() -> Result<Value, String> {
    let path = home().join(".config/ewe/oauth-client.json");
    let exists = path.exists();
    let valid = exists
        && std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .map(|v| {
                let c = v.get("installed").or_else(|| v.get("web"));
                c.and_then(|c| c.get("client_id"))
                    .and_then(|i| i.as_str())
                    .map(|i| !i.is_empty())
                    .unwrap_or(false)
            })
            .unwrap_or(false);
    Ok(json!({
        "path": path.to_string_lossy(),
        "exists": exists,
        "valid": valid,
    }))
}

// ── networking (nmcli — argv vectors, never a shell string) ─────────────────

/// NetworkManager's own verdict: full | limited | portal | none | unknown.
/// The User pane gates "Sign in with Google" on it — an offline sign-in only
/// ever produced "Waiting for the browser…" (first bare-metal install,
/// 2026-09-02).
/// The account app (RFC-006): installed? Only the packaged binary counts.
pub fn sync_app_installed() -> bool {
    std::path::Path::new("/usr/bin/ewe-sync").exists()
}

/// Open ewe-sync — argv only, detached, nothing inherited from this process.
pub async fn open_sync_app() -> Result<bool, String> {
    if !sync_app_installed() {
        return Ok(false);
    }
    Command::new("/usr/bin/ewe-sync")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(estr)?;
    Ok(true)
}

pub async fn net_connectivity() -> Result<String, String> {
    Ok(run_out("nmcli", &["networking", "connectivity", "check"])
        .await
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".into()))
}

pub async fn net_status() -> Result<Value, String> {
    let has_wifi = run_out("nmcli", &["-t", "-f", "TYPE", "device", "status"])
        .await
        .unwrap_or_default()
        .lines()
        .any(|l| l.trim() == "wifi");
    let wifi_on = run_out("nmcli", &["-t", "-f", "WIFI", "radio"])
        .await
        .unwrap_or_default()
        .trim()
        == "enabled";

    let mut wifi: Vec<Value> = Vec::new();
    if has_wifi && wifi_on {
        let text = run_out(
            "nmcli",
            &[
                "-t",
                "-f",
                "IN-USE,SIGNAL,SECURITY,SSID",
                "device",
                "wifi",
                "list",
            ],
        )
        .await
        .unwrap_or_default();
        let mut seen = std::collections::HashSet::new();
        for l in text.lines() {
            let p: Vec<&str> = l.splitn(4, ':').collect();
            if p.len() < 4 {
                continue;
            }
            let ssid = p[3];
            if ssid.is_empty() || !seen.insert(ssid.to_string()) {
                continue;
            }
            wifi.push(json!({
                "ssid": ssid,
                "signal": p[1].parse::<i64>().unwrap_or(0),
                "sec": p[2],
                "active": p[0] == "*",
            }));
        }
        wifi.sort_by_key(|w| {
            (
                !(w["active"].as_bool().unwrap_or(false)),
                -w["signal"].as_i64().unwrap_or(0),
            )
        });
    }

    // the (first) ethernet port: device + NetworkManager state — connected /
    // connecting / disconnected (cable in, link switched off) / unavailable
    // (no cable). The pane's Wired switch drives `wired_set` on it.
    let mut wired = Value::Null;
    for l in run_out("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE", "device"])
        .await
        .unwrap_or_default()
        .lines()
    {
        let p: Vec<&str> = l.splitn(3, ':').collect();
        if p.len() == 3 && p[1] == "ethernet" {
            wired = json!({ "dev": p[0], "state": p[2] });
            break;
        }
    }

    let mut active: Vec<Value> = Vec::new();
    for l in run_out(
        "nmcli",
        &[
            "-t",
            "-f",
            "NAME,TYPE,DEVICE,STATE",
            "connection",
            "show",
            "--active",
        ],
    )
    .await
    .unwrap_or_default()
    .lines()
    {
        // NAME may itself contain ':' — nmcli escapes it, but be permissive and
        // split from the right for the three fixed fields.
        let p: Vec<&str> = l.rsplitn(4, ':').collect();
        if p.len() == 4 {
            active.push(json!({ "name": p[3], "type": p[2], "dev": p[1], "state": p[0] }));
        }
    }

    let mut vpn: Vec<Value> = Vec::new();
    for l in run_out(
        "nmcli",
        &["-t", "-f", "NAME,TYPE,ACTIVE", "connection", "show"],
    )
    .await
    .unwrap_or_default()
    .lines()
    {
        let p: Vec<&str> = l.rsplitn(3, ':').collect();
        if p.len() == 3 && (p[1].contains("vpn") || p[1].contains("wireguard")) {
            vpn.push(json!({ "name": p[2], "active": p[0] == "yes" }));
        }
    }

    let ips: Vec<String> =
        run_sh("ip -4 -o addr show scope global 2>/dev/null | awk '{print $2\": \"$4}'")
            .await
            .unwrap_or_default()
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();

    let ssh: Vec<String> = std::fs::read_to_string(home().join(".ssh/config"))
        .unwrap_or_default()
        .lines()
        .filter(|l| l.trim_start().to_lowercase().starts_with("host "))
        .flat_map(|l| {
            l.split_whitespace()
                .skip(1)
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
        })
        .filter(|h| !h.contains('*') && !h.contains('?'))
        .collect();

    Ok(json!({
        "hasWifi": has_wifi, "wifiOn": wifi_on, "wifi": wifi, "saved": wifi_saved().await,
        "wired": wired, "active": active, "vpn": vpn, "ips": ips, "sshHosts": ssh,
    }))
}

/// Saved Wi-Fi profiles keyed by SSID — `{ssid: {name, psk}}`, psk being
/// "stored" (the key is in the profile), "agent" (NetworkManager would ask a
/// secret agent, and nothing in ewe is one — so the pane asks the user once
/// and stores it) or "none" (open network). Keyed by SSID, not profile
/// name: a profile need not be named after its network, and the old
/// name-based check made the pane ask for a password it already had.
/// `nmcli` cannot list 802-11-wireless.ssid across profiles in one call, so
/// this asks per profile. The shell's scripts/wifi-profiles.sh is the same.
async fn wifi_saved() -> Value {
    let mut m = serde_json::Map::new();
    let list = run_out("nmcli", &["-t", "-f", "NAME,TYPE", "connection", "show"])
        .await
        .unwrap_or_default();
    for l in list.lines() {
        let Some(name) = l.strip_suffix(":802-11-wireless") else {
            continue;
        };
        let name = name.replace("\\:", ":");
        let ssid = run_out(
            "nmcli",
            &["-g", "802-11-wireless.ssid", "connection", "show", &name],
        )
        .await
        .unwrap_or_default();
        let ssid = ssid.trim_end_matches('\n');
        if ssid.is_empty() || ssid.starts_with("Error") {
            continue;
        }
        let kmgmt = run_out(
            "nmcli",
            &[
                "-g",
                "802-11-wireless-security.key-mgmt",
                "connection",
                "show",
                &name,
            ],
        )
        .await
        .unwrap_or_default();
        let flags = run_out(
            "nmcli",
            &[
                "-g",
                "802-11-wireless-security.psk-flags",
                "connection",
                "show",
                &name,
            ],
        )
        .await
        .unwrap_or_default();
        let psk = if kmgmt.trim().is_empty() {
            "none"
        } else if flags.trim().is_empty() || flags.trim().starts_with('0') {
            "stored"
        } else {
            "agent"
        };
        m.insert(ssid.to_string(), json!({ "name": name, "psk": psk }));
    }
    Value::Object(m)
}

/// The wired port on or off: `device disconnect` drops the link and stops
/// autoconnect until `device connect` (or a re-plug) — the way to stay on
/// Wi-Fi with the cable still in.
pub async fn wired_set(dev: String, on: bool) -> Result<String, String> {
    if dev.is_empty()
        || dev.len() > 32
        || !dev
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        return Err("invalid device".into());
    }
    let out = run_out(
        "nmcli",
        &[
            "device",
            if on { "connect" } else { "disconnect" },
            dev.as_str(),
        ],
    )
    .await?;
    if out.contains("Error") {
        return Err(out.lines().next().unwrap_or("failed").to_string());
    }
    Ok(out)
}

pub async fn wifi_set(on: bool) -> Result<(), String> {
    let _ = run_out("nmcli", &["radio", "wifi", if on { "on" } else { "off" }]).await?;
    Ok(())
}

pub async fn wifi_connect(
    ssid: String,
    password: Option<String>,
    profile: Option<String>,
) -> Result<String, String> {
    if ssid.is_empty() || ssid.len() > 64 {
        return Err("invalid SSID".into());
    }
    let pw = password.unwrap_or_default();
    let profile = profile.filter(|p| !p.is_empty() && p.len() <= 128);
    let out = if let Some(prof) = profile {
        // a saved profile: join it as is, or put the fresh key INTO it — the
        // old `device wifi connect` path minted a duplicate "SSID 1" profile
        // every time a password was typed for a network NM already knew
        if !pw.is_empty() {
            let m = run_out(
                "nmcli",
                &[
                    "connection",
                    "modify",
                    prof.as_str(),
                    "802-11-wireless-security.psk",
                    pw.as_str(),
                    "802-11-wireless-security.psk-flags",
                    "0",
                ],
            )
            .await?;
            if m.contains("Error") {
                return Err(m
                    .lines()
                    .next()
                    .unwrap_or("could not store the password")
                    .to_string());
            }
        }
        run_out("nmcli", &["connection", "up", "id", prof.as_str()]).await?
    } else {
        let mut args = vec!["device", "wifi", "connect", ssid.as_str()];
        if !pw.is_empty() {
            args.push("password");
            args.push(pw.as_str());
        }
        run_out("nmcli", &args).await?
    };
    if out.contains("Error") {
        return Err(out
            .lines()
            .next()
            .unwrap_or("connection failed")
            .to_string());
    }
    crate::shell::poke_sync(); // the new Wi-Fi profile travels in the sync bundle
    Ok(out)
}

/// Bring a saved connection (VPN/WireGuard) up or down by name.
pub async fn connection_set(name: String, up: bool) -> Result<String, String> {
    if name.is_empty() || name.len() > 128 {
        return Err("invalid connection name".into());
    }
    let out = run_out(
        "nmcli",
        &["connection", if up { "up" } else { "down" }, name.as_str()],
    )
    .await?;
    if out.contains("Error") {
        let first = out.lines().next().unwrap_or("failed").to_string();
        // "The VPN service failed to start" hides the reason; it is one
        // journal line back — say it (2026-09-10: "Could not establish IPsec
        // connection", the strongSwan-6.1-has-no-IKEv1 case)
        if up {
            if let Some(why) = nm_vpn_failure_reason(&name).await {
                return Err(format!("{first} — {why}"));
            }
        }
        return Err(first);
    }
    Ok(out)
}

/// NetworkManager's journal line for a VPN profile that failed to come up:
///   vpn[…,"<name>"]: failed to connect: '<reason>'
/// The last one within the past few minutes, or None (no such line, or the
/// journal isn't readable for this user).
async fn nm_vpn_failure_reason(name: &str) -> Option<String> {
    let out = run_out(
        "journalctl",
        &[
            "-u",
            "NetworkManager",
            "-n",
            "150",
            "-o",
            "cat",
            "--since",
            "-3min",
            "--no-pager",
        ],
    )
    .await
    .ok()?;
    let quoted = format!("\"{name}\"");
    const MARK: &str = "failed to connect: '";
    let line = out
        .lines()
        .rev()
        .find(|l| l.contains(&quoted) && l.contains(MARK))?;
    let rest = &line[line.find(MARK)? + MARK.len()..];
    let why = rest[..rest.find('\'')?].trim().to_string();
    if why.is_empty() {
        return None;
    }
    if why.to_ascii_lowercase().contains("ipsec") {
        Some(format!(
            "{why} — L2TP/IPsec needs IKEv1: libreswan with ikev1-policy=accept (install.sh sets it up; see the manual's VPN section)"
        ))
    } else {
        Some(why)
    }
}

// ── VPN profiles (nmcli, argv-only) ─────────────────────────────────────────
//
// Nothing in ewe is a NetworkManager secret agent, so a profile without
// stored secrets can only fail with "secrets were required … --ask". The
// pane answers with an inline credentials form and stores them IN the
// profile (`password-flags=0` — GNOME's "store for all users": a root-only
// file under /etc/NetworkManager), after which the toggle just works.
// L2TP/IPsec (gateway + user + password + pre-shared key) is what surfaced
// this on the first bare-metal install (2026-09-02).

fn nm_dict_escape(v: &str) -> String {
    // nmcli splits dict-property values on ',' — a comma in a password must
    // survive as '\,'
    v.replace(',', "\\,")
}

fn valid_conn_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 128 && !name.starts_with('-')
}

fn nm_failed(out: &str) -> Option<String> {
    if out.contains("Error") {
        Some(
            out.lines()
                .find(|l| l.contains("Error"))
                .unwrap_or("failed")
                .trim()
                .to_string(),
        )
    } else {
        None
    }
}

/// What kind of profile is asking: {service, data, user, needsPsk}.
pub async fn vpn_info(name: String) -> Result<Value, String> {
    if !valid_conn_name(&name) {
        return Err("invalid connection name".into());
    }
    let out = run_out(
        "nmcli",
        &[
            "-t",
            "-g",
            "vpn.service-type,vpn.data",
            "connection",
            "show",
            name.as_str(),
        ],
    )
    .await?;
    let mut rows = out.lines();
    let service = rows.next().unwrap_or("").trim().to_string();
    let data = rows.next().unwrap_or("").trim().to_string();
    let user = data
        .split(',')
        .filter_map(|p| p.split_once('='))
        .find(|(k, _)| matches!(k.trim(), "user" | "username"))
        .map(|(_, v)| v.trim().to_string())
        .unwrap_or_default();
    Ok(json!({
        "service": service,
        "data": data,
        "user": user,
        "needsPsk": service.ends_with("l2tp"),
    }))
}

/// Store username / password / (L2TP) pre-shared key in the profile.
pub async fn vpn_set_secrets(
    name: String,
    user: String,
    password: String,
    psk: Option<String>,
) -> Result<(), String> {
    if !valid_conn_name(&name) {
        return Err("invalid connection name".into());
    }
    if user.is_empty() || password.is_empty() {
        return Err("username and password are required".into());
    }
    let service = run_out(
        "nmcli",
        &[
            "-t",
            "-g",
            "vpn.service-type",
            "connection",
            "show",
            name.as_str(),
        ],
    )
    .await
    .unwrap_or_default()
    .trim()
    .to_string();
    let l2tp = service.ends_with("l2tp");
    let ovpn = service.ends_with("openvpn");
    let user_kv = format!("user={}", nm_dict_escape(&user));
    let username_kv = format!("username={}", nm_dict_escape(&user));
    let pw_kv = format!("password={}", nm_dict_escape(&password));
    let psk = psk.unwrap_or_default();
    let psk_kv = format!("ipsec-psk={}", nm_dict_escape(&psk));
    let mut args: Vec<&str> = vec![
        "connection",
        "modify",
        name.as_str(),
        "vpn.user-name",
        user.as_str(),
        "+vpn.data",
        "password-flags=0",
    ];
    if l2tp {
        args.extend(["+vpn.data", user_kv.as_str()]);
    }
    if ovpn {
        args.extend(["+vpn.data", username_kv.as_str()]);
    }
    args.extend(["+vpn.secrets", pw_kv.as_str()]);
    if l2tp && !psk.is_empty() {
        args.extend([
            "+vpn.data",
            "ipsec-enabled=yes",
            "+vpn.data",
            "ipsec-psk-flags=0",
            "+vpn.secrets",
            psk_kv.as_str(),
        ]);
    }
    let out = run_out("nmcli", &args).await?;
    if let Some(e) = nm_failed(&out) {
        return Err(e);
    }
    Ok(())
}

/// A new L2TP/IPsec profile from its four facts — no file involved.
pub async fn vpn_add_l2tp(
    name: String,
    gateway: String,
    user: String,
    password: String,
    psk: Option<String>,
) -> Result<(), String> {
    if !valid_conn_name(&name) {
        return Err("invalid connection name".into());
    }
    if gateway.is_empty() || gateway.len() > 253 || gateway.contains([',', ' ']) {
        return Err("invalid gateway".into());
    }
    if user.is_empty() || password.is_empty() {
        return Err("username and password are required".into());
    }
    let psk = psk.unwrap_or_default();
    let mut data = format!(
        "gateway={}, user={}, password-flags=0",
        nm_dict_escape(&gateway),
        nm_dict_escape(&user)
    );
    let mut secrets = format!("password={}", nm_dict_escape(&password));
    if psk.is_empty() {
        data.push_str(", ipsec-enabled=no");
    } else {
        data.push_str(", ipsec-enabled=yes, ipsec-psk-flags=0");
        secrets.push_str(&format!(", ipsec-psk={}", nm_dict_escape(&psk)));
    }
    let out = run_out(
        "nmcli",
        &[
            "connection",
            "add",
            "type",
            "vpn",
            "ifname",
            "*",
            "con-name",
            name.as_str(),
            "vpn-type",
            "l2tp",
            "vpn.user-name",
            user.as_str(),
            "vpn.data",
            data.as_str(),
            "vpn.secrets",
            secrets.as_str(),
        ],
    )
    .await?;
    if let Some(e) = nm_failed(&out) {
        return Err(e);
    }
    crate::shell::poke_sync(); // the definition travels in ewe.conf; secrets never
    Ok(())
}

/// Import an OpenVPN (.ovpn) or WireGuard (.conf) file as a profile.
pub async fn vpn_import(kind: String, path: String) -> Result<String, String> {
    let kind = match kind.as_str() {
        "openvpn" | "wireguard" => kind,
        _ => return Err("kind must be openvpn or wireguard".into()),
    };
    let p = std::path::Path::new(&path);
    if !p.is_file() {
        return Err("no such file".into());
    }
    let out = run_out(
        "nmcli",
        &[
            "connection",
            "import",
            "type",
            kind.as_str(),
            "file",
            path.as_str(),
        ],
    )
    .await?;
    if let Some(e) = nm_failed(&out) {
        return Err(e);
    }
    crate::shell::poke_sync();
    Ok(out.trim().to_string())
}

// ── connection details: IP, DNS, MAC, metered (nmcli, argv-only) ────────────
//
// The Networking pane's per-connection sheet. Reads one profile with
// `nmcli -t connection show <uuid>` (one `key:value` per line; the IP4.* /
// IP6.* lines are the live configuration while it is up) and writes back
// only the keys in NET_KEYS, each value checked before nmcli sees it. DNS
// goes to systemd-resolved through NetworkManager (system/networkmanager/
// 10-ewe-dns.conf), so per-link servers and DNS over TLS take effect there.

/// What the sheet may read and write. The two link families' MAC/MTU keys
/// are both listed; a profile only answers for its own.
const NET_KEYS: &[&str] = &[
    "connection.autoconnect",
    "connection.metered",
    "connection.dns-over-tls",
    "ipv4.method",
    "ipv4.addresses",
    "ipv4.gateway",
    "ipv4.dns",
    "ipv4.dns-search",
    "ipv4.ignore-auto-dns",
    "ipv6.method",
    "ipv6.addresses",
    "ipv6.gateway",
    "ipv6.dns",
    "ipv6.ignore-auto-dns",
    "802-11-wireless.cloned-mac-address",
    "802-11-wireless.mtu",
    "802-3-ethernet.cloned-mac-address",
    "802-3-ethernet.mtu",
];

fn valid_uuid(u: &str) -> bool {
    u.len() == 36 && u.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// "a, b c" → ["a", "b", "c"]: the sheet's fields take commas or spaces.
fn net_list(v: &str) -> Vec<&str> {
    v.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .collect()
}

fn is_ip(s: &str, v6: bool) -> bool {
    if v6 {
        s.parse::<std::net::Ipv6Addr>().is_ok()
    } else {
        s.parse::<std::net::Ipv4Addr>().is_ok()
    }
}

/// address/prefix (the prefix is optional: nmcli defaults it to /32 · /128)
fn is_cidr(s: &str, v6: bool) -> bool {
    let (ip, pfx) = s.split_once('/').unwrap_or((s, ""));
    is_ip(ip, v6)
        && (pfx.is_empty()
            || pfx
                .parse::<u8>()
                .map(|p| p <= if v6 { 128 } else { 32 })
                .unwrap_or(false))
}

fn is_mac(s: &str) -> bool {
    let p: Vec<&str> = s.split(':').collect();
    p.len() == 6
        && p.iter()
            .all(|b| b.len() == 2 && b.chars().all(|c| c.is_ascii_hexdigit()))
}

/// The value nmcli gets for `key`, normalised — or why it is refused.
fn net_value(key: &str, v: &str) -> Result<String, String> {
    let v = v.trim();
    let bad = || Err(format!("{key}: “{v}” is not a valid value"));
    let v6 = key.starts_with("ipv6.");
    match key {
        "connection.autoconnect" | "ipv4.ignore-auto-dns" | "ipv6.ignore-auto-dns" => {
            if matches!(v, "yes" | "no") {
                Ok(v.into())
            } else {
                bad()
            }
        }
        "connection.metered" => {
            if matches!(v, "unknown" | "yes" | "no") {
                Ok(v.into())
            } else {
                bad()
            }
        }
        // -1 default (resolved's global setting), 0 off, 1 opportunistic, 2 on
        "connection.dns-over-tls" => {
            if matches!(v, "-1" | "0" | "1" | "2") {
                Ok(v.into())
            } else {
                bad()
            }
        }
        "ipv4.method" => {
            if matches!(v, "auto" | "manual" | "disabled" | "link-local" | "shared") {
                Ok(v.into())
            } else {
                bad()
            }
        }
        "ipv6.method" => {
            if matches!(
                v,
                "auto" | "dhcp" | "manual" | "disabled" | "ignore" | "link-local"
            ) {
                Ok(v.into())
            } else {
                bad()
            }
        }
        "ipv4.addresses" | "ipv6.addresses" => {
            let l = net_list(v);
            if l.iter().all(|a| is_cidr(a, v6)) {
                Ok(l.join(","))
            } else {
                bad()
            }
        }
        "ipv4.gateway" | "ipv6.gateway" => {
            if v.is_empty() || is_ip(v, v6) {
                Ok(v.into())
            } else {
                bad()
            }
        }
        "ipv4.dns" | "ipv6.dns" => {
            let l = net_list(v);
            if l.iter().all(|a| is_ip(a, v6)) {
                Ok(l.join(","))
            } else {
                bad()
            }
        }
        // search domains; "~." routes every lookup to this link's servers
        "ipv4.dns-search" => {
            let l = net_list(v);
            let ok = l.iter().all(|d| {
                d.len() <= 253
                    && d.chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '~'))
            });
            if ok {
                Ok(l.join(","))
            } else {
                bad()
            }
        }
        "802-11-wireless.cloned-mac-address" | "802-3-ethernet.cloned-mac-address" => {
            if matches!(v, "" | "preserve" | "permanent" | "random" | "stable") || is_mac(v) {
                Ok(v.into())
            } else {
                bad()
            }
        }
        "802-11-wireless.mtu" | "802-3-ethernet.mtu" => {
            let n = if v.is_empty() || v == "auto" {
                Some(0)
            } else {
                v.parse::<u32>().ok()
            };
            match n {
                Some(n) if n == 0 || (576..=9000).contains(&n) => Ok(n.to_string()),
                _ => bad(),
            }
        }
        _ => Err(format!("{key} cannot be changed here")),
    }
}

/// The saved Wi-Fi and wired profiles: {name, uuid, type, dev, active}.
pub async fn net_connections() -> Result<Vec<Value>, String> {
    let text = run_out(
        "nmcli",
        &[
            "-t",
            "-f",
            "UUID,TYPE,DEVICE,ACTIVE,NAME",
            "connection",
            "show",
        ],
    )
    .await?;
    let mut out = Vec::new();
    for l in text.lines() {
        // NAME last: the fixed fields split cleanly and the rest is the name
        let p: Vec<&str> = l.splitn(5, ':').collect();
        if p.len() != 5 || !valid_uuid(p[0]) {
            continue;
        }
        if p[1] != "802-11-wireless" && p[1] != "802-3-ethernet" {
            continue;
        }
        out.push(json!({
            "uuid": p[0], "type": p[1], "dev": p[2], "active": p[3] == "yes",
            "name": p[4].replace("\\:", ":"),
        }));
    }
    // the ones in use first, then by name
    out.sort_by_key(|c| {
        (
            !c["active"].as_bool().unwrap_or(false),
            c["name"].as_str().unwrap_or("").to_lowercase(),
        )
    });
    Ok(out)
}

/// One profile: `settings` (the NET_KEYS it has, as nmcli prints them) and
/// `live` — what is in effect while it is up (addresses, gateway, DNS, the
/// device and its hardware address).
pub async fn net_conn_details(uuid: String) -> Result<Value, String> {
    if !valid_uuid(&uuid) {
        return Err("invalid connection".into());
    }
    let text = run_out("nmcli", &["-t", "connection", "show", uuid.as_str()]).await?;
    if let Some(e) = nm_failed(&text) {
        return Err(e);
    }
    let mut settings = serde_json::Map::new();
    let mut live = serde_json::Map::new();
    let mut name = String::new();
    let mut ctype = String::new();
    for l in text.lines() {
        let Some((k, v)) = l.split_once(':') else {
            continue;
        };
        let v = v.trim();
        match k {
            "connection.id" => name = v.to_string(),
            "connection.type" => ctype = v.to_string(),
            _ => {}
        }
        if NET_KEYS.contains(&k) {
            settings.insert(k.to_string(), json!(v));
            continue;
        }
        // IP4.ADDRESS[1], IP4.DNS[2] … → live["IP4.ADDRESS"] = [..]
        let base = k.split('[').next().unwrap_or(k);
        if matches!(
            base,
            "IP4.ADDRESS"
                | "IP4.GATEWAY"
                | "IP4.DNS"
                | "IP4.DOMAIN"
                | "IP6.ADDRESS"
                | "IP6.GATEWAY"
                | "IP6.DNS"
                | "IP6.DOMAIN"
                | "GENERAL.DEVICES"
        ) && !v.is_empty()
        {
            let e = live.entry(base.to_string()).or_insert_with(|| json!([]));
            if let Some(a) = e.as_array_mut() {
                a.push(json!(v));
            }
        }
    }
    let dev = live
        .get("GENERAL.DEVICES")
        .and_then(|d| d.get(0))
        .and_then(|d| d.as_str())
        .unwrap_or("")
        .to_string();
    if !dev.is_empty() {
        let hw = run_out(
            "nmcli",
            &["-g", "GENERAL.HWADDR", "device", "show", dev.as_str()],
        )
        .await
        .unwrap_or_default()
        .trim()
        .replace("\\:", ":");
        if is_mac(&hw) {
            live.insert("HWADDR".into(), json!(hw));
        }
    }
    Ok(json!({
        "uuid": uuid, "name": name, "type": ctype, "dev": dev,
        "settings": settings, "live": live,
    }))
}

/// Write the changed keys in one `nmcli connection modify`, then put them in
/// effect on a profile that is up: `device reapply` keeps the link (IP and
/// DNS changes), and when NetworkManager cannot reapply a key (MAC, MTU) the
/// profile is brought up again.
pub async fn net_conn_apply(
    uuid: String,
    changes: std::collections::BTreeMap<String, String>,
) -> Result<String, String> {
    if !valid_uuid(&uuid) {
        return Err("invalid connection".into());
    }
    if changes.is_empty() {
        return Ok(String::new());
    }
    let mut args: Vec<String> = vec!["connection".into(), "modify".into(), uuid.clone()];
    for (k, v) in &changes {
        if !NET_KEYS.contains(&k.as_str()) {
            return Err(format!("{k} cannot be changed here"));
        }
        args.push(k.clone());
        args.push(net_value(k, v)?);
    }
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = run_out("nmcli", &argv).await?;
    if let Some(e) = nm_failed(&out) {
        return Err(e);
    }

    let dev = run_out(
        "nmcli",
        &["-g", "GENERAL.DEVICES", "connection", "show", uuid.as_str()],
    )
    .await
    .unwrap_or_default()
    .trim()
    .to_string();
    if !dev.is_empty() && !dev.contains("Error") {
        let r = run_out("nmcli", &["device", "reapply", dev.as_str()]).await?;
        if nm_failed(&r).is_some() {
            let up = run_out("nmcli", &["connection", "up", uuid.as_str()]).await?;
            if let Some(e) = nm_failed(&up) {
                return Err(format!("Saved, but it did not come back up: {e}"));
            }
        }
    }
    crate::shell::poke_sync();
    Ok(out.trim().to_string())
}

/// Forget a saved Wi-Fi or wired profile.
pub async fn net_conn_forget(uuid: String) -> Result<(), String> {
    if !valid_uuid(&uuid) {
        return Err("invalid connection".into());
    }
    let out = run_out("nmcli", &["connection", "delete", uuid.as_str()]).await?;
    if let Some(e) = nm_failed(&out) {
        return Err(e);
    }
    crate::shell::poke_sync();
    Ok(())
}

/// The machine's name on the network (what DHCP and mDNS announce).
///
/// Only `hostnamectl hostname`'s stdout, and only when it succeeded: until
/// 0.28.1 this read `run_out` (stdout + stderr), so a refused hostnamectl (a
/// sandbox, a dead hostnamed) answered its error text and the page showed it
/// as the computer's name. Then `/etc/hostname`, then the kernel's name.
pub async fn hostname_get() -> Result<String, String> {
    let ctl = Command::new("hostnamectl")
        .arg("hostname")
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .await
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    let etc = std::fs::read_to_string("/etc/hostname").ok();
    let kernel = std::fs::read_to_string("/proc/sys/kernel/hostname").ok();
    Ok(pick_hostname([ctl, etc, kernel]))
}

/// The first answer that reads as a host name: its first line, trimmed, if
/// that is one word of at most 253 printable characters (`/etc/hostname` may
/// carry comments and blank lines; an error message has spaces). "" when none.
fn pick_hostname<const N: usize>(answers: [Option<String>; N]) -> String {
    answers
        .into_iter()
        .flatten()
        .find_map(|text| {
            let line = text
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with('#'))?;
            let one_word =
                line.len() <= 253 && line.chars().all(|c| c.is_ascii_graphic() || !c.is_ascii());
            one_word.then(|| line.to_string())
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod hostname_tests {
    use super::pick_hostname;

    fn s(v: &str) -> Option<String> {
        Some(v.to_string())
    }

    #[test]
    fn hostnamectl_wins_when_it_answered() {
        assert_eq!(
            pick_hostname([s("studio\n"), s("other\n"), s("kernel\n")]),
            "studio"
        );
    }

    #[test]
    fn a_failed_hostnamectl_falls_back_to_etc_hostname() {
        // hostnamectl refused (None: non-zero exit, stderr never read)
        assert_eq!(
            pick_hostname([None, s("studio\n"), s("kernel\n")]),
            "studio"
        );
    }

    #[test]
    fn an_error_message_is_never_a_name() {
        let err = s("Failed to connect to bus: No such file or directory\n");
        assert_eq!(pick_hostname([err, s("studio\n"), None]), "studio");
    }

    #[test]
    fn etc_hostname_comments_and_blank_lines_are_skipped() {
        assert_eq!(
            pick_hostname([None, s("# set by the installer\n\n  studio  \n"), None]),
            "studio"
        );
    }

    #[test]
    fn the_kernel_name_is_the_last_resort() {
        assert_eq!(pick_hostname([None, None, s("kernel\n")]), "kernel");
        assert_eq!(pick_hostname([None, s(""), s("kernel\n")]), "kernel");
    }

    #[test]
    fn nothing_at_all_is_empty() {
        assert_eq!(pick_hostname::<3>([None, None, None]), "");
    }
}

/// Rename the machine. hostnamed asks polkit, so a password prompt may appear.
pub async fn hostname_set(name: String) -> Result<(), String> {
    let n = name.trim();
    let ok = !n.is_empty()
        && n.len() <= 63
        && !n.starts_with('-')
        && !n.ends_with('-')
        && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !ok {
        return Err("A name uses letters, digits and dashes (up to 63), not starting or ending with a dash.".into());
    }
    let out = Command::new("hostnamectl")
        .args(["set-hostname", n])
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(estr)?;
    if !out.status.success() {
        let e = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if e.is_empty() {
            "hostnamectl failed".into()
        } else {
            e
        });
    }
    Ok(())
}

// ── user account (avatar / name / session facts) ────────────────────────────

/// ~/.face + AccountsService — the same pipeline the in-shell pane used, so
/// the greeter picks the new icon up too.
async fn install_face(tmp: &std::path::Path) -> Result<String, String> {
    let face = home().join(".face");
    std::fs::copy(tmp, &face).map_err(|e| format!("could not save ~/.face: {e}"))?;
    let uid = run_out("id", &["-u"])
        .await
        .unwrap_or_default()
        .trim()
        .to_string();
    let obj = format!("/org/freedesktop/Accounts/User{uid}");
    let out = run_out(
        "busctl",
        &[
            "call",
            "org.freedesktop.Accounts",
            &obj,
            "org.freedesktop.Accounts.User",
            "SetIconFile",
            "s",
            &face.to_string_lossy(),
        ],
    )
    .await
    .unwrap_or_default();
    crate::shell::poke_sync(); // ~/.face travels in the sync bundle
    if out.to_lowercase().contains("error") {
        return Ok("Avatar saved to ~/.face, but AccountsService rejected the update — the login screen may keep the old icon.".into());
    }
    Ok(String::new())
}

/// The frontend crops in a canvas and sends a 512² PNG as base64.
pub async fn save_avatar(png_base64: String) -> Result<String, String> {
    if png_base64.len() > 8_000_000 {
        return Err("image too large".into());
    }
    let bytes = b64_decode(&png_base64).ok_or("invalid image data")?;
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Err("not a PNG".into());
    }
    let tmp = home().join(".cache/ewe-avatar.png");
    if let Some(d) = tmp.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::write(&tmp, &bytes).map_err(estr)?;
    install_face(&tmp).await
}

/// Google profile photo → avatar. Host-validated, downloaded with curl, then
/// the same ~/.face pipeline.
pub async fn avatar_from_url(url: String) -> Result<String, String> {
    let ok = url.starts_with("https://lh3.googleusercontent.com/")
        || url.starts_with("https://lh4.googleusercontent.com/")
        || url.starts_with("https://lh5.googleusercontent.com/")
        || url.starts_with("https://lh6.googleusercontent.com/");
    if !ok || url.len() > 1024 {
        return Err("only Google profile photo URLs are allowed here".into());
    }
    let tmp = home().join(".cache/ewe-avatar.png");
    if let Some(d) = tmp.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let out = Command::new("curl")
        .args(["-fsSL", "--max-time", "20", "-o"])
        .arg(&tmp)
        .arg(&url)
        .output()
        .await
        .map_err(estr)?;
    if !out.status.success() {
        return Err("could not download the profile photo".into());
    }
    install_face(&tmp).await
}

pub async fn set_real_name(name: String) -> Result<(), String> {
    let n = name.trim();
    if n.is_empty() || n.len() > 128 || n.contains(':') || n.contains('\n') {
        return Err("invalid name".into());
    }
    let uid = run_out("id", &["-u"])
        .await
        .unwrap_or_default()
        .trim()
        .to_string();
    let obj = format!("/org/freedesktop/Accounts/User{uid}");
    let out = run_out(
        "busctl",
        &[
            "call",
            "org.freedesktop.Accounts",
            &obj,
            "org.freedesktop.Accounts.User",
            "SetRealName",
            "s",
            n,
        ],
    )
    .await?;
    if out.to_lowercase().contains("error") {
        return Err(out
            .lines()
            .next()
            .unwrap_or("AccountsService refused")
            .to_string());
    }
    Ok(())
}

pub async fn user_info() -> Result<Value, String> {
    let user = std::env::var("USER").unwrap_or_default();
    let host = run_out("uname", &["-n"])
        .await
        .unwrap_or_default()
        .trim()
        .to_string();
    let real = run_out("getent", &["passwd", &user])
        .await
        .unwrap_or_default()
        .split(':')
        .nth(4)
        .unwrap_or("")
        .split(',')
        .next()
        .unwrap_or("")
        .to_string();
    let uptime = run_sh("uptime -p 2>/dev/null")
        .await
        .unwrap_or_default()
        .trim()
        .to_string();
    let has_face = home().join(".face").is_file();
    Ok(
        json!({ "user": user, "host": host, "realName": real, "uptime": uptime, "hasFace": has_face }),
    )
}

// Minimal base64 decoder (standard alphabet, padding optional) — not worth a
// crate dependency for one call site.
fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits = 0u32;
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a' + 26) as u32,
            b'0'..=b'9' => (c - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' => continue,
            _ => return None,
        };
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

// ── Bluetooth (ewe-bt — bluez over D-Bus; argv only) ────────────────────────
// The pairing DIALOG belongs to the shell (BtAgent, bluez's default agent).
// ewe-bt registers no agent of its own, so a Pair() it starts lands in that
// dialog — the one place "confirm 123456?" is answered. bluetoothctl would
// bring its own agent and the question would go to a process with no
// terminal; that was "works in the terminal, not in the GUI". When the shell
// is not running the app passes --auto: a Just-Works-only agent, so
// headphones still pair and anything that shows a code says why it cannot.

fn valid_bt_addr(a: &str) -> bool {
    let b = a.as_bytes();
    b.len() == 17
        && b.iter().enumerate().all(|(i, c)| {
            if i % 3 == 2 {
                *c == b':'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

async fn ewe_bt(args: &[&str]) -> Result<Value, String> {
    let Some(bin) = ewe_tool("ewe-bt") else {
        return Err("ewe-bt not installed — Bluetooth settings need ewe 0.12.6 or newer".into());
    };
    let out = Command::new("python3")
        .arg(bin)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(estr)?;
    let text = String::from_utf8_lossy(&out.stdout);
    let v: Value = serde_json::from_str(text.trim())
        .map_err(|_| format!("ewe-bt: unreadable reply: {}", text.trim()))?;
    if v.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(v)
    } else {
        Err(v
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("Bluetooth error")
            .to_string())
    }
}

pub async fn bt_status() -> Result<Value, String> {
    ewe_bt(&["status"]).await
}

pub async fn bt_power(on: bool) -> Result<(), String> {
    ewe_bt(&["power", if on { "on" } else { "off" }])
        .await
        .map(|_| ())
}

pub async fn bt_discoverable(on: bool) -> Result<(), String> {
    ewe_bt(&["discoverable", if on { "on" } else { "off" }])
        .await
        .map(|_| ())
}

/// Discovery runs for `seconds` in a DETACHED ewe-bt: bluez stops scanning
/// the moment the client that started it leaves the bus, so the call has to
/// stay alive — the pane polls `bt_status` meanwhile.
pub async fn bt_scan(seconds: u32) -> Result<(), String> {
    let Some(bin) = ewe_tool("ewe-bt") else {
        return Err("ewe-bt not installed — Bluetooth settings need ewe 0.12.6 or newer".into());
    };
    let secs = seconds.clamp(5, 120).to_string();
    Command::new("python3")
        .arg(bin)
        .args(["scan", secs.as_str()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(estr)?;
    Ok(())
}

pub async fn bt_pair(address: String) -> Result<Value, String> {
    if !valid_bt_addr(&address) {
        return Err("bad device address".into());
    }
    let shell_up = crate::shell::shell_running().await.unwrap_or(false);
    let mut args = vec!["pair", address.as_str()];
    if !shell_up {
        args.push("--auto");
    }
    ewe_bt(&args).await
}

pub async fn bt_connect(address: String) -> Result<(), String> {
    if !valid_bt_addr(&address) {
        return Err("bad device address".into());
    }
    ewe_bt(&["connect", address.as_str()]).await.map(|_| ())
}

pub async fn bt_disconnect(address: String) -> Result<(), String> {
    if !valid_bt_addr(&address) {
        return Err("bad device address".into());
    }
    ewe_bt(&["disconnect", address.as_str()]).await.map(|_| ())
}

pub async fn bt_trust(address: String, on: bool) -> Result<(), String> {
    if !valid_bt_addr(&address) {
        return Err("bad device address".into());
    }
    ewe_bt(&["trust", address.as_str(), if on { "on" } else { "off" }])
        .await
        .map(|_| ())
}

pub async fn bt_forget(address: String) -> Result<(), String> {
    if !valid_bt_addr(&address) {
        return Err("bad device address".into());
    }
    ewe_bt(&["forget", address.as_str()]).await.map(|_| ())
}

#[cfg(test)]
mod net_tests {
    use super::net_value;

    #[test]
    fn lists_are_normalised_and_checked_per_family() {
        assert_eq!(
            net_value("ipv4.dns", "1.1.1.1, 8.8.8.8").unwrap(),
            "1.1.1.1,8.8.8.8"
        );
        assert!(net_value("ipv4.dns", "2606:4700::1111").is_err());
        assert_eq!(
            net_value("ipv6.dns", "2606:4700:4700::1111").unwrap(),
            "2606:4700:4700::1111"
        );
        assert_eq!(
            net_value("ipv4.addresses", "192.168.1.20/24").unwrap(),
            "192.168.1.20/24"
        );
        assert!(net_value("ipv4.addresses", "192.168.1.20/33").is_err());
        assert_eq!(net_value("ipv4.dns", "").unwrap(), "");
        assert_eq!(
            net_value("ipv4.dns-search", "home.arpa ~.").unwrap(),
            "home.arpa,~."
        );
        assert!(net_value("ipv4.dns-search", "a;rm -rf").is_err());
    }

    #[test]
    fn enums_mac_mtu_and_unknown_keys() {
        assert!(net_value("ipv4.method", "manual").is_ok());
        assert!(net_value("ipv4.method", "dhcp").is_err());
        assert!(net_value("connection.dns-over-tls", "2").is_ok());
        assert!(net_value("802-11-wireless.cloned-mac-address", "stable").is_ok());
        assert!(net_value("802-11-wireless.cloned-mac-address", "02:1a:2b:3c:4d:5e").is_ok());
        assert!(net_value("802-11-wireless.cloned-mac-address", "02:1a").is_err());
        assert_eq!(net_value("802-3-ethernet.mtu", "auto").unwrap(), "0");
        assert_eq!(net_value("802-3-ethernet.mtu", "1400").unwrap(), "1400");
        assert!(net_value("802-3-ethernet.mtu", "100").is_err());
        assert!(net_value("connection.id", "x").is_err());
    }
}

#[cfg(test)]
mod revamp_tests {
    use super::*;

    #[test]
    fn an_eval_is_one_statement_on_one_line() {
        assert!(one_statement("hl.config({ general = { gaps_in = 6 } })"));
        for t in [
            "",
            "os.exit()",
            "hl.config({})\nos.exit()",
            "hl.config({}) --\ros.exit()",
            "hl.config({})\0",
        ] {
            assert!(!one_statement(t), "{t:?}");
        }
    }

    #[test]
    fn only_writing_scheme_verbs_poke_sync() {
        for v in ["list", "show", "export"] {
            assert!(!scheme_verb_writes(v), "{v} only reads");
        }
        for v in [
            "apply",
            "import",
            "duplicate",
            "remove",
            "set",
            "from-wallpaper",
        ] {
            assert!(scheme_verb_writes(v), "{v} writes ewe.conf");
        }
    }

    #[test]
    fn hyprland_version_from_the_banner() {
        assert_eq!(
            hypr_version(
                "Hyprland 0.57.0 built from branch v0.57.0 at commit 0aa6745f1234 clean (VERSION: bump to 0.57.0)."
            )
            .as_deref(),
            Some("0.57.0")
        );
        assert_eq!(
            hypr_version("Hyprland, built from branch v0.45.2 at commit 12ab dirty").as_deref(),
            Some("0.45.2")
        );
        assert_eq!(
            hypr_version("Hyprland, built from branch  at commit 12ab (VERSION: bump to 0.41.1).")
                .as_deref(),
            Some("0.41.1")
        );
        assert_eq!(hypr_version(""), None);
        assert_eq!(
            hypr_version("Hyprland, built from branch  at commit 0aa6"),
            None
        );
    }

    #[test]
    fn memory_and_disk_in_words() {
        // free -b: 12281 MiB of 31551 MiB
        assert_eq!(
            used_of("12877561856 33083424768", "in use").as_deref(),
            Some("12.0 GB of 30.8 GB in use")
        );
        // df -B1: 254 GiB of 953 GiB
        assert_eq!(
            used_of("272730423296 1023275532288", "used").as_deref(),
            Some("254 GB of 953 GB used")
        );
        assert_eq!(used_of("", "used"), None);
        assert_eq!(used_of("12 0", "used"), None);
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(1536), "1.5 KB");
    }

    #[test]
    fn desktop_names_include_hidden_entries() {
        let dir = std::env::temp_dir().join(format!("ewe-settings-apps-{}", std::process::id()));
        let apps = dir.join("applications");
        std::fs::create_dir_all(&apps).unwrap();
        std::fs::write(
            apps.join("brave-browser.desktop"),
            "[Desktop Entry]\nName[ka]=ბრეივი\nName=Brave Web Browser\nExec=brave %U\n\n[Desktop Action new-window]\nName=New Window\n",
        )
        .unwrap();
        std::fs::write(
            apps.join("kitty-open.desktop"),
            "[Desktop Entry]\nType=Application\nNoDisplay=true\nName=kitty URL Launcher\nExec=kitty +open %U\n",
        )
        .unwrap();
        std::fs::write(
            apps.join("broken.desktop"),
            "[Desktop Action x]\nName=Not me\n",
        )
        .unwrap();
        let dirs = vec![dir.join("nowhere"), apps.clone()];
        assert_eq!(
            desktop_name_in(&dirs, "brave-browser.desktop").as_deref(),
            Some("Brave Web Browser")
        );
        assert_eq!(
            desktop_name_in(&dirs, "kitty-open").as_deref(),
            Some("kitty URL Launcher")
        );
        assert_eq!(desktop_name_in(&dirs, "broken.desktop"), None);
        assert_eq!(desktop_name_in(&dirs, "missing.desktop"), None);
        assert_eq!(desktop_name_in(&dirs, "../etc/passwd"), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod locale_tests {
    use super::*;

    #[test]
    fn localectl_status_with_formats() {
        let text = "   System Locale: LANG=en_US.UTF-8\n                  LC_TIME=de_DE.UTF-8\n                  LC_PAPER=de_DE.UTF-8\n       VC Keymap: (unset)\n      X11 Layout: us\n";
        assert_eq!(
            parse_locale_status(text),
            vec![
                ("LANG".to_string(), "en_US.UTF-8".to_string()),
                ("LC_TIME".to_string(), "de_DE.UTF-8".to_string()),
                ("LC_PAPER".to_string(), "de_DE.UTF-8".to_string()),
            ]
        );
        assert!(parse_locale_status("System Locale: n/a\n").is_empty());
        assert!(!locale_var_ok("LC_ALL"));
        assert!(!locale_var_ok("PATH"));
        assert!(locale_value_ok("LANGUAGE", "ka_GE:en_US"));
        assert!(!locale_value_ok("LANG", "en_US.UTF-8' x"));
    }

    #[test]
    fn set_locale_names_every_variable() {
        let vars = vec![
            ("LANG".to_string(), "ka_GE.UTF-8".to_string()),
            ("LC_TIME".to_string(), "en_GB.UTF-8".to_string()),
        ];
        let s = set_locale_script("", &vars);
        assert_eq!(
            s,
            "( localectl set-locale 'LANG=ka_GE.UTF-8' 'LC_TIME=en_GB.UTF-8' || printf '%s\\n' 'LANG=ka_GE.UTF-8' 'LC_TIME=en_GB.UTF-8' > /etc/locale.conf )"
        );
    }

    #[test]
    fn only_the_allowed_families_install() {
        for ok in [
            "hunspell-de",
            "hunspell-en_us",
            "hunspell-fr-comprehensive",
            "firefox-i18n-pt-br",
            "thunderbird-i18n-ka",
            "libreoffice-fresh-de",
            "libreoffice-still-en-gb",
            "fcitx5",
            "fcitx5-mozc",
        ] {
            assert!(install_name_ok(ok), "{ok}");
        }
        for bad in [
            "hunspell",
            "hunspell-",
            "hunspell--x",
            "firefox",
            "linux",
            "hunspell-de;x",
            "hunspell-DE",
            "fcitx5x",
            "-hunspell-de",
            "hunspell-de --overwrite=*",
        ] {
            assert!(!install_name_ok(bad), "{bad}");
        }
    }

    #[test]
    fn pacman_missing_names() {
        let e = "error: target not found: hunspell-ka\nerror: package 'firefox' was not found\nwarning: x\n";
        assert_eq!(pacman_missing(e), vec!["hunspell-ka", "firefox"]);
    }
}

#[cfg(test)]
mod ime_tests {
    use super::valid_im;

    #[test]
    fn input_method_names() {
        assert!(valid_im("pinyin"));
        assert!(valid_im("m17n_hi_inscript2"));
        assert!(valid_im("m17n_pa_inscript2-guru"));
        assert!(!valid_im(""));
        assert!(!valid_im("x;rm -rf /"));
        assert!(!valid_im("../etc"));
        assert!(!valid_im(&"a".repeat(65)));
    }
}

#[cfg(test)]
mod conf_get_tests {
    use super::conf_value;
    use serde_json::json;

    #[test]
    fn what_ewe_conf_get_prints_is_read_back_as_a_value() {
        // a table prints as JSON, a string bare, numbers and booleans as JSON
        assert_eq!(
            conf_value("{\"level\": \"auto\", \"fps_cap\": 60}\n"),
            json!({ "level": "auto", "fps_cap": 60 })
        );
        assert_eq!(conf_value("auto\n"), json!("auto"));
        assert_eq!(conf_value("DP-1"), json!("DP-1"));
        assert_eq!(conf_value("60\n"), json!(60));
        assert_eq!(conf_value("false\n"), json!(false));
    }
}
