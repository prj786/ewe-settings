//! About this computer (SystemInfo.svelte): what this computer runs (ewe,
//! Hyprland, Linux, the graphics driver, memory, disk), the plugins on right
//! now with the way to Komble, whether the desktop's services run, and
//! Restart the shell — which asks first (it blinks the whole desktop), then
//! is the window's `Message::StartShell`, the same flow as the page alert's
//! "Start the shell".
//!
//! The System group's shared parts live under this module: [`kit`] (rows,
//! the pick list, avatars, the meter) and [`intl`] (dates and numbers the
//! way a region writes them, the clock).

pub mod intl;
pub mod kit;

use ewe::prelude::*;
use ewe::theme::Text as TextClass;
use ewe::widget::{Dialog, button, dialog};
use serde_json::{Value, json};

use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::Cx;
use crate::parts::{group, page, row_of};
use kit::{kv, kv_hint, value};

#[derive(Default)]
pub struct State {
    /// `diagnostics`' answer (None: still checking).
    pub d: Option<Value>,
    /// The default browser's own name.
    pub browser_name: String,
    /// "Restart the shell?" is up.
    pub confirm_restart: bool,
    /// A scene holds the page before the checks answer (`system-loading`).
    hold: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Checked(Option<Value>),
    BrowserName(String),
    OpenKomble,
    Opened(Result<bool, String>),
    AskRestart,
    CancelRestart,
    Restart,
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::System(msg))
}

/// The session's services, in words: what each one is for (a word and an
/// icon say whether it runs, never colour alone).
const SERVICES: [(&str, &str, &str); 4] = [
    (
        "Graphical session",
        "gsession",
        "The desktop session itself",
    ),
    (
        "Desktop portal",
        "portal",
        "Lets apps open files and share things",
    ),
    (
        "Screen sharing",
        "portal_hypr",
        "Screenshots and screen sharing",
    ),
    ("File pickers", "portal_files", "The Open and Save windows"),
];

/// `kernelText(k)`: "7.2.11-arch1-1" → "7.2.11"; "—" for none.
pub fn kernel_text(k: &str) -> String {
    // `.replace(/-arch\d+-\d+$/, "")`
    let cut = k.rfind("-arch").filter(|&i| {
        let tail = &k[i + "-arch".len()..];
        match tail.split_once('-') {
            Some((a, b)) => {
                !a.is_empty()
                    && !b.is_empty()
                    && a.bytes().all(|c| c.is_ascii_digit())
                    && b.bytes().all(|c| c.is_ascii_digit())
            }
            None => false,
        }
    });
    let t = cut.map_or(k, |i| &k[..i]);
    if t.is_empty() { "—".into() } else { t.into() }
}

fn str_of<'v>(d: &'v Value, k: &str) -> &'v str {
    d.get(k).and_then(Value::as_str).unwrap_or("")
}

/// `x || "—"`.
fn or_dash(s: &str) -> String {
    if s.is_empty() { "—".into() } else { s.into() }
}

