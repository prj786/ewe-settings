//! User (UserPane.svelte): who you are on this computer — your picture (in
//! the shape you pick), your name (click it to change it), how long you have
//! been signed in — and the accounts it is signed in to, read only: the
//! Nextcloud account and Settings sync (ewe Sync owns every verb that
//! changes them: RFC-005/006), and Google (optional, also connected in ewe
//! Sync). This window never touches a token; the statuses are the shell's
//! (`qs ipc call cloud status`, `google status`).
//!
//! Reads: `sync_app_installed`, then `user_info`, `cloud status`, `google
//! status`, `google_client_info` in turn — every 2 s while anything is in
//! flight or signed out, else every 14 s. Writes (never outside the demo in
//! tests and shots): `save_avatar` (a picture from the file chooser, its
//! centre cut to 512² PNG; or the account's picture), `set_real_name`, the
//! shape (`avatarShape` in the prefs).

use std::path::PathBuf;
use std::time::Duration;

use ewe::dialog::{FileFilter, OpenRequest};
use ewe::iced::widget::{Column, button as iced_button, column, container, row, space};
use ewe::iced::{Event, Pixels, keyboard, mouse, widget::Id};
use ewe::prelude::*;
use ewe::theme::{Button, Text as TextClass, color};
use ewe::widget::image::{ImageLoaded, ImageSource, Images};
use ewe::widget::{button, text_field};
use serde_json::{Value, json};
use settings_core::flow::Tone as Said;

use super::system::intl;
use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{Cx, Ran};
use crate::parts::{Shape, face, face_source, group, kv, letter, meter, page, row_of, seg};

#[derive(Default)]
pub struct State {
    /// `user_info`: `{ user, host, realName, uptime, hasFace }`.
    pub info: Option<Value>,
    /// ewe Sync is installed ("Open ewe Sync", "Sign in…").
    pub sync_app: bool,
    /// `qs ipc call cloud status` (None: no answer yet).
    pub cloud: Option<Value>,
    /// `qs ipc call google status`.
    pub google: Option<Value>,
    /// `google_client_info` (None: it failed; an empty answer is "falsy").
    pub gclient: Option<Value>,
    pub name_edit: String,
    pub editing_name: bool,
    pub images: Images,
    /// The pictures asked for, as they were asked.
    face_src: Option<ImageSource>,
    cloud_src: Option<ImageSource>,
    /// Two-second ticks since the page opened (every 7th reads anyway).
    polls: u32,
    /// A refresh is on its way (the next tick waits for it).
    refreshing: bool,
    /// A read was asked while one was out: it runs once that one ends (a
    /// change made meanwhile is not missed).
    again: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    SyncApp(bool),
    Info(Result<Value, String>),
    /// `ipcStatus`: the raw answer (an error or "" keeps the last good one).
    Cloud(Result<String, String>),
    Google(Result<String, String>),
    GClient(Option<Value>),
    Poll,
    Image(ImageLoaded),
    PickAvatar,
    Picked(Option<Vec<PathBuf>>),
    UseCloudPhoto,
    /// The picture cut to 512² PNG, base64 (or why it could not be read).
    Cropped(Result<String, String>),
    Saved(Box<Ran<String>>),
    EditName,
    NameInput(String),
    SaveName,
    NameSaved(Box<Ran>),
    /// A press or Tab while the name is edited: did the field lose focus?
    Pointer,
    Focus(bool),
    Shape(String),
    ShapeSet(Box<Ran>),
    OpenSync,
    SyncOpened(Result<bool, String>),
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::User(msg))
}

/// The name field (focused when the name is clicked).
fn name_id() -> Id {
    Id::new("user-name")
}

fn str_of<'v>(v: &'v Value, k: &str) -> &'v str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// JavaScript truthiness of an answer's field.
fn truthy(v: Option<&Value>) -> bool {
    v.is_some_and(|v| settings_core::js::Val::from_value(v).truthy())
}

fn yes(v: &Value, k: &str) -> bool {
    truthy(v.get(k))
}

/// `fmtBytes(n)`: "60 MB", "8.0 GB".
pub fn fmt_bytes(n: f64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut n = if n.is_finite() { n } else { 0.0 };
    let mut i = 0;
    while n >= 1024.0 && i < units.len() - 1 {
        n /= 1024.0;
        i += 1;
    }
    let num = if n < 10.0 && i > 0 {
        settings_core::js::to_fixed(n, 1)
    } else {
        settings_core::js::num(settings_core::js::round(n))
    };
    format!("{num} {}", units[i])
}

