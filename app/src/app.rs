//! ewe Settings (App.svelte): the rail and the page on screen, the keys,
//! Find a setting, the shell probe, the plugins, the live look, the toasts
//! and the error banner; `--page` (also from a second launch) and the
//! `--shot=` scenes.

use std::sync::Arc;
use std::time::{Duration, Instant};

use ewe::app::{App, Args, Core, Settings as AppSettings};
use ewe::iced::widget::{container, operation, space, stack};
use ewe::iced::{Size, window};
use ewe::prelude::*;
use ewe::shortcuts::{Shortcut, Shortcuts};
use ewe::widget::{ToastEvent, app_shell, modal, toaster, with_sheet};
use serde_json::Value;
use settings_core::api::Api;

use crate::cx::{Cx, Found, Hit, Tier};
use crate::find::{self, Find, FindMsg};
use crate::launch::Launch;
use crate::pages::{PageId, PageMsg, Pages};
use crate::parts;
use crate::trace;

/// The window's first size: the Tauri window's 1020 × 700.
pub const WINDOW: Size = Size::new(1020.0, 700.0); // ewe-lint: allow — tauri.conf.json's size

#[derive(Debug, Clone)]
pub enum Message {
    /// The rail, Up/Down on it, a result's page, `--page`.
    Go(PageId),
    /// Ctrl+1 … Ctrl+9.
    Shortcut(PageId),
    Find(FindMsg),
    Page(PageMsg),
    /// `ewe-theme show` answered (theme.js `refreshTheme`).
    Theme(Option<(u64, Value)>),
    /// user-theme.json, read at start.
    Prefs(Result<Value, String>),
    /// ewe's version for the rail's foot.
    Version(String),
    /// Is the shell answering (`qs ipc call settings ping`)?
    Probe,
    Probed(bool),
    /// "Start the shell", and its answer.
    StartShell,
    ShellStarted(Result<(), String>),
    /// 2.5 s after the restart: is it up?
    ShellCheck,
    ShellChecked(bool),
    /// `ewe-plugin list --json`, as addons.rs shapes it.
    Addons(Result<Value, String>),
    /// The window got the keyboard: plugins, the shell and the look again.
    Focused,
    DismissError,
    Toast(ToastEvent),
    /// A second launch handed its arguments over.
    Activated(Box<Launch>),
    /// Find a setting's reveal answered: the row (or group) was there.
    Revealed(u64, bool),
    /// Look for the found row again (its page is still loading).
    RevealRetry(u64),
    /// The found row's mark goes (2.4 s).
    Unmark(u64),
    /// Esc nobody else took.
    Escape,
    /// Copy text to the clipboard (Copy as YAML).
    Copy(String),
    /// The scene is set up (`--shot=`).
    Shot,
    /// A frame was drawn (the start-up mark, a scene's no-op redraw).
    Painted,
    Nothing,
}

/// ewe Settings.
pub struct Settings {
    pub cx: Cx,
    pub pages: Pages,
    pub find: Find,
    pub launch: Launch,
    /// Find a setting's openings, numbered.
    found_seq: u64,
    /// How many times this opening looked for its row.
    reveal_tries: u32,
    paint_pending: bool,
    /// A scene holds Find's mark (the reference shot held its 2.4 s).
    pub hold_marks: bool,
}

impl Settings {
    /// The window over `api` with no task run (tests build it this way).
    pub fn new(api: Api, demo: bool, launch: Launch) -> Settings {
        let mut cx = Cx::new(api, demo);
        cx.page = launch.page.unwrap_or_default();
        Settings {
            cx,
            pages: Pages::default(),
            find: Find::default(),
            launch,
            found_seq: 0,
            reveal_tries: 0,
            paint_pending: true,
            hold_marks: false,
        }
    }

