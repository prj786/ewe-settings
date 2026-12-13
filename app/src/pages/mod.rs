//! The pages, one module each, registered once in [`registry!`] below — every
//! one of the 19 is registered already, so a phase-2 slice only fills in its
//! own files (`docs/SETTINGS-LIBEWE.md`, "How to add a page").
//!
//! A page module has the same five parts:
//!
//! ```ignore
//! #[derive(Default)] pub struct State { … }          // what the page keeps
//! #[derive(Debug, Clone)] pub enum Msg { … }         // what happens on it
//! pub fn open(st: &mut State, cx: &mut Cx) -> Task<Message>          // shown: its reads
//! pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message>
//! pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message>
//! pub fn layers<'a>(st: &'a State, cx: &'a Cx) -> Layers<'a>        // its sheet, its dialog
//! pub fn subscription(st: &State, cx: &Cx) -> Subscription<Message>   // while it is shown
//! pub fn scene(st: &mut State, cx: &mut Cx, scene: &str) -> Task<Message> // --shot=
//! pub fn demo(d: &Demo, cmd: &str, args: &Value) -> Option<Result<Value, String>> // dev-mock's answers
//! pub fn demo_scene(d: &mut Demo, scene: &str)       // a scene's changes to them
//! ```
//!
//! A page shown again starts over (its `State` is the default again, then
//! `open` runs), as a Svelte page mounted afresh; what outlives it lives in
//! `cx` (the stores, the look, the plugins).
//!
//! A page's view is built from [`crate::parts`] (the page, its groups, its
//! rows) and sends its own messages as `Message::Page(PageMsg::<Page>(..))`
//! (each module has a private `m()` for that). Every back-end call is a
//! `Task` (`crate::job!`); `cx` holds what pages share.

use ewe::prelude::*;
use ewe::widget::{Dialog, Sheet};
use settings_core::pages::{PAGES, PageInfo};

use crate::app::Message;
use crate::cx::Cx;

pub mod accessibility;
pub mod animations;
pub mod appearance;
pub mod bluetooth;
pub mod defaults;
pub mod displays;
pub mod input;
pub mod language;
pub mod layout;
pub mod network;
pub mod power;
pub mod saver;
pub mod shortcuts;
pub mod startup;
pub mod system;
pub mod time;
pub mod user;
pub mod wallpaper;
pub mod windowrules;

/// A page, by the pane id the rest of ewe uses (`--page <id>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PageId {
    #[default]
    Appearance,
    Wallpaper,
    Animations,
    Accessibility,
    Layout,
    WindowRules,
    Displays,
    Startup,
    Shortcuts,
    Network,
    Bluetooth,
    Input,
    Power,
    Saver,
    Defaults,
    Time,
    Language,
    User,
    System,
}

macro_rules! registry {
    ($($var:ident => $module:ident),* $(,)?) => {
        impl PageId {
            /// Every page in nav order (settings_core::pages::PAGES).
            pub const ALL: [PageId; 19] = [$(PageId::$var),*];
        }

        /// Every page's state.
        #[derive(Default)]
        pub struct Pages {
            $(pub $module: $module::State,)*
        }

        /// A page's own message.
        #[derive(Debug, Clone)]
        pub enum PageMsg {
            $($var($module::Msg),)*
        }

        impl Pages {
            /// The page was shown (opened from the rail, a result, `--page`):
            /// the reads it does on mount.
            pub fn open(&mut self, id: PageId, cx: &mut Cx) -> Task<Message> {
                match id {
                    $(PageId::$var => $module::open(&mut self.$module, cx),)*
                }
            }

            pub fn update(&mut self, msg: PageMsg, cx: &mut Cx) -> Task<Message> {
                match msg {
                    $(PageMsg::$var(m) => $module::update(&mut self.$module, cx, m),)*
                }
            }

            pub fn view<'a>(&'a self, id: PageId, cx: &'a Cx) -> Element<'a, Message> {
                match id {
                    $(PageId::$var => $module::view(&self.$module, cx),)*
                }
            }

            /// The page's sheet and dialog, over the window.
            pub fn layers<'a>(&'a self, id: PageId, cx: &'a Cx) -> Layers<'a> {
                match id {
                    $(PageId::$var => $module::layers(&self.$module, cx),)*
                }
            }

            /// `--shot=<scene>`: set the page up as the reference shot shows it.
            pub fn scene(&mut self, id: PageId, cx: &mut Cx, scene: &str) -> Task<Message> {
                match id {
                    $(PageId::$var => $module::scene(&mut self.$module, cx, scene),)*
                }
            }
        }

        /// The demo's answer to `cmd` from the page that owns it (dev-mock.html's
        /// answers live with their page, so the slices never share a match).
        pub fn demo(d: &crate::demo::Demo, cmd: &str, args: &serde_json::Value) -> Option<Result<serde_json::Value, String>> {
            None$(.or_else(|| $module::demo(d, cmd, args)))*
        }

        /// A scene's changes to the demo's answers, page by page.
        pub fn demo_scene(d: &mut crate::demo::Demo, scene: &str) {
            $($module::demo_scene(d, scene);)*
        }

        /// The page on screen's subscription (a page off screen runs none).
        pub fn subscription(pages: &Pages, cx: &Cx) -> Subscription<Message> {
            match cx.page {
                $(PageId::$var => $module::subscription(&pages.$module, cx),)*
            }
        }

        /// The page starts over (it is shown again).
        pub fn reset(pages: &mut Pages, id: PageId) {
            match id {
                $(PageId::$var => pages.$module = $module::State::default(),)*
            }
        }
    };
}

registry! {
    Appearance => appearance,
    Wallpaper => wallpaper,
    Animations => animations,
    Accessibility => accessibility,
    Layout => layout,
    WindowRules => windowrules,
    Displays => displays,
    Startup => startup,
    Shortcuts => shortcuts,
    Network => network,
    Bluetooth => bluetooth,
    Input => input,
    Power => power,
    Saver => saver,
    Defaults => defaults,
    Time => time,
    Language => language,
    User => user,
    System => system,
}

/// What a page shows over the window: a sheet (Sheet.svelte, at the right
/// edge) and a dialog (a modal, centred).
#[derive(Default)]
pub struct Layers<'a> {
    pub sheet: Option<Sheet<'a, Message>>,
    pub dialog: Option<Dialog<'a, Message>>,
}

impl PageId {
    /// Its place in nav order.
    pub fn index(self) -> usize {
        PageId::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }

    /// The pages.js entry: id, label, icon, group.
    pub fn info(self) -> &'static PageInfo {
        &PAGES[self.index()]
    }

    /// The pane id (`appearance`, `windowrules` …).
    pub fn id(self) -> &'static str {
        self.info().id
    }

    pub fn label(self) -> &'static str {
        self.info().label
    }

    pub fn from_id(id: &str) -> Option<PageId> {
        settings_core::pages::index_of(id).map(|i| PageId::ALL[i])
    }

    /// The page `d` steps away in nav order, wrapping (Up/Down on the rail).
    pub fn step(self, d: i32) -> PageId {
        let n = PageId::ALL.len() as i32;
        PageId::ALL[((self.index() as i32 + d) % n + n) as usize % PageId::ALL.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registry_is_pages_js_in_order() {
        for (i, p) in PageId::ALL.iter().enumerate() {
            assert_eq!(p.id(), PAGES[i].id);
            assert_eq!(PageId::from_id(p.id()), Some(*p));
        }
        assert_eq!(PageId::Appearance.step(-1), PageId::System);
        assert_eq!(PageId::Accessibility.step(1), PageId::Layout);
    }
}
