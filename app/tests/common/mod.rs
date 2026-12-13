//! What the app's tests share: the window over the demo's answers with every
//! call written down ([`Tap`]), and the window's task loop without a window
//! ([`Runner`]: iced's task streams on a tokio runtime, the messages fed back
//! to `update` as they come). Nothing reaches the system: the demo never runs
//! a command, `ewe-conf`, `hyprctl`, `qs` or colorscheme.sh.

#![allow(dead_code)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ewe::app::{App, Core};
use ewe::iced::futures::StreamExt;
use ewe::iced::futures::stream::{BoxStream, SelectAll};
use ewe::iced::{Size, Task};
use ewe::test;
use ewe_settings::demo::Demo;
use ewe_settings::launch::Launch;
use ewe_settings::{Message, Settings};
use iced_runtime::Action;
use serde_json::Value;
use settings_core::api::{Api, Fake};

/// The demo's answers, every call written down; `answer` overrides one.
pub struct Tap {
    pub demo: Demo,
    pub calls: Mutex<Vec<(String, Value)>>,
    pub overrides: Mutex<Vec<(String, Result<Value, String>)>>,
    /// Commands that never answer from now on (a hung back end).
    pub hung: Mutex<Vec<String>>,
}

impl Tap {
    pub fn new(demo: Demo) -> Arc<Tap> {
        Arc::new(Tap {
            demo,
            calls: Mutex::new(Vec::new()),
            overrides: Mutex::new(Vec::new()),
            hung: Mutex::new(Vec::new()),
        })
    }

    pub fn answer(&self, cmd: &str, v: Result<Value, String>) {
        self.overrides.lock().unwrap().push((cmd.to_string(), v));
    }

    /// `cmd` never answers from now on.
    pub fn hang(&self, cmd: &str) {
        self.hung.lock().unwrap().push(cmd.to_string());
    }

    /// `cmd` answers again.
    pub fn unhang(&self, cmd: &str) {
        self.hung.lock().unwrap().retain(|c| c != cmd);
    }

    pub fn calls(&self) -> Vec<(String, Value)> {
        self.calls.lock().unwrap().clone()
    }

    pub fn take(&self) -> Vec<(String, Value)> {
        std::mem::take(&mut *self.calls.lock().unwrap())
    }

    pub fn names(&self) -> Vec<String> {
        self.calls().into_iter().map(|(c, _)| c).collect()
    }

    /// The calls of `cmd`, their arguments.
    pub fn of(&self, cmd: &str) -> Vec<Value> {
        self.calls()
            .into_iter()
            .filter(|(c, _)| c == cmd)
            .map(|(_, a)| a)
            .collect()
    }
}

impl Fake for Tap {
    fn invoke(&self, cmd: &str, args: &Value) -> Result<Value, String> {
        self.calls
            .lock()
            .unwrap()
            .push((cmd.to_string(), args.clone()));
        if let Some((_, v)) = self
            .overrides
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|(c, _)| c == cmd)
        {
            return v.clone();
        }
        self.demo.invoke(cmd, args)
    }

    fn hangs(&self, cmd: &str, args: &Value) -> bool {
        let hung = self.hung.lock().unwrap().iter().any(|c| c == cmd) || self.demo.hangs(cmd, args);
        if hung {
            // asked, never answered: still written down
            self.calls
                .lock()
                .unwrap()
                .push((cmd.to_string(), args.clone()));
        }
        hung
    }
}

/// The window on `tap`, no task run yet.
pub fn app_on(tap: &Arc<Tap>) -> Settings {
    Settings::new(Api::fake(tap.clone()), true, Launch::default())
}

pub fn core() -> Core {
    test::core_sized::<Settings>(Size::new(1020.0, 700.0))
}

/// The window's task loop, without the window.
pub struct Runner {
    rt: tokio::runtime::Runtime,
    streams: SelectAll<BoxStream<'static, Action<Message>>>,
    pub log: Vec<Message>,
}

impl Default for Runner {
    fn default() -> Self {
        Runner::new()
    }
}

impl Runner {
    pub fn new() -> Runner {
        Runner {
            rt: tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
                .expect("a runtime"),
            streams: SelectAll::new(),
            log: Vec::new(),
        }
    }

    pub fn push(&mut self, t: Task<Message>) {
        if let Some(s) = iced_runtime::task::into_stream(t) {
            self.streams.push(s);
        }
    }

    /// `m` through `update`, its tasks queued.
    pub fn send(&mut self, a: &mut Settings, core: &Core, m: Message) {
        let t = a.update(core, m);
        self.push(t);
    }

    /// Run until `until(a)` holds (true) or `limit` passes (false).
    pub fn run(
        &mut self,
        a: &mut Settings,
        core: &Core,
        limit: Duration,
        until: impl Fn(&Settings) -> bool,
    ) -> bool {
        let Runner { rt, streams, log } = self;
        rt.block_on(async {
            let deadline = tokio::time::Instant::now() + limit;
            loop {
                if until(a) {
                    return true;
                }
                match tokio::time::timeout_at(deadline, streams.next()).await {
                    Ok(Some(Action::Output(m))) => {
                        log.push(m.clone());
                        let t = a.update(core, m);
                        if let Some(s) = iced_runtime::task::into_stream(t) {
                            streams.push(s);
                        }
                    }
                    Ok(Some(_)) => {}
                    Ok(None) | Err(_) => return until(a),
                }
            }
        })
    }

    /// Run everything queued to its end (or `limit`).
    pub fn settle(&mut self, a: &mut Settings, core: &Core, limit: Duration) {
        self.run(a, core, limit, |_| false);
    }
}

pub const SOON: Duration = Duration::from_secs(5);

/// The window started (App.svelte's onMount and the first page's reads), its
/// answers in.
pub fn started(tap: &Arc<Tap>, core: &Core, run: &mut Runner) -> Settings {
    let mut a = app_on(tap);
    let t = a.start();
    run.push(t);
    run.run(&mut a, core, SOON, |a| {
        a.cx.theme.is_some()
            && !a.cx.version.is_empty()
            && a.cx.addons.loaded
            && !a.pages.appearance.schemes.is_empty()
    });
    a
}
