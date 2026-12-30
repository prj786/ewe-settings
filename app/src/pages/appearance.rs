//! Appearance (Appearance.svelte): the schemes (`ewe-theme scheme …`, which
//! writes ewe.conf through ewe-conf), the accent, the look presets, Glass,
//! the windows and the event sounds (`ewe-conf set`, prefs). What the page
//! shows is read back from `ewe-theme show` (cx.theme) after every write,
//! never a copy kept here.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ewe::dialog::{FileFilter, OpenRequest};
use ewe::iced::widget::Id;
use ewe::iced::widget::{
    Stack, button as iced_button, column, container, mouse_area, row, space, text,
};
use ewe::prelude::*;
use ewe::theme::{Rgba, Text as TextClass};
use ewe::widget::{
    Dialog, MenuAt, Placement, Sheet, accent_picker, badge, button, dialog, icon_button, menu,
    menu_at, menu_item, popover, select, sheet, text_field, tooltip, with_popover,
};
use serde_json::{Value, json};
use settings_core::flow::Tone as Said;
use settings_core::look::{self, GLASS, GLASS_MIN};
use settings_core::overrides;

use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{self, Cx, Ran};
use crate::grid::fill_grid;
use crate::parts::{
    self, Choice, Range, SliderHold, alert, group, page, row_of, seg, slider_row, toggle_row,
};
use crate::style;

/// One scheme from `scheme list`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scheme {
    pub slug: String,
    pub name: String,
    pub variant: String,
    pub builtin: bool,
    pub current: bool,
    pub accent: String,
    pub swatch: Vec<String>,
}

impl Scheme {
    fn from_value(v: &Value) -> Scheme {
        let s = |k: &str| {
            v.get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        Scheme {
            slug: s("slug"),
            name: s("name"),
            variant: s("variant"),
            builtin: v.get("builtin").and_then(Value::as_bool).unwrap_or(false),
            current: v.get("current").and_then(Value::as_bool).unwrap_or(false),
            accent: s("accent"),
            swatch: v
                .get("swatch")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

/// What `scheme show` adds: the roles the preview is drawn in and the roles
/// the generator moved to keep contrast.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Detail {
    pub roles: BTreeMap<String, String>,
    pub adjusted: Vec<Value>,
}

/// `loadSchemes()`: the list, then one `show` each.
#[derive(Debug, Clone, Default)]
pub struct Schemes {
    pub list: Vec<Scheme>,
    pub detail: BTreeMap<String, Detail>,
}

/// The Import scheme sheet.
#[derive(Debug, Clone, Default)]
pub struct Import {
    pub file: String,
    pub url: String,
    pub name: String,
    pub flavour: String,
    pub error: String,
}

impl Import {
    fn src(&self) -> String {
        if self.file.is_empty() {
            self.url.trim().to_string()
        } else {
            self.file.clone()
        }
    }
    /// `/\.json($|\?)/i`: a Catppuccin palette, which has flavours.
    fn is_json(&self) -> bool {
        let l = self.src().to_ascii_lowercase();
        l.ends_with(".json") || l.contains(".json?")
    }
}

#[derive(Default)]
pub struct State {
    /// A command is on its way (the controls wait).
    pub busy: bool,
    pub schemes: Vec<Scheme>,
    pub detail: BTreeMap<String, Detail>,
    /// The compositor blurs behind the bar (EWE_NO_BLUR unset).
    pub blur_ok: Option<bool>,
    pub import: Option<Import>,
    /// The scheme whose Remove dialog is open.
    pub removing: Option<Scheme>,
    /// The scheme whose ⋯ menu is open.
    pub menu: Option<String>,
    /// The card under the pointer (its ⋯ shows).
    pub hover: Option<String>,
    /// The Custom… popover's colour.
    pub custom: Option<String>,
    pub glass: SliderHold,
    /// The opacity Glass returns to (remembered on this computer).
    pub last_glass: Option<f64>,
}

/// What a job brings back besides the stores.
#[derive(Debug, Clone, Default)]
pub struct Out {
    pub schemes: Option<Schemes>,
    /// Offer to apply this scheme (Duplicated, Imported).
    pub offer: Option<(String, String, String)>,
    pub clipboard: Option<String>,
    /// Import's error, for its sheet.
    pub import_error: Option<String>,
    pub imported: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Loaded(Box<Ran<Out>>),
    Blur(bool),
    /// The last Glass opacity, read off the UI thread.
    LastGlass(Option<f64>),
    Apply(String, String),
    Export(String, String),
    Duplicate(String),
    AskRemove(String),
    CancelRemove,
    Remove,
    FromWallpaper(bool),
    Menu(Option<String>),
    Hover(Option<String>),
    Accent(String),
    CustomOpen,
    CustomHex(String),
    CustomApply,
    CustomClose,
    Conf(&'static str, Value),
    GlassToggle,
    GlassMoved(f64),
    GlassReleased,
    Tint(bool),
    AppBlur,
    Transparency(bool),
    Sounds(bool),
    ImportOpen,
    ImportClose,
    ChooseFile,
    FilePicked(Option<Vec<PathBuf>>),
    ClearFile,
    Url(String),
    Name(String),
    Flavour(String),
    DoImport,
    Ran(Box<Ran<Out>>),
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Appearance(msg))
}

/// The ⋯ button of a card (its menu opens under it).
fn more_id(slug: &str) -> Id {
    Id::from(format!("scheme-more-{slug}"))
}

/// The Custom… button (its popover opens under it).
const CUSTOM: &str = "accent-custom";

/// `loadSchemes()`.
async fn load_schemes(api: &settings_core::api::Api) -> Schemes {
    let list: Vec<Scheme> = match api.scheme(&["list"]).await {
        Ok(r) => r
            .get("schemes")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(Scheme::from_value).collect())
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    let mut detail = BTreeMap::new();
    for s in &list {
        if let Ok(d) = api.scheme(&["show", &s.slug]).await {
            let roles = d
                .get("roles")
                .and_then(Value::as_object)
                .map(|o| {
                    o.iter()
                        .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
                        .collect()
                })
                .unwrap_or_default();
            let adjusted = d
                .get("adjusted")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            detail.insert(s.slug.clone(), Detail { roles, adjusted });
        }
    }
    Schemes { list, detail }
}

pub fn open(_st: &mut State, cx: &mut Cx) -> Task<Message> {
    // the state file is read (and written) as a task, never on the UI thread
    let last = if cx.demo {
        Task::none()
    } else {
        Task::perform(
            async { ewe::desktop::app_state().load::<f64>("last-glass") },
            |v| m(Msg::LastGlass(v)),
        )
    };
    let api = cx.api.clone();
    let blur = Task::perform(
        async move { api.blur_available().await.unwrap_or(true) },
        |b| m(Msg::Blur(b)),
    );
    let load = crate::job!(cx, |r| m(Msg::Loaded(Box::new(r))), |api, st, fx, out| {
        out.data = Some(Out {
            schemes: Some(load_schemes(api).await),
            ..Out::default()
        });
    });
    Task::batch([last, blur, load])
}

fn current(st: &State) -> Option<&Scheme> {
    st.schemes.iter().find(|s| s.current)
}

/// A scheme verb, then everything that follows from it read again (`scheme()`).
fn scheme_job(st: &mut State, cx: &Cx, args: Vec<String>, after: After) -> Task<Message> {
    st.busy = true;
    crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
        let r = api.theme_scheme(args).await?;
        let schemes = load_schemes(api).await;
        out.theme = cx::fetch_theme(api).await;
        let mut o = Out {
            schemes: Some(schemes),
            ..Out::default()
        };
        match after {
            After::Applied(name) => fx.applied(format!("Applied **{name}**")),
            After::Removed(name) => fx.applied(format!("Removed **{name}**")),
            After::Duplicated => {
                if let Some(d) = r.get("duplicated") {
                    let s = |k: &str| {
                        d.get(k)
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string()
                    };
                    o.offer = Some((
                        format!("Duplicated as **{}**", s("name")),
                        s("slug"),
                        s("name"),
                    ));
                }
            }
            After::FromWallpaper => {
                if let Some(name) = r
                    .get("scheme")
                    .and_then(|s| s.get("name"))
                    .and_then(Value::as_str)
                {
                    fx.applied(format!("Applied **{name}** from the wallpaper"));
                }
            }
        }
        out.data = Some(o);
    })
}

/// What a scheme verb says when it is done.
#[derive(Debug, Clone)]
enum After {
    Applied(String),
    Removed(String),
    Duplicated,
    FromWallpaper,
}

/// `setConf(key, value)` then the look again.
fn conf_job(st: &mut State, cx: &Cx, key: &'static str, value: Value) -> Task<Message> {
    st.busy = true;
    crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
        api.set_conf(key.to_string(), value).await?;
        out.theme = cx::fetch_theme(api).await;
    })
}

