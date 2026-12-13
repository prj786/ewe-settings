//! The looks Network and Bluetooth share that no part in `crate::parts` has
//! (app.css / components.css of 0.27.1), from tokens only: a row with a
//! glyph before its text (`.ewe-row__lead`), a read-only value (`KV.svelte`),
//! a sheet's row whose words end in an ellipsis, a nearby Wi-Fi network
//! (`.ewe-net`), its password box (`.ewe-net__join`), a busy button (a
//! spinner in a disabled button), and [`Secret`] — a password the page holds
//! while it is typed.

use ewe::iced::widget::{Column, button as iced_button, column, container, row, space, text};
use ewe::iced::{Pixels, Shadow};
use ewe::prelude::*;
use ewe::theme::{Button, Container, Text as TextClass, bg, color, outline, rounded};
use ewe::widget::{ellipsis, spinner};

use crate::app::Message;
use crate::style;

/// A secret typed on the page (a Wi-Fi password, a VPN's password or
/// pre-shared key): `{:?}` never prints it, and the page's copy is wiped
/// when it is cleared or dropped. (The text field and the back-end call make
/// their own copies, which this cannot reach.)
#[derive(Clone, Default, PartialEq)]
pub struct Secret(String);

impl Secret {
    pub fn new(s: impl Into<String>) -> Secret {
        Secret(s.into())
    }
    /// The words, for the field and the one back-end call they are for.
    pub fn expose(&self) -> &str {
        &self.0
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Empty it, wiping what it held.
    pub fn clear(&mut self) {
        wipe(&mut self.0);
    }
    /// Take what was typed (the page's own copy is wiped).
    pub fn set(&mut self, s: String) {
        wipe(&mut self.0);
        self.0 = s;
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(…)")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}

fn wipe(s: &mut String) {
    let mut bytes = std::mem::take(s).into_bytes();
    bytes.iter_mut().for_each(|b| *b = 0);
    std::hint::black_box(&bytes);
}

/// The row's padding, as `parts::Row` has it (CSS `.ewe-row` padding,
/// iced's text a pixel further in on the left).
fn row_pad() -> Padding {
    let s = ewe::theme::tokens().size;
    Padding {
        top: s.space_xs,
        bottom: s.space_xs,
        right: s.space_s,
        left: s.space_s - 1.0,
    }
}

/// A row with a 16px glyph before its title (`.ewe-row` with
/// `.ewe-row__lead`): the saved networks, the SSH hosts, the Bluetooth
/// devices. 40px tall, 48 with a description; `active` sets the title in
/// weight 500 (`.ewe-row.is-active`); `on_press` makes it a button that
/// lights under the pointer (`.ewe-row--interactive`).
pub struct LeadRow<'a> {
    glyph: &'a str,
    title: String,
    sub: Option<String>,
    mono: bool,
    active: bool,
    trail: Vec<Element<'a, Message>>,
    on_press: Option<Message>,
}

pub fn lead_row<'a>(glyph: &'a str, title: impl Into<String>) -> LeadRow<'a> {
    LeadRow {
        glyph,
        title: title.into(),
        sub: None,
        mono: false,
        active: false,
        trail: Vec::new(),
        on_press: None,
    }
}

impl<'a> LeadRow<'a> {
    /// The line under the title (`None`: no line, the row 40px).
    #[allow(clippy::should_implement_trait)]
    pub fn sub(mut self, s: Option<String>) -> Self {
        self.sub = s;
        self
    }
    /// The title in Geist Mono (a host name).
    pub fn mono(mut self, m: bool) -> Self {
        self.mono = m;
        self
    }
    pub fn active(mut self, a: bool) -> Self {
        self.active = a;
        self
    }
    pub fn trail(mut self, e: impl Into<Element<'a, Message>>) -> Self {
        self.trail.push(e.into());
        self
    }
    pub fn on_press(mut self, m: Message) -> Self {
        self.on_press = Some(m);
        self
    }

