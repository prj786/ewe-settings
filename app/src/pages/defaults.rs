//! Default apps (DefaultApps.svelte): which app opens links, mail, text,
//! pictures, videos, music, documents, archives and folders — one row per
//! `APP_CATS` kind, the apps by their own names (their desktop entries), a
//! pick sets the app for every MIME type of the kind (and the default web
//! browser for Browser), then the rows are read again.
//!
//! Reads: `mime_default` + `mime_apps` per kind (in `APP_CATS` order), then
//! `app_names` for every id seen. Write: `set_mime_default`.

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;
use std::time::Duration;

use ewe::prelude::*;
use serde_json::Value;
use settings_core::hypr::apps::{APP_CATS, app_cat};

use super::system::kit::{select_row, value};
use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{Cx, Ran};
use crate::parts::{Choice, group, page, row_of};

/// What the reads brought back.
#[derive(Debug, Clone, Default)]
pub struct Read {
    pub defaults: BTreeMap<&'static str, String>,
    pub choices: BTreeMap<&'static str, Vec<String>>,
    /// `app_names`' answer (None: it failed — the names stay as they were).
    pub names: Option<Value>,
}

#[derive(Default)]
pub struct State {
    /// The kind's key → the desktop id in use ("" for none).
    pub defaults: BTreeMap<&'static str, String>,
    /// The kind's key → the apps that take it.
    pub choices: BTreeMap<&'static str, Vec<String>>,
    /// Desktop id → the app's own name.
    pub names: HashMap<String, String>,
    pub loaded: bool,
    /// The newest read: an older answer never lands over it.
    seq: u64,
    /// A scene holds the page before its answers (`defaults-loading`).
    hold: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Read(u64, Box<Read>),
    /// The kind's key, the desktop id picked.
    Set(&'static str, String),
    Ran(Box<Ran>),
    /// Read again (400 ms after a pick).
    Refresh,
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Defaults(msg))
}

/// `tidy(id)`: an id with no readable entry, tidied as the last resort —
/// "org.gnome.Loupe.desktop" → "Loupe", "kitty-open.desktop" → "Kitty open".
pub fn tidy(id: &str) -> String {
    let bare = id.strip_suffix(".desktop").unwrap_or(id);
    let last = bare
        .rsplit('.')
        .next()
        .filter(|l| !l.is_empty())
        .unwrap_or(bare);
    let mut chars = last.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    // `.replace(/[-_]+/g, " ")` on the rest
    let mut rest = String::new();
    let mut run = false;
    for c in chars {
        if c == '-' || c == '_' {
            if !run {
                rest.push(' ');
            }
            run = true;
        } else {
            rest.push(c);
            run = false;
        }
    }
    format!("{}{rest}", first.to_uppercase())
}

/// `sentence(s)`: "Text Editor" → "Text editor".
pub fn sentence(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(f) => format!("{f}{}", chars.as_str().to_lowercase()),
        None => String::new(),
    }
}

/// The rows' titles, in `APP_CATS` order.
static LABELS: LazyLock<Vec<String>> =
    LazyLock::new(|| APP_CATS.iter().map(|c| sentence(c.key)).collect());

impl State {
    /// `nameOf(id)`: the app's name, else the tidied id.
    pub fn name_of(&self, id: &str) -> String {
        match self.names.get(id) {
            Some(n) if !n.is_empty() => n.clone(),
            _ => tidy(id),
        }
    }