/// `Number(x) || 0`.
fn number(v: Option<&Value>) -> f64 {
    let n = v.map_or(0.0, |v| settings_core::js::Val::from_value(v).to_number());
    if n.is_nan() { 0.0 } else { n }
}

/// `quotaPct`: the share of the account's storage in use, whole percent
/// (None: no total).
pub fn quota_pct(cloud: &Value) -> Option<f64> {
    let q = cloud.get("quota")?;
    let total = number(q.get("total"));
    if total <= 0.0 {
        return None;
    }
    let used = number(q.get("used"));
    Some(settings_core::js::round(used / total * 100.0).min(100.0))
}

/// `ipcStatus`: the answer when it reads, else the last good one.
fn status(raw: Result<String, String>, prev: Option<Value>) -> Option<Value> {
    match raw {
        Ok(r) if !r.trim().is_empty() => serde_json::from_str(r.trim()).ok().or(prev),
        _ => prev,
    }
}

/// The sync row's description.
pub fn sync_sub(c: &Value) -> String {
    let err = str_of(c, "syncError");
    if str_of(c, "syncState") == "syncing" {
        "Syncing…".into()
    } else if yes(c, "syncConflict") {
        if err.is_empty() {
            "The copy in your account changed since this computer last synced.".into()
        } else {
            err.into()
        }
    } else if !err.is_empty() {
        err.into()
    } else if !yes(c, "lastSync") {
        "Nothing is uploaded until you back up this computer in ewe Sync.".into()
    } else if yes(c, "inSync") {
        "Up to date".into()
    } else {
        "Changed since the last sync".into()
    }
}

/// The face's path: `~/.face` (the demo's: a shipped wallpaper).
fn face_path(demo: bool) -> String {
    if demo {
        return crate::demo::WALLS[3].into();
    }
    std::env::var("HOME").map_or_else(|_| String::new(), |h| format!("{h}/.face"))
}

/// The account's picture as ewe-cloud cached it (the demo's: a wallpaper).
fn cloud_path(c: &Value, demo: bool) -> Option<String> {
    let p = str_of(c, "avatarPath");
    if p.is_empty() {
        None
    } else if demo {
        Some(crate::demo::WALLS[2].into())
    } else {
        Some(p.into())
    }
}

/// The picture side on the page (`.ewe-avatar--xl`: `icon-4xl`) and the
/// account row's (`.ewe-avatar`: `control-lg`).
fn sides() -> (f32, f32) {
    let s = ewe::theme::tokens().size;
    (s.icon_4xl, s.control_lg)
}

fn shape(cx: &Cx) -> Shape {
    Shape::from_pref(
        cx.stores
            .prefs
            .get("avatarShape")
            .and_then(Value::as_str)
            .unwrap_or(""),
    )
}

/// Ask for the pictures the page shows now (the face in the shape picked,
/// the account's picture), once each.
fn pictures(st: &mut State, cx: &Cx) -> Task<Message> {
    let (big, small) = sides();
    let mut tasks = Vec::new();
    let face = st
        .info
        .as_ref()
        .filter(|i| yes(i, "hasFace"))
        .map(|_| face_source(&face_path(cx.demo), big, shape(cx)));
    if let Some(src) = &face
        && st.images.state(src).is_none()
    {
        tasks.push(st.images.load(src.clone()).map(|l| m(Msg::Image(l))));
    }
    st.face_src = face;
    let cloud = st
        .cloud
        .as_ref()
        .filter(|c| yes(c, "signedIn"))
        .and_then(|c| cloud_path(c, cx.demo))
        .map(|p| face_source(&p, small, Shape::Circle));
    if let Some(src) = &cloud
        && st.images.state(src).is_none()
    {
        tasks.push(st.images.load(src.clone()).map(|l| m(Msg::Image(l))));
    }
    st.cloud_src = cloud;
    Task::batch(tasks)
}

/// `refresh()`: who you are, then the account, Google and the client file,
/// each landing as it comes.
fn refresh(st: &mut State, cx: &Cx) -> Task<Message> {
    if st.refreshing {
        st.again = true;
        return Task::none();
    }
    st.refreshing = true;
    let api = cx.api.clone();
    let (a, b, c, d) = (api.clone(), api.clone(), api.clone(), api);
    Task::perform(async move { a.user_info().await }, |r| m(Msg::Info(r)))
        .chain(Task::perform(
            async move { b.qs_ipc("cloud".into(), "status".into(), None).await },
            |r| m(Msg::Cloud(r)),
        ))
        .chain(Task::perform(
            async move { c.qs_ipc("google".into(), "status".into(), None).await },
            |r| m(Msg::Google(r)),
        ))
        .chain(Task::perform(
            async move { d.google_client_info().await.ok() },
            |r| m(Msg::GClient(r)),
        ))
}

