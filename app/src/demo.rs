//! The dev mock's answers (`dev-mock.html`): what the `--shot=` scenes and
//! the tests run on — nothing reaches the system. The theme answers are real
//! `ewe-theme` output (`app/demo/*.json`, made by `scripts/demo-data.sh`, the
//! same replies `.dev-mock/` gives the Tauri page).
//!
//! The scenes are the reference shots' (`scripts/mock-shots.sh --list` on
//! the settings/ref branch): the same names, the same data, set up the way
//! the old harness clicked and typed them. `<scene>-w<width>` is the scene in
//! a narrower window (`--shot-width`, scripts/shots.sh).

use std::sync::Mutex;
use std::time::Duration;

use ewe::prelude::*;
use serde_json::{Value, json};
use settings_core::api::Fake;
use settings_core::flow::Tone as Said;

use crate::app::{Message, Settings};
use crate::find::FindMsg;
use crate::pages::PageId;

const THEME_DARK: &str = include_str!("../demo/theme-ewe-dark.json");
const THEME_LIGHT: &str = include_str!("../demo/theme-ewe-light.json");
const THEME_DARK_A11Y: &str = include_str!("../demo/theme-ewe-dark-a11y.json");
const THEME_LIGHT_A11Y: &str = include_str!("../demo/theme-ewe-light-a11y.json");
const LIST_DARK: &str = include_str!("../demo/list-ewe-dark.json");
const LIST_LIGHT: &str = include_str!("../demo/list-ewe-light.json");
const SHOW_DARK: &str = include_str!("../demo/show-ewe-dark.json");
const SHOW_LIGHT: &str = include_str!("../demo/show-ewe-light.json");
/// The scenes' own data (mock-shots.sh's `userscheme`, `usershow`, the custom
/// accent) and dev-mock.html's prefs.
const SCENES: &str = include_str!("../demo/scenes.json");

fn scenes(key: &str) -> Value {
    serde_json::from_str::<Value>(SCENES)
        .ok()
        .and_then(|v| v.get(key).cloned())
        .unwrap_or_default()
}

/// The shipped wallpapers, where a packaged ewe has them.
pub const WALLS: [&str; 6] = [
    "/usr/share/ewe/system/branding/wallpapers/ewe-blue.jpg",
    "/usr/share/ewe/system/branding/wallpapers/ewe-dark.png",
    "/usr/share/ewe/system/branding/wallpapers/ewe-dawn.jpg",
    "/usr/share/ewe/system/branding/wallpapers/ewe-flock.jpg",
    "/usr/share/ewe/system/branding/wallpapers/ewe-indigo.jpg",
    "/usr/share/ewe/system/branding/wallpapers/ewe-meadow.jpg",
];

/// The demo back end: dev-mock.html's answers, with a scene's changes.
pub struct Demo {
    pub dark: bool,
    /// Every accessibility mode on (the a11y theme answers).
    pub a11y: bool,
    /// `?shell=down`: the shell answers nothing.
    pub shell_down: bool,
    /// `?glass=<n>`: the bar opacity.
    pub glass: Option<f64>,
    /// A custom accent in the look (`#3a86ff`).
    pub accent: Option<String>,
    /// A user scheme (Gruvbox Dark) in use.
    pub user_scheme: bool,
    /// What `list_wallpapers` finds.
    pub walls: Vec<String>,
    /// hypr/generated/wallpapers.conf.
    pub wall_conf: String,
    /// `scheme import` fails.
    pub import_fails: bool,
    /// user-theme.json (write_prefs merges into it).
    prefs: Mutex<Value>,
    /// ewe.conf as `set_conf` left it: dotted key → value (`conf_get` reads
    /// a key, or the table of every key under it).
    conf: Mutex<serde_json::Map<String, Value>>,
    /// What a page's scene set for its own answers (`pages::<page>::demo_scene`
    /// writes, `pages::<page>::demo` reads): free-form, by the page's keys.
    /// Two keys every page may use, read before anything else answers:
    /// `cmd:<command>` — that command's answer (`{"$error": "…"}` fails it);
    /// `file:<rel>` — what `read_config` reads from that file. And `hangs`:
    /// a list of commands (or `read_config:<rel>`) that never answer — a
    /// page's "Reading…" or "Connecting…" state, as a hung back end leaves it.
    pub extra: std::collections::BTreeMap<String, Value>,
}

