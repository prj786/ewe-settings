//! What every page shares (App.svelte's stores and stores.js): the back end,
//! the flows' stores, the theme answer (`ewe-theme show`, what the Look
//! pages read), the shell's state, the plugins, the error banner, the toasts,
//! Find a setting's target and the window's tier.

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use ewe::prelude::*;
use ewe::widget::{Toasts, toast};
use serde_json::Value;
use settings_core::api::Api;
use settings_core::flow::{Effects, Stores, Tone as Said};

use crate::app::Message;
use crate::pages::PageId;

/// How wide the window is, as the pages' breakpoints read it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Tier {
    /// Below 720px: the rail folds to icons.
    pub compact: bool,
    /// Below 480px: the pages give back their side padding.
    pub narrow: bool,
}

/// The plugins (addons.js' store): `ewe-plugin list --json` as addons.rs
/// shapes it. `legacy` (an ewe before opt-in plugins) counts every plugin as
/// installed, so nothing disappears on an older shell.
#[derive(Debug, Clone, PartialEq)]
pub struct Addons {
    pub loaded: bool,
    pub state: Value,
}

impl Default for Addons {
    fn default() -> Self {
        Addons {
            loaded: false,
            state: serde_json::json!({ "legacy": true, "installed": {}, "plugins": [], "available": [], "removed": [] }),
        }
    }
}

impl Addons {
    fn legacy(&self) -> bool {
        self.state
            .get("legacy")
            .and_then(Value::as_bool)
            .unwrap_or(true)
    }

    /// `hasAddon(s, id)`: installed and on (or any plugin on an old ewe).
    pub fn has(&self, id: &str) -> bool {
        self.legacy() || self.state["installed"].get(id) == Some(&Value::Bool(true))
    }

    /// `addonInstalled(s, id)`: installed, on or off.
    pub fn installed(&self, id: &str) -> bool {
        self.legacy() || self.state["installed"].get(id).is_some()
    }
}

/// The result Find a setting is opening (search.js' `found`).
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub page: PageId,
    /// The row's title (`data-setting`).
    pub label: &'static str,
    /// Its group (`data-section`); "" for none.
    pub section: &'static str,
    pub is_page: bool,
    /// Which opening this is: a newer one (or leaving by the rail) stops an
    /// older one still looking.
    pub seq: u64,
    /// What was found: the row, the group, or nothing yet.
    pub hit: Option<Hit>,
    /// When the mark went up (it goes 2.4 s later).
    pub marked: Option<Instant>,
}

/// What a search's reveal landed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Row,
    Group,
}

/// What a page's job brought back (the `run(async () => …)` of a page):
/// the stores it touched, what it said, the look if it asked `ewe-theme`
/// again, the page's own data, and the error that stopped it.
#[derive(Debug, Clone)]
pub struct Ran<T = ()> {
    pub stores: Option<Stores>,
    pub fx: Effects,
    pub theme: Option<(u64, Value)>,
    pub data: Option<T>,
    pub failed: Option<String>,
}

impl<T> Default for Ran<T> {
    fn default() -> Self {
        Ran {
            stores: None,
            fx: Effects::default(),
            theme: None,
            data: None,
            failed: None,
        }
    }
}

/// Run a page's job on the back end, off the UI thread:
///
/// ```ignore
/// job!(cx, |m| m(Msg::Ran(Box::new(m))), |api, st, fx, out| {
///     overrides::set_accent(api, st, fx, &hex).await?;   // `?` → out.failed
///     out.theme = cx::fetch_theme(api).await;
/// })
/// ```
///
/// `api: &Api`, `st: &mut Stores` (a fork of the window's: only what the job
/// touches goes back), `fx: &mut Effects`, `out: &mut Ran<T>`; the body is
/// async and may use `?` on a `Result<_, String>` (the error lands in
/// `out.failed`, as the page's `run()` caught it).
#[macro_export]
macro_rules! job {
    ($cx:expr, $map:expr, |$api:ident, $st:ident, $fx:ident, $out:ident| $body:block) => {{
        let api_ = $cx.api.clone();
        let mut st_ = $cx.stores.fork();
        ::ewe::iced::Task::perform(
            async move {
                let mut fx_ = ::settings_core::flow::Effects::default();
                let mut out_ = $crate::cx::Ran::default();
                let r: ::std::result::Result<(), String> = async {
                    let $api = &api_;
                    let $st = &mut st_;
                    let $fx = &mut fx_;
                    let $out = &mut out_;
                    let _ = (&$api, &$st, &$fx, &$out);
                    $body
                    Ok(())
                }
                .await;
                out_.failed = r.err();
                out_.stores = Some(st_);
                out_.fx = fx_;
                out_
            },
            $map,
        )
    }};
}