pub fn open(st: &mut State, cx: &mut Cx) -> Task<Message> {
    let api = cx.api.clone();
    let sync = Task::perform(
        async move { api.sync_app_installed().await.unwrap_or(false) },
        |v| m(Msg::SyncApp(v)),
    );
    Task::batch([sync, refresh(st, cx)])
}

/// The picture at `path` as the page's canvas drew it: its centre cut
/// square (`crop`; else the whole picture squeezed), 512² PNG, base64 — on a
/// thread of its own, never the window's.
fn to_png(path: PathBuf, crop: bool, failed: &'static str) -> Task<Message> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(encode_face(&path, crop).map_err(|_| failed.to_string()));
    });
    Task::perform(
        async move { rx.await.unwrap_or_else(|_| Err(failed.to_string())) },
        |r| m(Msg::Cropped(r)),
    )
}

/// The 512² PNG of the picture at `path`, base64 — turned upright first by
/// its EXIF orientation (a phone's portrait JPEG is stored on its side; the
/// browser's canvas drew it upright).
pub fn encode_face(path: &std::path::Path, crop: bool) -> Result<String, String> {
    use image::ImageDecoder;
    let fail = |e: image::ImageError| e.to_string();
    let decoder = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .into_decoder()
        .map_err(fail)?;
    let mut decoder = decoder;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = image::DynamicImage::from_decoder(decoder).map_err(fail)?;
    img.apply_orientation(orientation);
    let img = if crop {
        let side = img.width().min(img.height());
        img.crop_imm(
            (img.width() - side) / 2,
            (img.height() - side) / 2,
            side,
            side,
        )
    } else {
        img
    };
    let img = img.resize_exact(512, 512, image::imageops::FilterType::Triangle);
    let mut png = Vec::new();
    img.to_rgba8()
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(base64(&png))
}