impl Demo {
    /// dev-mock.html as it is.
    pub fn new(dark: bool) -> Demo {
        Demo {
            dark,
            a11y: false,
            shell_down: false,
            glass: None,
            accent: None,
            user_scheme: false,
            walls: Vec::new(),
            wall_conf: String::new(),
            import_fails: false,
            prefs: Mutex::new(scenes("prefs")),
            conf: Mutex::new(Default::default()),
            extra: Default::default(),
        }
    }

    /// The answers a scene runs on.
    pub fn for_scene(scene: &str, dark: bool) -> Demo {
        let mut d = Demo::new(dark);
        let walls = || WALLS.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let conf = |p: &str| format!("mode=fill\nmute=1\n*={p}\n");
        match base(scene) {
            "shell-down" => d.shell_down = true,
            "appearance-glass" => d.glass = Some(85.0),
            "appearance-glass-low" => d.glass = Some(50.0),
            "appearance-solid" | "accessibility-on" => d.a11y = true,
            "appearance-user-scheme" | "appearance-scheme-menu" | "appearance-remove" => {
                d.user_scheme = true
            }
            "appearance-custom-accent" => {
                d.accent = scenes("custom_accent").as_str().map(String::from)
            }
            "appearance-import-error" => d.import_fails = true,
            "wallpaper" => {
                d.walls = walls();
                d.wall_conf = conf(WALLS[3]);
            }
            "wallpaper-video" => {
                d.walls = walls();
                d.walls.push("/home/nino/Videos/waves.mp4".into());
                d.wall_conf = conf("/home/nino/Videos/waves.mp4");
            }
            "animations-loading" => d.hang("read_config:quickshell/animations.json"),
            _ => {}
        }
        crate::pages::demo_scene(&mut d, base(scene));
        d
    }

    fn theme(&self) -> Value {
        let text = match (self.dark, self.a11y) {
            (true, false) => THEME_DARK,
            (false, false) => THEME_LIGHT,
            (true, true) => THEME_DARK_A11Y,
            (false, true) => THEME_LIGHT_A11Y,
        };
        let mut t: Value = serde_json::from_str(text).unwrap_or_default();
        if let Some(g) = self.glass {
            t["input"]["bar_opacity"] = json!(g);
        }
        if let Some(a) = &self.accent {
            t["input"]["accent"] = json!(a);
        }
        t
    }

    fn scheme(&self, args: &[String]) -> Result<Value, String> {
        let verb = args.first().map(String::as_str).unwrap_or("");
        match verb {
            "list" => {
                let mut l: Value =
                    serde_json::from_str(if self.dark { LIST_DARK } else { LIST_LIGHT })
                        .unwrap_or_default();
                if self.user_scheme {
                    if let Some(a) = l["schemes"].as_array_mut() {
                        for s in a.iter_mut() {
                            s["current"] = json!(false);
                        }
                        a.push(scenes("gruvbox"));
                    }
                    l["current"] = json!("gruvbox-dark");
                }
                Ok(l)
            }
            "show" => match args.get(1).map(String::as_str) {
                Some("ewe-dark") => Ok(serde_json::from_str(SHOW_DARK).unwrap_or_default()),
                Some("ewe-light") => Ok(serde_json::from_str(SHOW_LIGHT).unwrap_or_default()),
                Some("gruvbox-dark") => Ok(scenes("gruvbox_show")),
                _ => Err("no such scheme".into()),
            },
            "import" if self.import_fails => Err(
                "ewe-theme: could not read https://example.org/nope.yaml (404 Not Found)".into(),
            ),
            "export" => Ok(json!({ "ok": true, "yaml": "scheme: Ewe Dark\n" })),
            _ => Ok(json!({ "ok": true })),
        }
    }

