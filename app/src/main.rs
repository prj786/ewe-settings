//! ewe Settings on libewe (`docs/SETTINGS-LIBEWE.md`). `ewe-settings-next
//! --version` prints JSON; `--page <id>` / `--page=<id>` opens a page (also
//! handed to a running instance); `--shot=<scene>` is a screenshot scene on
//! the demo's answers (`scripts/shot.sh`).

fn main() -> ewe::iced::Result {
    ewe_settings::trace::mark("main");
    // The software renderer unless the environment chose one: ewe Files
    // measured wgpu at ~250 ms of start-up and ~150 MB of PSS for a window of
    // text and small pictures that tiny-skia draws the same
    // (ewe-apps docs/FILES-LIBEWE.md, "Renderer"). ICED_BACKEND=wgpu turns it on.
    if std::env::var_os("ICED_BACKEND").is_none() {
        // SAFETY: the first thing main does, before any thread exists.
        unsafe { std::env::set_var("ICED_BACKEND", "tiny-skia") };
    }
    ewe::app::run::<ewe_settings::Settings>()
}