/// Remember an opacity Glass can return to (`ewe-settings.lastGlass`).
fn remember_glass(st: &mut State, cx: &Cx) -> Task<Message> {
    let pct = look::glass_pct(&cx.input());
    if look::remembers(pct) && st.last_glass != Some(pct) {
        st.last_glass = Some(pct);
        if !cx.demo {
            return Task::perform(
                async move {
                    let _ = ewe::desktop::app_state().save("last-glass", &pct);
                },
                |_| Message::Nothing,
            );
        }
    }
    Task::none()
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Loaded(mut r) => {
            cx.landed(&mut r);
            if let Some(s) = r.data.and_then(|o| o.schemes) {
                st.schemes = s.list;
                st.detail.extend(s.detail);
            }
            remember_glass(st, cx)
        }
        Msg::Blur(b) => {
            st.blur_ok = Some(b);
            Task::none()
        }
        Msg::LastGlass(v) => {
            // one remembered while the read was out stands
            if st.last_glass.is_none() {
                st.last_glass = v;
            }
            Task::none()
        }
        Msg::Apply(slug, name) => {
            scheme_job(st, cx, vec!["apply".into(), slug], After::Applied(name))
        }
        Msg::Export(slug, name) => {
            st.busy = true;
            crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
                let r = api.theme_scheme(vec!["export".into(), slug]).await?;
                if let Some(yaml) = r
                    .get("yaml")
                    .and_then(Value::as_str)
                    .filter(|y| !y.is_empty())
                {
                    fx.applied(format!(
                        "Copied **{name}** as YAML. Paste it into a file to edit it."
                    ));
                    out.data = Some(Out {
                        clipboard: Some(yaml.to_string()),
                        ..Out::default()
                    });
                }
            })
        }
        Msg::Duplicate(slug) => {
            scheme_job(st, cx, vec!["duplicate".into(), slug], After::Duplicated)
        }
        Msg::AskRemove(slug) => {
            st.menu = None;
            st.removing = st.schemes.iter().find(|s| s.slug == slug).cloned();
            Task::none()
        }
        Msg::CancelRemove => {
            st.removing = None;
            Task::none()
        }
        Msg::Remove => match st.removing.take() {
            Some(s) => scheme_job(
                st,
                cx,
                vec!["remove".into(), s.slug],
                After::Removed(s.name),
            ),
            None => Task::none(),
        },
        Msg::FromWallpaper(light) => {
            let mut args = vec!["from-wallpaper".to_string(), "--apply".to_string()];
            if light {
                args.push("--light".into());
            }
            scheme_job(st, cx, args, After::FromWallpaper)
        }
        Msg::Menu(slug) => {
            st.menu = slug;
            Task::none()
        }
        Msg::Hover(slug) => {
            st.hover = slug;
            Task::none()
        }
        Msg::Accent(hex) => {
            st.busy = true;
            st.custom = None;
            // a built-in scheme wears ewe.conf's accent; a user scheme keeps its own
            let builtin = current(st).is_none_or(|s| s.builtin);
            crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
                if builtin {
                    overrides::set_accent(api, st, fx, &hex).await?;
                } else {
                    api.scheme(&["set", "accent", &hex]).await?;
                }
                let schemes = load_schemes(api).await;
                out.theme = cx::fetch_theme(api).await;
                out.data = Some(Out {
                    schemes: Some(schemes),
                    ..Out::default()
                });
            })
        }
        Msg::CustomOpen => {
            st.custom = Some(accent_of(st, cx));
            Task::none()
        }
        Msg::CustomHex(h) => {
            st.custom = Some(h);
            Task::none()
        }
        // what was typed, as `<input type=color>` gave it: `#rrggbb`, lower
        // case (`#abc`, `#aarrggbb`, spaces never reach prefs or ewe.conf)
        Msg::CustomApply => match st.custom.as_deref().and_then(cx::data_colour) {
            Some(c) => update(st, cx, Msg::Accent(c.to_hex())),
            None => Task::none(),
        },
        Msg::CustomClose => {
            st.custom = None;
            Task::none()
        }
        Msg::Conf(key, value) => conf_job(st, cx, key, value),
        Msg::GlassToggle => {
            let pct = look::glass_pct(&cx.input());
            let to = look::toggle_glass(pct, st.last_glass);
            conf_job(
                st,
                cx,
                "desktop.theme.bar_opacity",
                settings_core::js::num_json(to),
            )
        }
        Msg::GlassMoved(v) => {
            st.glass.moved(v);
            Task::none()
        }
        Msg::GlassReleased => match st.glass.released() {
            Some(v) => conf_job(
                st,
                cx,
                "desktop.theme.bar_opacity",
                settings_core::js::num_json(look::glass_write(v)),
            ),
            None => Task::none(),
        },
        Msg::Tint(on) => {
            st.busy = true;
            crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
                overrides::set_prefs(api, st, json!({ "tintBorders": on })).await?;
                overrides::apply_border(api, st, fx).await?;
            })
        }
        Msg::AppBlur => {
            let on = look::conf_truthy(cx.input().get("app_blur"));
            conf_job(st, cx, "desktop.theme.app_blur", json!(!on))
        }
        Msg::Transparency(on) => {
            st.busy = true;
            crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
                overrides::set_transparency(api, st, on).await?;
                out.theme = cx::fetch_theme(api).await;
            })
        }
        Msg::Sounds(on) => {
            st.busy = true;
            crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
                overrides::set_prefs(api, st, json!({ "eventSounds": on })).await?;
            })
        }
        Msg::ImportOpen => {
            st.import = Some(Import::default());
            Task::none()
        }
        Msg::ImportClose => {
            st.import = None;
            Task::none()
        }
        Msg::ChooseFile => {
            let filter = ["yaml", "yml", "toml", "json"]
                .iter()
                .fold(FileFilter::new("Schemes (YAML, TOML, JSON)"), |f, e| {
                    f.glob(format!("*.{e}"))
                });
            ewe::dialog::open_file(OpenRequest::new("Import a scheme").filter(filter))
                .map(|p| m(Msg::FilePicked(p)))
        }
        Msg::FilePicked(p) => {
            if let (Some(imp), Some(path)) =
                (st.import.as_mut(), p.and_then(|v| v.into_iter().next()))
            {
                imp.file = path.to_string_lossy().to_string();
                imp.url.clear();
            }
            Task::none()
        }
        Msg::ClearFile => {
            if let Some(i) = st.import.as_mut() {
                i.file.clear();
            }
            Task::none()
        }
        Msg::Url(u) => {
            if let Some(i) = st.import.as_mut() {
                i.url = u;
            }
            Task::none()
        }
        Msg::Name(n) => {
            if let Some(i) = st.import.as_mut() {
                i.name = n;
            }
            Task::none()
        }
        Msg::Flavour(f) => {
            if let Some(i) = st.import.as_mut() {
                i.flavour = f;
            }
            Task::none()
        }
        Msg::DoImport => {
            let Some(imp) = st.import.as_mut() else {
                return Task::none();
            };
            imp.error.clear();
            let mut args = vec!["import".to_string(), imp.src()];
            if !imp.name.trim().is_empty() {
                args.extend(["--name".to_string(), imp.name.trim().to_string()]);
            }
            if imp.is_json() && !imp.flavour.is_empty() && imp.flavour != " auto" {
                args.extend(["--flavour".to_string(), imp.flavour.clone()]);
            }
            st.busy = true;
            crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
                match api.theme_scheme(args).await {
                    Ok(r) => {
                        let schemes = load_schemes(api).await;
                        let mut o = Out {
                            schemes: Some(schemes),
                            imported: true,
                            ..Out::default()
                        };
                        if let Some(s) = r.get("imported") {
                            let g = |k: &str| {
                                s.get(k)
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_string()
                            };
                            o.offer =
                                Some((format!("Imported **{}**", g("name")), g("slug"), g("name")));
                        }
                        out.data = Some(o);
                    }
                    Err(e) => {
                        out.data = Some(Out {
                            import_error: Some(e),
                            ..Out::default()
                        })
                    }
                }
            })
        }
        Msg::Ran(mut r) => {
            st.busy = false;
            cx.landed(&mut r);
            if let Some(e) = r.failed.take() {
                cx.fail(e);
            }
            let mut tasks = Vec::new();
            if let Some(o) = r.data.take() {
                if let Some(s) = o.schemes {
                    st.schemes = s.list;
                    st.detail.extend(s.detail);
                }
                if o.imported {
                    st.import = None;
                }
                if let (Some(e), Some(imp)) = (o.import_error, st.import.as_mut()) {
                    imp.error = e;
                }
                if let Some((words, slug, name)) = o.offer {
                    cx.say_with(words, Said::Success, "Apply", m(Msg::Apply(slug, name)));
                }
                if let Some(y) = o.clipboard {
                    tasks.push(ewe::iced::clipboard::write(y));
                }
            }
            st.glass.settle(look::glass_pct(&cx.input()));
            tasks.push(remember_glass(st, cx));
            Task::batch(tasks)
        }
    }
}

