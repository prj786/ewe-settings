//! Language (Language.svelte): the display language (every UTF-8 locale
//! glibc knows; one not generated yet is generated first, behind one polkit
//! prompt), the apps' language packs (Firefox, Thunderbird, LibreOffice —
//! the ones installed), and spell checking (`[desktop.language]` in
//! ewe.conf through ewe-conf: the languages, on or off; a language's
//! dictionary from the official repositories, or Komble for the AUR's).
//!
//! Reads: `locale_info` (then `language_packs` for it), `spell_info`.
//! Writes: `set_locale`, `install_packages` (pkexec pacman, an allow-list),
//! `set_conf desktop.language.{spellcheck,check_spelling}`, `komble_search`
//! — never outside the demo in tests and shots.

use ewe::prelude::*;
use ewe::theme::Text as TextClass;
use ewe::widget::{Sheet, badge, button, icon_button, sheet};
use serde_json::{Value, json};
use settings_core::flow::Tone as Said;

use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{Cx, Ran};
use crate::parts::{Pick, group, note, page, pick_field_id, pick_list, row_of, toggle_row, words};

/// A row of one of the page's pick lists, before it is drawn: what it
/// picks (`id`), its words, whether it is the one in use.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub trail: String,
    pub selected: bool,
}

impl Item {
    /// The pick list's row, sending `on(id)` (nothing while `busy`).
    pub fn pick(self, busy: bool, on: impl Fn(String) -> Message) -> Pick {
        Pick::new(self.title, on(self.id))
            .trail(self.trail)
            .selected(self.selected)
            .busy(busy)
    }
}

/// A display language (`locale_info().choices`).
#[derive(Debug, Clone, PartialEq)]
pub struct Lang {
    pub code: String,
    pub label: String,
    pub generated: bool,
}

/// A spelling language (`spell_info().chosen` / `.available`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dict {
    pub code: String,
    pub label: String,
    /// "installed" | "repo" | "aur" | "missing"
    pub state: String,
    /// "repo" | "aur" | ""
    pub source: String,
    pub package: String,
}

impl Dict {
    fn from(v: &Value) -> Dict {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        Dict {
            code: s("code"),
            label: s("label"),
            state: s("state"),
            source: s("source"),
            package: s("package"),
        }
    }
}

#[derive(Default)]
pub struct State {
    /// `locale_info`: `{ current, currentLabel, generated, choices }`.
    pub loc: Option<Value>,
    pub lang_query: String,
    pub show_lang: bool,
    pub lang_busy: bool,
    /// `language_packs`: `{ locale, label, packs: [{ app, package, installed }] }`.
    pub packs: Option<Value>,
    pub packs_busy: bool,
    /// `spell_info`: `{ enabled, auto, confAvailable, chosen, available, … }`.
    pub spell: Option<Value>,
    pub spell_busy: bool,
    /// A spelling language being added (its save is out).
    pub adding: bool,
    pub show_add: bool,
    pub add_query: String,
    loc_seq: u64,
    spell_seq: u64,
    packs_seq: u64,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Locale(u64, Result<Value, String>),
    Packs(u64, Option<Value>),
    Spell(u64, Result<Value, String>),
    OpenLang,
    CloseLang,
    LangQuery(String),
    PickLang(String),
    LangSet(Box<Ran>),
    /// Install these packs (one, or every missing one).
    InstallPacks(Vec<String>),
    PacksDone(Box<Ran<Value>>),
    SpellOn(bool),
    /// Remove a spelling language (its code).
    Remove(String),
    /// Download / Open Komble for a chosen language (its code).
    GetDictionary(String),
    OpenAdd,
    CloseAdd,
    AddQuery(String),
    /// A language picked in "Add a spelling language" (its code).
    Add(String),
    /// A spelling write came back: read the spelling again (and ask Komble
    /// for a language only the AUR has a dictionary for).
    SpellDone(Box<Ran<Value>>),
    /// Komble answered `komble_search`.
    Komble(String, Result<bool, String>),
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Language(msg))
}