    /// The reads App.svelte's onMount did, and the first page's.
    pub fn start(&mut self) -> Task<Message> {
        let api = self.cx.api.clone();
        let prefs = {
            let api = api.clone();
            Task::perform(async move { api.read_prefs().await }, Message::Prefs)
        };
        let version = {
            let api = api.clone();
            Task::perform(
                async move {
                    api.shell_version()
                        .await
                        .unwrap_or_else(|_| "unknown".into())
                },
                Message::Version,
            )
        };
        let addons = self.cx.load_addons(false);
        let page = self.pages.open(self.cx.page, &mut self.cx);
        Task::batch([
            page,
            self.cx.refresh_theme(),
            addons,
            prefs,
            version,
            Task::done(Message::Probe),
        ])
    }

    /// The page on screen becomes `p` (a click, a key, a result, `--page`).
    /// A page shown again starts over, as a Svelte page did when it mounted.
    pub fn show(&mut self, p: PageId) -> Task<Message> {
        if p == self.cx.page {
            return Task::none();
        }
        self.cx.page = p;
        crate::pages::reset(&mut self.pages, p);
        self.pages.open(p, &mut self.cx)
    }

    /// "Keep these display settings?" is up: the window stays on Displays
    /// until it is answered (Keep, Revert, Esc) or its countdown reverts —
    /// the rail, Ctrl+1…9, Find and a `--page` hand-off are refused (0.27.1
    /// left the page and the dialog with it, the displays unreverted).
    pub fn pinned(&self) -> bool {
        self.cx.page == PageId::Displays && self.pages.displays.revert.is_some()
    }

    /// `go(id)`: the page, and Find's target dropped.
    fn go(&mut self, p: PageId) -> Task<Message> {
        if self.pinned() {
            return Task::none();
        }
        self.cx.found = None;
        if !self.find.showing() {
            // what the field's blur did: an empty search lets the rail fold
            self.find.open = false;
        }
        let t = self.show(p);
        // the page starts at its top
        let top = operation::snap_to(
            parts::page_scroll_id(),
            operation::RelativeOffset { x: 0.0, y: 0.0 },
        );
        Task::batch([t, top])
    }

    /// `openResult(r, i)`: the result's page, then its row found and marked.
    fn open_result(&mut self, i: usize) -> Task<Message> {
        if self.pinned() {
            return Task::none();
        }
        let Some(e) = self.find.results.get(i).copied() else {
            return Task::none();
        };
        let Some(page) = PageId::from_id(e.page) else {
            return Task::none();
        };
        self.find.picked = Some(i);
        self.found_seq += 1;
        self.reveal_tries = 0;
        self.cx.found = Some(Found {
            page,
            label: e.label,
            section: e.section,
            is_page: e.is_page,
            seq: self.found_seq,
            hit: (!e.is_page).then_some(Hit::Row),
            marked: None,
        });
        let shown = self.show(page);
        let seq = self.found_seq;
        let look = if e.is_page {
            operation::snap_to(
                parts::page_scroll_id(),
                operation::RelativeOffset { x: 0.0, y: 0.0 },
            )
        } else {
            self.reveal(seq)
        };
        Task::batch([shown, look])
    }

    fn reveal(&self, seq: u64) -> Task<Message> {
        crate::reveal::reveal(parts::found_id(), parts::page_scroll_id())
            .map(move |ok| Message::Revealed(seq, ok))
    }

    fn revealed(&mut self, seq: u64, ok: bool) -> Task<Message> {
        let Some(f) = self.cx.found.as_mut().filter(|f| f.seq == seq) else {
            return Task::none();
        };
        if ok {
            f.marked = Some(Instant::now());
            if self.hold_marks {
                return Task::none();
            }
            return after(MARK, Message::Unmark(seq));
        }
        self.reveal_tries += 1;
        // a row that names its whole group ("Glass") may only be the group;
        // any other row gets a moment longer to load (search.js)
        let group_after = if f.label == f.section { 3 } else { 15 };
        if self.reveal_tries >= group_after && !f.section.is_empty() {
            f.hit = Some(Hit::Group);
        }
        if self.reveal_tries >= 40 {
            // nothing to find: the page from its top
            if let Some(f) = self.cx.found.as_mut() {
                f.hit = None;
            }
            return operation::snap_to(
                parts::page_scroll_id(),
                operation::RelativeOffset { x: 0.0, y: 0.0 },
            );
        }
        after(RETRY, Message::RevealRetry(seq))
    }

