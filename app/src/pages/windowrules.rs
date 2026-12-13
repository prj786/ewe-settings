//! Window rules (WindowRules.svelte): per-app open rules — a workspace and/or
//! floating or tiled — one row each, the window class editable under the
//! app's name; Add rule… picks the app in a sheet. The list is
//! `quickshell/window-rules.json` (`{ rules: [{ name, class, workspace: 0|1..8,
//! mode: ""|"float"|"tile" }] }`), written whole through `write_config` (the
//! back end sends `ewe-conf set desktop.window_rules`, which regenerates
//! windowrules.lua), then `hyprctl reload`. Rules apply when a window opens.

use ewe::iced::widget::{Column, Stack, button as iced_button, container, row, text, text_input};
use ewe::iced::{Pixels, Shadow, widget::Id};
use ewe::prelude::*;
use ewe::theme::{Button, Container, Text as TextClass, TextField, Theme, bg, color, outline};
use ewe::widget::{MenuAt, menu, menu_at, menu_item, sheet};
use serde_json::Value;
use settings_core::js::{self, Val};

use super::startup::kit::{Pick, add_button, danger_x, empty, mono_xs, pick_field_id, pick_list};
use super::startup::parse_list;
use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{Cx, Ran};
use crate::parts::{group, page, page_action};

/// The file this page keeps.
pub const FILE: &str = "quickshell/window-rules.json";

/// A rule's two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Workspace,
    Mode,
}

#[derive(Default)]
pub struct State {
    /// `rules`, as the file has them.
    pub rules: Vec<Val>,
    /// `allApps` (`desktop_apps`).
    pub all: Vec<Value>,
    pub query: String,
    pub show_add: bool,
    /// The list open under a rule's select.
    pub menu: Option<(usize, Which)>,
    /// A rule's window class being edited: the rule, what the field holds
    /// and what it held when editing began.
    pub editing: Option<(usize, String, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct Loaded {
    pub rules: Option<Vec<Val>>,
    pub all: Vec<Value>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Ran(Box<Ran<Loaded>>),
    Saved(Box<Ran>),
    ShowAdd,
    CloseAdd,
    Query(String),
    Pick(usize),
    Remove(usize),
    Menu(Option<(usize, Which)>),
    Workspace(usize, u8),
    Mode(usize, &'static str),
    /// The class under rule `i` clicked: edit it.
    Edit(usize),
    ClassInput(String),
    /// Enter in the class field (its `change`).
    ClassSubmit,
    /// A press somewhere: is the class field still focused?
    ClassCheck,
    ClassFocused(bool),
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::WindowRules(msg))
}

/// `WS`: Any, Workspace 1 … 8.
pub fn workspaces() -> Vec<(u8, String)> {
    std::iter::once((0, "Any".to_string()))
        .chain((1..=8).map(|i| (i, format!("Workspace {i}"))))
        .collect()
}

/// `MODES`.
pub const MODES: [(&str, &str); 3] = [("", "As usual"), ("float", "Floating"), ("tile", "Tiled")];

/// `r.name || r.class`.
fn title_of(r: &Val) -> String {
    match r.get("name") {
        Some(n) if n.truthy() => n.to_js_string(),
        _ => js::string_of(r.get("class")),
    }
}

/// `enc(r.workspace || 0)`: the workspace as the select compares it.
fn ws_of(r: &Val) -> String {
    match r.get("workspace") {
        Some(w) if w.truthy() => w.to_js_string(),
        _ => "0".into(),
    }
}

/// `r.mode || ""`.
fn mode_of(r: &Val) -> String {
    match r.get("mode") {
        Some(v) if v.truthy() => v.to_js_string(),
        _ => String::new(),
    }
}

/// A desktop entry's window class: `(a.wmClass || a.id || "").trim()`.
fn class_of(a: &Value) -> String {
    let v = |k: &str| {
        a.get(k)
            .map(Val::from_value)
            .filter(Val::truthy)
            .map(|v| v.to_js_string())
    };
    js::trim(&v("wmClass").or_else(|| v("id")).unwrap_or_default()).to_string()
}

fn has_class(st: &State, klass: &str) -> bool {
    st.rules.iter().any(|r| {
        r.get("class")
            .is_some_and(|c| c.strict_eq(&Val::Str(klass.to_string())))
    })
}

pub fn open(_st: &mut State, cx: &mut Cx) -> Task<Message> {
    crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
        let mut l = Loaded::default();
        if let Ok(text) = api.read_config(FILE.into()).await {
            l.rules = parse_list(&text, "rules");
        }
        let all = api.desktop_apps().await;
        l.all = all.clone().unwrap_or_default();
        out.data = Some(l);
        all?;
    })
}

