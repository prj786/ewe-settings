//! Keyboard shortcuts (Shortcuts.svelte): every key the desktop knows, read
//! from ewe's `hypr/SHORTCUTS.md` — one group per `## ` heading, a row per
//! table line with its keys as Kbd caps. A heading or row that names a plugin
//! (`ewe.screenshot`, `ewe.cast` …) shows only while that plugin is on, so the
//! page never lists a key that does nothing. Read-only.

use ewe::prelude::*;
use ewe::widget::kbd;
use settings_core::hypr::shortcuts::{Line, shortcuts_model};

use super::startup::kit::empty;
use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{Addons, Cx, Ran};
use crate::parts::{group, page, row_of};

/// The file the page reads.
pub const FILE: &str = "hypr/SHORTCUTS.md";

#[derive(Default)]
pub struct State {
    /// `shortcutsModel(SHORTCUTS.md)`.
    pub rows: Vec<Line>,
    /// The file was read (or could not be).
    pub loaded: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Ran(Box<Ran<Vec<Line>>>),
    Addons(Result<serde_json::Value, String>),
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Shortcuts(msg))
}

pub fn open(_st: &mut State, cx: &mut Cx) -> Task<Message> {
    // loadAddons() beside the read, as the page's onMount did
    let api = cx.api.clone();
    let addons = Task::perform(async move { api.addons_state(Some(false)).await }, |r| {
        m(Msg::Addons(r))
    });
    let read = crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
        // a missing file is no rows (the empty state)
        out.data = Some(
            api.read_config(FILE.into())
                .await
                .map(|md| shortcuts_model(&md))
                .unwrap_or_default(),
        );
    });
    Task::batch([addons, read])
}

/// The page's `addons` store took `ewe-plugin list` (as App.svelte's).
pub fn take_addons(cx: &mut Cx, r: Result<serde_json::Value, String>) {
    cx.addons.loaded = true;
    match r {
        Ok(v) => cx.addons.state = v,
        // no answer at all: behave like an old ewe, hide nothing
        Err(_) => {
            cx.addons = Addons {
                loaded: true,
                ..Default::default()
            }
        }
    }
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Ran(mut r) => {
            cx.landed(&mut r);
            st.rows = r.data.take().unwrap_or_default();
            st.loaded = true;
            Task::none()
        }
        Msg::Addons(r) => {
            take_addons(cx, r);
            Task::none()
        }
    }
}

fn is_word(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `pluginOf(text)`: the first `\b(ewe\.[a-z][a-z0-9_-]*)\b` in it, "" for none.
pub fn plugin_of(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    for start in 0..chars.len() {
        if !chars[start..].starts_with(&['e', 'w', 'e', '.'])
            || is_word(start.checked_sub(1).map(|i| chars[i]))
            || !chars.get(start + 4).is_some_and(char::is_ascii_lowercase)
        {
            continue;
        }
        let mut end = start + 5;
        while chars
            .get(end)
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_' || *c == '-')
        {
            end += 1;
        }
        // the greedy run gives back characters until a word boundary follows
        while end > start + 4 {
            if is_word(Some(chars[end - 1])) != is_word(chars.get(end).copied()) {
                return chars[start..end].iter().collect();
            }
            end -= 1;
        }
    }
    String::new()
}

/// `live(text)`: names no plugin, or one that is on.
fn live(text: &str, addons: &Addons) -> bool {
    let p = plugin_of(text);
    p.is_empty() || addons.has(&p)
}

/// SHORTCUTS.md's flat lines grouped for the page (a group per heading, the
/// rows before the first heading in an untitled one), the plugins' rows only
/// while those plugins are on (once the plugins are known).
pub fn groups<'a>(rows: &'a [Line], addons: &Addons) -> Vec<(&'a str, Vec<&'a Line>)> {
    let mut acc: Vec<(&'a str, Vec<&'a Line>)> = Vec::new();
    for r in rows {
        if r.h || acc.is_empty() {
            acc.push((if r.h { r.a.as_str() } else { "" }, Vec::new()));
        }
        if !r.h {
            acc.last_mut().expect("a group").1.push(r);
        }
    }
    acc.into_iter()
        .filter(|(t, _)| !addons.loaded || live(t, addons))
        .map(|(t, rs)| {
            let rs = if addons.loaded {
                rs.into_iter().filter(|r| live(&r.b, addons)).collect()
            } else {
                rs
            };
            (t, rs)
        })
        .filter(|(_, rs)| !rs.is_empty())
        .collect()
}