    /// `optionsFor(key)`: the kind's apps (and the one in use), by name — the
    /// id beside the name only to tell two apps of one name apart — sorted
    /// as `localeCompare` sorts them.
    pub fn options_for(&self, key: &str) -> Vec<Choice> {
        let mut ids: Vec<String> = Vec::new();
        let chosen = self.choices.get(key).into_iter().flatten();
        let current = self.defaults.get(key).filter(|d| !d.is_empty());
        for id in chosen.chain(current) {
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        let labels: Vec<String> = ids.iter().map(|id| self.name_of(id)).collect();
        let mut out: Vec<Choice> = ids
            .iter()
            .zip(&labels)
            .map(|(id, label)| {
                let dup = labels.iter().filter(|l| *l == label).count() > 1;
                Choice {
                    value: id.clone(),
                    label: if dup {
                        format!("{label} ({})", tidy(id))
                    } else {
                        label.clone()
                    },
                }
            })
            .collect();
        out.sort_by(|a, b| super::system::intl::compare(&a.label, &b.label));
        out
    }
}

pub fn open(st: &mut State, cx: &mut Cx) -> Task<Message> {
    refresh(st, cx)
}

/// `refresh()`: every kind's default and apps, then their names.
fn refresh(st: &mut State, cx: &Cx) -> Task<Message> {
    st.seq += 1;
    let seq = st.seq;
    let api = cx.api.clone();
    Task::perform(
        async move {
            let mut r = Read::default();
            for c in APP_CATS {
                let d = api.mime_default(c.mime.into()).await.unwrap_or_default();
                let a = api.mime_apps(c.mime.into()).await.unwrap_or_default();
                r.defaults.insert(c.key, d);
                r.choices.insert(c.key, a);
            }
            // the ids in the page's order: the defaults, then every choice
            let mut ids: Vec<String> = Vec::new();
            let all = APP_CATS.iter().filter_map(|c| r.defaults.get(c.key)).chain(
                APP_CATS
                    .iter()
                    .filter_map(|c| r.choices.get(c.key))
                    .flatten(),
            );
            for id in all {
                if !id.is_empty() && !ids.contains(id) {
                    ids.push(id.clone());
                }
            }
            r.names = api.app_names(ids).await.ok();
            r
        },
        move |r| m(Msg::Read(seq, Box::new(r))),
    )
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Read(seq, r) => {
            if seq == st.seq {
                let r = *r;
                st.defaults = r.defaults;
                st.choices = r.choices;
                if let Some(Value::Object(o)) = r.names {
                    for (k, v) in o {
                        if let Some(n) = v.as_str() {
                            st.names.insert(k, n.to_string());
                        }
                    }
                }
                st.loaded = true;
            }
            Task::none()
        }
        Msg::Set(key, id) => {
            let Some(c) = app_cat(key) else {
                return Task::none();
            };
            let mimes: Vec<String> = c.mimes.iter().map(|s| s.to_string()).collect();
            let browser = key == "Browser";
            crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
                api.set_mime_default(id, mimes, browser).await?;
                fx.applied("Applied");
            })
        }
        Msg::Ran(mut r) => {
            cx.landed(&mut r);
            match r.failed {
                Some(e) => {
                    cx.fail(e);
                    Task::none()
                }
                None => crate::app::after(Duration::from_millis(400), m(Msg::Refresh)), // ewe-lint: allow — the page's setTimeout(refresh, 400)
            }
        }
        Msg::Refresh if st.hold => Task::none(),
        Msg::Refresh => refresh(st, cx),
    }
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let mut g = group("Open with")
        .first(cx.shell_up)
        .desc("Every app follows these, and so do links you open from a terminal.");
    for (c, label) in APP_CATS.iter().zip(LABELS.iter()) {
        let label = label.as_str();
        let key = c.key;
        let row = if !st.loaded {
            row_of(label).trail(value("…"))
        } else {
            let opts = st.options_for(key);
            if opts.is_empty() {
                row_of(label).trail(value("None installed"))
            } else {
                let cur = st.defaults.get(key).cloned().unwrap_or_default();
                select_row(label, opts, &cur, false, move |v| m(Msg::Set(key, v)))
            }
        };
        g = g.row(row);
    }
    page(
        cx,
        "Default apps",
        "Which app opens links, mail, text, pictures, videos and folders.",
        None,
        vec![g.view(cx)],
    )
}

pub fn layers<'a>(_st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    Layers::default()
}

pub fn subscription(_st: &State, _cx: &Cx) -> Subscription<Message> {
    Subscription::none()
}

/// The reference scenes: the page as it opens; `defaults-loading` — before
/// xdg-mime answers: the demo cannot hold a command of a page's (its
/// `hangs` is the window's), so the scene drops the answers that came and
/// any to come; `defaults-select` — the Browser list open — no scene can
/// open: iced's pick_list keeps whether it is open to itself.
pub fn scene(st: &mut State, _cx: &mut Cx, scene: &str) -> Task<Message> {
    if scene == "defaults-loading" {
        st.loaded = false;
        st.seq += 1;
        st.hold = true;
    }
    Task::none()
}