/// Standard base64 with padding (what `canvas.toDataURL` carried).
pub fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(A[(n >> 18) as usize & 63] as char);
        out.push(A[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            A[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            A[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::SyncApp(v) => {
            st.sync_app = v;
            Task::none()
        }
        Msg::Info(r) => {
            match r {
                Ok(v) => st.info = Some(v),
                Err(e) => cx.fail(e),
            }
            pictures(st, cx)
        }
        Msg::Cloud(r) => {
            let was = st.cloud.as_ref().is_some_and(|c| yes(c, "signedIn"));
            st.cloud = status(r, st.cloud.take());
            let now = st.cloud.as_ref().is_some_and(|c| yes(c, "signedIn"));
            if now
                && !was
                && let Some(src) = st.cloud_src.take()
                && let ImageSource::Cover { path, .. } = &src
            {
                // signed in again: the account's picture may be another
                st.images.forget(path);
            }
            pictures(st, cx)
        }
        Msg::Google(r) => {
            st.google = status(r, st.google.take());
            Task::none()
        }
        Msg::GClient(v) => {
            st.gclient = v;
            st.refreshing = false;
            if std::mem::take(&mut st.again) {
                return refresh(st, cx);
            }
            Task::none()
        }
        Msg::Poll => {
            st.polls += 1;
            // live while anything is in flight or signed out (Wi-Fi joined on
            // Network must bring Sign in back without a reopen); every 14 s
            // otherwise
            let live = match &st.cloud {
                None => true,
                Some(c) => {
                    yes(c, "busy")
                        || str_of(c, "syncState") == "syncing"
                        || yes(c, "pendingRestore")
                        || !yes(c, "signedIn")
                }
            } || st.google.as_ref().is_some_and(|g| yes(g, "busy"));
            let read = if live || st.polls.is_multiple_of(7) {
                refresh(st, cx)
            } else {
                Task::none()
            };
            // the shape may have come in with the prefs meanwhile
            Task::batch([read, pictures(st, cx)])
        }
        Msg::Image(l) => {
            st.images.update(l);
            Task::none()
        }
        Msg::PickAvatar => {
            let filter = ["jpg", "jpeg", "png", "webp"]
                .iter()
                .fold(FileFilter::new("Images"), |f, e| f.glob(format!("*.{e}")));
            ewe::dialog::open_file(OpenRequest::new("Change picture").filter(filter))
                .map(|p| m(Msg::Picked(p)))
        }
        Msg::Picked(Some(paths)) => match paths.into_iter().next() {
            Some(p) => to_png(p, true, "Error: could not read the image"),
            None => Task::none(),
        },
        Msg::Picked(None) => Task::none(),
        Msg::UseCloudPhoto => match st.cloud.as_ref().and_then(|c| cloud_path(c, cx.demo)) {
            Some(p) => to_png(p.into(), false, "Error: could not read the account avatar"),
            None => Task::none(),
        },
        Msg::Cropped(Err(e)) => {
            cx.fail(e);
            Task::none()
        }
        Msg::Cropped(Ok(b64)) => {
            crate::job!(cx, |r| m(Msg::Saved(Box::new(r))), |api, st, fx, out| {
                out.data = Some(api.save_avatar(b64).await?);
            })
        }
        Msg::Saved(mut r) => {
            cx.landed(&mut r);
            if let Some(e) = r.failed {
                cx.fail(e);
                return Task::none();
            }
            match r.data.unwrap_or_default() {
                w if !w.is_empty() => cx.fail(w),
                _ => cx.say("Picture changed", Said::Success),
            }
            // `faceVersion++`: the picture is read again
            st.images.forget(std::path::Path::new(&face_path(cx.demo)));
            st.face_src = None;
            refresh(st, cx)
        }
        Msg::EditName => {
            st.name_edit = st
                .info
                .as_ref()
                .map_or(String::new(), |i| str_of(i, "realName").to_string());
            st.editing_name = true;
            ewe::focus::to(name_id())
        }
        Msg::NameInput(v) => {
            st.name_edit = v;
            Task::none()
        }
        Msg::SaveName => {
            if !st.editing_name {
                return Task::none();
            }
            st.editing_name = false;
            let name = st.name_edit.trim().to_string();
            let real = st.info.as_ref().map_or("", |i| str_of(i, "realName"));
            if name.is_empty() || name == real {
                return Task::none();
            }
            crate::job!(
                cx,
                |r| m(Msg::NameSaved(Box::new(r))),
                |api, st, fx, out| {
                    api.set_real_name(name).await?;
                    fx.applied("Name updated");
                }
            )
        }
        Msg::NameSaved(mut r) => {
            cx.landed(&mut r);
            match r.failed {
                Some(e) => {
                    cx.fail(e);
                    Task::none()
                }
                None => refresh(st, cx),
            }
        }
        Msg::Pointer if st.editing_name => {
            ewe::iced::widget::operation::is_focused(name_id()).map(|f| m(Msg::Focus(f)))
        }
        Msg::Pointer => Task::none(),
        // the field lost the keyboard: the name is saved (`on:blur`)
        Msg::Focus(false) if st.editing_name => update(st, cx, Msg::SaveName),
        Msg::Focus(_) => Task::none(),
        Msg::Shape(v) => crate::job!(cx, |r| m(Msg::ShapeSet(Box::new(r))), |api, st, fx, out| {
            settings_core::overrides::set_prefs(api, st, json!({ "avatarShape": v })).await?;
        }),
        Msg::ShapeSet(mut r) => {
            cx.landed(&mut r);
            if let Some(e) = r.failed {
                // the page left it to the console
                eprintln!("ewe-settings: avatar shape: {e}");
            }
            pictures(st, cx)
        }
        Msg::OpenSync => {
            let api = cx.api.clone();
            Task::perform(async move { api.open_sync_app().await }, |r| {
                m(Msg::SyncOpened(r))
            })
        }
        Msg::SyncOpened(r) => {
            if let Err(e) = r {
                cx.fail(e);
            }
            Task::none()
        }
    }
}

/// `.user-name`: the name as a button — `font-size-lg`, semibold,
/// `text-primary`, no box.
fn name_button() -> Button<'static> {
    Button::custom(|t: &Theme, _status| {
        let c = &t.tokens().color;
        ewe::iced::widget::button::Style {
            background: None,
            text_color: color(c.text_primary),
            ..Default::default()
        }
    })
}

/// "You": the picture, the name and where you are, the picture's buttons.
fn you<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let (big, _) = sides();
    let info = st.info.as_ref();
    let real = info.map_or("", |i| str_of(i, "realName"));
    let user = info.map_or("", |i| str_of(i, "user"));
    let who = if !real.is_empty() { real } else { user };
    let pic = face(
        &st.images,
        st.face_src.as_ref(),
        letter(if who.is_empty() { "?" } else { who }),
        big,
        s.font_2xl,
        shape(cx),
    );
    let name: Element<'a, Message> = if st.editing_name {
        text_field("", st.name_edit.clone())
            .id(name_id())
            .on_input(|v| m(Msg::NameInput(v)))
            .on_submit(m(Msg::SaveName))
            .width(Length::Fill)
            .into()
    } else {
        iced_button(
            ewe::iced::widget::text(if who.is_empty() { "…" } else { who }.to_string())
                .size(s.font_lg)
                .line_height(Pixels(s.line_lg))
                .font(ewe::font::sans(ewe::iced::font::Weight::Semibold)),
        )
        .padding(0)
        .class(name_button())
        .on_press(m(Msg::EditName))
        .into()
    };
    let desc = match info {
        Some(i) => format!("{} on {}", str_of(i, "user"), str_of(i, "host")),
        None => String::new(),
    };
    let texts = column![
        name,
        styled(Type::Caption, desc)
            .class(TextClass::Muted)
            .width(Length::Fill)
    ]
    .width(Length::Fill);
    let mut buttons = Column::new()
        .spacing(s.space_s)
        .align_x(Alignment::End)
        .push(
            button("Change picture…")
                .size(ControlSize::Sm)
                .on_press(m(Msg::PickAvatar)),
        );
    if st
        .cloud
        .as_ref()
        .is_some_and(|c| yes(c, "signedIn") && !str_of(c, "avatarPath").is_empty())
    {
        buttons = buttons.push(
            button("Use account picture")
                .ghost()
                .size(ControlSize::Sm)
                .on_press(m(Msg::UseCloudPhoto)),
        );
    }
    container(
        row![pic, texts, buttons]
            .spacing(s.space_md)
            .align_y(Alignment::Center),
    )
    .padding(Padding::from([s.space_s, s.space_s]))
    .width(Length::Fill)
    .into()
}