    fn monitors() -> Value {
        let mon = |name: &str, w: u32, h: u32, x: u32, scale: f64, desc: &str| {
            json!({ "name": name, "description": desc, "width": w, "height": h, "refreshRate": 120, "x": x, "y": 0,
                "scale": scale, "transform": 0, "vrr": false, "currentFormat": "XRGB8888", "disabled": false,
                "mirrorOf": "none", "availableModes": [format!("{w}x{h}@120.00Hz"), format!("{w}x{h}@60.00Hz"), "1920x1080@60.00Hz"] })
        };
        json!([
            mon("eDP-1", 2880, 1800, 0, 2.0, "BOE NE160QDM"),
            mon("DP-1", 2560, 1440, 1440, 1.0, "Dell U2724D")
        ])
    }

    /// `d.hang(cmd)`: `cmd` never answers in this scene.
    pub fn hang(&mut self, what: &str) {
        let list = self
            .extra
            .entry("hangs".into())
            .or_insert_with(|| json!([]));
        if let Some(a) = list.as_array_mut() {
            a.push(json!(what));
        }
    }

    /// `d.answer(cmd, v)`: `cmd` answers `v` in this scene.
    pub fn answer(&mut self, cmd: &str, v: Value) {
        self.extra.insert(format!("cmd:{cmd}"), v);
    }

    /// `d.set_conf(key, v)`: ewe.conf holds `v` at the dotted `key` (as
    /// `ewe-conf set` would leave it).
    pub fn set_conf(&self, key: &str, v: Value) {
        if let Ok(mut c) = self.conf.lock() {
            c.insert(key.to_string(), v);
        }
    }

    /// `ewe-conf get key`: the value, or the table of the keys under it, or
    /// null.
    pub fn conf_get(&self, key: &str) -> Value {
        let Ok(c) = self.conf.lock() else {
            return Value::Null;
        };
        if let Some(v) = c.get(key) {
            return v.clone();
        }
        let under = format!("{key}.");
        let table: serde_json::Map<String, Value> = c
            .iter()
            .filter_map(|(k, v)| k.strip_prefix(&under).map(|k| (k.to_string(), v.clone())))
            .collect();
        if table.is_empty() {
            Value::Null
        } else {
            Value::Object(table)
        }
    }

    /// `d.file(rel, text)`: `read_config` finds `text` in `rel`.
    pub fn file(&mut self, rel: &str, text: impl Into<String>) {
        self.extra.insert(format!("file:{rel}"), json!(text.into()));
    }

    fn addons() -> Value {
        let plugins = json!([
            { "id": "ewe.clipboard", "name": "Clipboard & emoji", "description": "Clipboard history and an emoji picker under a scissors icon in the bar; records copies, never passwords.", "kinds": ["bar-widget", "panel", "service"], "barWidget": { "defaultSection": "right" }, "enabled": true, "valid": true },
            { "id": "ewe.sysmon", "name": "System monitor", "description": "CPU and memory meters in Quick settings; this shows them in the bar too.", "kinds": ["quick-tile", "bar-widget"], "barWidget": { "defaultSection": "right" }, "enabled": true, "valid": true },
            { "id": "ewe.insomnia", "name": "Insomnia", "description": "Keeps the screen on.", "kinds": ["service", "quick-tile", "bar-status"], "barWidget": null, "enabled": true, "valid": true }
        ]);
        json!({ "legacy": false, "installed": { "ewe.clipboard": true, "ewe.sysmon": true, "ewe.insomnia": true },
            "plugins": plugins, "available": [], "removed": [] })
    }
}

