mod commands;
mod pointer;

// The back end is `settings-core` (crates/settings-core): no UI toolkit in it,
// so the libewe app (app/) builds on the same code. commands.rs wraps it for
// the page; `--page` parsing is shared (settings_core::launch).
use settings_core::crash;
use settings_core::launch::page_arg;

use tauri::{Emitter, Manager};

/// The page this process was started on (`ewe-settings --page wallpaper`);
/// the front end reads it once, at mount.
#[tauri::command]
fn start_page() -> Option<String> {
    page_arg(&std::env::args().collect::<Vec<_>>())
}

pub fn run() {
    crash::log_panics();
    tauri::Builder::default()
        // a second `ewe-settings --page X` while Settings is open: bring the
        // window forward AND go to X — until 0.23.1 the page was dropped (and
        // the first start ignored it too), so "Change wallpaper…" showed
        // Appearance
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                if let Some(page) = page_arg(&args) {
                    let _ = w.emit("open-page", page);
                }
                let _ = w.show();
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            start_page,
            commands::set_conf,
            commands::read_config,
            commands::write_config,
            commands::remove_config,
            commands::hyprctl_query,
            commands::run_evals,
            commands::dpms_on,
            commands::hyprctl_reload,
            commands::vrr_caps,
            commands::xkb_registry,
            commands::time_info,
            commands::list_timezones,
            commands::set_timezone,
            commands::set_auto_timezone,
            commands::set_ntp,
            commands::locale_info,
            commands::set_locale,
            commands::install_packages,
            commands::ime,
            commands::wallpaper_backend,
            commands::wallpaper_reapply,
            commands::restart_hypridle,
            commands::restart_shell,
            commands::per_window_kb,
            commands::apply_colorscheme,
            commands::theme_scheme,
            commands::default_wallpaper_dir,
            commands::list_wallpapers,
            commands::desktop_apps,
            commands::app_names,
            commands::mime_default,
            commands::mime_apps,
            commands::set_mime_default,
            commands::diagnostics,
            commands::power_info,
            commands::set_power_profile,
            commands::game_status,
            commands::game_set,
            commands::set_charge_limit,
            commands::set_kbd_backlight,
            commands::qs_ipc,
            commands::blur_available,
            commands::theme_tokens,
            commands::google_client_info,
            commands::sync_app_installed,
            commands::open_sync_app,
            commands::net_connectivity,
            commands::net_status,
            commands::wired_set,
            commands::wifi_set,
            commands::wifi_connect,
            commands::connection_set,
            commands::vpn_info,
            commands::vpn_set_secrets,
            commands::vpn_add_l2tp,
            commands::vpn_import,
            commands::net_connections,
            commands::net_conn_details,
            commands::net_conn_apply,
            commands::net_conn_forget,
            commands::hostname_get,
            commands::hostname_set,
            commands::save_avatar,
            commands::avatar_from_url,
            commands::set_real_name,
            commands::user_info,
            commands::bt_status,
            commands::bt_power,
            commands::bt_discoverable,
            commands::bt_scan,
            commands::bt_pair,
            commands::bt_connect,
            commands::bt_disconnect,
            commands::bt_trust,
            commands::bt_forget,
            commands::spell_info,
            commands::komble_search,
            commands::formats_info,
            commands::set_formats,
            commands::language_packs,
            commands::addons_state,
            commands::open_addons,
            commands::read_prefs,
            commands::shell_version,
            commands::write_prefs,
            commands::poke_shell,
            commands::shell_running,
        ])
        .setup(|app| {
            // the window comes from tauri.conf.json, so it is hooked here.
            // It declares no minWidth/minHeight (420x480 until 0.26.1):
            // Hyprland gives a tiled window the size of its tile whatever the
            // window asks for, and a window that insists on more is drawn
            // squeezed into the tile (cropped on a scale-1 screen) while the
            // pointer is not, so every hover and click lands beside what is
            // drawn. The page takes any size.
            if let Some(w) = app.get_webview_window("main") {
                pointer::forget_hover_on_leave(&w);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running ewe Settings");
}