/// A row of its own look: `lead` (an avatar), a medium-weight title and a
/// description (the account, a Google profile).
fn account_row<'a>(
    lead: Option<Element<'a, Message>>,
    title: String,
    desc: Element<'a, Message>,
) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let title = styled(Type::Body, title)
        .font(ewe::font::sans(ewe::iced::font::Weight::Medium))
        .class(TextClass::Primary)
        .width(Length::Fill);
    let texts = column![title, desc].width(Length::Fill);
    let mut line = row![]
        .spacing(s.space_s + s.space_xs)
        .align_y(Alignment::Center);
    if let Some(l) = lead {
        line = line.push(l);
    }
    line = line.push(texts);
    let pad = s.space_xs;
    container(
        row![
            space()
                .width(crate::parts::STRUT)
                .height(s.control_2xl - 2.0 * pad),
            line
        ]
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: pad,
        bottom: pad,
        left: s.space_s - crate::parts::NUDGE,
        right: s.space_s,
    })
    .width(Length::Fill)
    .into()
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let (_, small) = sides();
    let shape_value = match shape(cx) {
        Shape::Circle => "circle",
        Shape::Rounded => "rounded",
        Shape::Square => "square",
    };
    let mut you_group = group("You")
        .first(cx.shell_up)
        .setting("Picture and name", you(st, cx))
        .row(
            row_of("Picture shape")
                .sub("On the lock screen and in the shell")
                .trail(seg(
                    vec![
                        ("circle", "Circle"),
                        ("rounded", "Rounded"),
                        ("square", "Square"),
                    ],
                    shape_value,
                    false,
                    |v: &str| m(Msg::Shape(v.to_string())),
                )),
        );
    if let Some(up) = st
        .info
        .as_ref()
        .map(|i| str_of(i, "uptime"))
        .filter(|u| !u.is_empty())
    {
        you_group = you_group.row(kv("Signed in for", up));
    }

    let no_shell = st.cloud.is_none() && !cx.shell_up;
    let mut account = group("Nextcloud account");
    let mut sync =
        group("Settings sync").desc("Backups, restoring and your other computers are in ewe Sync.");
    match &st.cloud {
        None if no_shell => {
            account = account.row(
                row_of("Nextcloud account").sub("Can't be read while the shell isn't running."),
            );
            sync = sync.row(row_of("Sync status").sub(
                "Unknown while the shell isn't running. ewe Sync still backs up and restores.",
            ));
        }
        None => {
            account = account.row(row_of("Nextcloud account").sub("Reading…"));
            sync = sync.row(row_of("Sync status").sub("Reading…"));
        }
        Some(c) if !yes(c, "signedIn") => {
            let mut r = row_of("Not signed in")
                .setting("Nextcloud account")
                .sub("Sign in to keep your settings, files and calendar in your own cloud.");
            if st.sync_app {
                r = r.trail(
                    button("Sign in…")
                        .primary()
                        .size(ControlSize::Sm)
                        .on_press(m(Msg::OpenSync)),
                );
            }
            account = account.row(r);
            sync = sync.row(row_of("Sync status").sub(
                "Off. Sign in to bring this computer's settings, apps and look to the next one.",
            ));
        }
        Some(c) => {
            let name = [str_of(c, "displayName"), str_of(c, "user")]
                .into_iter()
                .find(|x| !x.is_empty())
                .unwrap_or("")
                .to_string();
            let lead = face(
                &st.images,
                st.cloud_src.as_ref(),
                letter(if name.is_empty() { "?" } else { &name }),
                small,
                s.font_s,
                Shape::Circle,
            );
            let email = str_of(c, "email");
            let host = [str_of(c, "serverHost"), str_of(c, "server")]
                .into_iter()
                .find(|x| !x.is_empty())
                .unwrap_or("");
            let where_ = if email.is_empty() {
                host.to_string()
            } else {
                format!("{email} · {host}")
            };
            let mut desc = row![styled(Type::Caption, where_).class(TextClass::Muted)];
            if yes(c, "offline") {
                desc = desc.push(
                    styled(Type::Caption, " · Offline").class(TextClass::Tone(Tone::Warning)),
                );
            }
            account = account.setting(
                "Nextcloud account",
                account_row(Some(lead), name, desc.into()),
            );
            let quota = c.get("quota").filter(|q| !q.is_null());
            if let Some(pct) = quota_pct(c) {
                let q = &c["quota"];
                let figure = format!(
                    "{} of {}",
                    fmt_bytes(number(q.get("used"))),
                    fmt_bytes(number(q.get("total")))
                );
                // `.ewe-row--block`: 40px at least, the meter at its top
                let pad = s.space_xs;
                account = account.block(
                    container(
                        row![
                            space()
                                .width(crate::parts::STRUT)
                                .height(s.control_xl - 2.0 * pad),
                            meter("Storage", figure, pct as f32)
                        ]
                        .align_y(Alignment::Start),
                    )
                    .padding(Padding {
                        top: pad,
                        bottom: pad,
                        left: s.space_s - crate::parts::NUDGE,
                        right: s.space_s,
                    })
                    .width(Length::Fill),
                );
            } else if let Some(q) = quota {
                account = account.row(kv(
                    "Storage",
                    format!("{} used", fmt_bytes(number(q.get("used")))),
                ));
            }
            let path = str_of(c, "filesPath");
            let files = if yes(c, "filesMounted") {
                if path.is_empty() {
                    "~/Nextcloud".to_string()
                } else {
                    path.to_string()
                }
            } else if !path.is_empty() {
                format!("{path} (not connected)")
            } else {
                "—".into()
            };
            account = account.row(kv("Files", files));
            let cal = str_of(c, "calState");
            let calendar = if cal == "ok" {
                let n = number(c.get("eventCount"));
                format!(
                    "{} upcoming event{}",
                    settings_core::js::num(n),
                    if n == 1.0 { "" } else { "s" }
                )
            } else if cal.is_empty() {
                "—".into()
            } else {
                cal.into()
            };
            account = account.row(kv("Calendar", calendar));
            let err = str_of(c, "error");
            if !err.is_empty() {
                account = account.row(row_of("").sub(err));
            }

            let mut status = row_of("Sync status").sub(sync_sub(c));
            if yes(c, "syncConflict") && st.sync_app {
                status = status.trail(
                    button("Resolve in ewe Sync")
                        .primary()
                        .size(ControlSize::Sm)
                        .on_press(m(Msg::OpenSync)),
                );
            }
            let now = intl::now(cx.demo);
            let tag = intl::default_tag(cx.demo);
            let when = |k: &str| intl::sync_text(str_of(c, k), now, &tag, cx.demo);
            let machine = str_of(c, "remoteMachine");
            let backup = if !machine.is_empty() || yes(c, "remoteModified") {
                format!(
                    "From “{}”, {}",
                    if machine.is_empty() {
                        "another computer"
                    } else {
                        machine
                    },
                    when("remoteModified")
                )
            } else {
                "None yet".into()
            };
            let last = if yes(c, "localSyncedAt") {
                when("localSyncedAt")
            } else {
                "Never".into()
            };
            sync = sync
                .row(status)
                .row(kv("Backup in your account", backup))
                .row(kv("This computer last synced", last))
                .row(kv(
                    "Sync by itself",
                    if yes(c, "autoSync") { "On" } else { "Off" },
                ));
        }
    }

    let configured = st.google.as_ref().is_some_and(|g| yes(g, "configured"));
    let client = match st.gclient.as_ref().filter(|g| truthy(Some(g))) {
        Some(g) if yes(g, "valid") => "Found",
        Some(g) if yes(g, "exists") => "Found, but it isn't a desktop app file",
        Some(_) => "Not added",
        None if configured => "Found",
        None => "Not added",
    };
    let mut google = group("Google")
        .desc("Optional, for Gmail and a Drive folder. You connect it in ewe Sync, with your own Google client file.")
        .row(kv("Your Google client file", client).setting("Google"));
    match &st.google {
        None if !cx.shell_up => {
            google = google
                .row(row_of("Google account").sub("Can't be read while the shell isn't running."));
        }
        None => google = google.row(row_of("Google account").sub("Reading…")),
        Some(g) if !yes(g, "signedIn") => {
            google = google.row(kv("Google account", "Not connected"))
        }
        Some(g) => {
            let profile = g.get("profile").cloned().unwrap_or(Value::Null);
            let name = str_of(&profile, "name");
            let email = str_of(&profile, "email").to_string();
            google = google.block(account_row(
                None,
                if name.is_empty() {
                    "Google".into()
                } else {
                    name.into()
                },
                styled(Type::Caption, email).class(TextClass::Muted).into(),
            ));
            let mail = match str_of(g, "mailState") {
                "scope" => "No mail permission. Reconnect in ewe Sync.".to_string(),
                "ok" => format!(
                    "{} unread",
                    settings_core::js::num(number(g.get("mailUnread")))
                ),
                "" => "—".into(),
                other => other.into(),
            };
            google = google
                .row(kv("Gmail", mail))
                .row(kv("Drive folder", "~/Google Drive, when you're signed in"));
        }
    }

    let action = st
        .sync_app
        .then(|| Element::from(button("Open ewe Sync").on_press(m(Msg::OpenSync))));
    page(
        cx,
        "User",
        "Who you are on this computer, and the accounts it's signed in to.",
        action,
        vec![
            you_group.view(cx),
            account.view(cx),
            sync.view(cx),
            google.view(cx),
        ],
    )
}

