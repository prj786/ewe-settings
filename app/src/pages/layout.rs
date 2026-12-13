//! Layout (Layout.svelte): how windows tile (the switch, the style, the
//! scrolling column width), the gaps and borders (applied live, then kept),
//! the top bar (on/off, Separate or Merged with the dock, its icon size,
//! folding the extras, what its status row shows) and one Dock row that says
//! where the Dock plugin's settings are. The write-throughs are overrides.js'
//! (`settings_core::overrides`); the layout store is `cx.stores.layout`.

use ewe::prelude::*;
use ewe::widget::button;
use serde_json::{Value, json};
use settings_core::overrides::{self, Layout};

use super::shortcuts::take_addons;
use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{Cx, Ran};
use crate::parts::{Range, SliderHold, group, page, row_of, seg, slider_row, toggle_row};

/// `layoutModes`: id, label, what it does.
pub const LAYOUT_MODES: [(&str, &str, &str); 4] = [
    (
        "dwindle",
        "Dwindle",
        "Each new window splits the focused one in half. The classic tiling feel.",
    ),
    (
        "master",
        "Master",
        "One large window on the left, a stack on the right.",
    ),
    (
        "scrolling",
        "Scrolling",
        "Windows sit on an endless strip that scrolls sideways. Super+Alt+[ and ] move along it.",
    ),
    (
        "monocle",
        "Monocle",
        "One window at a time, filling the screen. Super+Tab turns the stack.",
    ),
];

/// `iconSizes`: `[desktop.bar] icon_size`.
pub const ICON_SIZES: [(&str, &str); 3] =
    [("small", "Small"), ("normal", "Normal"), ("large", "Large")];

/// `barLayouts`: `[desktop.bar] layout` (the shell reads it as barLayout).
pub const BAR_LAYOUTS: [(&str, &str); 2] = [("split", "Separate"), ("merged", "Merged")];

/// `barItems`: what the status row can show (absent = shown).
pub const BAR_ITEMS: [(&str, &str, &str); 9] = [
    (
        "sound",
        "Sound",
        "The volume, or the headset or headphones when sound goes there",
    ),
    (
        "mic",
        "Microphone in use",
        "An accent microphone while an app is listening",
    ),
    (
        "wifi",
        "Network",
        "Wi-Fi, or the wired connection, while connected",
    ),
    (
        "bluetooth",
        "Bluetooth",
        "While Bluetooth is on; filled when a device is connected",
    ),
    ("battery", "Battery", "Icon and percentage, on laptops"),
    (
        "power",
        "Power profile",
        "A leaf, a balance or a speedometer",
    ),
    (
        "keyboard",
        "Keyboard layout",
        "US or GE. Click it to switch.",
    ),
    ("tray", "System tray", "Icons from apps that ask for one"),
    ("tiling", "Tiling or floating", "The layout switch"),
];

/// The four gap sliders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Gap {
    In,
    Out,
    Border,
    Rounding,
}

#[derive(Default)]
pub struct State {
    pub gaps: [SliderHold; 4],
    pub column: SliderHold,
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// A write-through came back (its toasts, its banner, the stores).
    Ran(Box<Ran>),
    Addons(Result<Value, String>),
    Tiling(bool),
    Mode(&'static str),
    ColumnMoved(f64),
    ColumnReleased,
    GapMoved(Gap, f64),
    GapReleased(Gap),
    /// `setPrefs(patch)`.
    Prefs(Value),
    BarIcons(&'static str),
    /// Open Komble (Plugins in the bar, Dock: Open Komble).
    Komble,
    /// Komble → Plugins → Dock → Options.
    DockOptions,
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Layout(msg))
}

fn ran(r: Ran) -> Message {
    m(Msg::Ran(Box::new(r)))
}

fn gap_of(l: &Layout, g: Gap) -> f64 {
    match g {
        Gap::In => l.gaps_in,
        Gap::Out => l.gaps_out,
        Gap::Border => l.border_size,
        Gap::Rounding => l.rounding,
    }
}

pub fn open(_st: &mut State, cx: &mut Cx) -> Task<Message> {
    // loadLayout() and loadAddons(), as the page's onMount
    let layout = crate::job!(cx, ran, |api, st, fx, out| {
        overrides::load_layout(api, st).await;
    });
    let api = cx.api.clone();
    let addons = Task::perform(async move { api.addons_state(Some(false)).await }, |r| {
        m(Msg::Addons(r))
    });
    Task::batch([layout, addons])
}

/// `prefs[key]`.
fn pref<'a>(cx: &'a Cx, key: &str) -> Option<&'a Value> {
    cx.stores.prefs.get(key)
}