/// The accent shown: the look's, the scheme's, or the default.
fn accent_of(st: &State, cx: &Cx) -> String {
    let default = cx
        .theme
        .as_ref()
        .and_then(|t| t.pointer("/css_vars/--accent-default"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_lowercase();
    look::accent_value(
        &cx.input(),
        current(st).map(|s| s.accent.as_str()),
        &default,
    )
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let input = cx.input();
    let busy = st.busy;
    let blur_ok = st.blur_ok.unwrap_or(true);
    let truthy = |k: &str| look::conf_truthy(input.get(k));
    let windows_solid = look::windows_solid(&input);
    let solid_by = look::solid_by(&input);
    let glass_pct = look::glass_pct(&input);

    // ── Scheme: equal cards, four across, then "From wallpaper" ─────────
    let mut cards: Vec<Element<'a, Message>> = st
        .schemes
        .iter()
        .map(|sc| scheme_card(st, sc, busy))
        .collect();
    cards.push(from_wallpaper(busy));
    let grid = fill_grid(cards, 5.0 * s.control_md, s.space_s).start();
    let scheme_group = group("Scheme").first(true).bare().setting("Scheme", grid);

    // ── Accent color ─────────────────────────────────────────────────────
    let accent = accent_of(st, cx);
    let cur = current(st);
    let moves = cur
        .and_then(|c| st.detail.get(&c.slug))
        .map(|d| {
            let roles: Vec<String> = d
                .adjusted
                .iter()
                .filter_map(|a| a.get("role").and_then(Value::as_str).map(String::from))
                .collect();
            look::accent_moves_text(&roles)
        })
        .unwrap_or_default();
    let mut accent_group =
        group("Accent color").setting("Accent color", accent_row(st, cx, &accent, busy));
    if let Some(c) = cur.filter(|c| !c.builtin) {
        accent_group = accent_group.row(row_of("").sub(format!("Changing it changes {}.", c.name)));
    }
    if let Some(words) = moves {
        accent_group = accent_group.block(parts::row_pad(alert(Tone::Info, None, Some(&words))));
    }

    // ── Look presets ─────────────────────────────────────────────────────
    let look_group = group("Look")
        .row(row_of("Corners").trail(seg(
            vec![
                ("none", "Square"),
                ("small", "Small"),
                ("medium", "Medium"),
                ("large", "Large"),
            ],
            leak(look::corner(&input)),
            busy,
            |v: &str| m(Msg::Conf("desktop.theme.corner", json!(v))),
        )))
        .row(
            row_of("Density")
                .sub("How tall controls and rows are")
                .trail(seg(
                    vec![
                        ("compact", "Compact"),
                        ("comfortable", "Comfortable"),
                        ("roomy", "Roomy"),
                    ],
                    leak(look::input_or(&input, "density", "comfortable")),
                    busy,
                    |v: &str| m(Msg::Conf("desktop.theme.density", json!(v))),
                )),
        )
        .row(
            row_of("Outlines")
                .sub("The line around controls, cards and panels")
                .trail(seg(
                    vec![("none", "None"), ("thin", "Thin"), ("thick", "Thick")],
                    leak(look::input_or(&input, "stroke", "thin")),
                    busy,
                    |v: &str| m(Msg::Conf("desktop.theme.stroke", json!(v))),
                )),
        );

    // ── Glass: the switch reveals its opacity ────────────────────────────
    let mut glass = group("Glass");
    if !solid_by.is_empty() {
        let words = if windows_solid {
            "The bar, the dock, panels and every window stay solid while it is. Turn it off in Accessibility to use Glass."
        } else {
            "The bar, the dock and panels stay solid while it is. Turn it off in Accessibility to use Glass."
        };
        glass = glass.block(parts::row_pad(alert(
            Tone::Info,
            Some(&format!("{solid_by} is on")),
            Some(words),
        )));
    }
    glass = glass.row(toggle_row(
        "Glass",
        "A see-through bar, dock and panels, with what is behind them blurred",
        glass_pct < 100.0,
        busy || !solid_by.is_empty(),
        |_| m(Msg::GlassToggle),
    ));
    if glass_pct < 100.0 {
        glass = glass.row(
            slider_row(
                "Opacity",
                &st.glass,
                glass_pct,
                Range {
                    from: GLASS_MIN,
                    to: 99.0,
                    step: 1.0,
                    unit: "%",
                },
                busy || !solid_by.is_empty(),
                |v| m(Msg::GlassMoved(v)),
                m(Msg::GlassReleased),
            )
            .indent(true),
        );
        if solid_by.is_empty() && (glass_pct < GLASS || (!blur_ok && glass_pct < 90.0)) {
            let words = if !blur_ok && glass_pct < 90.0 {
                "This computer can't blur behind the bar, so the wallpaper stays sharp. Use 90% or more."
            } else {
                "Below 80%, the bar's text can lose contrast. 80% or more keeps it readable."
            };
            glass = glass.block(parts::row_pad(alert(
                Tone::Warning,
                Some("Text can be hard to read on bright wallpapers"),
                Some(words),
            )));
        }
    }

    // ── Windows ──────────────────────────────────────────────────────────
    let tint = cx
        .stores
        .prefs
        .get("tintBorders")
        .map(|v| settings_core::js::Val::from_value(v).truthy())
        .unwrap_or(false);
    let app_blur = truthy("app_blur");
    let windows = group("Windows")
        .row(toggle_row(
            "Tint window borders",
            "The active window's border follows the accent color",
            tint,
            busy,
            |v| m(Msg::Tint(v)),
        ))
        .row(toggle_row(
            "App blur",
            if !blur_ok {
                "This computer can't blur, so windows stay solid even when this is on"
            } else if windows_solid {
                "Off while Reduce transparency is on"
            } else {
                "Every window slightly see-through, blurred behind. Fullscreen stays solid."
            },
            app_blur && !windows_solid,
            busy || windows_solid,
            |_| m(Msg::AppBlur),
        ))
        .row(toggle_row(
            "Window transparency",
            if app_blur && blur_ok {
                "App blur already makes every window see-through"
            } else {
                "Windows you're not using turn very slightly see-through"
            },
            truthy("window_transparency") && !windows_solid,
            busy || windows_solid || (app_blur && blur_ok),
            |v| m(Msg::Transparency(v)),
        ));

    // ── Sound ────────────────────────────────────────────────────────────
    let sounds_on = cx.stores.prefs.get("eventSounds") != Some(&Value::Bool(false));
    let sound = group("Sound").row(toggle_row(
        "Event sounds",
        "Chimes for notifications, volume, screenshots and power",
        sounds_on,
        busy,
        |v| m(Msg::Sounds(v)),
    ));

    let action = parts::page_action(
        cx,
        "Import scheme",
        button("Import scheme…").on_press_maybe((!busy).then_some(m(Msg::ImportOpen))),
    );
    page(
        cx,
        "Appearance",
        "Scheme, accent, the look of controls, and Glass.",
        Some(action),
        vec![
            scheme_group.view(cx),
            accent_group.view(cx),
            look_group.view(cx),
            glass.view(cx),
            windows.view(cx),
            sound.view(cx),
        ],
    )
}

/// A segment value the page computed, for the segmented control's `'a`.
fn leak(s: String) -> &'static str {
    match s.as_str() {
        "none" => "none",
        "small" => "small",
        "medium" => "medium",
        "large" => "large",
        "compact" => "compact",
        "comfortable" => "comfortable",
        "roomy" => "roomy",
        "thin" => "thin",
        "thick" => "thick",
        _ => "",
    }
}

/// A role colour from a scheme's hex (data, not a style: the preview is
/// drawn in the scheme's own colours).
fn hex(h: Option<&String>) -> Rgba {
    h.and_then(|h| cx::data_colour(h))
        .unwrap_or(Rgba::TRANSPARENT)
}

/// SchemeCard.svelte inside `.scheme-grid`: the miniature desktop in the
/// scheme's roles, its name, the Adjusted badge, the state glyph, and the ⋯
/// menu floating over the preview's corner on hover.
fn scheme_card<'a>(st: &'a State, sc: &'a Scheme, busy: bool) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let sh = &t.shape;
    let detail = st.detail.get(&sc.slug);
    // the roles, or the list's five swatches until `show` answers
    let sw = |i: usize| sc.swatch.get(i).cloned();
    let role = |k: &str| -> Option<String> {
        match detail {
            Some(d) => d.roles.get(k).cloned(),
            None => match k {
                "surface-base" => sw(0),
                "surface-raised" | "surface-overlay" | "border-subtle" => sw(1),
                "text-primary" | "text-disabled" => sw(2),
                "accent" => sw(3),
                _ => None,
            },
        }
    };
    let base = hex(role("surface-base").as_ref());
    let raised = hex(role("surface-raised").as_ref());
    let overlay = hex(role("surface-overlay").as_ref());
    let border = hex(role("border-subtle").as_ref());
    let ink = hex(role("text-primary").as_ref());
    let muted = hex(role("text-disabled").as_ref());
    let accent = hex(role("accent").as_ref());

    // the preview: a bar, a window with text lines and a button, a popup
    let dot = |c: Rgba, w: f32| {
        container(space().width(w).height(s.space_xs)).class(style::fill(c, sh.full))
    };
    let bar = container(
        row![
            container(space().width(s.space_s).height(s.space_xs))
                .class(style::fill(accent, sh.border_2)),
            dot(muted, s.space_xs),
            dot(muted, s.space_xs)
        ]
        .spacing(s.space_xxs)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([0.0, s.space_xs]))
    .center_y(s.space_md - sh.border_1)
    .width(Length::Fill);
    let bar = column![
        bar,
        container(space().height(sh.border_1))
            .width(Length::Fill)
            .class(style::fill(border, 0.0))
    ];
    let win = container(
        column![
            row![
                container(space().height(s.space_xs))
                    .width(Length::FillPortion(60))
                    .class(style::fill(ink, sh.border_2)),
                space().width(Length::FillPortion(40))
            ],
            row![
                container(space().height(sh.border_2))
                    .width(Length::FillPortion(80))
                    .class(style::fill(muted, sh.border_2)),
                space().width(Length::FillPortion(20))
            ],
            row![
                container(space().height(sh.border_2))
                    .width(Length::FillPortion(55))
                    .class(style::fill(muted, sh.border_2)),
                space().width(Length::FillPortion(45))
            ],
            space().height(Length::Fill),
            row![
                space().width(Length::Fill),
                container(space().width(s.space_md + s.space_xs).height(s.space_s))
                    .class(style::fill(accent, sh.border_2))
            ]
        ]
        .spacing(s.space_xxs),
    )
    .padding(s.space_xs + sh.border_1)
    .width(Length::Fill)
    .height(Length::Fill)
    .class(style::fill_outlined(raised, border, sh.slight));
    let win = container(win).padding(Padding {
        top: s.space_md + s.space_s - sh.border_1,
        right: s.space_lg + s.space_s - sh.border_1,
        bottom: s.space_s - sh.border_1,
        left: s.space_s - sh.border_1,
    });
    let pop = container(
        container(space())
            .width(s.space_lg)
            .height(s.space_lg)
            .class(style::fill_outlined(overlay, border, sh.slight)),
    )
    .padding(Padding {
        top: 2.0 * s.space_md - sh.border_1,
        right: s.space_s - sh.border_1,
        bottom: 0.0,
        left: 0.0,
    })
    .width(Length::Fill)
    .align_right(Length::Fill);
    let preview_h = s.control_2xl + s.control_xl - s.space_xs;
    let preview = container(
        Stack::new()
            .width(Length::Fill)
            .height(Length::Fill)
            .push(win)
            .push(pop)
            .push(bar),
    )
    .padding(sh.border_1)
    .width(Length::Fill)
    .height(preview_h)
    .class(style::fill_outlined(base, border, sh.secondary))
    .clip(true);

    // the name, the Adjusted badge, the state
    let moved = detail
        .map(|d| look::moved_roles(&d.adjusted))
        .unwrap_or_default();
    // the name wraps beside a badge (`.ewe-scheme__name { flex: 1 }`)
    let mut meta = row![
        styled(Type::BodyStrong, sc.name.clone())
            .class(TextClass::Primary)
            .width(Length::Fill)
    ]
    .spacing(s.space_xs + s.space_xxs)
    .align_y(Alignment::Center);
    if !moved.is_empty() {
        meta = meta.push(tooltip(
            badge("Adjusted").tone(Tone::Warning),
            look::adjusted_text(moved.len()),
        ));
    }
    if sc.current {
        meta = meta.push(tooltip(icon("check").class(TextClass::Accent), "In use"));
    } else if sc.builtin {
        meta = meta.push(tooltip(
            icon("lock").size(IconSize::Sm).class(TextClass::Muted),
            "Built in",
        ));
    }
    let meta = container(
        row![
            space().width(crate::parts::STRUT).height(s.control_sm),
            meta
        ]
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([0.0, s.space_xxs]));
    let body = column![preview, meta]
        .spacing(s.space_s)
        .width(Length::Fill);
    let apply = (!busy && !sc.current).then(|| m(Msg::Apply(sc.slug.clone(), sc.name.clone())));
    // CSS is border-box: the 2px edge is inside the card's 8px padding
    let card = iced_button(body)
        .padding(s.space_s + sh.border_2)
        .width(Length::Fill)
        .class(style::scheme_card(sc.current))
        .on_press_maybe(apply.clone());
    let card = ewe::focus::focusable(card)
        .on_activate_maybe(apply)
        .ring(ewe::focus::Ring::Outside)
        .radius(sh.rounded);

    // the ⋯ menu, over the preview's corner on hover and while open
    let open = st.menu.as_deref() == Some(sc.slug.as_str());
    let shows = open || st.hover.as_deref() == Some(sc.slug.as_str());
    let mut layers = Stack::new().width(Length::Fill).push(card);
    if shows {
        let more = icon_button("ellipsis", format!("More for {}", sc.name))
            .variant(ewe::theme::IconVariant::Secondary)
            .size(ControlSize::Sm)
            .on_press_maybe(
                (!busy).then(|| m(Msg::Menu(if open { None } else { Some(sc.slug.clone()) }))),
            );
        let more = container(more).id(more_id(&sc.slug));
        layers = layers.push(
            container(more)
                .padding(s.space_s + s.space_xs)
                .width(Length::Fill)
                .align_right(Length::Fill)
                .align_top(Length::Shrink),
        );
    }
    let hovered = mouse_area(layers)
        .on_enter(m(Msg::Hover(Some(sc.slug.clone()))))
        .on_exit(m(Msg::Hover(None)));
    let menu_open = open.then(|| {
        let mut mn = menu()
            .item(
                menu_item("Apply")
                    .icon("check")
                    .disabled(sc.current)
                    .on_press(m(Msg::Apply(sc.slug.clone(), sc.name.clone()))),
            )
            .item(
                menu_item("Copy as YAML")
                    .icon("copy")
                    .on_press(m(Msg::Export(sc.slug.clone(), sc.name.clone()))),
            )
            .item(
                menu_item("Duplicate")
                    .icon("plus")
                    .on_press(m(Msg::Duplicate(sc.slug.clone()))),
            );
        if sc.slug == "wallpaper" {
            mn = mn.item(
                menu_item("Make a light version")
                    .icon("image")
                    .on_press(m(Msg::FromWallpaper(true))),
            );
        }
        if !sc.builtin {
            mn = mn.divider().item(
                menu_item("Remove…")
                    .icon("trash-2")
                    .danger()
                    .on_press(m(Msg::AskRemove(sc.slug.clone()))),
            );
        }
        (MenuAt::Widget(more_id(&sc.slug)), mn)
    });
    menu_at(hovered, menu_open)
        .placement(Placement::BelowEnd)
        .on_close(m(Msg::Menu(None)))
        .into()
}