pub fn layers<'a>(_st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    Layers::default()
}

/// Every 2 s the account is looked at again (each 7th tick when all is
/// quiet); while the name is edited, a press or Tab elsewhere saves it.
pub fn subscription(st: &State, _cx: &Cx) -> Subscription<Message> {
    let poll = ewe::iced::time::every(Duration::from_secs(2)).map(|_| m(Msg::Poll)); // ewe-lint: allow — the page's 2 s poll
    if !st.editing_name {
        return poll;
    }
    let blur = ewe::iced::event::listen_with(|e, _status, _window| match e {
        Event::Mouse(mouse::Event::ButtonPressed(_)) => Some(m(Msg::Pointer)),
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Tab),
            ..
        }) => Some(m(Msg::Pointer)),
        _ => None,
    });
    Subscription::batch([poll, blur])
}

/// The reference scenes (mock-shots.sh): scrolled to the end, a picture in
/// the Rounded shape, the conflict with Settings sync at the top, the name
/// being edited, Google connected at the end; `user-loading` — the shell not
/// answering yet (`qs ipc` hangs in the demo).
pub fn scene(st: &mut State, cx: &mut Cx, scene: &str) -> Task<Message> {
    match scene {
        "user-end" | "user-google" => crate::demo::scroll_end(),
        "user-conflict" => crate::demo::scroll_to_group("Settings sync"),
        "user-picture" => {
            cx.stores.patch_prefs("avatarShape", json!("rounded"));
            pictures(st, cx)
        }
        "user-edit-name" => update(st, cx, Msg::EditName),
        _ => Task::none(),
    }
}