    /// Find a setting's messages (also a scene's typing).
    pub fn update_find(&mut self, m: FindMsg) -> Task<Message> {
        match m {
            FindMsg::Query(q) => {
                self.find.open = true;
                self.find.set(q);
                Task::none()
            }
            FindMsg::Clear => {
                self.find.set(String::new());
                ewe::focus::to(find::field_id())
            }
            FindMsg::Open => {
                self.find.open = true;
                Task::batch([
                    ewe::focus::to(find::field_id()),
                    operation::select_all(find::field_id()),
                ])
            }
            FindMsg::Close => {
                self.find.close();
                ewe::focus::to(crate::rail::nav_id(self.cx.page))
            }
            FindMsg::Down => ewe::focus::to(find::result_id(0)),
            FindMsg::Submit => {
                if self.find.results.is_empty() {
                    Task::none()
                } else {
                    self.open_result(0)
                }
            }
            FindMsg::Pick(i) => self.open_result(i),
        }
    }

    fn probed(&mut self, up: bool) -> Task<Message> {
        // two misses in a row before saying so: one restart gap is not "down"
        self.cx.misses = if up { 0 } else { self.cx.misses + 1 };
        self.cx.shell_up = up || self.cx.misses < 2;
        if self.cx.misses == 1 {
            return after(Duration::from_millis(1500), Message::Probe); // ewe-lint: allow — App.svelte's retry
        }
        Task::none()
    }

    /// The window's tier for this frame.
    fn tier(&self, core: &Core) -> (Tier, bool) {
        let w = self.launch.shot_width.unwrap_or(core.window_size.width);
        let tier = Tier {
            compact: w < 720.0,
            narrow: w < 480.0,
        }; // ewe-lint: allow — the CSS breakpoints
        (tier, tier.compact && !self.find.searching())
    }
}

/// `m` after `d`. The timer is made when the task runs (on the runtime), never
/// when `update` builds it.
pub fn after(d: Duration, m: Message) -> Task<Message> {
    Task::perform(async move { tokio::time::sleep(d).await }, move |_| {
        m.clone()
    })
}

/// How long Find a setting's mark stays (search.js).
const MARK: Duration = Duration::from_millis(2400); // ewe-lint: allow — search.js' 2.4 s
/// How often a reveal looks again while the page loads.
const RETRY: Duration = Duration::from_millis(100); // ewe-lint: allow — search.js' 100 ms