/// The last tile: a scheme from the wallpaper (`.scheme-add`).
fn from_wallpaper<'a>(busy: bool) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let body = column![
        icon("image").size(IconSize::Lg).class(TextClass::Secondary),
        styled(Type::BodyStrong, "From wallpaper").class(TextClass::Primary),
        styled(Type::Caption, "Colors picked from your picture")
            .class(TextClass::Muted)
            .align_x(ewe::iced::alignment::Horizontal::Center)
    ]
    .spacing(s.space_xs + s.space_xxs)
    .align_x(Alignment::Center);
    let inner = container(body)
        .center_x(Length::Fill)
        .center_y(4.0 * s.space_lg - 2.0 * s.space_s);
    let b = iced_button(inner)
        .padding(s.space_s)
        .width(Length::Fill)
        .class(style::dashed_button(false))
        .on_press_maybe((!busy).then_some(m(Msg::FromWallpaper(false))));
    Stack::new()
        .width(Length::Fill)
        .push(b)
        .push(style::dashed())
        .into()
}

/// The Accent color block (`.accent-row`): the presets, a custom colour in
/// use as one more selected swatch, the hex, and Custom….
fn accent_row<'a>(st: &'a State, cx: &'a Cx, accent: &str, busy: bool) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let value = cx::data_colour(accent).unwrap_or(Rgba::TRANSPARENT);
    let is_preset = cx
        .accent_presets
        .iter()
        .any(|p| p.color.to_hex() == value.to_hex());
    let mut picker = accent_picker(&cx.accent_presets, value);
    if !busy {
        picker = picker.on_change(|p| m(Msg::Accent(p.color.to_hex().to_lowercase())));
    }
    let mut swatches = row![picker].spacing(s.space_s).align_y(Alignment::Center);
    if !is_preset && !accent.is_empty() {
        swatches = swatches.push(tooltip(custom_swatch(value), format!("Custom {accent}")));
    }
    let hex_label = text(accent.to_string())
        .size(s.font_s)
        .line_height(ewe::iced::Pixels(s.line_s))
        .font(ewe::font::MONO)
        .class(TextClass::Secondary);
    let custom = button("Custom…")
        .ghost()
        .size(ControlSize::Sm)
        .id(CUSTOM)
        .on_press_maybe((!busy).then_some(m(Msg::CustomOpen)));
    let pop = st.custom.as_ref().map(|h| {
        let ok = cx::data_colour(h).is_some();
        popover()
            .title("Pick any color")
            .push(
                text_field("#rrggbb", h.clone())
                    .mono(true)
                    .on_input(|v| m(Msg::CustomHex(v)))
                    .on_submit(m(Msg::CustomApply)),
            )
            .action(
                button("Use this color")
                    .primary()
                    .on_press_maybe(ok.then_some(m(Msg::CustomApply))),
            )
            .on_close(m(Msg::CustomClose))
            .placement(Placement::BelowEnd)
    });
    let custom = with_popover(tooltip(custom, "Pick any color"), pop);
    container(
        row![container(swatches).width(Length::Fill), hex_label, custom]
            .spacing(s.space_s + s.space_xxs)
            .align_y(Alignment::Center),
    )
    // the picker's swatches carry their 4px selection rim in their slot
    // (the CSS ring is a box-shadow, outside the layout): give it back
    .padding(Padding::from([
        s.space_xs + s.space_xxs - 2.0 * t.shape.border_2,
        s.space_s - 2.0 * t.shape.border_2,
    ]))
    .width(Length::Fill)
    .into()
}

