//! Startup apps (Startup.svelte): the apps that open by themselves at sign-in,
//! each with its switch and Remove; Add app… picks one from the installed
//! apps in a sheet. The list is `quickshell/startup-apps.json` (`{ apps:
//! [{ name, exec, icon, enabled }] }`), written whole through `write_config`
//! (the back end sends it on as `ewe-conf set apps.startup`).
//!
//! The list syncs, and an entry is a command: one that another computer added
//! does not run here until somebody says yes. ewe-conf shows it in the file as
//! `{ …, enabled: false, held: true }`; the switch is the yes, and the `held`
//! mark goes back with the record (that is how ewe-conf knows the answer).

use ewe::prelude::*;
use ewe::widget::{sheet, switch};
use serde_json::Value;
use settings_core::hypr::apps::clean_exec;
use settings_core::js::{self, Val};

use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{Cx, Ran};
use crate::parts::{
    Pick, add_button, danger_x, empty, group, page, page_action, pick_field_id, pick_list, row_of,
};

/// The file this page keeps.
pub const FILE: &str = "quickshell/startup-apps.json";

#[derive(Default)]
pub struct State {
    /// `apps`: `[{ name, exec, icon, enabled }]`, as the file has them.
    pub apps: Vec<Val>,
    /// `allApps`: the installed apps (`desktop_apps`).
    pub all: Vec<Value>,
    pub query: String,
    pub show_add: bool,
}

/// What opening the page read.
#[derive(Debug, Clone, Default)]
pub struct Loaded {
    pub apps: Option<Vec<Val>>,
    pub all: Vec<Value>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Ran(Box<Ran<Loaded>>),
    /// A save came back (its toast, its banner).
    Saved(Box<Ran>),
    ShowAdd,
    CloseAdd,
    Query(String),
    /// The `n`th app the sheet lists.
    Pick(usize),
    Toggle(usize),
    Remove(usize),
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Startup(msg))
}

/// `a.name` (a desktop entry's).
fn name_of(a: &Value) -> String {
    a.get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// `cleanExec(a.exec)` of a desktop entry.
fn exec_of(a: &Value) -> String {
    let e = a.get("exec").map(Val::from_value).unwrap_or_default();
    clean_exec(&if e.truthy() {
        e.to_js_string()
    } else {
        String::new()
    })
}

/// `JSON.parse(text || "{}").apps`, when it is a list.
pub fn parse_list(text: &str, key: &str) -> Option<Vec<Val>> {
    let text = if text.is_empty() { "{}" } else { text };
    match Val::parse(text).ok()?.get(key) {
        Some(Val::Arr(a)) => Some(a.clone()),
        _ => None,
    }
}

pub fn open(_st: &mut State, cx: &mut Cx) -> Task<Message> {
    crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
        let mut l = Loaded::default();
        // a missing or broken file is no list yet
        if let Ok(text) = api.read_config(FILE.into()).await {
            l.apps = parse_list(&text, "apps");
        }
        let all = api.desktop_apps().await;
        l.all = all.clone().unwrap_or_default();
        out.data = Some(l);
        all?;
    })
}

/// `candidates`: the installed apps not in the list yet, matching the query.
pub fn candidates(st: &State) -> Vec<&Value> {
    let q = js::lower(js::trim(&st.query));
    st.all
        .iter()
        .filter(|a| {
            let exec = exec_of(a);
            !st.apps.iter().any(|x| {
                x.get("exec")
                    .is_some_and(|e| e.strict_eq(&Val::Str(exec.clone())))
            }) && (q.is_empty() || js::lower(&name_of(a)).contains(&q))
        })
        .collect()
}