    pub fn view(self) -> Element<'a, Message> {
        let s = ewe::theme::tokens().size;
        let lead = icon(self.glyph).px(s.icon_md).class(TextClass::Secondary);
        let weight = if self.active {
            ewe::iced::font::Weight::Medium
        } else {
            ewe::iced::font::Weight::Normal
        };
        let face = if self.mono {
            ewe::font::MONO
        } else {
            ewe::font::sans(weight)
        };
        let mut texts = Column::new().width(Length::Fill).push(
            ellipsis(self.title)
                .size(s.font_md)
                .line_height(Pixels(s.line_md))
                .font(face)
                .class(TextClass::Primary)
                .width(Length::Fill),
        );
        let tall = self.sub.is_some();
        if let Some(d) = self.sub {
            texts = texts.push(
                ellipsis(d)
                    .style(Type::Caption)
                    .class(TextClass::Muted)
                    .width(Length::Fill),
            );
        }
        let min_h = if tall { s.control_2xl } else { s.control_xl };
        let mut inner = row![lead, texts]
            .spacing(s.space_s + s.space_xs)
            .align_y(Alignment::Center);
        if !self.trail.is_empty() {
            inner = inner.push(
                row(self.trail)
                    .spacing(s.space_s)
                    .align_y(Alignment::Center),
            );
        }
        // the minimum height as a 1px strut beside the content, outside its
        // spacing (as `parts::Row`)
        let line = row![space().width(1).height(min_h - 2.0 * s.space_xs), inner]
            .align_y(Alignment::Center);
        match self.on_press {
            Some(m) => {
                let b = iced_button(line)
                    .padding(row_pad())
                    .width(Length::Fill)
                    .class(style::row_button(false))
                    .on_press(m.clone());
                ewe::focus::focusable(b)
                    .on_activate(m)
                    .ring(ewe::focus::Ring::Inside)
                    .radius(ewe::theme::tokens().shape.secondary)
                    .into()
            }
            None => container(line)
                .padding(row_pad())
                .width(Length::Fill)
                .into(),
        }
    }
}

/// `.kv-value`: a read-only value in the row's right column, in
/// `text-secondary` at 12px (Geist Mono for addresses), on one line.
pub fn kv_value<'a>(v: impl Into<String>, mono: bool) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let v = v.into();
    let face = if mono {
        ewe::font::MONO
    } else {
        ewe::font::SANS
    };
    let words = ellipsis(v.clone())
        .size(s.font_s)
        .line_height(Pixels(s.line_s))
        .font(face)
        .class(TextClass::Secondary);
    ewe::widget::tooltip(words, v).into()
}

/// `KV.svelte`: a read-only fact as a settings row.
pub fn kv<'a>(k: impl Into<String>, v: impl Into<String>, mono: bool) -> crate::parts::Row<'a> {
    crate::parts::row_of(k).trail(kv_value(v, mono))
}

/// A row in a sheet (`.ewe-sheet__body .ewe-row`): as a page's row, but the
/// title and the description end in an ellipsis instead of wrapping (the
/// `.page` rule that wraps them does not reach a sheet). `block` puts the
/// control under the text.
pub fn sheet_row<'a>(
    title: &str,
    sub: &str,
    block: bool,
    trail: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let mut texts = Column::new().width(Length::Fill);
    if !title.is_empty() {
        texts = texts.push(
            ellipsis(title.to_string())
                .style(Type::Body)
                .class(TextClass::Primary)
                .width(Length::Fill),
        );
    }
    if !sub.is_empty() {
        texts = texts.push(
            ellipsis(sub.to_string())
                .style(Type::Caption)
                .class(TextClass::Muted)
                .width(Length::Fill),
        );
    }
    let min_h = if sub.is_empty() {
        s.control_xl
    } else {
        s.control_2xl
    };
    let content: Element<'a, Message> = if block {
        let mut c = column![texts].spacing(s.space_s).width(Length::Fill);
        if !trail.is_empty() {
            c = c.push(row(trail).spacing(s.space_s).align_y(Alignment::Center));
        }
        c.into()
    } else {
        let mut r = row![texts]
            .spacing(s.space_s + s.space_xs)
            .align_y(Alignment::Center);
        if !trail.is_empty() {
            r = r.push(row(trail).spacing(s.space_s).align_y(Alignment::Center));
        }
        r.into()
    };
    let line =
        row![space().width(1).height(min_h - 2.0 * s.space_xs), content].align_y(Alignment::Center);
    container(line)
        .padding(row_pad())
        .width(Length::Fill)
        .into()
}