/// dev-mock.html's answers: you, the account (`?sync=conflict`, signed
/// out, with a picture), Google (off, or connected), ewe Sync.
pub fn demo(d: &crate::demo::Demo, cmd: &str, args: &Value) -> Option<Result<Value, String>> {
    let has = |k: &str| d.extra.contains_key(k);
    Some(Ok(match cmd {
        "sync_app_installed" => json!(true),
        "open_sync_app" => json!(true),
        "user_info" => {
            let mut u = json!({ "user": "mock", "host": "ewe", "realName": "Nino Beridze", "uptime": "3 h 12 min" });
            if has("user_face") {
                u["hasFace"] = json!(true);
            }
            u
        }
        "qs_ipc" if args["target"] == "cloud" && args["func"] == "status" => {
            if has("user_signedout") {
                return Some(Ok(json!(
                    json!({ "probed": true, "signedIn": false }).to_string()
                )));
            }
            let conflict = has("user_conflict");
            let mut c = json!({
                "probed": true, "signedIn": true, "displayName": "Nino", "user": "nino", "email": "nino@example.org",
                "serverHost": "cloud.example.org", "quota": { "used": 62474867u64, "total": 8589934592u64 },
                "syncState": if conflict { "error" } else { "idle" }, "syncConflict": conflict,
                "syncError": if conflict { "The copy in your account was saved by this computer but is not the one it last synced — push anyway to replace it, or restore it. Open ewe-sync to decide." } else { "" },
                "inSync": !conflict, "lastSync": "2026-10-10T09:00:00Z", "localSyncedAt": "2026-10-10T09:00:00Z",
                "autoSync": true, "remoteMachine": "studio", "remoteModified": "2026-10-10T09:00:00Z",
                "filesMounted": true, "filesPath": "~/Nextcloud", "calState": "ok", "eventCount": 3
            });
            if has("user_face") {
                c["avatarPath"] = json!("/home/mock/.cache/ewe-cloud/avatar.png");
            }
            json!(c.to_string())
        }
        "qs_ipc" if args["target"] == "google" && args["func"] == "status" => {
            if has("user_google") {
                json!(
                    json!({ "signedIn": true, "configured": true,
                    "profile": { "name": "Nino Beridze", "email": "nino.beridze@gmail.example" },
                    "mailState": "ok", "mailUnread": 3 })
                    .to_string()
                )
            } else {
                // mock-shots.sh's `$google_off`
                json!(json!({ "signedIn": false, "configured": false }).to_string())
            }
        }
        "google_client_info" if has("user_google") => {
            json!({ "path": "/home/mock/.config/ewe/oauth-client.json", "exists": true, "valid": true })
        }
        "save_avatar" => json!(""),
        "set_real_name" => Value::Null,
        _ => return None,
    }))
}