/// The custom colour in use, selected like a preset: the swatch in its
/// colour with the check in whichever ink reads, inside the double ring.
fn custom_swatch<'a>(c: Rgba) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let ink = match look::ink(&c.to_hex()) {
        look::Ink::Black => t.color.black,
        look::Ink::White => t.color.neutral_0,
    };
    let disc = container(icon("check").px(s.icon_sm).class(TextClass::Role(ink)))
        .center(s.control_md)
        .class(style::swatch(c));
    container(disc)
        .center(s.control_md + 4.0 * t.shape.border_2)
        .class(style::swatch_ring())
        .into()
}

pub fn layers<'a>(st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    Layers {
        sheet: st.import.as_ref().map(|i| import_sheet(st, i)),
        dialog: st.removing.as_ref().map(remove_dialog),
    }
}

/// Remove a user scheme: irreversible, so a danger dialog names it.
fn remove_dialog<'a>(s: &'a Scheme) -> Dialog<'a, Message> {
    let mut desc = "It's deleted on every computer that syncs your settings. Copy it as YAML first to keep it.".to_string();
    if s.current {
        desc.push_str(" The desktop switches to Ewe Dark.");
    }
    dialog(format!("Remove {}?", s.name))
        .icon("trash-2")
        .danger()
        .description(desc)
        .secondary_action("Cancel", m(Msg::CancelRemove))
        .primary_action(format!("Remove {}", s.name), m(Msg::Remove))
        .on_close(m(Msg::CancelRemove))
}

