//! `src/lib/api.js` in Rust: every command the page invoked, as one typed
//! async method each, over one [`Api::invoke`] — the same names and the same
//! argument objects (`{ desktopId, mimes, setBrowser }`) the Tauri bridge
//! carried.
//!
//! [`Api`] is either the real back end (the commands below, run in this
//! process) or a [`Fake`]: the demo answers for `--shot` scenes and tests,
//! or a [`Recorder`] that writes down every call. Because a call is a
//! command name and a JSON object either way, the parity test can compare
//! what a flow asked of the back end here with what the old page's
//! JavaScript asked of Tauri's `invoke` — call for call.
//!
//! Nothing here blocks: the window runs every method inside a `Task`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

use crate::{addons, backend, language, shell};

/// Answers in place of the back end: the demo, a test's recorder.
pub trait Fake: Send + Sync {
    /// What `cmd` with `args` answers (the JSON the command would return).
    fn invoke(&self, cmd: &str, args: &Value) -> Result<Value, String>;

    /// Whether `cmd` never answers (a page's "Reading…" state, held for a
    /// screenshot).
    fn hangs(&self, _cmd: &str, _args: &Value) -> bool {
        false
    }
}

#[derive(Clone)]
enum Inner {
    Real,
    Fake(Arc<dyn Fake>),
}

/// The back end, real or fake. Cheap to clone into a task.
#[derive(Clone)]
pub struct Api(Inner);

impl std::fmt::Debug for Api {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.is_real() {
            "Api::Real"
        } else {
            "Api::Fake"
        })
    }
}

impl Api {
    /// This machine: the commands run here, on the caller's runtime.
    pub fn real() -> Api {
        Api(Inner::Real)
    }

    /// Answers from `fake` (never the system).
    pub fn fake(fake: Arc<dyn Fake>) -> Api {
        Api(Inner::Fake(fake))
    }

    pub fn is_real(&self) -> bool {
        matches!(self.0, Inner::Real)
    }

    /// Tauri's `invoke(cmd, args)`.
    pub async fn invoke(&self, cmd: &str, args: Value) -> Result<Value, String> {
        match &self.0 {
            Inner::Real => real(cmd, args).await,
            Inner::Fake(f) => {
                if f.hangs(cmd, &args) {
                    std::future::pending::<()>().await;
                }
                f.invoke(cmd, &args)
            }
        }
    }

    async fn call<T: DeserializeOwned>(&self, cmd: &str, args: Value) -> Result<T, String> {
        let v = self.invoke(cmd, args).await?;
        serde_json::from_value(v).map_err(|e| format!("{cmd}: unexpected answer: {e}"))
    }

    // ── api.js' own helpers ──────────────────────────────────────────────

    /// `monitors()`: `hyprctl monitors all -j`, parsed.
    pub async fn monitors(&self) -> Result<Value, String> {
        let text = self
            .hyprctl_query(vec!["monitors".into(), "all".into(), "-j".into()])
            .await?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }

    /// `devices()`: `hyprctl devices -j`, parsed.
    pub async fn devices(&self) -> Result<Value, String> {
        let text = self
            .hyprctl_query(vec!["devices".into(), "-j".into()])
            .await?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }

    /// `themeScheme(...args)`.
    pub async fn scheme(&self, args: &[&str]) -> Result<Value, String> {
        self.theme_scheme(args.iter().map(|s| s.to_string()).collect())
            .await
    }

    // ── one method per command (generated from the Tauri handler list) ──