/// dev-mock.html's answers: what xdg-mime / gio say, and the names behind
/// the ids.
pub fn demo(_d: &crate::demo::Demo, cmd: &str, args: &Value) -> Option<Result<Value, String>> {
    use serde_json::json;
    let mime = args.get("mime").and_then(Value::as_str).unwrap_or("");
    Some(Ok(match cmd {
        "mime_default" => json!(match mime {
            "x-scheme-handler/https" => "helium.desktop",
            "text/plain" => "dev.zed.Zed.desktop",
            "image/png" => "org.gnome.Loupe.desktop",
            "video/mp4" => "mpv.desktop",
            "inode/directory" => "org.gnome.Nautilus.desktop",
            _ => "",
        }),
        "mime_apps" => match mime {
            "x-scheme-handler/https" => {
                json!(["helium.desktop", "zen.desktop", "kitty-open.desktop"])
            }
            "text/plain" => json!(["dev.zed.Zed.desktop", "org.gnome.TextEditor.desktop"]),
            "image/png" => json!(["org.gnome.Loupe.desktop", "helium.desktop"]),
            "video/mp4" => json!(["mpv.desktop", "vlc.desktop"]),
            "inode/directory" => json!(["org.gnome.Nautilus.desktop"]),
            _ => json!([]),
        },
        "app_names" => {
            let all = [
                ("helium.desktop", "Helium"),
                ("zen.desktop", "Zen Browser"),
                ("kitty-open.desktop", "kitty URL Launcher"),
                ("dev.zed.Zed.desktop", "Zed"),
                ("org.gnome.TextEditor.desktop", "Text Editor"),
                ("org.gnome.Loupe.desktop", "Image Viewer"),
                ("mpv.desktop", "mpv Media Player"),
                ("vlc.desktop", "VLC media player"),
                ("org.gnome.Nautilus.desktop", "Files"),
            ];
            let ids: Vec<&str> = args["ids"]
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let mut o = serde_json::Map::new();
            for (k, v) in all {
                if ids.contains(&k) {
                    o.insert(k.into(), json!(v));
                }
            }
            Value::Object(o)
        }
        "set_mime_default" => Value::Null,
        _ => return None,
    }))
}

/// No changes: `defaults-loading` is set up by [`scene`].
pub fn demo_scene(_d: &mut crate::demo::Demo, _scene: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    // what the page's own functions answer under node for the same inputs
    #[test]
    fn ids_are_tidied_and_kinds_said_in_sentence_case() {
        assert_eq!(tidy("org.gnome.Loupe.desktop"), "Loupe");
        assert_eq!(tidy("kitty-open.desktop"), "Kitty open");
        assert_eq!(tidy("my__odd--app"), "My odd app");
        assert_eq!(tidy("trailing."), "Trailing.");
        assert_eq!(tidy(""), "");
        assert_eq!(sentence("Text Editor"), "Text editor");
        assert_eq!(sentence("Browser"), "Browser");
    }

    #[test]
    fn options_are_names_sorted_and_two_of_one_name_told_apart() {
        let mut st = State::default();
        st.choices.insert(
            "Browser",
            vec![
                "helium.desktop".into(),
                "zen.desktop".into(),
                "kitty-open.desktop".into(),
            ],
        );
        st.defaults.insert("Browser", "helium.desktop".into());
        for (k, v) in [
            ("helium.desktop", "Helium"),
            ("zen.desktop", "Zen Browser"),
            ("kitty-open.desktop", "kitty URL Launcher"),
        ] {
            st.names.insert(k.into(), v.into());
        }
        let labels: Vec<String> = st
            .options_for("Browser")
            .into_iter()
            .map(|c| c.label)
            .collect();
        assert_eq!(labels, ["Helium", "kitty URL Launcher", "Zen Browser"]);
        st.names.insert("zen.desktop".into(), "Helium".into());
        let labels: Vec<String> = st
            .options_for("Browser")
            .into_iter()
            .map(|c| c.label)
            .collect();
        assert_eq!(
            labels,
            ["Helium (Helium)", "Helium (Zen)", "kitty URL Launcher"]
        );
        // the one in use is offered even when the list lacks it
        st.defaults.insert("Mail", "thunderbird.desktop".into());
        assert_eq!(st.options_for("Mail")[0].label, "Thunderbird");
    }
}
