//! Wallpaper (WallpaperPane.svelte): the picture or video behind the
//! windows, for every display or one at a time — `hypr/generated/
//! wallpapers.conf` (hypr.js' text; `write_config` hands it to `ewe-conf set
//! desktop.wallpapers`), then `wallpaper.sh --reapply`, whose `error:` line
//! goes to the banner and whose `note:` line (or "Wallpaper applied") is the
//! toast.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ewe::dialog::{FileFilter, OpenRequest};
use ewe::iced::widget::{Stack, button as iced_button, container};
use ewe::prelude::*;
use ewe::theme::Text as TextClass;
use ewe::widget::image::{Corner, Fit, ImageLoaded, ImageSource, Images, ThumbSize};
use ewe::widget::{badge, empty_state, image};
use settings_core::hypr::wallpapers::{
    WallpapersConf, is_gif, is_video, parse_wallpapers_conf, wallpapers_conf_text,
};
use settings_core::look::{fit_hint, folder_name, reapply_outcome, wallpaper_backends};

use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{Cx, Ran};
use crate::grid::fill_grid;
use crate::parts::{self, Choice, alert, group, page, select_row, toggle_row};
use crate::style;

const CONF: &str = "hypr/generated/wallpapers.conf";

#[derive(Default)]
pub struct State {
    /// The mount's reads are in.
    pub loaded: bool,
    pub conf: WallpapersConf,
    /// "*" (all displays) or an output's name.
    pub target: String,
    /// The folder the pictures come from.
    pub dir: String,
    pub files: Vec<String>,
    /// The displays that are on.
    pub outputs: Vec<String>,
    pub img_backend: String,
    pub video_backend: String,
    pub images: Images,
    /// Pictures that could not be read (named instead of drawn).
    pub broken: BTreeSet<String>,
}

/// What the mount reads.
#[derive(Debug, Clone, Default)]
pub struct Read {
    pub conf: Option<WallpapersConf>,
    pub outputs: Option<Vec<String>>,
    pub backends: Option<(String, String)>,
    pub dir: Option<String>,
    pub files: Option<Vec<String>>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Read(Box<Ran<Read>>),
    Target(String),
    Fit(String),
    Mute,
    /// A picture picked (from the grid or Choose file…).
    Assign(String),
    Browse,
    Picked(Option<Vec<PathBuf>>),
    /// The folder of a file picked elsewhere, listed.
    Listed(String, Vec<String>),
    /// The write and the reapply's answer.
    Wrote(Box<Ran<Result<String, String>>>),
    Thumb(ImageLoaded),
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Wallpaper(msg))
}

pub fn open(st: &mut State, cx: &mut Cx) -> Task<Message> {
    st.target = "*".into();
    crate::job!(cx, |r| m(Msg::Read(Box::new(r))), |api, st, fx, out| {
        let mut read = Read::default();
        if let Ok(text) = api.read_config(CONF.into()).await {
            read.conf = Some(parse_wallpapers_conf(&text));
        }
        if let Ok(mons) = api.monitors().await {
            read.outputs = mons.as_array().map(|a| {
                a.iter()
                    .filter(|m| !m.get("disabled").and_then(|d| d.as_bool()).unwrap_or(false))
                    .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(String::from))
                    .collect()
            });
        }
        if let Ok(out) = api.wallpaper_backend().await {
            read.backends = Some(wallpaper_backends(&out));
        }
        if let Ok(dir) = api.default_wallpaper_dir().await {
            read.files = api.list_wallpapers(dir.clone()).await.ok();
            read.dir = Some(dir);
        }
        out.data = Some(read);
    })
}

/// The thumbnails the grid needs, off the UI thread.
fn thumbs(st: &mut State) -> Task<Message> {
    let tasks: Vec<Task<Message>> = st
        .files
        .iter()
        .filter(|f| !is_video(f))
        .map(|f| ImageSource::thumbnail(f.clone(), ThumbSize::Large))
        .filter(|src| st.images.state(src).is_none())
        .collect::<Vec<_>>()
        .into_iter()
        .map(|src| st.images.load(src).map(|l| m(Msg::Thumb(l))))
        .collect();
    Task::batch(tasks)
}