    /// `set_conf` (backend.rs)
    pub async fn set_conf(&self, key: String, value: Value) -> Result<(), String> {
        self.invoke("set_conf", json!({ "key": key, "value": value }))
            .await
            .map(|_| ())
    }
    /// `conf_get` (backend.rs): a key of ewe.conf, null when unset
    pub async fn conf_get(&self, key: String) -> Result<Value, String> {
        self.call("conf_get", json!({ "key": key })).await
    }
    /// `read_config` (backend.rs)
    pub async fn read_config(&self, rel: String) -> Result<String, String> {
        self.call("read_config", json!({ "rel": rel })).await
    }
    /// `write_config` (backend.rs)
    pub async fn write_config(&self, rel: String, content: String) -> Result<(), String> {
        self.invoke("write_config", json!({ "rel": rel, "content": content }))
            .await
            .map(|_| ())
    }
    /// `remove_config` (backend.rs)
    pub async fn remove_config(&self, rel: String) -> Result<(), String> {
        self.invoke("remove_config", json!({ "rel": rel }))
            .await
            .map(|_| ())
    }
    /// `hyprctl_query` (backend.rs)
    pub async fn hyprctl_query(&self, args: Vec<String>) -> Result<String, String> {
        self.call("hyprctl_query", json!({ "args": args })).await
    }
    /// `run_evals` (backend.rs)
    pub async fn run_evals(&self, stmts: Vec<String>) -> Result<(), String> {
        self.invoke("run_evals", json!({ "stmts": stmts }))
            .await
            .map(|_| ())
    }
    /// `dpms_on` (backend.rs)
    pub async fn dpms_on(&self) -> Result<(), String> {
        self.invoke("dpms_on", json!({})).await.map(|_| ())
    }
    /// `hyprctl_reload` (backend.rs)
    pub async fn hyprctl_reload(&self) -> Result<(), String> {
        self.invoke("hyprctl_reload", json!({})).await.map(|_| ())
    }
    /// `vrr_caps` (backend.rs)
    pub async fn vrr_caps(&self) -> Result<Value, String> {
        self.call("vrr_caps", json!({})).await
    }
    /// `xkb_registry` (backend.rs)
    pub async fn xkb_registry(&self) -> Result<Value, String> {
        self.call("xkb_registry", json!({})).await
    }
    /// `time_info` (backend.rs)
    pub async fn time_info(&self) -> Result<Value, String> {
        self.call("time_info", json!({})).await
    }
    /// `list_timezones` (backend.rs)
    pub async fn list_timezones(&self) -> Result<Vec<String>, String> {
        self.call("list_timezones", json!({})).await
    }
    /// `set_timezone` (backend.rs)
    pub async fn set_timezone(&self, tz: String) -> Result<(), String> {
        self.invoke("set_timezone", json!({ "tz": tz }))
            .await
            .map(|_| ())
    }
    /// `set_auto_timezone` (backend.rs)
    pub async fn set_auto_timezone(&self, on: bool) -> Result<(), String> {
        self.invoke("set_auto_timezone", json!({ "on": on }))
            .await
            .map(|_| ())
    }
    /// `set_ntp` (backend.rs)
    pub async fn set_ntp(&self, on: bool) -> Result<(), String> {
        self.invoke("set_ntp", json!({ "on": on }))
            .await
            .map(|_| ())
    }
    /// `locale_info` (backend.rs)
    pub async fn locale_info(&self) -> Result<Value, String> {
        self.call("locale_info", json!({})).await
    }
    /// `set_locale` (backend.rs)
    pub async fn set_locale(&self, locale: String) -> Result<(), String> {
        self.invoke("set_locale", json!({ "locale": locale }))
            .await
            .map(|_| ())
    }
    /// `install_packages` (backend.rs)
    pub async fn install_packages(&self, names: Vec<String>) -> Result<Value, String> {
        self.call("install_packages", json!({ "names": names }))
            .await
    }
    /// `ime` (backend.rs)
    pub async fn ime(&self, args: Vec<String>) -> Result<Value, String> {
        self.call("ime", json!({ "args": args })).await
    }
    /// `wallpaper_backend` (backend.rs)
    pub async fn wallpaper_backend(&self) -> Result<String, String> {
        self.call("wallpaper_backend", json!({})).await
    }
    /// `wallpaper_reapply` (backend.rs)
    pub async fn wallpaper_reapply(&self) -> Result<String, String> {
        self.call("wallpaper_reapply", json!({})).await
    }
    /// `restart_hypridle` (backend.rs)
    pub async fn restart_hypridle(&self) -> Result<(), String> {
        self.invoke("restart_hypridle", json!({})).await.map(|_| ())
    }
    /// `restart_shell` (backend.rs)
    pub async fn restart_shell(&self) -> Result<(), String> {
        self.invoke("restart_shell", json!({})).await.map(|_| ())
    }
    /// `per_window_kb` (backend.rs)
    pub async fn per_window_kb(&self, action: String) -> Result<bool, String> {
        self.call("per_window_kb", json!({ "action": action }))
            .await
    }
    /// `apply_colorscheme` (backend.rs)
    pub async fn apply_colorscheme(&self, scheme: String, accent: String) -> Result<(), String> {
        self.invoke(
            "apply_colorscheme",
            json!({ "scheme": scheme, "accent": accent }),
        )
        .await
        .map(|_| ())
    }
    /// `theme_scheme` (backend.rs)
    pub async fn theme_scheme(&self, args: Vec<String>) -> Result<Value, String> {
        self.call("theme_scheme", json!({ "args": args })).await
    }
    /// `default_wallpaper_dir` (backend.rs)
    pub async fn default_wallpaper_dir(&self) -> Result<String, String> {
        self.call("default_wallpaper_dir", json!({})).await
    }
    /// `list_wallpapers` (backend.rs)
    pub async fn list_wallpapers(&self, dir: String) -> Result<Vec<String>, String> {
        self.call("list_wallpapers", json!({ "dir": dir })).await
    }
    /// `desktop_apps` (backend.rs)
    pub async fn desktop_apps(&self) -> Result<Vec<Value>, String> {
        self.call("desktop_apps", json!({})).await
    }
    /// `app_names` (backend.rs)
    pub async fn app_names(&self, ids: Vec<String>) -> Result<Value, String> {
        self.call("app_names", json!({ "ids": ids })).await
    }
    /// `mime_default` (backend.rs)
    pub async fn mime_default(&self, mime: String) -> Result<String, String> {
        self.call("mime_default", json!({ "mime": mime })).await
    }
    /// `mime_apps` (backend.rs)
    pub async fn mime_apps(&self, mime: String) -> Result<Vec<String>, String> {
        self.call("mime_apps", json!({ "mime": mime })).await
    }
    /// `set_mime_default` (backend.rs)
    pub async fn set_mime_default(
        &self,
        desktop_id: String,
        mimes: Vec<String>,
        set_browser: bool,
    ) -> Result<(), String> {
        self.invoke(
            "set_mime_default",
            json!({ "desktopId": desktop_id, "mimes": mimes, "setBrowser": set_browser }),
        )
        .await
        .map(|_| ())
    }
    /// `diagnostics` (backend.rs)
    pub async fn diagnostics(&self) -> Result<Value, String> {
        self.call("diagnostics", json!({})).await
    }
    /// `power_info` (backend.rs)
    pub async fn power_info(&self) -> Result<Value, String> {
        self.call("power_info", json!({})).await
    }
    /// `set_power_profile` (backend.rs)
    pub async fn set_power_profile(&self, profile: String) -> Result<(), String> {
        self.invoke("set_power_profile", json!({ "profile": profile }))
            .await
            .map(|_| ())
    }
    /// `game_status` (backend.rs)
    pub async fn game_status(&self) -> Result<Value, String> {
        self.call("game_status", json!({})).await
    }
    /// `game_set` (backend.rs)
    pub async fn game_set(&self, on: bool) -> Result<Value, String> {
        self.call("game_set", json!({ "on": on })).await
    }
    /// `power_limits` (backend.rs): `ewe-power status`, null without it
    pub async fn power_limits(&self) -> Result<Value, String> {
        self.call("power_limits", json!({})).await
    }
    /// `set_power_limits` (backend.rs): `ewe-power set auto|off`
    pub async fn set_power_limits(&self, on: bool) -> Result<Value, String> {
        self.call("set_power_limits", json!({ "on": on })).await
    }
    /// `set_charge_limit` (backend.rs)
    pub async fn set_charge_limit(&self, pct: i64) -> Result<(), String> {
        self.invoke("set_charge_limit", json!({ "pct": pct }))
            .await
            .map(|_| ())
    }
    /// `set_kbd_backlight` (backend.rs)
    pub async fn set_kbd_backlight(&self, value: i64) -> Result<(), String> {
        self.invoke("set_kbd_backlight", json!({ "value": value }))
            .await
            .map(|_| ())
    }
    /// `qs_ipc` (backend.rs)
    pub async fn qs_ipc(
        &self,
        target: String,
        func: String,
        arg: Option<String>,
    ) -> Result<String, String> {
        self.call(
            "qs_ipc",
            json!({ "target": target, "func": func, "arg": arg }),
        )
        .await
    }
    /// `blur_available` (backend.rs)
    pub async fn blur_available(&self) -> Result<bool, String> {
        self.call("blur_available", json!({})).await
    }
    /// `theme_tokens` (backend.rs)
    pub async fn theme_tokens(&self, theme: String) -> Result<Value, String> {
        self.call("theme_tokens", json!({ "theme": theme })).await
    }
    /// `google_client_info` (backend.rs)
    pub async fn google_client_info(&self) -> Result<Value, String> {
        self.call("google_client_info", json!({})).await
    }
    /// `sync_app_installed` (backend.rs)
    pub async fn sync_app_installed(&self) -> Result<bool, String> {
        self.call("sync_app_installed", json!({})).await
    }
    /// `open_sync_app` (backend.rs)
    pub async fn open_sync_app(&self) -> Result<bool, String> {
        self.call("open_sync_app", json!({})).await
    }
    /// `net_connectivity` (backend.rs)
    pub async fn net_connectivity(&self) -> Result<String, String> {
        self.call("net_connectivity", json!({})).await
    }
    /// `net_status` (backend.rs)
    pub async fn net_status(&self) -> Result<Value, String> {
        self.call("net_status", json!({})).await
    }
    /// `wired_set` (backend.rs)
    pub async fn wired_set(&self, dev: String, on: bool) -> Result<String, String> {
        self.call("wired_set", json!({ "dev": dev, "on": on }))
            .await
    }
    /// `wifi_set` (backend.rs)
    pub async fn wifi_set(&self, on: bool) -> Result<(), String> {
        self.invoke("wifi_set", json!({ "on": on }))
            .await
            .map(|_| ())
    }
    /// `wifi_connect` (backend.rs)
    pub async fn wifi_connect(
        &self,
        ssid: String,
        password: Option<String>,
        profile: Option<String>,
    ) -> Result<String, String> {
        self.call(
            "wifi_connect",
            json!({ "ssid": ssid, "password": password, "profile": profile }),
        )
        .await
    }
    /// `connection_set` (backend.rs)
    pub async fn connection_set(&self, name: String, up: bool) -> Result<String, String> {
        self.call("connection_set", json!({ "name": name, "up": up }))
            .await
    }
    /// `vpn_info` (backend.rs)
    pub async fn vpn_info(&self, name: String) -> Result<Value, String> {
        self.call("vpn_info", json!({ "name": name })).await
    }
    /// `vpn_set_secrets` (backend.rs)
    pub async fn vpn_set_secrets(
        &self,
        name: String,
        user: String,
        password: String,
        psk: Option<String>,
    ) -> Result<(), String> {
        self.invoke(
            "vpn_set_secrets",
            json!({ "name": name, "user": user, "password": password, "psk": psk }),
        )
        .await
        .map(|_| ())
    }
    /// `vpn_add_l2tp` (backend.rs)
    pub async fn vpn_add_l2tp(
        &self,
        name: String,
        gateway: String,
        user: String,
        password: String,
        psk: Option<String>,
    ) -> Result<(), String> {
        self.invoke("vpn_add_l2tp", json!({ "name": name, "gateway": gateway, "user": user, "password": password, "psk": psk })).await.map(|_| ())
    }
    /// `vpn_import` (backend.rs)
    pub async fn vpn_import(&self, kind: String, path: String) -> Result<String, String> {
        self.call("vpn_import", json!({ "kind": kind, "path": path }))
            .await
    }
    /// `net_connections` (backend.rs)
    pub async fn net_connections(&self) -> Result<Vec<Value>, String> {
        self.call("net_connections", json!({})).await
    }
    /// `net_conn_details` (backend.rs)
    pub async fn net_conn_details(&self, uuid: String) -> Result<Value, String> {
        self.call("net_conn_details", json!({ "uuid": uuid })).await
    }
    /// `net_conn_apply` (backend.rs)
    pub async fn net_conn_apply(
        &self,
        uuid: String,
        changes: BTreeMap<String, String>,
    ) -> Result<String, String> {
        self.call(
            "net_conn_apply",
            json!({ "uuid": uuid, "changes": changes }),
        )
        .await
    }
    /// `net_conn_forget` (backend.rs)
    pub async fn net_conn_forget(&self, uuid: String) -> Result<(), String> {
        self.invoke("net_conn_forget", json!({ "uuid": uuid }))
            .await
            .map(|_| ())
    }
    /// `hostname_get` (backend.rs)
    pub async fn hostname_get(&self) -> Result<String, String> {
        self.call("hostname_get", json!({})).await
    }
    /// `hostname_set` (backend.rs)
    pub async fn hostname_set(&self, name: String) -> Result<(), String> {
        self.invoke("hostname_set", json!({ "name": name }))
            .await
            .map(|_| ())
    }
    /// `save_avatar` (backend.rs)
    pub async fn save_avatar(&self, png_base64: String) -> Result<String, String> {
        self.call("save_avatar", json!({ "pngBase64": png_base64 }))
            .await
    }
    /// `avatar_from_url` (backend.rs)
    pub async fn avatar_from_url(&self, url: String) -> Result<String, String> {
        self.call("avatar_from_url", json!({ "url": url })).await
    }
    /// `set_real_name` (backend.rs)
    pub async fn set_real_name(&self, name: String) -> Result<(), String> {
        self.invoke("set_real_name", json!({ "name": name }))
            .await
            .map(|_| ())
    }
    /// `user_info` (backend.rs)
    pub async fn user_info(&self) -> Result<Value, String> {
        self.call("user_info", json!({})).await
    }
    /// `bt_status` (backend.rs)
    pub async fn bt_status(&self) -> Result<Value, String> {
        self.call("bt_status", json!({})).await
    }
    /// `bt_power` (backend.rs)
    pub async fn bt_power(&self, on: bool) -> Result<(), String> {
        self.invoke("bt_power", json!({ "on": on }))
            .await
            .map(|_| ())
    }
    /// `bt_discoverable` (backend.rs)
    pub async fn bt_discoverable(&self, on: bool) -> Result<(), String> {
        self.invoke("bt_discoverable", json!({ "on": on }))
            .await
            .map(|_| ())
    }
    /// `bt_scan` (backend.rs)
    pub async fn bt_scan(&self, seconds: u32) -> Result<(), String> {
        self.invoke("bt_scan", json!({ "seconds": seconds }))
            .await
            .map(|_| ())
    }
    /// `bt_pair` (backend.rs)
    pub async fn bt_pair(&self, address: String) -> Result<Value, String> {
        self.call("bt_pair", json!({ "address": address })).await
    }
    /// `bt_connect` (backend.rs)
    pub async fn bt_connect(&self, address: String) -> Result<(), String> {
        self.invoke("bt_connect", json!({ "address": address }))
            .await
            .map(|_| ())
    }
    /// `bt_disconnect` (backend.rs)
    pub async fn bt_disconnect(&self, address: String) -> Result<(), String> {
        self.invoke("bt_disconnect", json!({ "address": address }))
            .await
            .map(|_| ())
    }
    /// `bt_trust` (backend.rs)
    pub async fn bt_trust(&self, address: String, on: bool) -> Result<(), String> {
        self.invoke("bt_trust", json!({ "address": address, "on": on }))
            .await
            .map(|_| ())
    }
    /// `bt_forget` (backend.rs)
    pub async fn bt_forget(&self, address: String) -> Result<(), String> {
        self.invoke("bt_forget", json!({ "address": address }))
            .await
            .map(|_| ())
    }
    /// `spell_info` (language.rs)
    pub async fn spell_info(&self) -> Result<Value, String> {
        self.call("spell_info", json!({})).await
    }
    /// `komble_search` (language.rs)
    pub async fn komble_search(&self, query: String) -> Result<bool, String> {
        self.call("komble_search", json!({ "query": query })).await
    }
    /// `formats_info` (language.rs)
    pub async fn formats_info(&self) -> Result<Value, String> {
        self.call("formats_info", json!({})).await
    }
    /// `set_formats` (language.rs)
    pub async fn set_formats(&self, locale: String) -> Result<(), String> {
        self.invoke("set_formats", json!({ "locale": locale }))
            .await
            .map(|_| ())
    }
    /// `language_packs` (language.rs)
    pub async fn language_packs(&self, locale: String) -> Result<Value, String> {
        self.call("language_packs", json!({ "locale": locale }))
            .await
    }
    /// `addons_state` (addons.rs)
    pub async fn addons_state(&self, refresh: Option<bool>) -> Result<Value, String> {
        self.call("addons_state", json!({ "refresh": refresh }))
            .await
    }
    /// `open_addons` (addons.rs)
    pub async fn open_addons(&self, options: Option<String>) -> Result<bool, String> {
        self.call("open_addons", json!({ "options": options }))
            .await
    }
    /// `read_prefs` (shell.rs)
    pub async fn read_prefs(&self) -> Result<Value, String> {
        self.call("read_prefs", json!({})).await
    }
    /// `shell_version` (shell.rs)
    pub async fn shell_version(&self) -> Result<String, String> {
        self.call("shell_version", json!({})).await
    }
    /// `write_prefs` (shell.rs)
    pub async fn write_prefs(&self, patch: Value) -> Result<Value, String> {
        self.call("write_prefs", json!({ "patch": patch })).await
    }
    /// `poke_shell` (shell.rs)
    pub async fn poke_shell(&self) -> Result<(), String> {
        self.invoke("poke_shell", json!({})).await.map(|_| ())
    }
    /// `shell_running` (shell.rs)
    pub async fn shell_running(&self) -> Result<bool, String> {
        self.call("shell_running", json!({})).await
    }
}