/// `candidates`: apps with no rule yet, matching the query.
pub fn candidates(st: &State) -> Vec<&Value> {
    let q = js::lower(js::trim(&st.query));
    st.all
        .iter()
        .filter(|a| {
            !has_class(st, &class_of(a))
                && (q.is_empty()
                    || js::lower(a.get("name").and_then(Value::as_str).unwrap_or_default())
                        .contains(&q))
        })
        .collect()
}

/// `save()`: the list through ewe-conf, Hyprland reloaded (the rules are
/// named, so a reload never stacks them), then "Saved. Applies when the app
/// next opens."
fn save(st: &State, cx: &Cx) -> Task<Message> {
    let text = Val::from_pairs([("rules", Val::Arr(st.rules.clone()))]).stringify(2);
    crate::job!(cx, |r| m(Msg::Saved(Box::new(r))), |api, st, fx, out| {
        api.write_config(FILE.into(), text).await?;
        api.hyprctl_reload().await?;
        fx.applied("Saved. Applies when the app next opens.");
    })
}

/// `patch(i, p)`: `{ ...r, ...p }`, then save.
fn patch(st: &mut State, cx: &Cx, i: usize, key: &str, v: Val) -> Task<Message> {
    let Some(r) = st.rules.get_mut(i) else {
        return Task::none();
    };
    let mut next = Val::spread(&[r]);
    next.set(key, v);
    *r = next;
    save(st, cx)
}

/// The class field's `change`: the trimmed text, or the class it had.
fn commit_class(st: &mut State, cx: &Cx) -> Task<Message> {
    let Some((i, text, was)) = st.editing.take() else {
        return Task::none();
    };
    if text == was {
        return Task::none();
    }
    let Some(r) = st.rules.get(i) else {
        return Task::none();
    };
    let t = js::trim(&text);
    let klass = if t.is_empty() {
        r.get("class").cloned().unwrap_or_default()
    } else {
        Val::Str(t.to_string())
    };
    patch(st, cx, i, "class", klass)
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    // a click elsewhere ends the class edit first (the field's blur, then the
    // click), as in the page
    let before = match &msg {
        Msg::Remove(_) | Msg::ShowAdd | Msg::Menu(Some(_)) | Msg::Edit(_) => commit_class(st, cx),
        _ => Task::none(),
    };
    let t = match msg {
        Msg::Ran(mut r) => {
            cx.landed(&mut r);
            if let Some(l) = r.data.take() {
                if let Some(rules) = l.rules {
                    st.rules = rules;
                }
                st.all = l.all;
            }
            if let Some(e) = r.failed {
                cx.fail(e);
            }
            Task::none()
        }
        Msg::Saved(mut r) => {
            cx.landed(&mut r);
            if let Some(e) = r.failed {
                cx.fail(e);
            }
            Task::none()
        }
        Msg::ShowAdd => {
            st.query.clear();
            st.show_add = true;
            ewe::focus::to(pick_field_id())
        }
        Msg::CloseAdd => {
            st.show_add = false;
            Task::none()
        }
        Msg::Query(q) => {
            st.query = q;
            Task::none()
        }
        Msg::Pick(i) => {
            let Some(a) = candidates(st).into_iter().take(60).nth(i).cloned() else {
                return Task::none();
            };
            // Wayland app ids are usually the desktop file's id; X11 and
            // Electron apps say theirs in StartupWMClass
            let klass = class_of(&a);
            st.show_add = false;
            st.query.clear();
            if klass.is_empty() || has_class(st, &klass) {
                return Task::none();
            }
            st.rules.push(Val::from_pairs([
                (
                    "name",
                    a.get("name").map(Val::from_value).unwrap_or_default(),
                ),
                ("class", Val::Str(klass)),
                ("workspace", Val::Num(0.0)),
                ("mode", Val::Str(String::new())),
            ]));
            save(st, cx)
        }
        Msg::Remove(i) => {
            if i < st.rules.len() {
                st.rules.remove(i);
            }
            st.menu = None;
            save(st, cx)
        }
        Msg::Menu(open) => {
            st.menu = open;
            Task::none()
        }
        Msg::Workspace(i, w) => {
            st.menu = None;
            patch(st, cx, i, "workspace", Val::Num(f64::from(w)))
        }
        Msg::Mode(i, mode) => {
            st.menu = None;
            patch(st, cx, i, "mode", Val::from(mode))
        }
        Msg::Edit(i) => {
            let was = st
                .rules
                .get(i)
                .map(|r| js::string_of(r.get("class")))
                .unwrap_or_default();
            st.editing = Some((i, was.clone(), was));
            ewe::focus::to(class_id())
        }
        Msg::ClassInput(text) => {
            if let Some(e) = st.editing.as_mut() {
                e.1 = text;
            }
            Task::none()
        }
        Msg::ClassSubmit => commit_class(st, cx),
        Msg::ClassCheck => {
            if st.editing.is_none() {
                return Task::none();
            }
            ewe::iced::widget::operation::is_focused(class_id()).map(|f| m(Msg::ClassFocused(f)))
        }
        Msg::ClassFocused(focused) => {
            if focused {
                Task::none()
            } else {
                commit_class(st, cx)
            }
        }
    };
    Task::batch([before, t])
}