/// `write()`: the conf, then the reapply.
fn write(st: &State, cx: &Cx) -> Task<Message> {
    let text = wallpapers_conf_text(&st.conf.mode, st.conf.mute, &st.conf.map);
    crate::job!(cx, |r| m(Msg::Wrote(Box::new(r))), |api, st, fx, out| {
        api.write_config(CONF.into(), text).await?;
        out.data = Some(match api.wallpaper_reapply().await {
            Ok(o) => reapply_outcome(&o),
            Err(e) => Err(e),
        });
    })
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Read(mut r) => {
            cx.landed(&mut r);
            let read = r.data.take().unwrap_or_default();
            if let Some(c) = read.conf {
                st.conf = c;
            }
            if let Some(o) = read.outputs {
                st.outputs = o;
            }
            if let Some((i, v)) = read.backends {
                st.img_backend = i;
                st.video_backend = v;
            }
            if let Some(d) = read.dir {
                st.dir = d;
            }
            if let Some(f) = read.files {
                st.files = f;
            }
            st.loaded = true;
            thumbs(st)
        }
        Msg::Target(t) => {
            st.target = t;
            Task::none()
        }
        Msg::Fit(mode) => {
            st.conf.mode = mode;
            if st.conf.map.is_empty() {
                Task::none()
            } else {
                write(st, cx)
            }
        }
        Msg::Mute => {
            st.conf.mute = !st.conf.mute;
            write(st, cx)
        }
        Msg::Assign(path) => {
            if is_video(&path) && st.video_backend.is_empty() {
                cx.fail("Video wallpapers need the mpvpaper package. Install it from Komble, then pick the video again.");
                return Task::none();
            }
            if is_gif(&path) && st.img_backend == "swaybg" {
                cx.fail("This GIF stays still until the awww package is installed. Komble can install it.");
            }
            if st.target == "*" {
                // "all displays" replaces the per-display picks
                st.conf.map = vec![("*".into(), path)];
            } else {
                let t = st.target.clone();
                st.conf.set(&t, &path);
            }
            write(st, cx)
        }
        Msg::Browse => {
            let filter = FileFilter::new("Wallpapers");
            let filter = [
                "jpg", "jpeg", "png", "webp", "gif", "mp4", "webm", "mkv", "mov", "m4v",
            ]
            .iter()
            .fold(filter, |f, e| f.glob(format!("*.{e}")));
            ewe::dialog::open_file(OpenRequest::new("Choose a wallpaper").filter(filter))
                .map(|p| m(Msg::Picked(p)))
        }
        Msg::Picked(Some(paths)) => {
            let Some(p) = paths.first() else {
                return Task::none();
            };
            let path = p.to_string_lossy().to_string();
            let assign = update(st, cx, Msg::Assign(path.clone()));
            let parent = p
                .parent()
                .map(|d| d.to_string_lossy().to_string())
                .unwrap_or_default();
            if parent.is_empty() || parent == st.dir {
                return assign;
            }
            let api = cx.api.clone();
            let list = Task::perform(
                async move {
                    let files = api
                        .list_wallpapers(parent.clone())
                        .await
                        .unwrap_or_default();
                    (parent, files)
                },
                |(d, f)| m(Msg::Listed(d, f)),
            );
            Task::batch([assign, list])
        }
        Msg::Picked(None) => Task::none(),
        Msg::Listed(dir, files) => {
            st.dir = dir;
            st.files = files;
            thumbs(st)
        }
        Msg::Wrote(mut r) => {
            cx.landed(&mut r);
            match r.data.take() {
                Some(Ok(words)) => cx.say(words, settings_core::flow::Tone::Success),
                Some(Err(e)) => cx.fail(e),
                // the write itself failed: the page's unhandled rejection
                None => eprintln!("ewe-settings: wallpaper: {}", r.failed.unwrap_or_default()),
            }
            Task::none()
        }
        Msg::Thumb(l) => {
            if let Err(e) = &l.result {
                eprintln!("ewe-settings: wallpaper preview: {e}");
                st.broken
                    .insert(l.source.path().to_string_lossy().to_string());
            }
            st.images.update(l);
            Task::none()
        }
    }
}