impl Fake for Demo {
    fn invoke(&self, cmd: &str, a: &Value) -> Result<Value, String> {
        let str_arg = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        // a scene's own answers first, then the page that owns the command,
        // then dev-mock.html's
        if let Some(v) = self.extra.get(&format!("cmd:{cmd}")) {
            return match v.get("$error").and_then(Value::as_str) {
                Some(e) => Err(e.to_string()),
                None => Ok(v.clone()),
            };
        }
        if cmd == "read_config"
            && let Some(v) = self.extra.get(&format!("file:{}", str_arg("rel")))
        {
            return Ok(v.clone());
        }
        // `?shell=down`: nothing of the shell's answers, whoever owns the verb
        if self.shell_down && cmd == "qs_ipc" {
            return Err("the shell did not answer".into());
        }
        if let Some(r) = crate::pages::demo(self, cmd, a) {
            return r;
        }
        Ok(match cmd {
            "hyprctl_query" => {
                let args: Vec<String> =
                    serde_json::from_value(a["args"].clone()).unwrap_or_default();
                match args.first().map(String::as_str) {
                    Some("devices") => json!(json!({ "mice": [{ "name": "logitech-mx-master-3" }, { "name": "elan-touchpad" }] }).to_string()),
                    Some("--batch") => json!(""),
                    _ => json!(Demo::monitors().to_string()),
                }
            }
            "read_config" => match str_arg("rel").as_str() {
                "hypr/generated/wallpapers.conf" => json!(self.wall_conf),
                "hypr/SHORTCUTS.md" => json!(SHORTCUTS_MD),
                _ => json!(""),
            },
            "desktop_apps" => desktop_apps(),
            "read_prefs" => self.prefs.lock().map(|p| p.clone()).unwrap_or_default(),
            "write_prefs" => {
                let mut p = self.prefs.lock().map_err(|e| e.to_string())?;
                if let (Some(o), Some(patch)) = (p.as_object_mut(), a["patch"].as_object()) {
                    for (k, v) in patch {
                        o.insert(k.clone(), v.clone());
                    }
                }
                p.clone()
            }
            "shell_version" => json!("0.21.2-beta"),
            "shell_running" => json!(!self.shell_down),
            "theme_tokens" => self.theme(),
            "theme_scheme" => {
                let args: Vec<String> =
                    serde_json::from_value(a["args"].clone()).unwrap_or_default();
                self.scheme(&args)?
            }
            "blur_available" => json!(true),
            "set_conf" => {
                self.set_conf(&str_arg("key"), a["value"].clone());
                Value::Null
            }
            "conf_get" => self.conf_get(&str_arg("key")),
            "addons_state" => Demo::addons(),
            "open_addons" => json!(true),
            "default_wallpaper_dir" => json!("/usr/share/ewe/system/branding/wallpapers"),
            "list_wallpapers" => json!(self.walls),
            "wallpaper_backend" => json!("img=awww video=mpvpaper"),
            "wallpaper_reapply" => json!(""),
            "run_evals" | "poke_shell" | "write_config" | "apply_colorscheme"
            | "hyprctl_reload" => Value::Null,
            "restart_shell" => Value::Null,
            // dev-mock.html's default
            _ => json!(""),
        })
    }

    fn hangs(&self, cmd: &str, a: &Value) -> bool {
        let file = format!("{cmd}:{}", a["rel"].as_str().unwrap_or(""));
        self.extra
            .get("hangs")
            .and_then(Value::as_array)
            .is_some_and(|l| l.iter().any(|h| h == cmd || h == file.as_str()))
    }
}

/// dev-mock.html's `hypr/SHORTCUTS.md`: two groups.
pub const SHORTCUTS_MD: &str = "## Windows\n| Super + Q | Close the window |\n| Super + F | Fullscreen |\n## Workspaces\n| Super + 1 … 9 | Go to a workspace |\n| Super + Shift + 1 … 9 | Move the window there |";

