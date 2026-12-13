//! Keyboard and mouse → Typing in other languages (TypingLanguages.svelte):
//! Chinese, Japanese, Korean, Vietnamese, Indic and more through fcitx5,
//! installed only when someone adds a language. ewe-ime owns the rest
//! (`[desktop.ime]` in ewe.conf, fcitx5's setup, the session); this asks it,
//! and installs packages through the one `install_packages` command (one
//! password prompt).

use ewe::prelude::*;
use ewe::theme::Text as TextClass;
use ewe::widget::{Sheet, button, icon_button, sheet, spinner};
use serde_json::{Value, json};
use settings_core::flow::Tone as Said;
use settings_core::js;

use super::code_badge;
use super::{Msg as PageMsg, m as page_m};
use crate::app::Message;
use crate::cx::{Cx, Ran};
use crate::parts::{
    self, Pick, alert, group, lead_row, pick_field_id, pick_list, row_of, toggle_row,
};

#[derive(Default)]
pub struct Ime {
    /// `ewe-ime status` (None: still reading).
    pub st: Option<Value>,
    /// An ewe without ewe-ime: the group is not shown.
    pub unavailable: String,
    /// The language being installed or changed ("*": all of them).
    pub busy: String,
    pub show_add: bool,
    pub query: String,
    /// What each language downloads on this computer (`{id: bytes | null}`),
    /// None until `ewe-ime sizes` answers.
    pub sizes: Option<Value>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// `refresh()`'s answer.
    Status(Result<Value, String>),
    OpenAdd,
    CloseAdd,
    Query(String),
    Sizes(Value),
    Add(Value),
    InstallMissing,
    Remove(String, String),
    SetOn(bool),
    Configure,
    /// A change is back: the new status (if it brought one), whether the
    /// download sizes are stale now, whether to read the status again.
    Done(Box<Ran<Done>>),
}

#[derive(Debug, Clone, Default)]
pub struct Done {
    pub st: Option<Value>,
    pub stale_sizes: bool,
    pub refresh: bool,
}

fn m(msg: Msg) -> Message {
    page_m(PageMsg::Ime(msg))
}