pub fn open(_st: &mut State, cx: &mut Cx) -> Task<Message> {
    // `loadAddons()`, then the checks and the browser's name
    let api = cx.api.clone();
    let addons = Task::perform(
        async move { api.addons_state(Some(false)).await },
        Message::Addons,
    );
    let api = cx.api.clone();
    let checks = Task::perform(async move { api.diagnostics().await.ok() }, |d| {
        m(Msg::Checked(d))
    });
    Task::batch([addons, checks])
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Checked(_) if st.hold => Task::none(),
        Msg::Checked(d) => {
            let browser = d
                .as_ref()
                .map(|d| str_of(d, "browser").to_string())
                .unwrap_or_default();
            st.d = d;
            if browser.is_empty() {
                return Task::none();
            }
            let api = cx.api.clone();
            Task::perform(
                async move {
                    api.app_names(vec![browser.clone()])
                        .await
                        .ok()
                        .and_then(|n| n.get(&browser).and_then(Value::as_str).map(String::from))
                        .unwrap_or_default()
                },
                |n| m(Msg::BrowserName(n)),
            )
        }
        Msg::BrowserName(n) => {
            st.browser_name = n;
            Task::none()
        }
        Msg::OpenKomble => {
            let api = cx.api.clone();
            Task::perform(async move { api.open_addons(None).await }, |r| {
                m(Msg::Opened(r))
            })
        }
        Msg::Opened(r) => {
            // addons.js' openAddons throws an Error; the page showed String(e)
            match r {
                Ok(true) => {}
                Ok(false) => {
                    cx.fail("Error: Komble isn't installed, so there is nowhere to browse plugins.")
                }
                Err(e) => cx.fail(e),
            }
            Task::none()
        }
        Msg::AskRestart => {
            st.confirm_restart = true;
            Task::none()
        }
        Msg::CancelRestart => {
            st.confirm_restart = false;
            Task::none()
        }
        Msg::Restart => {
            st.confirm_restart = false;
            Task::done(Message::StartShell)
        }
    }
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let version = if cx.version.is_empty() {
        "unknown"
    } else {
        cx.version.as_str()
    };
    let mut this = group("This computer")
        .first(cx.shell_up)
        .row(kv("ewe", version));
    match &st.d {
        Some(d) => {
            let hypr = str_of(d, "hypr");
            let raw = str_of(d, "hypr_raw");
            let kernel = str_of(d, "kernel");
            this = this
                .row(kv_hint(
                    "Hyprland",
                    or_dash(hypr),
                    if raw.is_empty() { hypr } else { raw },
                ))
                .row(kv_hint("Linux", kernel_text(kernel), kernel))
                .row(kv("Graphics driver", or_dash(str_of(d, "gpu"))))
                .row(kv("Memory", or_dash(str_of(d, "mem"))))
                .row(kv("Disk", or_dash(str_of(d, "disk"))));
        }
        None => this = this.row(row_of("").sub("Checking…")),
    }

    let mut plugins = group("Plugins").row(
        row_of("Plugins")
            .sub("Extras like the dock, music and mail. You add them, and set them up, in Komble.")
            .trail(
                button("Open Komble")
                    .size(ControlSize::Sm)
                    .on_press(m(Msg::OpenKomble)),
            ),
    );
    let st_addons = &cx.addons.state;
    let legacy = st_addons
        .get("legacy")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if cx.addons.loaded && !legacy {
        let on: Vec<String> = st_addons["plugins"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["enabled"].as_bool() == Some(true) && p["valid"] != json!(false))
            .map(|p| {
                let name = p["name"].as_str().unwrap_or("");
                if name.is_empty() {
                    p["id"].as_str().unwrap_or("").to_string()
                } else {
                    name.to_string()
                }
            })
            .collect();
        let words = if on.is_empty() {
            "None".to_string()
        } else {
            on.join(", ")
        };
        plugins = plugins.row(kv("On right now", words));
    }

    let mut blocks = vec![this.view(cx), plugins.view(cx)];
    if let Some(d) = &st.d {
        let mut health = group("Session health");
        for (label, key, sub) in SERVICES {
            let state = str_of(d, key);
            let running = state == "active";
            let words = if running {
                "Running"
            } else if !state.is_empty() {
                "Not running"
            } else {
                "—"
            };
            let (glyph, tone) = if running {
                ("check-circle-2", Tone::Success)
            } else {
                ("alert-circle", Tone::Danger)
            };
            health = health.row(
                row_of(label)
                    .sub(sub)
                    .trail(value(words))
                    .trail(icon(glyph).size(IconSize::Md).class(TextClass::Tone(tone))),
            );
        }
        let browser = str_of(d, "browser");
        let browser = if !st.browser_name.is_empty() {
            st.browser_name.clone()
        } else if !browser.is_empty() {
            browser
                .strip_suffix(".desktop")
                .unwrap_or(browser)
                .to_string()
        } else {
            "—".into()
        };
        health = health.row(kv("Default browser", browser));
        blocks.push(health.view(cx));
    }

    let shell = group("Shell").row(
        row_of("Restart the shell")
            .sub("The bar, the dock and the panels start again. Your windows stay open.")
            .trail(
                button(if cx.shell_restarting {
                    "Restarting…"
                } else {
                    "Restart…"
                })
                .size(ControlSize::Sm)
                .on_press_maybe((!cx.shell_restarting).then_some(m(Msg::AskRestart))),
            ),
    );
    blocks.push(shell.view(cx));
    let _ = s;
    page(
        cx,
        "About this computer",
        "What this computer runs, and whether the desktop's services are up.",
        None,
        blocks,
    )
}

/// Restarting blinks the whole desktop, so it asks first.
pub fn layers<'a>(st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    Layers {
        sheet: None,
        dialog: st.confirm_restart.then(restart_dialog),
    }
}

fn restart_dialog<'a>() -> Dialog<'a, Message> {
    dialog("Restart the shell?")
        .icon("refresh-cw")
        .description(
            "The bar, the dock and the panels go away for a moment and come back. Your windows stay open.",
        )
        // Cancel is the page's secondary button (bordered), not the card's
        // ghost one
        .action("Cancel", m(Msg::CancelRestart))
        .primary_action("Restart", m(Msg::Restart))
        .on_close(m(Msg::CancelRestart))
}

pub fn subscription(_st: &State, _cx: &Cx) -> Subscription<Message> {
    Subscription::none()
}

/// The reference scenes: `system-end` scrolled to its end; `system-restart`
/// the dialog; `system-loading` before the checks answer (the demo cannot
/// hold a page's command, so the scene drops the answer).
pub fn scene(st: &mut State, _cx: &mut Cx, scene: &str) -> Task<Message> {
    match scene {
        "system-end" => crate::demo::scroll_end(),
        "system-restart" => {
            st.confirm_restart = true;
            Task::none()
        }
        "system-loading" => {
            st.d = None;
            st.browser_name.clear();
            st.hold = true;
            Task::none()
        }
        _ => Task::none(),
    }
}

/// dev-mock.html's `diagnostics`.
pub fn demo(_d: &crate::demo::Demo, cmd: &str, _args: &Value) -> Option<Result<Value, String>> {
    match cmd {
        "diagnostics" => Some(Ok(json!({
            "hypr": "0.57.0",
            "hypr_raw": "Hyprland 0.57.0 built from branch v0.57.0 at commit 0aa6745f clean",
            "kernel": "7.2.11-arch1-1", "gpu": "amdgpu",
            "mem": "12.0 GB of 30.8 GB in use", "disk": "254 GB of 953 GB used",
            "gsession": "active", "portal": "active", "portal_hypr": "active", "portal_gtk": "inactive",
            "browser": "helium.desktop", "hypridle": "yes"
        }))),
        _ => None,
    }
}

pub fn demo_scene(_d: &mut crate::demo::Demo, _scene: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kernel_without_arch_s_build_numbers() {
        assert_eq!(kernel_text("7.2.11-arch1-1"), "7.2.11");
        assert_eq!(kernel_text("6.12.4-zen1-1-zen"), "6.12.4-zen1-1-zen");
        assert_eq!(kernel_text("7.2.11-arch1-1-x"), "7.2.11-arch1-1-x");
        assert_eq!(kernel_text("-arch1-1"), "—");
        assert_eq!(kernel_text(""), "—");
    }
}