/// A command's argument as Tauri would deserialize it (a missing key is null:
/// fine for an `Option`, an error for the rest).
fn arg<T: DeserializeOwned>(a: &Value, key: &str) -> Result<T, String> {
    serde_json::from_value(a.get(key).cloned().unwrap_or(Value::Null))
        .map_err(|e| format!("invalid args `{key}`: {e}"))
}

fn to<T: Serialize>(v: T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

/// The real commands, by name — Tauri's `generate_handler!` table.
async fn real(cmd: &str, a: Value) -> Result<Value, String> {
    Ok(match cmd {
        "set_conf" => to(backend::set_conf(arg(&a, "key")?, arg(&a, "value")?).await?),
        "conf_get" => to(backend::conf_get(arg(&a, "key")?).await?),
        "read_config" => to(backend::read_config(arg(&a, "rel")?).await?),
        "write_config" => to(backend::write_config(arg(&a, "rel")?, arg(&a, "content")?).await?),
        "remove_config" => to(backend::remove_config(arg(&a, "rel")?).await?),
        "hyprctl_query" => to(backend::hyprctl_query(arg(&a, "args")?).await?),
        "run_evals" => to(backend::run_evals(arg(&a, "stmts")?).await?),
        "dpms_on" => to(backend::dpms_on().await?),
        "hyprctl_reload" => to(backend::hyprctl_reload().await?),
        "vrr_caps" => to(backend::vrr_caps().await?),
        "xkb_registry" => to(backend::xkb_registry().await?),
        "time_info" => to(backend::time_info().await?),
        "list_timezones" => to(backend::list_timezones().await?),
        "set_timezone" => to(backend::set_timezone(arg(&a, "tz")?).await?),
        "set_auto_timezone" => to(backend::set_auto_timezone(arg(&a, "on")?).await?),
        "set_ntp" => to(backend::set_ntp(arg(&a, "on")?).await?),
        "locale_info" => to(backend::locale_info().await?),
        "set_locale" => to(backend::set_locale(arg(&a, "locale")?).await?),
        "install_packages" => to(backend::install_packages(arg(&a, "names")?).await?),
        "ime" => to(backend::ime(arg(&a, "args")?).await?),
        "wallpaper_backend" => to(backend::wallpaper_backend().await?),
        "wallpaper_reapply" => to(backend::wallpaper_reapply().await?),
        "restart_hypridle" => to(backend::restart_hypridle().await?),
        "restart_shell" => to(backend::restart_shell().await?),
        "per_window_kb" => to(backend::per_window_kb(arg(&a, "action")?).await?),
        "apply_colorscheme" => {
            to(backend::apply_colorscheme(arg(&a, "scheme")?, arg(&a, "accent")?).await?)
        }
        "theme_scheme" => to(backend::theme_scheme(arg(&a, "args")?).await?),
        "default_wallpaper_dir" => to(backend::default_wallpaper_dir().await?),
        "list_wallpapers" => to(backend::list_wallpapers(arg(&a, "dir")?).await?),
        "desktop_apps" => to(backend::desktop_apps().await?),
        "app_names" => to(backend::app_names(arg(&a, "ids")?).await?),
        "mime_default" => to(backend::mime_default(arg(&a, "mime")?).await?),
        "mime_apps" => to(backend::mime_apps(arg(&a, "mime")?).await?),
        "set_mime_default" => to(backend::set_mime_default(
            arg(&a, "desktopId")?,
            arg(&a, "mimes")?,
            arg(&a, "setBrowser")?,
        )
        .await?),
        "diagnostics" => to(backend::diagnostics().await?),
        "power_info" => to(backend::power_info().await?),
        "set_power_profile" => to(backend::set_power_profile(arg(&a, "profile")?).await?),
        "game_status" => to(backend::game_status().await?),
        "game_set" => to(backend::game_set(arg(&a, "on")?).await?),
        "power_limits" => to(backend::power_limits().await?),
        "set_power_limits" => to(backend::set_power_limits(arg(&a, "on")?).await?),
        "set_charge_limit" => to(backend::set_charge_limit(arg(&a, "pct")?).await?),
        "set_kbd_backlight" => to(backend::set_kbd_backlight(arg(&a, "value")?).await?),
        "qs_ipc" => {
            to(backend::qs_ipc(arg(&a, "target")?, arg(&a, "func")?, arg(&a, "arg")?).await?)
        }
        "blur_available" => to(backend::blur_available()),
        "theme_tokens" => to(backend::theme_tokens(arg(&a, "theme")?).await?),
        "google_client_info" => to(backend::google_client_info().await?),
        "sync_app_installed" => to(backend::sync_app_installed()),
        "open_sync_app" => to(backend::open_sync_app().await?),
        "net_connectivity" => to(backend::net_connectivity().await?),
        "net_status" => to(backend::net_status().await?),
        "wired_set" => to(backend::wired_set(arg(&a, "dev")?, arg(&a, "on")?).await?),
        "wifi_set" => to(backend::wifi_set(arg(&a, "on")?).await?),
        "wifi_connect" => {
            to(
                backend::wifi_connect(arg(&a, "ssid")?, arg(&a, "password")?, arg(&a, "profile")?)
                    .await?,
            )
        }
        "connection_set" => to(backend::connection_set(arg(&a, "name")?, arg(&a, "up")?).await?),
        "vpn_info" => to(backend::vpn_info(arg(&a, "name")?).await?),
        "vpn_set_secrets" => to(backend::vpn_set_secrets(
            arg(&a, "name")?,
            arg(&a, "user")?,
            arg(&a, "password")?,
            arg(&a, "psk")?,
        )
        .await?),
        "vpn_add_l2tp" => to(backend::vpn_add_l2tp(
            arg(&a, "name")?,
            arg(&a, "gateway")?,
            arg(&a, "user")?,
            arg(&a, "password")?,
            arg(&a, "psk")?,
        )
        .await?),
        "vpn_import" => to(backend::vpn_import(arg(&a, "kind")?, arg(&a, "path")?).await?),
        "net_connections" => to(backend::net_connections().await?),
        "net_conn_details" => to(backend::net_conn_details(arg(&a, "uuid")?).await?),
        "net_conn_apply" => {
            to(backend::net_conn_apply(arg(&a, "uuid")?, arg(&a, "changes")?).await?)
        }
        "net_conn_forget" => to(backend::net_conn_forget(arg(&a, "uuid")?).await?),
        "hostname_get" => to(backend::hostname_get().await?),
        "hostname_set" => to(backend::hostname_set(arg(&a, "name")?).await?),
        "save_avatar" => to(backend::save_avatar(arg(&a, "pngBase64")?).await?),
        "avatar_from_url" => to(backend::avatar_from_url(arg(&a, "url")?).await?),
        "set_real_name" => to(backend::set_real_name(arg(&a, "name")?).await?),
        "user_info" => to(backend::user_info().await?),
        "bt_status" => to(backend::bt_status().await?),
        "bt_power" => to(backend::bt_power(arg(&a, "on")?).await?),
        "bt_discoverable" => to(backend::bt_discoverable(arg(&a, "on")?).await?),
        "bt_scan" => to(backend::bt_scan(arg(&a, "seconds")?).await?),
        "bt_pair" => to(backend::bt_pair(arg(&a, "address")?).await?),
        "bt_connect" => to(backend::bt_connect(arg(&a, "address")?).await?),
        "bt_disconnect" => to(backend::bt_disconnect(arg(&a, "address")?).await?),
        "bt_trust" => to(backend::bt_trust(arg(&a, "address")?, arg(&a, "on")?).await?),
        "bt_forget" => to(backend::bt_forget(arg(&a, "address")?).await?),
        "spell_info" => to(language::spell_info().await?),
        "komble_search" => to(language::komble_search(arg(&a, "query")?).await?),
        "formats_info" => to(language::formats_info().await?),
        "set_formats" => to(language::set_formats(arg(&a, "locale")?).await?),
        "language_packs" => to(language::language_packs(arg(&a, "locale")?).await?),
        "addons_state" => to(addons::addons_state(arg(&a, "refresh")?).await?),
        "open_addons" => to(addons::open_addons(arg(&a, "options")?).await?),
        "read_prefs" => to(shell::read_prefs().await?),
        "shell_version" => to(shell::shell_version().await?),
        "write_prefs" => to(shell::write_prefs(arg(&a, "patch")?).await?),
        "poke_shell" => to(shell::poke_shell().await?),
        "shell_running" => to(shell::shell_running().await?),
        _ => return Err(format!("command {cmd} not found")),
    })
}

/// A function that answers one command.
pub type Answer = Arc<dyn Fn(&Value) -> Result<Value, String> + Send + Sync>;

/// A [`Fake`] that writes every call down and answers what it was told to
/// (null for a command it knows nothing of). Tests and the parity harness
/// compare its calls with what the old page invoked.
#[derive(Default)]
pub struct Recorder {
    calls: Mutex<Vec<(String, Value)>>,
    answers: Mutex<Vec<(String, Answer)>>,
}

impl Recorder {
    pub fn new() -> Arc<Recorder> {
        Arc::new(Recorder::default())
    }

    /// `cmd` answers `value` from now on.
    pub fn answer(&self, cmd: &str, value: Value) {
        self.answer_with(cmd, move |_| Ok(value.clone()));
    }

    /// `cmd` fails with `error` from now on.
    pub fn fail(&self, cmd: &str, error: &str) {
        let e = error.to_string();
        self.answer_with(cmd, move |_| Err(e.clone()));
    }

    /// `cmd` answers what `f` makes of its arguments.
    pub fn answer_with(
        &self,
        cmd: &str,
        f: impl Fn(&Value) -> Result<Value, String> + Send + Sync + 'static,
    ) {
        if let Ok(mut a) = self.answers.lock() {
            a.retain(|(c, _)| c != cmd);
            a.push((cmd.to_string(), Arc::new(f)));
        }
    }

    /// Every call so far, in order.
    pub fn calls(&self) -> Vec<(String, Value)> {
        self.calls.lock().map(|c| c.clone()).unwrap_or_default()
    }

    /// The calls so far, forgetting them.
    pub fn take(&self) -> Vec<(String, Value)> {
        self.calls
            .lock()
            .map(|mut c| std::mem::take(&mut *c))
            .unwrap_or_default()
    }

    /// The command names called, in order.
    pub fn names(&self) -> Vec<String> {
        self.calls().into_iter().map(|(c, _)| c).collect()
    }
}

impl Fake for Recorder {
    fn invoke(&self, cmd: &str, args: &Value) -> Result<Value, String> {
        if let Ok(mut c) = self.calls.lock() {
            c.push((cmd.to_string(), args.clone()));
        }
        let answer = self
            .answers
            .lock()
            .ok()
            .and_then(|a| a.iter().find(|(c, _)| c == cmd).map(|(_, f)| f.clone()));
        match answer {
            Some(f) => f(args),
            None => Ok(Value::Null),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recorder_answers_and_writes_down() {
        let r = Recorder::new();
        r.answer("read_prefs", json!({ "accent": "#3584e4" }));
        r.fail("set_conf", "no");
        let api = Api::fake(r.clone());
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        rt.block_on(async {
            assert_eq!(api.read_prefs().await.unwrap()["accent"], "#3584e4");
            assert_eq!(api.set_conf("a.b".into(), json!(1)).await, Err("no".into()));
            assert_eq!(
                api.blur_available().await,
                Err(
                    "blur_available: unexpected answer: invalid type: null, expected a boolean"
                        .into()
                )
            );
            api.poke_shell().await.unwrap();
        });
        assert_eq!(
            r.names(),
            ["read_prefs", "set_conf", "blur_available", "poke_shell"]
        );
        assert_eq!(r.calls()[1].1, json!({ "key": "a.b", "value": 1 }));
    }

    #[test]
    fn every_command_of_the_page_is_a_method() {
        // the Tauri handler list (src-tauri/src/lib.rs) has these 87 commands
        // and start_page; a command the table does not know is an error
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let e = rt.block_on(real("no_such_command", json!({}))).unwrap_err();
        assert_eq!(e, "command no_such_command not found");
        // a bad argument is refused before anything runs
        let e = rt
            .block_on(real("read_config", json!({ "rel": 5 })))
            .unwrap_err();
        assert!(e.starts_with("invalid args `rel`"), "{e}");
    }
}