/// `refresh()`: `ewe-ime status`.
pub fn refresh(cx: &Cx) -> Task<Message> {
    let api = cx.api.clone();
    Task::perform(async move { api.ime(vec!["status".into()]).await }, |r| {
        m(Msg::Status(r))
    })
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|x| Value::as_str(x).unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn text_of(v: &Value, k: &str) -> String {
    v.get(k)
        .map(|x| js::string_of(Some(&js::Val::from_value(x))))
        .unwrap_or_default()
}

fn truthy(v: &Value, k: &str) -> bool {
    js::truthy_of(v.get(k).map(js::Val::from_value).as_ref())
}

pub fn update(ime: &mut Ime, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Status(r) => {
            match r {
                Ok(st) => {
                    ime.st = Some(st);
                    ime.unavailable.clear();
                }
                Err(e) => ime.unavailable = e,
            }
            Task::none()
        }
        Msg::OpenAdd => {
            ime.query.clear();
            ime.show_add = true;
            let focus = ewe::focus::to(pick_field_id());
            if ime.sizes.is_some() {
                return focus;
            }
            let api = cx.api.clone();
            let sizes = Task::perform(async move { api.ime(vec!["sizes".into()]).await }, |r| {
                m(Msg::Sizes(match r {
                    Ok(v) => match v.get("sizes") {
                        Some(s) if js::Val::from_value(s).truthy() => s.clone(),
                        _ => json!({}),
                    },
                    Err(_) => json!({}),
                }))
            });
            Task::batch([focus, sizes])
        }
        Msg::CloseAdd => {
            ime.show_add = false;
            ime.query.clear();
            Task::none()
        }
        Msg::Query(q) => {
            ime.query = q;
            Task::none()
        }
        Msg::Sizes(s) => {
            ime.sizes = Some(s);
            Task::none()
        }
        Msg::Add(c) => {
            ime.show_add = false;
            ime.query.clear();
            ime.busy = text_of(&c, "id");
            let id = ime.busy.clone();
            let language = text_of(&c, "language");
            let packages = strs(&c["packages"]);
            if !packages.is_empty() {
                cx.say(
                    format!("Installing **{language}**… ewe asks for your password once."),
                    Said::Info,
                );
            }
            crate::job!(cx, |r| m(Msg::Done(Box::new(r))), |api, st, fx, out| {
                let mut done = Done {
                    refresh: true,
                    ..Done::default()
                };
                let r: Result<(), String> = async {
                    if !packages.is_empty() {
                        api.install_packages(packages).await?;
                    }
                    done.st = Some(api.ime(vec!["add".into(), id]).await?);
                    done.stale_sizes = true;
                    fx.applied(format!("{language} added. Ctrl+Space switches to it."));
                    Ok(())
                }
                .await;
                if let Err(e) = r {
                    fx.error(e);
                }
                out.data = Some(done);
            })
        }
        Msg::InstallMissing => {
            ime.busy = "*".into();
            let missing = ime
                .st
                .as_ref()
                .map(|s| strs(&s["missing"]))
                .unwrap_or_default();
            cx.say("Installing… ewe asks for your password once.", Said::Info);
            crate::job!(cx, |r| m(Msg::Done(Box::new(r))), |api, st, fx, out| {
                let mut done = Done {
                    refresh: true,
                    ..Done::default()
                };
                let r: Result<(), String> = async {
                    api.install_packages(missing).await?;
                    api.ime(vec!["apply".into()]).await?;
                    done.st = Some(api.ime(vec!["status".into()]).await?);
                    fx.applied("Installed");
                    Ok(())
                }
                .await;
                if let Err(e) = r {
                    fx.error(e);
                }
                out.data = Some(done);
            })
        }
        Msg::Remove(id, language) => {
            ime.busy = id.clone();
            crate::job!(cx, |r| m(Msg::Done(Box::new(r))), |api, st, fx, out| {
                let mut done = Done::default();
                match api.ime(vec!["remove".into(), id]).await {
                    Ok(r) => {
                        let note = r.get("note").map(js::Val::from_value);
                        match note {
                            Some(n) if n.truthy() => fx.toast(n.to_js_string(), Said::Info),
                            _ => fx.applied(format!("{language} removed")),
                        }
                        done.st = Some(r);
                    }
                    Err(e) => fx.error(e),
                }
                out.data = Some(done);
            })
        }
        Msg::SetOn(on) => {
            ime.busy = "*".into();
            let verb = if on { "enable" } else { "disable" };
            crate::job!(cx, |r| m(Msg::Done(Box::new(r))), |api, st, fx, out| {
                let mut done = Done::default();
                match api.ime(vec![verb.into()]).await {
                    Ok(s) => done.st = Some(s),
                    Err(e) => fx.error(e),
                }
                out.data = Some(done);
            })
        }
        Msg::Configure => crate::job!(cx, |r| m(Msg::Done(Box::new(r))), |api, st, fx, out| {
            if let Err(e) = api.ime(vec!["configure".into()]).await {
                fx.error(e);
            }
        }),
        Msg::Done(mut r) => {
            cx.landed(&mut r);
            let Some(done) = r.data.take() else {
                return Task::none();
            };
            if let Some(st) = done.st {
                ime.st = Some(st);
            }
            if done.stale_sizes {
                ime.sizes = None;
            }
            ime.busy.clear();
            if done.refresh {
                refresh(cx)
            } else {
                Task::none()
            }
        }
    }
}

/// `sizeText(c, sizes)`: "About 170 MB to download", rounded the way people
/// say sizes.
pub fn size_text(c: &Value, sizes: Option<&Value>) -> String {
    if c["packages"].as_array().is_none_or(Vec::is_empty) {
        return "On this computer".into();
    }
    let Some(sizes) = sizes else {
        return "Working out the download size…".into();
    };
    let b = match sizes.get(text_of(c, "id")) {
        None | Some(Value::Null) => return "Downloads first".into(),
        Some(b) => js::Val::from_value(b).to_number(),
    };
    if b == 0.0 {
        return "On this computer".into();
    }
    let mb = b / 1_048_576.0;
    if mb < 1.0 {
        return "Less than 1 MB to download".into();
    }
    let n = if mb >= 100.0 {
        js::round(mb / 10.0) * 10.0
    } else {
        js::round(mb).max(1.0)
    };
    format!("About {} MB to download", js::num(n))
}