/// Import scheme: a file or a web address; a toast offers to apply it.
fn import_sheet<'a>(st: &'a State, imp: &'a Import) -> Sheet<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let drop = column![
        container(icon("file-down").size(IconSize::Xl).class(TextClass::Muted)).padding(Padding {
            bottom: s.space_xs,
            ..Padding::ZERO
        }),
        styled(
            Type::BodyStrong,
            if imp.file.is_empty() {
                "Choose a file…"
            } else {
                "Choose another file…"
            }
        )
        .class(TextClass::Primary),
        styled(Type::Caption, "Base16, Base24, Omarchy, Catppuccin or Gogh")
            .class(TextClass::Muted),
    ]
    .spacing(s.space_xs)
    .align_x(Alignment::Center);
    let drop = iced_button(
        container(drop)
            .center_x(Length::Fill)
            .center_y(3.0 * s.control_2xl - 2.0 * s.space_md),
    )
    .padding(s.space_md)
    .width(Length::Fill)
    .class(style::dashed_button(true))
    .on_press(m(Msg::ChooseFile));
    let drop: Element<'a, Message> = Stack::new()
        .width(Length::Fill)
        .push(drop)
        .push(style::dashed())
        .into();
    let mut body: Vec<Element<'a, Message>> = vec![drop];
    if !imp.file.is_empty() {
        let name = imp.file.rsplit('/').next().unwrap_or(&imp.file).to_string();
        let file = row![
            icon("file-down").class(TextClass::Secondary),
            column![
                ewe::widget::ellipsis(name)
                    .style(Type::Body)
                    .class(TextClass::Primary)
                    .width(Length::Fill),
                styled(Type::Caption, imp.file.clone()).class(TextClass::Muted)
            ]
            .spacing(s.space_xxs)
            .width(Length::Fill),
            icon_button("x", "Clear the file")
                .size(ControlSize::Sm)
                .on_press(m(Msg::ClearFile))
        ]
        .spacing(s.space_s)
        .align_y(Alignment::Center);
        body.push(
            container(file)
                .padding(Padding {
                    top: s.space_xs,
                    right: s.space_xs,
                    bottom: s.space_xs,
                    left: s.space_s,
                })
                .width(Length::Fill)
                .class(style::file_row())
                .into(),
        );
    }
    let mut url = text_field("https://…/scheme.yaml", imp.url.clone()).label("Or a web address");
    if imp.file.is_empty() {
        url = url.on_input(|v| m(Msg::Url(v)));
    }
    body.push(url.into());
    body.push(
        text_field("The name in the file", imp.name.clone())
            .label("Name")
            .optional(true)
            .on_input(|v| m(Msg::Name(v)))
            .into(),
    );
    if imp.is_json() {
        let flavours = parts::choices(&[
            (" auto", "Automatic"),
            ("latte", "Latte (light)"),
            ("frappe", "Frappé"),
            ("macchiato", "Macchiato"),
            ("mocha", "Mocha"),
        ]);
        let want = if imp.flavour.is_empty() {
            " auto"
        } else {
            imp.flavour.as_str()
        };
        let cur = flavours.iter().find(|f| f.value == want).cloned();
        let sel = select(flavours, cur)
            .label("Catppuccin flavor")
            .width(Length::Shrink)
            .on_change(|c: Choice| m(Msg::Flavour(c.value)));
        body.push(sel.into());
    }
    if !imp.error.is_empty() {
        body.push(
            alert(
                Tone::Danger,
                Some("Couldn't import the scheme"),
                Some(&imp.error),
            )
            .into(),
        );
    }
    body.push(parts::note(
        "To make your own, duplicate a scheme, copy it as YAML, change the colors in any text editor and import it here.",
    ));
    let src = imp.src();
    let mut sh = sheet("Import scheme").on_close(m(Msg::ImportClose));
    for b in body {
        sh = sh.push(b);
    }
    sh.footer(button("Cancel").on_press(m(Msg::ImportClose)))
        .footer(
            button(if st.busy {
                "Importing…"
            } else {
                "Import scheme"
            })
            .primary()
            .on_press_maybe((!st.busy && !src.is_empty()).then_some(m(Msg::DoImport))),
        )
}