static THEME_SEQ: AtomicU64 = AtomicU64::new(0);

/// `refreshTheme()`'s question: `ewe-theme show` for the look, numbered so an
/// older answer never replaces a newer one.
pub async fn fetch_theme(api: &Api) -> Option<(u64, Value)> {
    let mine = THEME_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    match api.theme_tokens("ewe".into()).await {
        Ok(t) if t.is_object() => Some((mine, t)),
        // no ewe-theme (an older ewe): the look stays as it was
        _ => None,
    }
}

/// What every page shares.
pub struct Cx {
    pub api: Api,
    /// The demo's answers (`--shot`, tests): nothing is remembered on disk.
    pub demo: bool,
    pub stores: Stores,
    /// `ewe-theme show` (theme.js' `theme`): `input`, `accessibility`,
    /// `accent_presets`, … — what the Look pages show.
    pub theme: Option<Value>,
    theme_applied: u64,
    /// `theme.accent_presets`, as the Accent picker takes them.
    pub accent_presets: Vec<ewe::tokens::AccentPreset>,
    /// The shell answers (two misses in a row before saying it does not).
    pub shell_up: bool,
    pub misses: u32,
    pub shell_restarting: bool,
    /// ewe's version (the rail's foot), "" until read.
    pub version: String,
    pub addons: Addons,
    /// The error banner (stores.js `errorMsg`), "" for none.
    pub error: String,
    pub toasts: Toasts<Message>,
    /// The last toast's words (tests read them: a toast's `**bold**` spans
    /// are not one text to `has_text`).
    pub said: Option<String>,
    /// The page on screen.
    pub page: PageId,
    pub found: Option<Found>,
    /// The window's width tier, set by the view.
    pub tier: Cell<Tier>,
    /// A write moved what the look is built from (stores.js `themeKey`):
    /// the window asks `ewe-theme show` again after this update.
    pub theme_dirty: bool,
}

impl Cx {
    pub fn new(api: Api, demo: bool) -> Cx {
        Cx {
            api,
            demo,
            stores: Stores::default(),
            theme: None,
            theme_applied: 0,
            accent_presets: Vec::new(),
            shell_up: true,
            misses: 0,
            shell_restarting: false,
            version: String::new(),
            addons: Addons::default(),
            error: String::new(),
            toasts: Toasts::new(),
            said: None,
            page: PageId::Appearance,
            found: None,
            tier: Cell::new(Tier::default()),
            theme_dirty: false,
        }
    }

    pub fn tier(&self) -> Tier {
        self.tier.get()
    }

    /// `theme.input` (what ewe-theme built the look from).
    pub fn input(&self) -> Value {
        settings_core::look::input(self.theme.as_ref())
    }

    /// Take a theme answer, unless a newer one is already in.
    pub fn take_theme(&mut self, theme: Option<(u64, Value)>) {
        if let Some((seq, t)) = theme
            && seq >= self.theme_applied
        {
            self.theme_applied = seq;
            self.set_theme(t);
        }
    }