/// The Language options line: whether what you type may go online.
fn options_sub(st: &Value) -> &'static str {
    match st.get("cloud_pinyin") {
        Some(Value::Bool(false)) => {
            "Dictionaries, fuzzy Pinyin and more. Online suggestions are off."
        }
        Some(Value::Bool(true)) => {
            "Dictionaries, fuzzy Pinyin and more. Online suggestions are on."
        }
        _ => "Dictionaries, fuzzy Pinyin and more",
    }
}

/// The languages added (`st.engines`).
fn engines(ime: &Ime) -> Vec<Value> {
    ime.st
        .as_ref()
        .and_then(|s| s["engines"].as_array().cloned())
        .unwrap_or_default()
}

/// The group (none at all on an ewe without ewe-ime).
pub fn view<'a>(ime: &'a Ime, cx: &'a Cx) -> Option<Element<'a, Message>> {
    if !ime.unavailable.is_empty() {
        return None;
    }
    let s = ewe::theme::tokens().size;
    let busy = !ime.busy.is_empty();
    let add = button("Add a language…")
        .icon("plus")
        .size(ControlSize::Sm)
        .on_press_maybe((ime.st.is_some() && !busy).then(|| m(Msg::OpenAdd)));
    let mut g = group("Typing in other languages")
        .desc("Chinese, Japanese, Korean, Vietnamese, Hindi and more.")
        .action(add);
    let Some(st) = ime.st.as_ref() else {
        return Some(g.row(row_of("").sub("Reading…")).view(cx));
    };
    let engines = engines(ime);
    if engines.is_empty() {
        g = g.row(
            row_of("No languages added")
                .sub("Nothing is installed until you add one.")
                .setting("Typing in other languages"),
        );
        return Some(g.view(cx));
    }
    let enabled = truthy(st, "enabled");
    g = g.row(toggle_row(
        "Type in these languages",
        "Ctrl+Space switches to them. Super+Space still changes the layout.",
        enabled,
        busy,
        |v| m(Msg::SetOn(v)),
    ));
    for e in &engines {
        let id = text_of(e, "id");
        let language = text_of(e, "language");
        let native = text_of(e, "native");
        let sub = if !truthy(e, "installed") {
            "Not installed on this computer".to_string()
        } else if ime.busy == id {
            "Working…".to_string()
        } else {
            text_of(e, "method")
        };
        let dim = !enabled;
        // the language, then its own name in `text-muted`, `space-s` after it
        let title_class = if dim {
            TextClass::Disabled
        } else {
            TextClass::Primary
        };
        let mut title = ewe::iced::widget::Row::new()
            .spacing(s.space_s)
            .push(styled(Type::Body, language.clone()).class(title_class));
        if !native.is_empty() {
            title = title.push(styled(Type::Body, native).class(TextClass::Muted));
        }
        let title: Element<'a, Message> = title.into();
        let mut trail: Vec<Element<'a, Message>> = Vec::new();
        if ime.busy == id {
            trail.push(spinner().size(IconSize::Sm).into());
        }
        trail.push(
            icon_button("x", format!("Remove {language}"))
                .size(ControlSize::Sm)
                .on_press_maybe((!busy).then(|| m(Msg::Remove(id.clone(), language.clone()))))
                .into(),
        );
        let mut r = lead_row(code_badge(text_of(e, "glyph"), false), "")
            .title_el(title)
            .sub(sub)
            .wrap(true)
            .dim(dim);
        for t in trail {
            r = r.trail(t);
        }
        g = g.block(r.view());
    }
    if truthy(st, "configtool") && truthy(st, "installed") {
        g = g.row(
            row_of("Language options").sub(options_sub(st)).trail(
                button("Open…")
                    .size(ControlSize::Sm)
                    .on_press(m(Msg::Configure)),
            ),
        );
    }
    let missing_any = engines.iter().any(|e| !truthy(e, "installed"))
        || (!engines.is_empty() && !truthy(st, "installed"));
    if missing_any {
        let desc = if strs(&st["missing"]).is_empty() {
            "Some languages need their part installed."
        } else {
            "This computer got the list from your account. Install the missing parts to type them here."
        };
        let mut install = button("Install").size(ControlSize::Sm);
        if ime.busy == "*" {
            install = install.loading(true);
        }
        let install = install.on_press_maybe((!busy).then(|| m(Msg::InstallMissing)));
        g = g.after(
            alert(
                Tone::Warning,
                Some("Not installed on this computer"),
                Some(desc),
            )
            .action(install),
        );
    } else if truthy(st, "on") && truthy(st, "needs_signout") {
        g = g.after(alert(
            Tone::Info,
            Some("Sign out once for older apps"),
            Some("Most apps can use it now. Apps that were already open pick it up when they restart, and older (X11) apps after you sign out and back in."),
        ));
    }
    Some(g.view(cx))
}