pub fn subscription(_st: &State, _cx: &Cx) -> Subscription<Message> {
    Subscription::none()
}

/// The reference scenes (mock-shots.sh): scrolled, Glass at the top, the
/// menu, the dialog, the sheet in its states.
pub fn scene(st: &mut State, _cx: &mut Cx, scene: &str) -> Task<Message> {
    match scene {
        "appearance-end" => crate::demo::scroll_end(),
        "appearance-glass" | "appearance-glass-low" | "appearance-solid" => {
            crate::demo::scroll_to_group("Glass")
        }
        "appearance-scheme-menu" => {
            st.hover = Some("gruvbox-dark".into());
            st.menu = Some("gruvbox-dark".into());
            Task::none()
        }
        "appearance-remove" => {
            st.removing = st
                .schemes
                .iter()
                .find(|s| s.slug == "gruvbox-dark")
                .cloned();
            Task::none()
        }
        "appearance-import" => {
            st.import = Some(Import::default());
            Task::none()
        }
        "appearance-import-json" => {
            st.import = Some(Import {
                url: "https://example.org/catppuccin/palette.json".into(),
                ..Import::default()
            });
            Task::none()
        }
        "appearance-import-error" => {
            st.import = Some(Import {
                url: "https://example.org/nope.yaml".into(),
                ..Import::default()
            });
            Task::done(m(Msg::DoImport))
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
