//! Network's own looks (app.css / components.css of 0.27.1), from tokens
//! only: a nearby Wi-Fi network (`.ewe-net`), its password box
//! (`.ewe-net__join`), the forms of the sheets, and [`Secret`] — a password
//! the page holds while it is typed. The rows, facts and busy buttons it
//! shares with the other pages are `crate::parts`'.

use ewe::iced::Shadow;
use ewe::iced::widget::{Column, container};
use ewe::prelude::*;
use ewe::theme::{Button, Container, Text as TextClass, bg, color, outline, rounded};

use crate::app::Message;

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