/// dev-mock.html's `desktop_apps` (Startup apps and Window rules ask it).
pub fn desktop_apps() -> Value {
    json!([
        { "id": "helium", "name": "Helium", "exec": "helium %U", "icon": "helium", "comment": "Web browser" },
        { "id": "kitty", "name": "kitty", "exec": "kitty", "icon": "kitty", "comment": "Terminal" },
        { "id": "org.gnome.Nautilus", "name": "Files", "exec": "nautilus", "icon": "files", "comment": "Your files" }
    ])
}

/// A scene without its narrow-window suffix (`appearance-w560` → `appearance`).
pub fn base(scene: &str) -> &str {
    match scene.rsplit_once("-w") {
        Some((b, w)) if !w.is_empty() && w.bytes().all(|c| c.is_ascii_digit()) => b,
        _ => scene,
    }
}

/// The page a scene shows: its name's first part, or Appearance for the
/// window's own scenes (find, toasts, the banner, the shell).
pub fn page_of(scene: &str) -> PageId {
    let b = base(scene);
    PageId::ALL
        .iter()
        .copied()
        .find(|p| b == p.id() || b.starts_with(&format!("{}-", p.id())))
        .unwrap_or(PageId::Appearance)
}

/// The scene's page, then (once the answers are in, 600 ms on, as the old
/// harness waited) the rest of it.
pub fn scene_start(app: &mut Settings, scene: &str) -> Task<Message> {
    let page = page_of(scene);
    let shown = app.show(page);
    let later = crate::app::after(Duration::from_millis(600), Message::Shot); // ewe-lint: allow — the harness' pause
    Task::batch([shown, later])
}

/// The rest of the scene: what the old harness typed, clicked or set.
pub fn scene(app: &mut Settings) -> Task<Message> {
    let Some(scene) = app.launch.shot.clone() else {
        return Task::none();
    };
    let b = base(&scene);
    match b {
        "find-results" => app.update_find(FindMsg::Query("bar".into())),
        "find-empty" => app.update_find(FindMsg::Query("zzqx".into())),
        "find-reveal" => {
            app.hold_marks = true;
            let t = app.update_find(FindMsg::Query("glass".into()));
            Task::batch([t, app.update_find(FindMsg::Submit)])
        }
        "toast" => {
            app.cx.say("Applied **Ewe Light**", Said::Success);
            Task::none()
        }
        "toast-action" => {
            app.cx.say_with(
                "Duplicated as **Ewe Dark copy**",
                Said::Success,
                "Apply",
                Message::Nothing,
            );
            Task::none()
        }
        "error-banner" => {
            app.cx
                .fail("ewe-conf set desktop.theme.corner failed: ewe.conf is not writable");
            Task::none()
        }
        _ => {
            let page = app.cx.page;
            app.pages.scene(page, &mut app.cx, b)
        }
    }
}

/// A scene's "scrolled to the end" (`$end`): the page's scroll at its foot,
/// then a no-op message so the window draws it (a widget operation alone
/// neither lays out nor redraws).
pub fn scroll_end() -> Task<Message> {
    ewe::iced::widget::operation::snap_to(
        crate::parts::page_scroll_id(),
        ewe::iced::widget::operation::RelativeOffset { x: 0.0, y: 1.0 },
    )
    .chain(Task::done(Message::Nothing))
}

/// A scene's "that group at the top" (`$(at <group>)`).
pub fn scroll_to_group(title: &str) -> Task<Message> {
    crate::reveal::to_top(
        crate::parts::group_id(title),
        crate::parts::page_scroll_id(),
    )
    .map(|_| Message::Nothing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_find_their_page_and_their_base() {
        assert_eq!(base("appearance-w560"), "appearance");
        assert_eq!(base("find-results-w700"), "find-results");
        assert_eq!(base("animations-expanded"), "animations-expanded");
        assert_eq!(page_of("accessibility-on"), PageId::Accessibility);
        assert_eq!(page_of("appearance-glass-w880"), PageId::Appearance);
        assert_eq!(page_of("toast"), PageId::Appearance);
        assert_eq!(page_of("wallpaper-video"), PageId::Wallpaper);
        assert!(Demo::for_scene("appearance-solid", true).a11y);
    }
}