/// `save()`: the whole list, then "Saved. Applies the next time you sign in."
fn save(st: &State, cx: &Cx) -> Task<Message> {
    let text = Val::from_pairs([("apps", Val::Arr(st.apps.clone()))]).stringify(2);
    crate::job!(cx, |r| m(Msg::Saved(Box::new(r))), |api, st, fx, out| {
        api.write_config(FILE.into(), text).await?;
        fx.applied("Saved. Applies the next time you sign in.");
    })
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Ran(mut r) => {
            cx.landed(&mut r);
            if let Some(l) = r.data.take() {
                if let Some(apps) = l.apps {
                    st.apps = apps;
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
            let exec = exec_of(&a);
            if st.apps.iter().any(|x| {
                x.get("exec")
                    .is_some_and(|e| e.strict_eq(&Val::Str(exec.clone())))
            }) {
                return Task::none();
            }
            let icon = a.get("icon").map(Val::from_value).unwrap_or_default();
            st.apps.push(Val::from_pairs([
                (
                    "name",
                    a.get("name").map(Val::from_value).unwrap_or_default(),
                ),
                ("exec", Val::Str(exec)),
                (
                    "icon",
                    if icon.truthy() {
                        icon
                    } else {
                        Val::Str(String::new())
                    },
                ),
                ("enabled", Val::Bool(true)),
            ]));
            st.show_add = false;
            st.query.clear();
            save(st, cx)
        }
        Msg::Toggle(i) => {
            if let Some(a) = st.apps.get_mut(i) {
                let off = a
                    .get("enabled")
                    .is_some_and(|e| e.strict_eq(&Val::Bool(false)));
                let mut next = Val::spread(&[a]);
                next.set("enabled", Val::Bool(off));
                *a = next;
            }
            save(st, cx)
        }
        Msg::Remove(i) => {
            if i < st.apps.len() {
                st.apps.remove(i);
            }
            save(st, cx)
        }
    }
}

/// A command as one line of text: every run of spaces, line breaks and other
/// control characters is one space, and the marks that turn text around are
/// gone — nothing in it can push the rest of it out of sight.
fn one_line(exec: &str) -> String {
    let turns = |c: char| {
        ('\u{200b}'..='\u{200f}').contains(&c)
            || ('\u{202a}'..='\u{202e}').contains(&c)
            || ('\u{2060}'..='\u{2069}').contains(&c)
    };
    exec.replace(turns, "")
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// What a row says under the name: nothing while the app opens; off, whose
/// doing that is — a command from another computer waits for a yes, and says
/// what it would run.
fn why_off(on: bool, held: bool, exec: Option<&Val>) -> String {
    match (on, held) {
        (true, _) => String::new(),
        (false, true) => format!(
            "Added on another computer. Runs: {}",
            one_line(&js::string_of(exec))
        ),
        (false, false) => "Won't open at sign-in".into(),
    }
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let action = page_action(cx, "Add app", add_button("Add app…", m(Msg::ShowAdd)));
    let g = if st.apps.is_empty() {
        group("Apps").first(true).block(empty(
            "rocket",
            "Nothing starts by itself",
            "Add an app to open it every time you sign in.",
            Some(add_button("Add app…", m(Msg::ShowAdd)).into()),
        ))
    } else {
        let mut g = group("Apps")
            .first(true)
            .desc("Changes apply the next time you sign in.");
        for (i, a) in st.apps.iter().enumerate() {
            let name = js::string_of(a.get("name"));
            let on = !a
                .get("enabled")
                .is_some_and(|e| e.strict_eq(&Val::Bool(false)));
            let held = js::truthy_of(a.get("held"));
            g = g.row(
                row_of(name.clone())
                    .sub(why_off(on, held, a.get("exec")))
                    .one_line(held)
                    .trail(switch(on).on_toggle(move |_| m(Msg::Toggle(i))))
                    .trail(danger_x(format!("Remove {name}"), m(Msg::Remove(i)))),
            );
        }
        g
    };
    page(
        cx,
        "Startup apps",
        "Apps that open by themselves every time you sign in.",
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
        .enumerate()
        .map(|(i, a)| {
            Pick::new(name_of(a), m(Msg::Pick(i)))
                .trail(a.get("comment").and_then(Value::as_str).unwrap_or_default())
        })
        .collect();
    let list = pick_list(
        &st.query,
        "Search apps",
        "Every app already opens at sign-in.",
        items,
        |q| m(Msg::Query(q)),
        m(Msg::Query(String::new())),
    );
    Layers {
        sheet: Some(sheet("Add an app").push(list).on_close(m(Msg::CloseAdd))),
        dialog: None,
    }
}

pub fn subscription(_st: &State, _cx: &Cx) -> Subscription<Message> {
    Subscription::none()
}

/// The two apps of the `startup` scene (mock-shots.sh), as the file holds
/// them.
fn scene_file() -> String {
    let app = |name: &str, on: bool| {
        serde_json::json!({ "name": name, "exec": name.to_lowercase(),
            "icon": name.to_lowercase(), "enabled": on })
    };
    serde_json::json!({ "apps": [app("Helium", true), app("kitty", false)] }).to_string()
}

/// The reference scenes: the two apps (the demo answers no file, so the
/// scene sets them as the page would have read them), the sheet, a query.
pub fn scene(st: &mut State, _cx: &mut Cx, scene: &str) -> Task<Message> {
    match scene {
        "startup-add" => st.show_add = true,
        "startup-add-nomatch" => {
            st.show_add = true;
            st.query = "zzqx".into();
        }
        _ => {}
    }
    Task::none()
}

/// dev-mock.html's answers this page owns (None: not this page's command).
pub fn demo(
    _d: &crate::demo::Demo,
    cmd: &str,
    _args: &serde_json::Value,
) -> Option<Result<serde_json::Value, String>> {
    let _ = cmd;
    None
}

/// What a `--shot` scene changes in the demo's answers for this page: the
/// file the page reads.
pub fn demo_scene(d: &mut crate::demo::Demo, scene: &str) {
    if scene == "startup" {
        d.file(FILE, scene_file());
    }
}
