//! The Tauri commands: thin wrappers over `settings-core`, which holds the
//! back end with no UI toolkit in it (the libewe app builds on the same crate).
//! Every name and parameter is the one the page invokes (`src/lib/api.js`):
//! Tauri turns `desktop_id` into `desktopId`, so a renamed parameter breaks
//! the page.

use serde_json::Value;
use settings_core::{addons, backend, language, shell};

#[tauri::command]
pub async fn set_conf(key: String, value: Value) -> Result<(), String> {
    backend::set_conf(key, value).await
}
#[tauri::command]
pub async fn read_config(rel: String) -> Result<String, String> {
    backend::read_config(rel).await
}
#[tauri::command]
pub async fn write_config(rel: String, content: String) -> Result<(), String> {
    backend::write_config(rel, content).await
}
#[tauri::command]
pub async fn remove_config(rel: String) -> Result<(), String> {
    backend::remove_config(rel).await
}
#[tauri::command]
pub async fn hyprctl_query(args: Vec<String>) -> Result<String, String> {
    backend::hyprctl_query(args).await
}
#[tauri::command]
pub async fn run_evals(stmts: Vec<String>) -> Result<(), String> {
    backend::run_evals(stmts).await
}
#[tauri::command]
pub async fn dpms_on() -> Result<(), String> {
    backend::dpms_on().await
}
#[tauri::command]
pub async fn hyprctl_reload() -> Result<(), String> {
    backend::hyprctl_reload().await
}
#[tauri::command]
pub async fn vrr_caps() -> Result<serde_json::Value, String> {
    backend::vrr_caps().await
}
#[tauri::command]
pub async fn xkb_registry() -> Result<serde_json::Value, String> {
    backend::xkb_registry().await
}
#[tauri::command]
pub async fn time_info() -> Result<Value, String> {
    backend::time_info().await
}
#[tauri::command]
pub async fn list_timezones() -> Result<Vec<String>, String> {
    backend::list_timezones().await
}
#[tauri::command]
pub async fn set_timezone(tz: String) -> Result<(), String> {
    backend::set_timezone(tz).await
}
#[tauri::command]
pub async fn set_auto_timezone(on: bool) -> Result<(), String> {
    backend::set_auto_timezone(on).await
}
#[tauri::command]
pub async fn set_ntp(on: bool) -> Result<(), String> {
    backend::set_ntp(on).await
}
#[tauri::command]
pub async fn locale_info() -> Result<Value, String> {
    backend::locale_info().await
}
#[tauri::command]
pub async fn set_locale(locale: String) -> Result<(), String> {
    backend::set_locale(locale).await
}
#[tauri::command]
pub async fn install_packages(names: Vec<String>) -> Result<Value, String> {
    backend::install_packages(names).await
}
#[tauri::command]
pub async fn ime(args: Vec<String>) -> Result<Value, String> {
    backend::ime(args).await
}
#[tauri::command]
pub async fn wallpaper_backend() -> Result<String, String> {
    backend::wallpaper_backend().await
}
#[tauri::command]
pub async fn wallpaper_reapply() -> Result<String, String> {
    backend::wallpaper_reapply().await
}
#[tauri::command]
pub async fn restart_hypridle() -> Result<(), String> {
    backend::restart_hypridle().await
}
#[tauri::command]
pub async fn restart_shell() -> Result<(), String> {
    backend::restart_shell().await
}
#[tauri::command]
pub async fn per_window_kb(action: String) -> Result<bool, String> {
    backend::per_window_kb(action).await
}
#[tauri::command]
pub async fn apply_colorscheme(scheme: String, accent: String) -> Result<(), String> {
    backend::apply_colorscheme(scheme, accent).await
}
#[tauri::command]
pub async fn theme_scheme(args: Vec<String>) -> Result<Value, String> {
    backend::theme_scheme(args).await
}
#[tauri::command]
pub async fn default_wallpaper_dir() -> Result<String, String> {
    backend::default_wallpaper_dir().await
}
#[tauri::command]
pub async fn list_wallpapers(dir: String) -> Result<Vec<String>, String> {
    backend::list_wallpapers(dir).await
}
#[tauri::command]
pub async fn desktop_apps() -> Result<Vec<Value>, String> {
    backend::desktop_apps().await
}
#[tauri::command]
pub async fn app_names(ids: Vec<String>) -> Result<Value, String> {
    backend::app_names(ids).await
}
#[tauri::command]
pub async fn mime_default(mime: String) -> Result<String, String> {
    backend::mime_default(mime).await
}
#[tauri::command]
pub async fn mime_apps(mime: String) -> Result<Vec<String>, String> {
    backend::mime_apps(mime).await
}
#[tauri::command]
pub async fn set_mime_default(
    desktop_id: String,
    mimes: Vec<String>,
    set_browser: bool,
) -> Result<(), String> {
    backend::set_mime_default(desktop_id, mimes, set_browser).await
}
#[tauri::command]
pub async fn diagnostics() -> Result<Value, String> {
    backend::diagnostics().await
}
#[tauri::command]
pub async fn power_info() -> Result<Value, String> {
    backend::power_info().await
}
#[tauri::command]
pub async fn set_power_profile(profile: String) -> Result<(), String> {
    backend::set_power_profile(profile).await
}
#[tauri::command]
pub async fn game_status() -> Result<Value, String> {
    backend::game_status().await
}
#[tauri::command]
pub async fn game_set(on: bool) -> Result<Value, String> {
    backend::game_set(on).await
}
#[tauri::command]
pub async fn set_charge_limit(pct: i64) -> Result<(), String> {
    backend::set_charge_limit(pct).await
}
#[tauri::command]
pub async fn set_kbd_backlight(value: i64) -> Result<(), String> {
    backend::set_kbd_backlight(value).await
}
#[tauri::command]
pub async fn qs_ipc(target: String, func: String, arg: Option<String>) -> Result<String, String> {
    backend::qs_ipc(target, func, arg).await
}
#[tauri::command]
pub fn blur_available() -> bool {
    backend::blur_available()
}
#[tauri::command]
pub async fn theme_tokens(theme: String) -> Result<Value, String> {
    backend::theme_tokens(theme).await
}
#[tauri::command]
pub async fn google_client_info() -> Result<Value, String> {
    backend::google_client_info().await
}
#[tauri::command]
pub fn sync_app_installed() -> bool {
    backend::sync_app_installed()
}
#[tauri::command]
pub async fn open_sync_app() -> Result<bool, String> {
    backend::open_sync_app().await
}
#[tauri::command]
pub async fn net_connectivity() -> Result<String, String> {
    backend::net_connectivity().await
}
#[tauri::command]
pub async fn net_status() -> Result<Value, String> {
    backend::net_status().await
}
#[tauri::command]
pub async fn wired_set(dev: String, on: bool) -> Result<String, String> {
    backend::wired_set(dev, on).await
}
#[tauri::command]
pub async fn wifi_set(on: bool) -> Result<(), String> {
    backend::wifi_set(on).await
}
#[tauri::command]
pub async fn wifi_connect(
    ssid: String,
    password: Option<String>,
    profile: Option<String>,
) -> Result<String, String> {
    backend::wifi_connect(ssid, password, profile).await
}
#[tauri::command]
pub async fn connection_set(name: String, up: bool) -> Result<String, String> {
    backend::connection_set(name, up).await
}
#[tauri::command]
pub async fn vpn_info(name: String) -> Result<Value, String> {
    backend::vpn_info(name).await
}
#[tauri::command]
pub async fn vpn_set_secrets(
    name: String,
    user: String,
    password: String,
    psk: Option<String>,
) -> Result<(), String> {
    backend::vpn_set_secrets(name, user, password, psk).await
}
#[tauri::command]
pub async fn vpn_add_l2tp(
    name: String,
    gateway: String,
    user: String,
    password: String,
    psk: Option<String>,
) -> Result<(), String> {
    backend::vpn_add_l2tp(name, gateway, user, password, psk).await
}
#[tauri::command]
pub async fn vpn_import(kind: String, path: String) -> Result<String, String> {
    backend::vpn_import(kind, path).await
}
#[tauri::command]
pub async fn net_connections() -> Result<Vec<Value>, String> {
    backend::net_connections().await
}
#[tauri::command]
pub async fn net_conn_details(uuid: String) -> Result<Value, String> {
    backend::net_conn_details(uuid).await
}
#[tauri::command]
pub async fn net_conn_apply(
    uuid: String,
    changes: std::collections::BTreeMap<String, String>,
) -> Result<String, String> {
    backend::net_conn_apply(uuid, changes).await
}
#[tauri::command]
pub async fn net_conn_forget(uuid: String) -> Result<(), String> {
    backend::net_conn_forget(uuid).await
}
#[tauri::command]
pub async fn hostname_get() -> Result<String, String> {
    backend::hostname_get().await
}
#[tauri::command]
pub async fn hostname_set(name: String) -> Result<(), String> {
    backend::hostname_set(name).await
}
#[tauri::command]
pub async fn save_avatar(png_base64: String) -> Result<String, String> {
    backend::save_avatar(png_base64).await
}
#[tauri::command]
pub async fn avatar_from_url(url: String) -> Result<String, String> {
    backend::avatar_from_url(url).await
}
#[tauri::command]
pub async fn set_real_name(name: String) -> Result<(), String> {
    backend::set_real_name(name).await
}
#[tauri::command]
pub async fn user_info() -> Result<Value, String> {
    backend::user_info().await
}
#[tauri::command]
pub async fn bt_status() -> Result<Value, String> {
    backend::bt_status().await
}
#[tauri::command]
pub async fn bt_power(on: bool) -> Result<(), String> {
    backend::bt_power(on).await
}
#[tauri::command]
pub async fn bt_discoverable(on: bool) -> Result<(), String> {
    backend::bt_discoverable(on).await
}
#[tauri::command]
pub async fn bt_scan(seconds: u32) -> Result<(), String> {
    backend::bt_scan(seconds).await
}
#[tauri::command]
pub async fn bt_pair(address: String) -> Result<Value, String> {
    backend::bt_pair(address).await
}
#[tauri::command]
pub async fn bt_connect(address: String) -> Result<(), String> {
    backend::bt_connect(address).await
}
#[tauri::command]
pub async fn bt_disconnect(address: String) -> Result<(), String> {
    backend::bt_disconnect(address).await
}
#[tauri::command]
pub async fn bt_trust(address: String, on: bool) -> Result<(), String> {
    backend::bt_trust(address, on).await
}
#[tauri::command]
pub async fn bt_forget(address: String) -> Result<(), String> {
    backend::bt_forget(address).await
}
#[tauri::command]
pub async fn spell_info() -> Result<Value, String> {
    language::spell_info().await
}
#[tauri::command]
pub async fn komble_search(query: String) -> Result<bool, String> {
    language::komble_search(query).await
}
#[tauri::command]
pub async fn formats_info() -> Result<Value, String> {
    language::formats_info().await
}
#[tauri::command]
pub async fn set_formats(locale: String) -> Result<(), String> {
    language::set_formats(locale).await
}
#[tauri::command]
pub async fn language_packs(locale: String) -> Result<Value, String> {
    language::language_packs(locale).await
}
#[tauri::command]
pub async fn addons_state(refresh: Option<bool>) -> Result<Value, String> {
    addons::addons_state(refresh).await
}
#[tauri::command]
pub async fn open_addons(options: Option<String>) -> Result<bool, String> {
    addons::open_addons(options).await
}
#[tauri::command]
pub async fn read_prefs() -> Result<Value, String> {
    shell::read_prefs().await
}
#[tauri::command]
pub async fn shell_version() -> Result<String, String> {
    shell::shell_version().await
}
#[tauri::command]
pub async fn write_prefs(patch: Value) -> Result<Value, String> {
    shell::write_prefs(patch).await
}
#[tauri::command]
pub async fn poke_shell() -> Result<(), String> {
    shell::poke_shell().await
}
#[tauri::command]
pub async fn shell_running() -> Result<bool, String> {
    shell::shell_running().await
}