/// The class field while it is being edited.
fn class_id() -> Id {
    Id::new("rule-class")
}

/// A rule's select trigger (the menu opens under it).
fn trigger_id(i: usize, w: Which) -> Id {
    Id::from(format!(
        "rule-{}-{i}",
        if w == Which::Workspace { "ws" } else { "mode" }
    ))
}

/// `.select-trigger` (SelectRow's box): the Text field box, its value, a
/// chevron pointing up while the list is open; at least 4 × control-md wide.
fn trigger<'a>(label: String, open: bool, on: Message) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    // the value, with room kept for the chevron (drawn over the box's right
    // end: a box held to its minimum width packs its content at the start)
    let face = container(
        ewe::widget::ellipsis(label)
            .size(s.font_md)
            .line_height(Pixels(s.line_md))
            .font(ewe::font::SANS),
    )
    .center_y(Length::Fill);
    let b = iced_button(face)
        .padding(Padding {
            top: 0.0,
            bottom: 0.0,
            left: s.space_s,
            right: s.space_s + s.space_xs + s.icon_md,
        })
        .height(s.control_md)
        .on_press(on)
        .class(Button::custom(move |th: &Theme, status| {
            let tk = th.tokens();
            let c = &tk.color;
            let line = match status {
                _ if open => c.focus_ring,
                ewe::iced::widget::button::Status::Hovered => c.text_muted,
                _ => c.border_strong,
            };
            ewe::iced::widget::button::Style {
                background: Some(bg(c.surface_sunken)),
                text_color: color(c.text_primary),
                border: outline(line, tk.shape.field_border_width, tk.shape.primary),
                shadow: Shadow::default(),
                snap: true,
            }
        }));
    let chevron = container(
        icon(if open { "chevron-up" } else { "chevron-down" })
            .px(s.icon_md)
            .class(TextClass::Secondary),
    )
    .padding(Padding {
        right: s.space_s,
        ..Padding::ZERO
    })
    .align_right(Length::Fill)
    .center_y(Length::Fill);
    ewe::widget::bounded(Stack::new().push(b).push(chevron))
        .min_width(4.0 * s.control_md)
        .max_width(10.0 * s.control_md)
        .into()
}