/// The scenes' answers (mock-shots.sh's wraps of `user_info` / `qs_ipc`).
pub fn demo_scene(d: &mut crate::demo::Demo, scene: &str) {
    let flag = |d: &mut crate::demo::Demo, k: &str| {
        d.extra.insert(k.into(), Value::Bool(true));
    };
    match scene {
        "user-picture" => flag(d, "user_face"),
        "user-conflict" => flag(d, "user_conflict"),
        "user-signedout" => flag(d, "user_signedout"),
        "user-google" => flag(d, "user_google"),
        "user-shelldown" => d.shell_down = true,
        // `qs ipc` hangs: the shell not answering yet
        "user-loading" => d.hang("qs_ipc"),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_shares_as_the_page_wrote_them() {
        assert_eq!(fmt_bytes(62474867.0), "60 MB");
        assert_eq!(fmt_bytes(8589934592.0), "8.0 GB");
        assert_eq!(fmt_bytes(0.0), "0 B");
        assert_eq!(fmt_bytes(1023.0), "1023 B");
        assert_eq!(fmt_bytes(1536.0), "1.5 KB");
        assert_eq!(fmt_bytes(f64::NAN), "0 B");
        let c = json!({ "quota": { "used": 62474867u64, "total": 8589934592u64 } });
        assert_eq!(quota_pct(&c), Some(1.0));
        assert_eq!(
            quota_pct(&json!({ "quota": { "used": 9, "total": 0 } })),
            None
        );
        assert_eq!(
            quota_pct(&json!({ "quota": { "used": 20, "total": 10 } })),
            Some(100.0)
        );
        assert_eq!(base64(b"ewe"), "ZXdl");
        assert_eq!(base64(b"ew"), "ZXc=");
        assert_eq!(base64(b"e"), "ZQ==");
    }

    #[test]
    fn a_bad_answer_keeps_the_last_good_status() {
        let prev = Some(json!({ "signedIn": true }));
        assert_eq!(status(Err("no shell".into()), prev.clone()), prev);
        assert_eq!(status(Ok("  ".into()), prev.clone()), prev);
        assert_eq!(status(Ok("{oops".into()), prev.clone()), prev);
        assert_eq!(
            status(Ok(r#"{"signedIn":false}"#.into()), prev),
            Some(json!({ "signedIn": false }))
        );
    }

    #[test]
    fn the_sync_line_says_what_state_it_is_in() {
        assert_eq!(sync_sub(&json!({ "syncState": "syncing" })), "Syncing…");
        assert_eq!(
            sync_sub(&json!({ "syncConflict": true })),
            "The copy in your account changed since this computer last synced."
        );
        assert_eq!(sync_sub(&json!({ "syncError": "boom" })), "boom");
        assert_eq!(
            sync_sub(&json!({})),
            "Nothing is uploaded until you back up this computer in ewe Sync."
        );
        assert_eq!(
            sync_sub(&json!({ "lastSync": "x", "inSync": true })),
            "Up to date"
        );
        assert_eq!(
            sync_sub(&json!({ "lastSync": "x" })),
            "Changed since the last sync"
        );
    }
}