/// Chromium's spelling languages (Electron 44's
/// `availableSpellCheckerLanguages`): ewe Browser checks a chosen language
/// only when it is one of these.
const BROWSER: &[&str] = &[
    "af", "bg", "ca", "cs", "cy", "da", "de", "el", "en", "en-AU", "en-CA", "en-GB", "en-US", "es",
    "es-419", "es-AR", "es-ES", "es-MX", "es-US", "et", "fa", "fo", "fr", "he", "hi", "hr", "hu",
    "hy", "id", "it", "ko", "lt", "lv", "nb", "nl", "pl", "pt", "pt-BR", "pt-PT", "ro", "ru", "sh",
    "sk", "sl", "sq", "sr", "sv", "ta", "tg", "tr", "uk", "vi",
];

/// `inBrowser(code)`: "en_US" → en-US is there; "ka_GE" → no.
pub fn in_browser(code: &str) -> bool {
    let tag = code.split('-').next().unwrap_or("").replacen('_', "-", 1);
    let lang = tag.split('-').next().unwrap_or("");
    BROWSER.contains(&tag.as_str()) || BROWSER.contains(&lang)
}

/// `rowSub(d)`: why a chosen language is not ready, and whether ewe Browser
/// checks it.
pub fn row_sub(d: &Dict) -> String {
    let mut parts: Vec<&str> = Vec::new();
    if d.state == "missing" {
        parts.push(match d.source.as_str() {
            "repo" => "Dictionary not on this computer",
            "aur" => "Its dictionary is in Komble",
            _ => "No dictionary for it yet",
        });
    }
    if !in_browser(&d.code) {
        parts.push("Not in ewe Browser yet");
    }
    parts.join(" · ")
}

fn str_of<'v>(v: &'v Value, k: &str) -> &'v str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

fn matches(q: &str, label: &str, code: &str) -> bool {
    q.is_empty() || label.to_lowercase().contains(q) || code.to_lowercase().contains(q)
}

impl State {
    fn chosen(&self) -> Vec<Dict> {
        self.spell
            .as_ref()
            .and_then(|s| s["chosen"].as_array())
            .map(|a| a.iter().map(Dict::from).collect())
            .unwrap_or_default()
    }

    fn available(&self) -> Vec<Dict> {
        self.spell
            .as_ref()
            .and_then(|s| s["available"].as_array())
            .map(|a| a.iter().map(Dict::from).collect())
            .unwrap_or_default()
    }