/// `currentFor(t)`: the picture a display (or all of them) shows.
fn current_for<'a>(st: &'a State, t: &str) -> &'a str {
    st.conf.get(t).or_else(|| st.conf.get("*")).unwrap_or("")
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let any_video = st.conf.map.iter().any(|(_, v)| is_video(v));
    let any_animated = st.conf.map.iter().any(|(_, v)| is_video(v) || is_gif(v));
    let folder = if st.dir.is_empty() {
        String::new()
    } else {
        folder_name(&st.dir)
    };

    let mut options = group("Options")
        .first(true)
        .desc("Applied now and every time you sign in. A display you plug in gets its wallpaper by itself.");
    if st.outputs.len() > 1 {
        let mut opts = vec![Choice {
            value: "*".into(),
            label: "All displays".into(),
        }];
        opts.extend(st.outputs.iter().map(|o| Choice {
            value: o.clone(),
            label: o.clone(),
        }));
        options = options.row(select_row("Set for", opts, &st.target, false, |v| {
            m(Msg::Target(v))
        }));
    }
    options = options.row(
        select_row(
            "Fit",
            parts::choices(&[
                ("fill", "Fill"),
                ("fit", "Fit"),
                ("center", "Center"),
                ("tile", "Tile"),
            ]),
            &st.conf.mode,
            false,
            |v| m(Msg::Fit(v)),
        )
        .sub(fit_hint(&st.conf.mode)),
    );
    options = options.row(toggle_row(
        "Mute video wallpapers",
        if any_video {
            ""
        } else {
            "For when a video is the wallpaper"
        },
        st.conf.mute,
        !any_video,
        |_| m(Msg::Mute),
    ));

    let mut blocks = vec![options.view(cx)];
    if any_animated {
        blocks.push(
            alert(
                Tone::Warning,
                None,
                Some("Moving wallpapers keep the graphics card busy all the time, which uses noticeably more battery."),
            )
            .into(),
        );
    }
    if !st.files.is_empty() {
        let cur = current_for(st, &st.target);
        let tiles: Vec<Element<'a, Message>> =
            st.files.iter().map(|f| tile(st, f, cur == f)).collect();
        let desc = if folder.is_empty() {
            String::new()
        } else {
            format!("From the folder “{folder}”. Choose file… takes one from anywhere.")
        };
        let grid = fill_grid(tiles, 5.0 * s.control_md, s.space_s + s.space_xs).aspect(10.0 / 16.0);
        blocks.push(group("Pictures").desc(desc).bare().block(grid).view(cx));
    } else if !st.dir.is_empty() {
        let what = if folder.is_empty() {
            "wallpaper folder".to_string()
        } else {
            format!("“{folder}” folder")
        };
        let empty = empty_state("image", "No pictures or videos here")
            .description(format!(
                "The {what} is empty. Choose a file to use one from anywhere."
            ))
            .action(ewe::widget::button("Choose file…").on_press(m(Msg::Browse)));
        blocks.push(group("Pictures").block(empty).view(cx));
    }
    let action = parts::page_action(
        cx,
        "Choose file",
        ewe::widget::button("Choose file…").on_press(m(Msg::Browse)),
    );
    page(
        cx,
        "Wallpaper",
        "The picture or video behind your windows, for every display or one at a time.",
        Some(action),
        blocks,
    )
}

/// One picture of the grid (`.ewe-wallitem`): the picture (a film glyph for
/// a video, its name for one that could not be read), a Video or GIF badge,
/// the check on the one in use.
fn tile<'a>(st: &'a State, f: &'a str, cur: bool) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let name = f.rsplit('/').next().unwrap_or(f);
    let picture: Element<'a, Message> = if is_video(f) {
        container(icon("film").size(IconSize::Xl))
            .center(Length::Fill)
            .class(style::wall_fallback())
            .into()
    } else if st.broken.contains(f) {
        container(
            ewe::iced::widget::column![
                styled(Type::Caption, name).class(TextClass::Secondary),
                styled(Type::Caption, "No preview").class(TextClass::Muted)
            ]
            .spacing(s.space_xxs)
            .align_x(Alignment::Center),
        )
        .center(Length::Fill)
        .padding(Padding::from([0.0, s.space_s]))
        .class(style::wall_fallback())
        .into()
    } else {
        let src = ImageSource::thumbnail(f.to_string(), ThumbSize::Large);
        image(st.images.get(&src))
            .width(Length::Fill)
            .height(Length::Fill)
            .fit(Fit::Cover)
            .corner(Corner::Primary)
            .into()
    };
    let mut layers = Stack::new()
        .width(Length::Fill)
        .height(Length::Fill)
        .push(picture);
    if is_video(f) || is_gif(f) {
        let b = badge(if is_video(f) { "Video" } else { "GIF" })
            .tone(Tone::Accent)
            .solid();
        layers = layers.push(
            container(b)
                .align_bottom(Length::Fill)
                .align_left(Length::Fill)
                .padding(s.space_xs),
        );
    }
    if cur {
        // the 2px `surface-base` ring inside the accent edge, then the check
        layers = layers.push(
            container(ewe::iced::widget::space())
                .width(Length::Fill)
                .height(Length::Fill)
                .class(style::wall_ring()),
        );
        let check = container(icon("check").size(IconSize::Xs))
            .center(s.line_md)
            .class(style::check_disc());
        layers = layers.push(
            container(check)
                .align_top(Length::Fill)
                .align_right(Length::Fill)
                .padding(s.space_xs),
        );
    }
    let edge = if cur {
        t.shape.border_2
    } else {
        t.shape.border_1
    };
    let frame = container(layers)
        .padding(edge)
        .width(Length::Fill)
        .height(Length::Fill)
        .class(style::wall_frame(cur));
    let b = iced_button(frame)
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .class(style::bare_button())
        .on_press(m(Msg::Assign(f.to_string())));
    ewe::widget::tooltip(b, name).into()
}

pub fn layers<'a>(_st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    Layers::default()
}

pub fn subscription(_st: &State, _cx: &Cx) -> Subscription<Message> {
    Subscription::none()
}

/// The reference scenes: the shipped set, the empty folder, a video (scrolled).
pub fn scene(_st: &mut State, _cx: &mut Cx, scene: &str) -> Task<Message> {
    match scene {
        "wallpaper-video" => crate::demo::scroll_end(),
        _ => Task::none(),
    }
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