/// One of a rule's two selects, its list (a menu with the chosen one
/// checked) under it while open.
fn select_of<'a>(st: &'a State, i: usize, w: Which, r: &Val) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let open = st.menu == Some((i, w));
    let (label, items) = match w {
        Which::Workspace => {
            let cur = ws_of(r);
            let all = workspaces();
            let label = all
                .iter()
                .find(|(v, _)| v.to_string() == cur)
                .map_or_else(|| "Any".to_string(), |(_, l)| l.clone());
            let items: Vec<_> = all
                .into_iter()
                .map(|(v, l)| {
                    menu_item(l)
                        .checked(v.to_string() == cur)
                        .on_press(m(Msg::Workspace(i, v)))
                })
                .collect();
            (label, items)
        }
        Which::Mode => {
            let cur = mode_of(r);
            let label = MODES
                .iter()
                .find(|(v, _)| *v == cur)
                .map_or("As usual", |(_, l)| l)
                .to_string();
            let items: Vec<_> = MODES
                .iter()
                .map(|(v, l)| {
                    menu_item(*l)
                        .checked(*v == cur)
                        .on_press(m(Msg::Mode(i, v)))
                })
                .collect();
            (label, items)
        }
    };
    let id = trigger_id(i, w);
    let base = container(trigger(
        label,
        open,
        m(Msg::Menu(if open { None } else { Some((i, w)) })),
    ))
    .id(id.clone());
    let list = open.then(|| {
        (
            MenuAt::Widget(id),
            menu()
                .items(items)
                .width(4.0 * s.control_md + 2.0 * s.space_s),
        )
    });
    menu_at(base, list).on_close(m(Msg::Menu(None))).into()
}

/// `.rule-class` at rest: the class in 11px mono, `text-muted`, a 1px edge
/// that shows on hover (`border-subtle`); a click edits it.
fn class_rest<'a>(i: usize, klass: String) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    // the CSS box's 1px edge takes room (iced's does not)
    let b = iced_button(mono_xs(klass).wrapping(text::Wrapping::None))
        .padding(Padding::from([
            t.shape.border_1,
            s.space_xxs + t.shape.border_1,
        ]))
        .width(Length::Fill)
        .on_press(m(Msg::Edit(i)))
        .class(Button::custom(|th: &Theme, status| {
            let tk = th.tokens();
            let c = &tk.color;
            let line = match status {
                ewe::iced::widget::button::Status::Hovered
                | ewe::iced::widget::button::Status::Pressed => c.border_subtle,
                _ => ewe::theme::Rgba::TRANSPARENT,
            };
            ewe::iced::widget::button::Style {
                background: None,
                text_color: color(c.text_muted),
                border: outline(line, tk.shape.border_1, tk.shape.slight),
                shadow: Shadow::default(),
                snap: true,
            }
        }));
    ewe::widget::bounded(b).max_width(7.0 * s.control_md).into()
}

/// `.rule-class:focus`: the field, a `focus-ring` edge, `text-primary`.
fn class_edit<'a>(text_now: &str) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let input = text_input("", text_now)
        .id(class_id())
        .size(s.font_xs)
        .line_height(Pixels(s.line_xs))
        .font(ewe::font::MONO)
        .padding(0)
        .class(TextField::Bare)
        .on_input(|v| m(Msg::ClassInput(v)))
        .on_submit(m(Msg::ClassSubmit));
    let c = container(input)
        .padding(Padding::from([
            t.shape.border_1,
            s.space_xxs + t.shape.border_1,
        ]))
        .width(Length::Fill)
        .class(Container::custom(|th: &Theme| {
            let tk = th.tokens();
            container::Style {
                border: outline(tk.color.focus_ring, tk.shape.border_1, tk.shape.slight),
                ..Default::default()
            }
        }));
    ewe::widget::bounded(c).max_width(7.0 * s.control_md).into()
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let action = page_action(cx, "Add rule", add_button("Add rule…", m(Msg::ShowAdd)));
    let g = if st.rules.is_empty() {
        group("Rules").first(true).block(empty(
            "layout-grid",
            "No rules yet",
            "Add one to always open an app on a chosen workspace, or make it float or tile.",
            Some(add_button("Add rule…", m(Msg::ShowAdd)).into()),
        ))
    } else {
        let mut g = group("Rules").first(true).desc(
            "They apply when the app's window opens. If one isn't caught, edit the window class under its name.",
        );
        for (i, r) in st.rules.iter().enumerate() {
            let title = title_of(r);
            let klass = js::string_of(r.get("class"));
            let field = match &st.editing {
                Some((e, text_now, _)) if *e == i => class_edit(text_now),
                _ => class_rest(i, klass),
            };
            // the title, then the class 2px under it (`.rule-class`)
            let texts = Column::new()
                .push(
                    styled(Type::Body, title.clone())
                        .class(TextClass::Primary)
                        .width(Length::Fill),
                )
                .push(container(field).padding(Padding {
                    top: s.space_xxs,
                    ..Padding::ZERO
                }))
                .width(Length::Fill);
            // Row.svelte's grammar (parts::Row): the text, then the controls
            // 8px apart, 12px after the text; 4px above and below
            let controls = row![
                select_of(st, i, Which::Workspace, r),
                select_of(st, i, Which::Mode, r),
                danger_x(format!("Remove the rule for {title}"), m(Msg::Remove(i)))
            ]
            .spacing(s.space_s)
            .align_y(Alignment::Center);
            let line = row![texts, controls]
                .spacing(s.space_s + s.space_xs)
                .align_y(Alignment::Center);
            g = g.block(container(line).width(Length::Fill).padding(Padding {
                top: s.space_xs,
                bottom: s.space_xs,
                right: s.space_s,
                left: s.space_s - 1.0,
            }));
        }
        g
    };
    page(
        cx,
        "Window rules",
        "Always open an app on a chosen workspace, or make it float or tile.",
        Some(action),
        vec![g.view(cx)],
    )
}