/// The Add a language sheet.
pub fn sheet_of<'a>(ime: &'a Ime) -> Option<Sheet<'a, Message>> {
    if !ime.show_add {
        return None;
    }
    let taken: Vec<String> = engines(ime).iter().map(|e| text_of(e, "id")).collect();
    let q = js::lower(js::trim(&ime.query));
    let catalog = ime
        .st
        .as_ref()
        .and_then(|s| s["catalog"].as_array().cloned())
        .unwrap_or_default();
    let items: Vec<Pick> = catalog
        .into_iter()
        .filter(|c| {
            !taken.contains(&text_of(c, "id"))
                && (q.is_empty()
                    || js::lower(&text_of(c, "language")).contains(&q)
                    || js::lower(&text_of(c, "method")).contains(&q)
                    || js::lower(&text_of(c, "native")).contains(&q))
        })
        .map(|c| {
            Pick::new(
                format!("{} — {}", text_of(&c, "language"), text_of(&c, "method")),
                m(Msg::Add(c.clone())),
            )
            .desc(size_text(&c, ime.sizes.as_ref()))
            .trail(text_of(&c, "native"))
        })
        .collect();
    let list = pick_list(
        &ime.query,
        "Search languages",
        "Nothing to pick from.",
        items,
        |q| m(Msg::Query(q)),
        m(Msg::Query(String::new())),
    );
    Some(
        sheet("Add a language")
            .on_close(m(Msg::CloseAdd))
            .push(list)
            .push(parts::note(
                "A language that is not on this computer yet is downloaded first, with one password prompt. Removing it later leaves its programs installed; Komble can remove them.",
            )),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_the_way_people_say_them() {
        let c = |p: Value| json!({ "id": "x", "packages": p });
        let one = c(json!(["fcitx5-x"]));
        assert_eq!(size_text(&c(json!([])), None), "On this computer");
        assert_eq!(size_text(&one, None), "Working out the download size…");
        assert_eq!(size_text(&one, Some(&json!({}))), "Downloads first");
        assert_eq!(
            size_text(&one, Some(&json!({ "x": null }))),
            "Downloads first"
        );
        assert_eq!(
            size_text(&one, Some(&json!({ "x": 0 }))),
            "On this computer"
        );
        assert_eq!(
            size_text(&one, Some(&json!({ "x": 1000 }))),
            "Less than 1 MB to download"
        );
        assert_eq!(
            size_text(&one, Some(&json!({ "x": 2097152 }))),
            "About 2 MB to download"
        );
        assert_eq!(
            size_text(&one, Some(&json!({ "x": 1572864 }))),
            "About 2 MB to download"
        );
        assert_eq!(
            size_text(&one, Some(&json!({ "x": 173015040 }))),
            "About 170 MB to download"
        );
        assert_eq!(
            size_text(&one, Some(&json!({ "x": 104857600 }))),
            "About 100 MB to download"
        );
    }
}