/// `prefs.barEnabled === false`.
fn bar_off(cx: &Cx) -> bool {
    pref(cx, "barEnabled") == Some(&Value::Bool(false))
}

/// `barShows(key)`: not switched off.
fn bar_shows(cx: &Cx, key: &str) -> bool {
    pref(cx, "barShow").and_then(|b| b.get(key)) != Some(&Value::Bool(false))
}

/// `$prefs.barLayout === "merged"`.
fn merged(cx: &Cx) -> bool {
    pref(cx, "barLayout").and_then(Value::as_str) == Some("merged")
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Ran(mut r) => {
            cx.landed(&mut r);
            if let Some(e) = r.failed {
                // the page's handlers did not catch these: the console only
                eprintln!("ewe-settings: layout: {e}");
            }
            let l = cx.stores.layout.clone();
            for g in [Gap::In, Gap::Out, Gap::Border, Gap::Rounding] {
                st.gaps[g as usize].settle(gap_of(&l, g));
            }
            st.column
                .settle(settings_core::js::round(l.column_width * 100.0));
            Task::none()
        }
        Msg::Addons(r) => {
            take_addons(cx, r);
            Task::none()
        }
        Msg::Tiling(on) => crate::job!(cx, ran, |api, st, fx, out| {
            overrides::set_tiling(api, st, fx, on).await?;
        }),
        Msg::Mode(mode) => {
            if cx.stores.layout.mode == mode {
                return Task::none();
            }
            crate::job!(cx, ran, |api, st, fx, out| {
                overrides::set_layout_mode(api, st, fx, mode).await?;
            })
        }
        Msg::ColumnMoved(v) => {
            st.column.moved(v);
            Task::none()
        }
        Msg::ColumnReleased => match st.column.released() {
            Some(v) => {
                let cw = settings_core::js::round(v) / 100.0;
                crate::job!(cx, ran, |api, st, fx, out| {
                    overrides::set_column_width(api, st, fx, cw).await?;
                })
            }
            None => Task::none(),
        },
        Msg::GapMoved(g, v) => {
            st.gaps[g as usize].moved(v);
            Task::none()
        }
        Msg::GapReleased(g) => match st.gaps[g as usize].released() {
            Some(v) => {
                // `setLayout(patch)`: the store first (at once, as the page's
                // `layout.update`), then the live apply and the write
                let v = settings_core::js::round(v);
                let mut l = cx.stores.layout.clone();
                match g {
                    Gap::In => l.gaps_in = v,
                    Gap::Out => l.gaps_out = v,
                    Gap::Border => l.border_size = v,
                    Gap::Rounding => l.rounding = v,
                }
                cx.stores.layout = l;
                crate::job!(cx, ran, |api, st, fx, out| {
                    overrides::apply_gaps(api, st, fx).await?;
                })
            }
            None => Task::none(),
        },
        Msg::Prefs(patch) => crate::job!(cx, ran, |api, st, fx, out| {
            overrides::set_prefs(api, st, patch).await?;
        }),
        Msg::BarIcons(v) => {
            let current = cx.input()["bar_icon_size"]
                .as_str()
                .unwrap_or("normal")
                .to_string();
            if current == v {
                return Task::none();
            }
            crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
                match api.set_conf("desktop.bar.icon_size".into(), json!(v)).await {
                    Ok(()) => out.theme = crate::cx::fetch_theme(api).await,
                    Err(e) => fx.error(e),
                }
            })
        }
        Msg::Komble => open_komble(cx, None),
        Msg::DockOptions => open_komble(cx, Some("ewe.dock")),
    }
}