pub fn layers<'a>(st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    if !st.show_add {
        return Layers::default();
    }
    let items: Vec<Pick> = candidates(st)
        .into_iter()
        .take(60)
        .map(|a| Pick {
            title: a
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            trail: a
                .get("comment")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        })
        .collect();
    let list = pick_list(
        &st.query,
        "Search apps",
        "Every app already has a rule.",
        items,
        |q| m(Msg::Query(q)),
        m(Msg::Query(String::new())),
        |i| m(Msg::Pick(i)),
    );
    Layers {
        sheet: Some(
            sheet("Add a rule for…")
                .push(list)
                .on_close(m(Msg::CloseAdd)),
        ),
        dialog: None,
    }
}

pub fn subscription(st: &State, _cx: &Cx) -> Subscription<Message> {
    if st.editing.is_none() {
        return Subscription::none();
    }
    // the field's blur: a press anywhere, or Tab, then ask whether it kept
    // the focus
    ewe::iced::event::listen_with(|e, _status, _w| {
        use ewe::iced::{Event, keyboard, mouse};
        match e {
            Event::Mouse(mouse::Event::ButtonPressed(_)) => Some(m(Msg::ClassCheck)),
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Tab),
                ..
            }) => Some(m(Msg::ClassCheck)),
            _ => None,
        }
    })
}

/// A rule as the scenes' file has it.
fn rule(name: &str, class: &str, ws: f64, mode: &str) -> Val {
    Val::from_pairs([
        ("name", Val::from(name)),
        ("class", Val::from(class)),
        ("workspace", Val::Num(ws)),
        ("mode", Val::from(mode)),
    ])
}

/// The reference scenes: three rules (the demo answers no file, so the
/// scene sets them as the page would have read them), the sheet, a list open.
pub fn scene(st: &mut State, _cx: &mut Cx, scene: &str) -> Task<Message> {
    match scene {
        "windowrules" => {
            st.rules = vec![
                rule("Helium", "helium", 2.0, ""),
                rule("kitty", "kitty", 0.0, "float"),
                rule("Files", "org.gnome.Nautilus", 3.0, "tile"),
            ];
        }
        "windowrules-add" => st.show_add = true,
        "windowrules-select" => {
            st.rules = vec![
                rule("Helium", "helium", 2.0, ""),
                rule("kitty", "kitty", 0.0, "float"),
            ];
            st.menu = Some((0, Which::Workspace));
        }
        _ => {}
    }
    Task::none()
}

/// dev-mock.html's answers this page owns (desktop_apps is Startup apps').
pub fn demo(
    _d: &crate::demo::Demo,
    _cmd: &str,
    _args: &serde_json::Value,
) -> Option<Result<serde_json::Value, String>> {
    None
}

/// What a `--shot` scene changes in the demo's answers for this page.
pub fn demo_scene(_d: &mut crate::demo::Demo, _scene: &str) {}