    fn langs(&self) -> Vec<Lang> {
        self.loc
            .as_ref()
            .and_then(|l| l["choices"].as_array())
            .map(|a| {
                a.iter()
                    .map(|c| Lang {
                        code: str_of(c, "code").into(),
                        label: str_of(c, "label").into(),
                        generated: c["generated"].as_bool().unwrap_or(false),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn current(&self) -> &str {
        self.loc.as_ref().map_or("", |l| str_of(l, "current"))
    }

    /// The Display language sheet's rows: the query's, at most 60.
    pub fn lang_items(&self) -> Vec<Item> {
        let q = self.lang_query.trim().to_lowercase();
        let cur = self.current().to_string();
        self.langs()
            .into_iter()
            .filter(|c| matches(&q, &c.label, &c.code))
            .take(60)
            .map(|c| Item {
                selected: c.code == cur,
                trail: if c.generated { "" } else { "Needs setup" }.into(),
                id: c.code,
                title: c.label,
            })
            .collect()
    }

    /// `addItems`: the dictionaries the query finds, at most 80.
    pub fn add_items(&self) -> Vec<Item> {
        let q = self.add_query.trim().to_lowercase();
        self.available()
            .into_iter()
            .filter(|d| matches(&q, &d.label, &d.code))
            .take(80)
            .map(|d| Item {
                trail: match d.state.as_str() {
                    "installed" => "Ready",
                    "repo" => "Download",
                    _ => "In Komble",
                }
                .into(),
                id: d.code,
                title: d.label,
                selected: false,
            })
            .collect()
    }

    fn missing_packs(&self) -> Vec<Value> {
        self.packs
            .as_ref()
            .and_then(|p| p["packs"].as_array())
            .map(|a| {
                a.iter()
                    .filter(|p| p["installed"].as_bool() != Some(true))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn read_locale(st: &mut State, cx: &Cx) -> Task<Message> {
    st.loc_seq += 1;
    let seq = st.loc_seq;
    let api = cx.api.clone();
    Task::perform(async move { api.locale_info().await }, move |r| {
        m(Msg::Locale(seq, r))
    })
}

fn read_packs(st: &mut State, cx: &Cx) -> Task<Message> {
    let cur = st.current().to_string();
    if cur.is_empty() {
        return Task::none();
    }
    st.packs_seq += 1;
    let seq = st.packs_seq;
    let api = cx.api.clone();
    Task::perform(
        async move { api.language_packs(cur).await.ok() },
        move |r| m(Msg::Packs(seq, r)),
    )
}

fn read_spell(st: &mut State, cx: &Cx) -> Task<Message> {
    st.spell_seq += 1;
    let seq = st.spell_seq;
    let api = cx.api.clone();
    Task::perform(async move { api.spell_info().await }, move |r| {
        m(Msg::Spell(seq, r))
    })
}

pub fn open(st: &mut State, cx: &mut Cx) -> Task<Message> {
    let loc = read_locale(st, cx);
    let spell = read_spell(st, cx);
    Task::batch([loc, spell])
}

/// `install(names, what)`: "Installing …" now, then whether it was.
fn installed_words(res: &Value, what: &str) -> String {
    let n = res["installed"].as_array().map_or(0, Vec::len);
    if n > 0 {
        format!("{what} installed")
    } else {
        format!("{what} was already installed")
    }
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Locale(seq, r) => {
            if seq != st.loc_seq {
                return Task::none();
            }
            match r {
                Ok(v) => {
                    st.loc = Some(v);
                    read_packs(st, cx)
                }
                Err(e) => {
                    cx.fail(e);
                    Task::none()
                }
            }
        }
        Msg::Packs(seq, p) => {
            if seq == st.packs_seq {
                st.packs = p;
            }
            Task::none()
        }
        Msg::Spell(seq, r) => {
            if seq == st.spell_seq {
                match r {
                    Ok(v) => st.spell = Some(v),
                    Err(e) => cx.fail(e),
                }
            }
            Task::none()
        }
        Msg::OpenLang => {
            st.lang_query.clear();
            st.show_lang = true;
            ewe::focus::to(pick_field_id())
        }
        Msg::CloseLang => {
            st.show_lang = false;
            st.lang_query.clear();
            Task::none()
        }
        Msg::LangQuery(q) => {
            st.lang_query = q;
            Task::none()
        }
        Msg::PickLang(code) => {
            if st.lang_busy || code == st.current() {
                return Task::none();
            }
            let Some(c) = st.langs().into_iter().find(|c| c.code == code) else {
                return Task::none();
            };
            st.lang_busy = true;
            if !c.generated {
                cx.say(format!("Preparing {}…", c.label), Said::Success);
            }
            crate::job!(cx, |r| m(Msg::LangSet(Box::new(r))), |api, st, fx, out| {
                api.set_locale(c.code.clone()).await?;
                fx.applied(format!("Language set to {}", c.label));
            })
        }
        Msg::LangSet(mut r) => {
            st.lang_busy = false;
            cx.landed(&mut r);
            if let Some(e) = r.failed {
                cx.fail(e);
                return Task::none();
            }
            st.show_lang = false;
            st.lang_query.clear();
            // the language, its packs, then the spelling (it follows the language)
            let loc = read_locale(st, cx);
            let spell = read_spell(st, cx);
            Task::batch([loc, spell])
        }
        Msg::InstallPacks(names) => {
            if st.packs_busy || names.is_empty() {
                return Task::none();
            }
            let label = st
                .packs
                .as_ref()
                .map_or("", |p| str_of(p, "label"))
                .to_string();
            let what = if names.len() == 1 {
                let app = st
                    .packs
                    .as_ref()
                    .and_then(|p| p["packs"].as_array())
                    .and_then(|a| a.iter().find(|p| str_of(p, "package") == names[0]))
                    .map_or(String::new(), |p| str_of(p, "app").to_string());
                format!("{app} in {label}")
            } else {
                format!("Language packs for {label}")
            };
            st.packs_busy = true;
            cx.say(format!("Installing {what}…"), Said::Success);
            crate::job!(
                cx,
                |r| m(Msg::PacksDone(Box::new(r))),
                |api, st, fx, out| {
                    let res = api.install_packages(names).await?;
                    fx.applied(installed_words(&res, &what));
                }
            )
        }
        Msg::PacksDone(mut r) => {
            st.packs_busy = false;
            cx.landed(&mut r);
            if let Some(e) = r.failed {
                cx.fail(e);
                return Task::none();
            }
            let packs = read_packs(st, cx);
            let spell = read_spell(st, cx);
            Task::batch([packs, spell])
        }
        Msg::SpellOn(on) => crate::job!(
            cx,
            |r| m(Msg::SpellDone(Box::new(r))),
            |api, st, fx, out| {
                api.set_conf("desktop.language.check_spelling".into(), json!(on))
                    .await?;
                fx.applied(if on {
                    "Spell checking on"
                } else {
                    "Spell checking off"
                });
            }
        ),
        Msg::Remove(code) => {
            let list: Vec<String> = st
                .chosen()
                .into_iter()
                .map(|c| c.code)
                .filter(|c| *c != code)
                .collect();
            if list.is_empty() {
                return Task::none();
            }
            save_chosen(cx, list, None)
        }
        Msg::GetDictionary(code) => {
            let Some(d) = st.chosen().into_iter().find(|d| d.code == code) else {
                return Task::none();
            };
            get_dictionary(st, cx, d)
        }
        Msg::OpenAdd => {
            st.add_query.clear();
            st.show_add = true;
            ewe::focus::to(pick_field_id())
        }
        Msg::CloseAdd => {
            st.show_add = false;
            st.add_query.clear();
            Task::none()
        }
        Msg::AddQuery(q) => {
            st.add_query = q;
            Task::none()
        }
        Msg::Add(code) => {
            if st.spell_busy || st.adding {
                return Task::none();
            }
            let Some(d) = st.available().into_iter().find(|d| d.code == code) else {
                return Task::none();
            };
            st.show_add = false;
            st.add_query.clear();
            let mut list: Vec<String> = st
                .chosen()
                .into_iter()
                .map(|c| c.code)
                .filter(|c| *c != d.code)
                .collect();
            list.push(d.code.clone());
            let repo = d.state == "repo";
            if repo {
                st.spell_busy = true;
                cx.say(format!("Installing {} spelling…", d.label), Said::Success);
            }
            // a dictionary only the AUR has: Komble is asked after the save
            let then_komble = (d.state == "aur").then(|| d.clone());
            // a second Add waits for this one's save
            st.adding = true;
            crate::job!(
                cx,
                |r| m(Msg::SpellDone(Box::new(r))),
                |api, st, fx, out| {
                    if repo {
                        let res = api.install_packages(vec![d.package.clone()]).await?;
                        fx.applied(installed_words(&res, &format!("{} spelling", d.label)));
                    }
                    // Komble is asked whether the save goes through or not
                    // (saveChosen kept its error to itself)
                    if let Some(k) = then_komble {
                        out.data = Some(json!({ "komble": k.code }));
                    }
                    api.set_conf("desktop.language.spellcheck".into(), json!(list))
                        .await?;
                    fx.applied(format!("{} added", d.label));
                }
            )
        }
        Msg::SpellDone(mut r) => {
            st.spell_busy = false;
            st.adding = false;
            cx.landed(&mut r);
            let mut tasks = Vec::new();
            match r.failed.take() {
                Some(e) => cx.fail(e),
                None => tasks.push(read_spell(st, cx)),
            }
            if let Some(code) = r
                .data
                .as_ref()
                .and_then(|d| d["komble"].as_str())
                .map(String::from)
                && let Some(d) = st.available().into_iter().find(|d| d.code == code)
            {
                tasks.push(get_dictionary(st, cx, d));
            }
            Task::batch(tasks)
        }
        Msg::Komble(label, r) => {
            match r {
                Ok(true) => cx.say(format!("Komble is looking for {label}"), Said::Success),
                Ok(false) => cx.fail("Komble is not installed."),
                Err(e) => cx.fail(e),
            }
            Task::none()
        }
    }
}

/// `saveChosen(list, msg)`: the languages through ewe-conf, then read again.
fn save_chosen(cx: &Cx, list: Vec<String>, said: Option<String>) -> Task<Message> {
    crate::job!(
        cx,
        |r| m(Msg::SpellDone(Box::new(r))),
        |api, st, fx, out| {
            api.set_conf("desktop.language.spellcheck".into(), json!(list))
                .await?;
            if let Some(s) = said {
                fx.applied(s);
            }
        }
    )
}

/// `getDictionary(d)`: Komble for the AUR's, else installed from the
/// repositories (one password prompt).
fn get_dictionary(st: &mut State, cx: &mut Cx, d: Dict) -> Task<Message> {
    if st.spell_busy || d.package.is_empty() {
        return Task::none();
    }
    if d.source == "aur" || d.state == "aur" {
        let api = cx.api.clone();
        let label = d.label.clone();
        return Task::perform(
            async move { api.komble_search(d.package).await },
            move |r| m(Msg::Komble(label.clone(), r)),
        );
    }
    st.spell_busy = true;
    let what = format!("{} spelling", d.label);
    cx.say(format!("Installing {what}…"), Said::Success);
    crate::job!(
        cx,
        |r| m(Msg::SpellDone(Box::new(r))),
        |api, st, fx, out| {
            let res = api.install_packages(vec![d.package.clone()]).await?;
            fx.applied(installed_words(&res, &what));
        }
    )
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let loc = st.loc.as_ref();
    let generated = loc.is_some_and(|l| l["generated"].as_bool() == Some(true));
    let needs_setup = loc.is_some_and(|l| !str_of(l, "current").is_empty()) && !generated;
    let shown = match loc {
        None => "…".to_string(),
        Some(l) => {
            let label = str_of(l, "currentLabel");
            if label.is_empty() {
                "Not set".into()
            } else {
                label.into()
            }
        }
    };
    let display = group("Display language")
        .first(cx.shell_up)
        .desc("Apps that are already open switch after you sign out and back in.")
        .row(
            row_of("Display language")
                .sub(if needs_setup {
                    "Needs setting up. ewe does it when you pick it."
                } else {
                    "Every app's menus and dates"
                })
                .trail(words(shown))
                .trail(
                    button("Change…")
                        .size(ControlSize::Sm)
                        .on_press(m(Msg::OpenLang)),
                ),
        );
    let mut blocks = vec![display.view(cx)];

    let packs: Vec<&Value> = st
        .packs
        .as_ref()
        .and_then(|p| p["packs"].as_array())
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    if !packs.is_empty() {
        let label = st.packs.as_ref().map_or("", |p| str_of(p, "label"));
        let missing: Vec<String> = st
            .missing_packs()
            .iter()
            .map(|p| str_of(p, "package").to_string())
            .collect();
        let mut g = group("Also for your apps")
            .desc(format!("Language packs so these apps speak {label} too."));
        if missing.len() > 1 {
            g = g.action(
                button("Install all")
                    .icon("download")
                    .size(ControlSize::Sm)
                    .on_press_maybe((!st.packs_busy).then(|| m(Msg::InstallPacks(missing)))),
            );
        }
        for p in packs {
            let pkg = str_of(p, "package").to_string();
            let trail: Element<'a, Message> = if p["installed"].as_bool() == Some(true) {
                badge("Installed").tone(Tone::Success).into()
            } else {
                button("Install")
                    .size(ControlSize::Sm)
                    .on_press_maybe(
                        (!st.packs_busy).then(|| m(Msg::InstallPacks(vec![pkg.clone()]))),
                    )
                    .into()
            };
            g = g.row(row_of(str_of(p, "app")).sub(pkg.clone()).trail(trail));
        }
        blocks.push(g.view(cx));
    }

    let spell = st.spell.as_ref();
    let auto = spell.is_some_and(|s| s["auto"].as_bool() == Some(true));
    let enabled = spell.is_none_or(|s| s["enabled"].as_bool().unwrap_or(true));
    let conf_ok = spell.is_some_and(|s| s["confAvailable"].as_bool() == Some(true));
    let chosen = st.chosen();
    let few = chosen.len() <= 1;
    let mut g = group("Spell checking")
        .desc(if auto {
            "Chosen from the display language until you add or remove one."
        } else {
            "Words you type are checked in these languages."
        })
        .action(
            button("Add a language…")
                .icon("plus")
                .size(ControlSize::Sm)
                .on_press_maybe((spell.is_some() && !st.spell_busy).then_some(m(Msg::OpenAdd))),
        )
        .row(toggle_row(
            "Check spelling as you type",
            "In ewe Browser, and in apps that use the system dictionaries",
            enabled,
            spell.is_none() || !conf_ok,
            |on| m(Msg::SpellOn(on)),
        ));
    for (i, d) in chosen.into_iter().enumerate() {
        let mut row = row_of(d.label.clone())
            .sub(row_sub(&d))
            .dim(spell.is_some() && !enabled);
        if i == 0 {
            row = row.setting("Spelling languages");
        }
        if d.state == "missing" && !d.source.is_empty() {
            row = row.trail(
                button(if d.source == "aur" {
                    "Open Komble"
                } else {
                    "Download"
                })
                .size(ControlSize::Sm)
                .on_press_maybe((!st.spell_busy).then(|| m(Msg::GetDictionary(d.code.clone())))),
            );
        }
        row = row.trail(
            icon_button("x", format!("Remove {}", d.label))
                .size(ControlSize::Sm)
                .on_press_maybe((!few).then(|| m(Msg::Remove(d.code.clone())))),
        );
        g = g.row(row);
    }
    blocks.push(g.view(cx));
    let _ = TextClass::Muted;
    page(
        cx,
        "Language",
        "The language of menus and dates, your apps' language packs, and spelling.",
        None,
        blocks,
    )
}

pub fn layers<'a>(st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    let sheet = if st.show_lang {
        Some(lang_sheet(st))
    } else if st.show_add {
        Some(add_sheet(st))
    } else {
        None
    };
    Layers {
        sheet,
        dialog: None,
    }
}

/// Pick a display language.
fn lang_sheet<'a>(st: &'a State) -> Sheet<'a, Message> {
    sheet("Display language")
        .on_close(m(Msg::CloseLang))
        .push(pick_list(
            &st.lang_query,
            "Search languages",
            "Nothing to pick from.",
            st.lang_items()
                .into_iter()
                .map(|it| it.pick(st.lang_busy, |id| m(Msg::PickLang(id))))
                .collect(),
            |q| m(Msg::LangQuery(q)),
            m(Msg::LangQuery(String::new())),
        ))
        .push(note(
            "A language marked “Needs setup” is prepared first. That takes a moment and asks for your password.",
        ))
}

/// Add a spelling language.
fn add_sheet<'a>(st: &'a State) -> Sheet<'a, Message> {
    sheet("Add a spelling language")
        .on_close(m(Msg::CloseAdd))
        .push(pick_list(
            &st.add_query,
            "Search languages",
            "Nothing to pick from.",
            st.add_items()
                .into_iter()
                .map(|it| it.pick(false, |id| m(Msg::Add(id))))
                .collect(),
            |q| m(Msg::AddQuery(q)),
            m(Msg::AddQuery(String::new())),
        ))
        .push(note(
            "“Download” installs the dictionary and asks for your password. “In Komble” opens Komble, which builds it for you.",
        ))
}

pub fn subscription(_st: &State, _cx: &Cx) -> Subscription<Message> {
    Subscription::none()
}

/// The reference scenes: the page (`?lang=ka`: a Georgian desktop, at its
/// end and at its top), the Display language sheet, the Add sheet.
pub fn scene(st: &mut State, cx: &mut Cx, scene: &str) -> Task<Message> {
    match scene {
        "language-ka" => crate::demo::scroll_end(),
        "language-sheet" => update(st, cx, Msg::OpenLang),
        "language-add" => update(st, cx, Msg::OpenAdd),
        _ => Task::none(),
    }
}

/// dev-mock.html's answers: spelling, the packs, the installs, Komble
/// (`locale_info` and `formats_info` are Time and place's).
pub fn demo(d: &crate::demo::Demo, cmd: &str, args: &Value) -> Option<Result<Value, String>> {
    let ka = d.extra.contains_key("lang_ka");
    let row = |code: &str, label: &str, state: &str, source: &str, pkg: &str| json!({ "code": code, "label": label, "state": state, "source": source, "package": pkg });
    Some(Ok(match cmd {
        "spell_info" => {
            let chosen = if ka {
                json!([
                    row(
                        "ka_GE",
                        "Georgian (Georgia)",
                        "missing",
                        "aur",
                        "hunspell-ka"
                    ),
                    row(
                        "en_US",
                        "English (United States)",
                        "installed",
                        "repo",
                        "hunspell-en_us"
                    ),
                    row(
                        "de_DE",
                        "German (Germany)",
                        "missing",
                        "repo",
                        "hunspell-de"
                    )
                ])
            } else {
                json!([row(
                    "en_US",
                    "English (United States)",
                    "installed",
                    "repo",
                    "hunspell-en_us"
                )])
            };
            json!({
                "enabled": true, "auto": !ka, "confAvailable": true,
                "system": if ka { "ka_GE" } else { "en_US" },
                "systemLabel": if ka { "Georgian (Georgia)" } else { "English (United States)" },
                "chosen": chosen,
                "available": [
                    row("en_GB", "English (United Kingdom)", "installed", "repo", "hunspell-en_gb"),
                    row("de_DE", "German (Germany)", "repo", "repo", "hunspell-de"),
                    row("fr_FR", "French (France)", "repo", "repo", "hunspell-fr-comprehensive"),
                    row("ru_RU", "Russian (Russia)", "repo", "repo", "hunspell-ru"),
                    row("es_ES", "Spanish (Spain)", "repo", "repo", "hunspell-es_es"),
                    row("ka_GE", "Georgian (Georgia)", "aur", "aur", "hunspell-ka"),
                    row("uk_UA", "Ukrainian (Ukraine)", "aur", "aur", "hunspell-uk")
                ]
            })
        }
        "language_packs" => {
            if ka {
                json!({ "locale": "ka_GE.UTF-8", "label": "Georgian (Georgia)", "packs": [
                    { "app": "Firefox", "package": "firefox-i18n-ka", "installed": false },
                    { "app": "LibreOffice", "package": "libreoffice-fresh-ka", "installed": true }] })
            } else {
                json!({ "locale": "en_US.UTF-8", "label": "English (United States)", "packs": [] })
            }
        }
        "install_packages" => json!({ "ok": true, "installed": args["names"] }),
        "komble_search" => json!(true),
        "set_locale" => Value::Null,
        _ => return None,
    }))
}

/// `?lang=ka`: Language (and Time and place) as on a Georgian desktop.
pub fn demo_scene(d: &mut crate::demo::Demo, scene: &str) {
    if scene.starts_with("language-ka") {
        d.extra.insert("lang_ka".into(), Value::Bool(true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ewe_browser_checks_chromium_s_languages() {
        assert!(in_browser("en_US"));
        assert!(in_browser("de_DE"));
        assert!(in_browser("pt_BR"));
        assert!(!in_browser("ka_GE"));
        assert!(!in_browser("ja_JP"));
        let d = |code: &str, state: &str, source: &str| Dict {
            code: code.into(),
            state: state.into(),
            source: source.into(),
            ..Dict::default()
        };
        assert_eq!(
            row_sub(&d("ka_GE", "missing", "aur")),
            "Its dictionary is in Komble · Not in ewe Browser yet"
        );
        assert_eq!(
            row_sub(&d("de_DE", "missing", "repo")),
            "Dictionary not on this computer"
        );
        assert_eq!(
            row_sub(&d("xx_YY", "missing", "")),
            "No dictionary for it yet · Not in ewe Browser yet"
        );
        assert_eq!(row_sub(&d("en_US", "installed", "repo")), "");
    }
}