/// `.ewe-net` in the page's well: a nearby network, 40px, `secondary`
/// corners, `surface-hover` under the pointer; the connected one in
/// `accent-text`, weight 600.
pub fn net_button(active: bool) -> Button<'static> {
    Button::custom(move |t: &Theme, status| {
        let tk = t.tokens();
        let c = &tk.color;
        let fill = match status {
            ewe::iced::widget::button::Status::Hovered
            | ewe::iced::widget::button::Status::Pressed => Some(bg(c.surface_hover)),
            _ => None,
        };
        ewe::iced::widget::button::Style {
            background: fill,
            text_color: color(if active {
                c.accent_text
            } else {
                c.text_primary
            }),
            border: rounded(tk.shape.secondary),
            shadow: Shadow::default(),
            snap: true,
        }
    })
}

/// `.ewe-net__join`: the password box under a network — `surface-base`, a
/// 1px `focus-ring` edge, `secondary` corners.
pub fn join_box() -> Container<'static> {
    Container::custom(|t: &Theme| {
        let tk = t.tokens();
        container::Style {
            background: Some(bg(tk.color.surface_base)),
            border: outline(tk.color.focus_ring, tk.shape.border_1, tk.shape.secondary),
            ..Default::default()
        }
    })
}

/// A button busy with something that has no end yet ("Searching…"): the
/// variant's disabled look with a spinner before the words, as
/// `<button disabled><span class="ewe-spinner">` drew it.
pub fn busy_button<'a>(label: &str, size: ControlSize) -> Element<'a, Message> {
    let m = size.button();
    let words = text(label.to_string())
        .size(m.font_size)
        .line_height(Pixels(m.line_height))
        .font(ewe::font::sans(ewe::iced::font::Weight::Medium))
        .wrapping(text::Wrapping::None);
    let content = row![spinner().size(IconSize::Sm), words]
        .spacing(m.gap)
        .align_y(Alignment::Center);
    iced_button(container(content).center_y(Length::Fill))
        .padding(Padding::from([0.0, m.padding_x]))
        .height(m.height)
        .class(Button::Secondary)
        .into()
}

/// `.net-form`: a form in a well or a sheet — 12px between its fields, 8px
/// inside.
pub fn form<'a>(items: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    container(
        Column::with_children(items)
            .spacing(s.space_s + s.space_xs)
            .width(Length::Fill),
    )
    .padding(s.space_s)
    .width(Length::Fill)
    .into()
}

/// `.ewe-field__helper`: a line of help at 11px in `text-muted`.
pub fn helper<'a>(words: impl Into<String>) -> Element<'a, Message> {
    styled(Type::Caption, words.into())
        .class(TextClass::Muted)
        .width(Length::Fill)
        .into()
}

/// `.ewe-field__helper--error`: the error line, `danger`, with its glyph.
pub fn error_line<'a>(words: impl Into<String>) -> Element<'a, Message> {
    ewe::widget::helper_line(words.into(), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_never_prints_and_is_wiped() {
        let mut s = Secret::new("hunter2");
        assert_eq!(format!("{s:?}"), "Secret(…)");
        assert_eq!(s.expose(), "hunter2");
        s.set("correct horse".into());
        assert_eq!(s.expose(), "correct horse");
        s.clear();
        assert!(s.is_empty());
    }
}