/// `"Super + Shift + W"` → its keys (`split(/\s*\+\s*/)`, empty ones out).
pub fn keys(a: &str) -> Vec<String> {
    let parts: Vec<&str> = a.split('+').collect();
    let last = parts.len().saturating_sub(1);
    parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let mut p: &str = p;
            if i > 0 {
                p = p.trim_start_matches(settings_core::js::is_space);
            }
            if i < last {
                p = p.trim_end_matches(settings_core::js::is_space);
            }
            p.to_string()
        })
        .filter(|p| !p.is_empty())
        .collect()
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let mut blocks: Vec<Element<'a, Message>> = Vec::new();
    if !st.loaded {
        blocks.push(
            group("Shortcuts")
                .first(true)
                .row(row_of("").sub("Reading the shortcuts…"))
                .view(cx),
        );
    } else if st.rows.is_empty() {
        blocks.push(
            group("Shortcuts")
                .first(true)
                .block(empty(
                    "command",
                    "No shortcuts to show",
                    "The list of shortcuts is missing from this computer. Updating ewe brings it back.",
                    None,
                ))
                .view(cx),
        );
    }
    for (title, rows) in groups(&st.rows, &cx.addons) {
        let first = blocks.is_empty();
        let mut g = group(if title.is_empty() { "Shortcuts" } else { title }).first(first);
        for r in rows {
            g = g.row(row_of(r.b.clone()).trail(kbd(keys(&r.a))));
        }
        blocks.push(g.view(cx));
    }
    page(
        cx,
        "Keyboard shortcuts",
        "Every shortcut the desktop knows. They're always there, never required.",
        None,
        blocks,
    )
}

pub fn layers<'a>(_st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    Layers::default()
}

pub fn subscription(_st: &State, _cx: &Cx) -> Subscription<Message> {
    Subscription::none()
}

/// dev-mock.html's SHORTCUTS.md: two groups.
pub const MOCK_MD: &str = "## Windows\n| Super + Q | Close the window |\n| Super + F | Fullscreen |\n## Workspaces\n| Super + 1 … 9 | Go to a workspace |\n| Super + Shift + 1 … 9 | Move the window there |";

/// ewe's real SHORTCUTS.md (the ref's `.dev-mock/SHORTCUTS.md`).
pub const REAL_MD: &str = include_str!("../../demo/SHORTCUTS.md");

/// The reference scenes: the demo's file (the demo answers none, so the
/// scene sets what the page would have read), ewe's real one, none.
pub fn scene(st: &mut State, _cx: &mut Cx, scene: &str) -> Task<Message> {
    st.loaded = true;
    match scene {
        "shortcuts" => st.rows = shortcuts_model(MOCK_MD),
        "shortcuts-full" => st.rows = shortcuts_model(REAL_MD),
        "shortcuts-full-end" => {
            st.rows = shortcuts_model(REAL_MD);
            return Task::done(Message::Nothing).chain(crate::demo::scroll_end());
        }
        "shortcuts-empty" => st.rows.clear(),
        _ => {}
    }
    Task::none()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_names_are_found_at_word_edges() {
        assert_eq!(plugin_of("Screenshot (`ewe.screenshot`)"), "ewe.screenshot");
        assert_eq!(plugin_of("the ewe.cast- plugin"), "ewe.cast");
        assert_eq!(plugin_of("ewe.c"), "ewe.c");
        assert_eq!(plugin_of("newe.cast"), "");
        assert_eq!(plugin_of("ewe.Cast"), "");
        assert_eq!(plugin_of("ewe.<id> and ewe.media"), "ewe.media");
        assert_eq!(plugin_of("plain"), "");
    }

    #[test]
    fn keys_split_on_plus() {
        assert_eq!(keys("Super + Shift + 1 … 9"), ["Super", "Shift", "1 … 9"]);
        assert_eq!(
            keys("Super + Return / Ctrl + Alt + T"),
            ["Super", "Return / Ctrl", "Alt", "T"]
        );
        assert_eq!(keys("Super +  + x"), ["Super", "x"]);
        assert_eq!(keys("Print"), ["Print"]);
    }

    #[test]
    fn the_real_file_hides_plugins_that_are_off() {
        let rows = shortcuts_model(REAL_MD);
        let on = Addons {
            loaded: true,
            state: serde_json::json!({ "legacy": false, "installed": { "ewe.clipboard": true } }),
        };
        let gs = groups(&rows, &on);
        assert!(gs.len() > 3);
        assert!(
            gs.iter()
                .flat_map(|(_, r)| r)
                .all(|r| !r.b.contains("ewe.screenshot"))
        );
        // before the plugins are known nothing is hidden
        let all = groups(&rows, &Addons::default());
        assert!(
            all.iter().map(|(_, r)| r.len()).sum::<usize>()
                > gs.iter().map(|(_, r)| r.len()).sum::<usize>()
        );
    }
}