    /// The look `ewe-theme show` answered.
    pub fn set_theme(&mut self, t: Value) {
        let c = ewe::theme::tokens().color;
        self.accent_presets = settings_core::look::accent_presets(Some(&t))
            .into_iter()
            .filter_map(|p| {
                let color = data_colour(&p.hex)?;
                let ink = p.ink.as_deref().and_then(data_colour).unwrap_or(
                    match settings_core::look::ink(&p.hex) {
                        settings_core::look::Ink::Black => c.black,
                        settings_core::look::Ink::White => c.neutral_0,
                    },
                );
                Some(ewe::tokens::AccentPreset {
                    name: p.name,
                    color,
                    ink,
                })
            })
            .collect();
        self.theme = Some(t);
    }

    /// `loadAddons()` (addons.js): `ewe-plugin list --json` (cached 5 s,
    /// `refresh` asks anew), landing in [`Cx::take_addons`] through
    /// `Message::Addons`. Every page that names a plugin asks it on mount.
    pub fn load_addons(&self, refresh: bool) -> Task<Message> {
        let api = self.api.clone();
        Task::perform(
            async move { api.addons_state(Some(refresh)).await },
            Message::Addons,
        )
    }

    /// The plugins answered; no answer at all behaves like an old ewe (hide
    /// nothing).
    pub fn take_addons(&mut self, r: Result<Value, String>) {
        match r {
            Ok(v) => {
                self.addons = Addons {
                    loaded: true,
                    state: v,
                }
            }
            Err(_) => {
                self.addons = Addons {
                    loaded: true,
                    ..Default::default()
                }
            }
        }
    }

    /// `refreshTheme()` as its own task.
    pub fn refresh_theme(&self) -> Task<Message> {
        let api = self.api.clone();
        Task::perform(async move { fetch_theme(&api).await }, Message::Theme)
    }

    /// stores.js `toast(message, tone)`: one at a time, 5 s (8 s with an
    /// action), `**name**` in weight 600.
    pub fn say(&mut self, words: impl Into<String>, tone: Said) {
        let words = words.into();
        self.said = Some(words.clone());
        self.toasts
            .push(toast(words).icon(glyph(tone)).tone(ewe_tone(tone)));
    }

    /// A toast with one action ("Duplicated as **x**" · Apply).
    pub fn say_with(&mut self, words: impl Into<String>, tone: Said, label: &str, then: Message) {
        let words = words.into();
        self.said = Some(words.clone());
        self.toasts.push(
            toast(words)
                .icon(glyph(tone))
                .tone(ewe_tone(tone))
                .action(label, then),
        );
    }

    /// `errorMsg.set(e)`.
    pub fn fail(&mut self, e: impl Into<String>) {
        self.error = e.into();
    }

    /// A job is back: the stores it touched, the look it read, what it said
    /// (the last toast shows; the banner takes the last error).
    pub fn landed<T>(&mut self, ran: &mut Ran<T>) {
        if let Some(st) = ran.stores.take() {
            let key_before = settings_core::look::theme_key(&self.stores.prefs);
            st.merge_into(&mut self.stores);
            if settings_core::look::theme_key(&self.stores.prefs) != key_before
                && ran.theme.is_none()
            {
                // a prefs write moved what the look is built from
                self.theme_dirty = true;
            }
        }
        self.take_theme(ran.theme.take());
        if let Some(e) = ran.fx.banner() {
            self.error = e.to_string();
        }
        if let Some(t) = ran.fx.last() {
            self.say(t.message.clone(), t.tone);
        }
    }
}

/// The toast's glyph per tone (Toasts.svelte).
pub fn glyph(tone: Said) -> &'static str {
    match tone {
        Said::Success => "check-circle-2",
        Said::Warning => "alert-triangle",
        Said::Danger => "alert-circle",
        Said::Info => "info",
    }
}

pub fn ewe_tone(tone: Said) -> Tone {
    match tone {
        Said::Success => Tone::Success,
        Said::Warning => Tone::Warning,
        Said::Danger => Tone::Danger,
        Said::Info => Tone::Info,
    }
}

/// A colour the data names (an accent preset, a scheme's roles, the accent
/// in use): what the person chose, not a look of this app's.
pub fn data_colour(hex: &str) -> Option<ewe::theme::Rgba> {
    ewe::theme::Rgba::parse(hex) // ewe-lint: allow — the data's own colour (a scheme, an accent)
}