/// `openAddons()` / `openPluginOptions(id)`: Komble; missing → the banner.
fn open_komble(cx: &Cx, options: Option<&'static str>) -> Task<Message> {
    crate::job!(cx, ran, |api, st, fx, out| {
        match api.open_addons(options.map(String::from)).await {
            Ok(true) => {}
            // String(new Error(…))
            Ok(false) => fx.error(match options {
                None => "Error: Komble isn't installed, so there is nowhere to browse plugins.",
                Some(_) => {
                    "Error: Komble isn't installed, so there is nowhere to change plugin settings."
                }
            }),
            Err(e) => fx.error(e),
        }
    })
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let l = &cx.stores.layout;
    let mode = if l.mode.is_empty() {
        "dwindle"
    } else {
        l.mode.as_str()
    };
    let mode_desc = LAYOUT_MODES
        .iter()
        .find(|(id, _, _)| *id == mode)
        .unwrap_or(&LAYOUT_MODES[0])
        .2;
    // the segment of the mode in use (none for a mode the page does not offer)
    let mode: &'static str = LAYOUT_MODES
        .iter()
        .find(|(id, _, _)| *id == mode)
        .map_or("", |(id, _, _)| id);
    let tiling_on = pref(cx, "tilingEnabled") != Some(&Value::Bool(false));
    let modes: Vec<(&str, &str)> = LAYOUT_MODES.iter().map(|(id, l, _)| (*id, *l)).collect();
    let mut windows = group("Windows")
        .first(true)
        .row(toggle_row(
            "Tiling",
            "Off: every new window opens floating, like a stacking desktop",
            tiling_on,
            false,
            |v| m(Msg::Tiling(v)),
        ))
        .row(
            row_of("Tiling style")
                .setting("Tiling style")
                .sub(mode_desc)
                .trail(seg(modes, mode, false, |v| m(Msg::Mode(v)))),
        );
    if l.mode == "scrolling" {
        windows = windows.row(
            slider_row(
                "Column width",
                &st.column,
                settings_core::js::round(l.column_width * 100.0),
                Range {
                    from: 20.0,
                    to: 100.0,
                    step: 1.0,
                    unit: "%",
                },
                false,
                |v| m(Msg::ColumnMoved(v)),
                m(Msg::ColumnReleased),
            )
            .indent(true),
        );
    }

    let gap_row = |g: Gap, label: &'static str, sub: &'static str, max: f64| {
        slider_row(
            label,
            &st.gaps[g as usize],
            gap_of(l, g),
            Range {
                from: 0.0,
                to: max,
                step: 1.0,
                unit: " px",
            },
            false,
            move |v| m(Msg::GapMoved(g, v)),
            m(Msg::GapReleased(g)),
        )
        .sub(sub)
    };
    let gaps = group("Gaps and borders")
        .row(gap_row(Gap::In, "Inner gaps", "Between windows", 40.0))
        .row(gap_row(
            Gap::Out,
            "Outer gaps",
            "Between windows and the screen's edge",
            60.0,
        ))
        .row(gap_row(Gap::Border, "Border width", "", 8.0))
        .row(gap_row(Gap::Rounding, "Corner radius", "", 24.0));

    let off = bar_off(cx);
    let merged = merged(cx);
    // `Number(theme.input.text_scale ?? 100)`
    let text_scale = match cx.input().get("text_scale") {
        None | Some(Value::Null) => 100.0,
        Some(v) => settings_core::js::Val::from_value(v).to_number(),
    };
    let icons = cx.input()["bar_icon_size"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("normal")
        .to_string();
    let icons: &'static str = ICON_SIZES
        .iter()
        .find(|(v, _)| *v == icons)
        .map_or("", |(v, _)| v);
    let bar = group("Top bar")
        .row(toggle_row(
            "Top bar",
            "Workspace, window title, status and clock. Super+Shift+B hides it until you sign out.",
            !off,
            false,
            |v| m(Msg::Prefs(json!({ "barEnabled": v }))),
        ))
        .row(
            row_of("Bar and dock")
                .setting("Bar and dock")
                .sub(if merged {
                    "One full-width bar at the bottom, like Windows: the dock's apps and workspaces on the left, status and clock on the right"
                } else {
                    "The bar at the top, the dock at the bottom"
                })
                .dim(off)
                .trail(seg(
                    BAR_LAYOUTS.to_vec(),
                    if merged { "merged" } else { "split" },
                    off,
                    move |v| {
                        if v == if merged { "merged" } else { "split" } {
                            Message::Nothing
                        } else {
                            m(Msg::Prefs(json!({ "barLayout": v })))
                        }
                    },
                )),
        )
        .row(
            row_of("Bar icons")
                .setting("Bar icons")
                .sub(if text_scale >= 130.0 {
                    "The bar grows with its icons. At text size 130% they're a size larger."
                } else if merged {
                    "The merged bar is 48\u{a0}px tall, 56\u{a0}px with large icons"
                } else {
                    "The bar grows with its icons: 36, 40 or 48\u{a0}px tall"
                })
                .dim(off)
                .trail(seg(ICON_SIZES.to_vec(), icons, off, |v| m(Msg::BarIcons(v)))),
        )
        .row(toggle_row(
            "Fold the extras",
            "Tray icons, plugin buttons and the tiling switch hide behind an arrow. Click the arrow to show them.",
            pref(cx, "barCollapse") == Some(&Value::Bool(true)),
            off,
            |v| m(Msg::Prefs(json!({ "barCollapse": v }))),
        ));

    let mut status = group("Status row").desc("What the right side of the top bar shows.");
    for (key, title, sub) in BAR_ITEMS {
        let shows = bar_shows(cx, key);
        let current = pref(cx, "barShow").cloned();
        status = status.row(toggle_row(title, sub, shows, off, move |on| {
            // `{ ...($prefs.barShow || {}), [key]: on }`
            let mut show = match &current {
                Some(Value::Object(o)) => o.clone(),
                _ => serde_json::Map::new(),
            };
            show.insert(key.to_string(), Value::Bool(on));
            m(Msg::Prefs(json!({ "barShow": show })))
        }));
    }
    status = status.row(
        row_of("Plugins in the bar")
            .sub("Each plugin has its own Show in bar switch, with its options in Komble")
            .trail(
                button("Open Komble")
                    .size(ControlSize::Sm)
                    .on_press(m(Msg::Komble)),
            ),
    );

    // the Dock's settings are the Dock plugin's own (Komble → Options): one
    // row says where and opens that dialog
    let dock_row = if !cx.addons.loaded {
        row_of("Dock").sub("Checking…")
    } else if cx.addons.installed("ewe.dock") {
        row_of("Dock")
            .sub(if !cx.addons.has("ewe.dock") {
                "The Dock plugin is installed but turned off. Turn it on in Komble."
            } else if merged {
                "It sits in the merged bar. Which displays show it is the Dock plugin's own setting"
            } else {
                "Auto-hide, icon size and which displays show it are the Dock plugin's own settings"
            })
            .trail(
                button("Dock settings")
                    .size(ControlSize::Sm)
                    .on_press(m(Msg::DockOptions)),
            )
    } else {
        row_of("Dock")
            .sub("Pinned apps, the launcher and your workspaces at the bottom of the screen. It's a plugin you add in Komble.")
            .trail(
                button("Open Komble")
                    .size(ControlSize::Sm)
                    .on_press(m(Msg::Komble)),
            )
    };
    let dock = group("Dock").row(dock_row);

    page(
        cx,
        "Layout",
        "How windows tile, the space around them, the top bar and the dock.",
        None,
        vec![
            windows.view(cx),
            gaps.view(cx),
            bar.view(cx),
            status.view(cx),
            dock.view(cx),
        ],
    )
}

pub fn layers<'a>(_st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    Layers::default()
}