impl App for Settings {
    type Message = Message;
    /// The binary, the Wayland app id (`StartupWMClass=ewe-settings`), the
    /// bus name and the journal tag. The title (`NAME`) is what Hyprland
    /// floats the window by (`hyprland.lua`: `^ewe [Ss]ettings$`).
    const ID: &'static str = "ewe-settings";
    const NAME: &'static str = "ewe Settings";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    fn settings() -> AppSettings {
        // no minimum size: Hyprland gives a tiled window its tile whatever it
        // asks for (the Tauri window asked for none); not remembered: the
        // Tauri window opened at 1020 × 700 every time
        AppSettings {
            size: WINDOW,
            min_size: None,
            remember_windows: false,
            ..AppSettings::default()
        }
    }

    fn init(core: &Core) -> (Self, Task<Message>) {
        trace::mark("window");
        let launch = Launch::parse(&core.args);
        let (api, demo) = match &launch.shot {
            Some(scene) => {
                let dark = ewe::theme::tokens().mode == ewe::theme::Mode::Dark;
                (
                    Api::fake(Arc::new(crate::demo::Demo::for_scene(scene, dark))),
                    true,
                )
            }
            None => (Api::real(), false),
        };
        let mut app = Settings::new(api, demo, launch);
        let mut tasks = vec![app.start()];
        if let Some(scene) = app.launch.shot.clone() {
            tasks.push(crate::demo::scene_start(&mut app, &scene));
        }
        (app, Task::batch(tasks))
    }

    fn update(&mut self, _core: &Core, message: Message) -> Task<Message> {
        let t = match message {
            Message::Go(p) | Message::Shortcut(p) => self.go(p),
            Message::Find(m) => self.update_find(m),
            Message::Page(m) => self.pages.update(m, &mut self.cx),
            Message::Theme(t) => {
                self.cx.take_theme(t);
                Task::none()
            }
            Message::Prefs(r) => {
                match r {
                    Ok(v) => self.cx.stores.set_prefs(v),
                    Err(e) => eprintln!("ewe-settings: read_prefs: {e}"),
                }
                self.cx.refresh_theme()
            }
            Message::Version(v) => {
                self.cx.version = v;
                Task::none()
            }
            Message::Probe => {
                let api = self.cx.api.clone();
                Task::perform(
                    async move { api.shell_running().await.unwrap_or(false) },
                    Message::Probed,
                )
            }
            Message::Probed(up) => self.probed(up),
            Message::StartShell => {
                self.cx.shell_restarting = true;
                let api = self.cx.api.clone();
                Task::perform(
                    async move { api.restart_shell().await },
                    Message::ShellStarted,
                )
            }
            Message::ShellStarted(r) => {
                if let Err(e) = r {
                    self.cx.fail(e);
                }
                after(Duration::from_millis(2500), Message::ShellCheck) // ewe-lint: allow — stores.js' 2.5 s
            }
            Message::ShellCheck => {
                let api = self.cx.api.clone();
                Task::perform(
                    async move { api.shell_running().await.unwrap_or(false) },
                    Message::ShellChecked,
                )
            }
            Message::ShellChecked(up) => {
                self.cx.shell_up = up;
                self.cx.shell_restarting = false;
                Task::none()
            }
            Message::Addons(r) => {
                self.cx.take_addons(r);
                Task::none()
            }
            Message::Focused => {
                // plugins are installed in Komble, next door: their rows appear
                // without a relaunch; the shell and the look are asked again
                Task::batch([
                    self.cx.load_addons(true),
                    Task::done(Message::Probe),
                    self.cx.refresh_theme(),
                ])
            }
            Message::DismissError => {
                self.cx.error.clear();
                Task::none()
            }
            Message::Toast(e) => match self.cx.toasts.update(e) {
                Some(m) => Task::done(m),
                None => Task::none(),
            },
            Message::Activated(l) => match l.page {
                // a page the shell asked for: the search closes, the page shows
                Some(_) if self.pinned() => Task::none(),
                Some(p) => {
                    self.find.close();
                    self.cx.found = None;
                    self.show(p)
                }
                None => Task::none(),
            },
            Message::Revealed(seq, ok) => self.revealed(seq, ok),
            Message::RevealRetry(seq) if self.cx.found.as_ref().is_some_and(|f| f.seq == seq) => {
                self.reveal(seq)
            }
            Message::RevealRetry(_) => Task::none(),
            Message::Unmark(seq) => {
                if let Some(f) = self.cx.found.as_mut().filter(|f| f.seq == seq) {
                    f.marked = None;
                }
                Task::none()
            }
            Message::Escape => {
                if self.find.showing() {
                    // Esc in the results goes back to the field
                    ewe::focus::to(find::field_id())
                } else {
                    Task::none()
                }
            }
            Message::Copy(text) => ewe::iced::clipboard::write(text),
            Message::Shot => crate::demo::scene(self),
            Message::Painted => {
                if std::mem::take(&mut self.paint_pending) {
                    trace::mark("painted");
                }
                Task::none()
            }
            Message::Nothing => Task::none(),
        };
        // a write moved what the look is built from: ask ewe-theme again
        if std::mem::take(&mut self.cx.theme_dirty) {
            return Task::batch([t, self.cx.refresh_theme()]);
        }
        t
    }

    fn view<'a>(&'a self, core: &'a Core) -> Element<'a, Message> {
        let (tier, compact) = self.tier(core);
        self.cx.tier.set(tier);
        let height = self.launch.shot_height.unwrap_or(core.window_size.height);
        let rail = crate::rail::view(self, compact, height);
        let mut pane = ewe::iced::widget::Column::new()
            .width(Length::Fill)
            .height(Length::Fill);
        if !self.cx.error.is_empty() {
            pane = pane.push(
                parts::alert(Tone::Danger, None, Some(&self.cx.error))
                    .banner()
                    .dismiss(Message::DismissError),
            );
        }
        pane = pane.push(self.pages.view(self.cx.page, &self.cx));
        // the pane's 1px edge takes room in CSS (border-box) and none in
        // iced: the banner and the page start inside it
        let pane = container(pane).padding(ewe::theme::tokens().shape.border_1);
        let shell = app_shell(rail, pane);
        let layers = self.pages.layers(self.cx.page, &self.cx);
        let shell = with_sheet(shell, layers.sheet);
        let shell = modal(shell, layers.dialog);
        // the toasts over every layer, on a layer of their own so the
        // window's widgets keep their state when a toast comes or goes;
        // `.toasts { bottom: space-s + space-xs }`
        let s = ewe::theme::tokens().size;
        let toasts = toaster(
            space().width(Length::Fill).height(Length::Fill),
            &self.cx.toasts,
            Message::Toast,
        );
        let lift = (s.space_s + s.space_xs - s.window_gap).max(0.0);
        let toasts = container(toasts).padding(Padding {
            bottom: lift,
            ..Padding::ZERO
        });
        let root: Element<'a, Message> = stack![shell, toasts].into();
        match (self.launch.shot_width, self.launch.shot_height) {
            (None, None) => root,
            (w, h) => container(
                container(root)
                    .width(w.unwrap_or(WINDOW.width))
                    .height(h.unwrap_or(WINDOW.height)),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        }
    }

    fn title(&self) -> String {
        Self::NAME.to_string()
    }

    fn activate(&mut self, _core: &Core, args: Args) -> Task<Message> {
        // `ewe-settings --page X` while Settings is open: forward AND go to X
        // (the runtime has raised the window)
        Task::done(Message::Activated(Box::new(Launch::parse(&args))))
    }

    fn theme_changed(&mut self, _core: &Core) -> Task<Message> {
        // theme-tokens.json moved (a scheme from the shell, the command line,
        // another computer): the Look pages read `ewe-theme show` again
        self.cx.refresh_theme()
    }

    fn shortcuts(&self) -> Shortcuts<Message> {
        // Ctrl+1 … Ctrl+9: the first nine pages; Ctrl+F finds a setting
        let mut list: Vec<Shortcut<Message>> = PageId::ALL[..9]
            .iter()
            .enumerate()
            .map(|(i, p)| Shortcut::new(&format!("Ctrl+{}", i + 1), Message::Shortcut(*p)).global())
            .collect();
        list.push(Shortcut::new("Ctrl+F", Message::Find(FindMsg::Open)).global());
        list.push(Shortcut::new("Esc", Message::Escape));
        Shortcuts::new(list)
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            self.cx.toasts.subscription().map(Message::Toast),
            window::events().filter_map(|(_, e)| match e {
                window::Event::Focused => Some(Message::Focused),
                _ => None,
            }),
        ];
        // every 10 s while the shell is not answering (or just missed)
        if !self.cx.shell_up || self.cx.misses > 0 {
            subs.push(ewe::iced::time::every(Duration::from_secs(10)).map(|_| Message::Probe));
        }
        if self.paint_pending {
            subs.push(window::frames().map(|_| Message::Painted));
        }
        subs.push(crate::pages::subscription(&self.pages, &self.cx));
        Subscription::batch(subs)
    }
}