pub fn subscription(_st: &State, _cx: &Cx) -> Subscription<Message> {
    Subscription::none()
}

/// The reference scenes (mock-shots.sh): scrolled, Scrolling with its column
/// width, Merged, the bar off, the Dock plugin installed.
pub fn scene(_st: &mut State, cx: &mut Cx, scene: &str) -> Task<Message> {
    match scene {
        "layout-end" => crate::demo::scroll_end(),
        "layout-scrolling" => {
            let mut l = cx.stores.layout.clone();
            l.mode = "scrolling".into();
            l.column_width = 0.6;
            cx.stores.layout = l;
            Task::none()
        }
        "layout-merged" => {
            cx.stores.patch_prefs("barLayout", json!("merged"));
            Task::done(Message::Nothing).chain(crate::demo::scroll_to_group("Top bar"))
        }
        "layout-bar-off" => {
            cx.stores.patch_prefs("barEnabled", json!(false));
            Task::done(Message::Nothing).chain(crate::demo::scroll_to_group("Top bar"))
        }
        "layout-dock" => {
            // dev-mock's ?addons=dock: the Dock plugin installed and on
            if let Some(o) = cx.addons.state["installed"].as_object_mut() {
                o.insert("ewe.dock".into(), Value::Bool(true));
            }
            Task::done(Message::Nothing).chain(crate::demo::scroll_end())
        }
        _ => Task::none(),
    }
}

/// dev-mock.html's answers this page owns (None: not this page's command).
pub fn demo(
    _d: &crate::demo::Demo,
    _cmd: &str,
    _args: &serde_json::Value,
) -> Option<Result<serde_json::Value, String>> {
    None
}

/// What a `--shot` scene changes in the demo's answers for this page.
pub fn demo_scene(_d: &mut crate::demo::Demo, _scene: &str) {}
