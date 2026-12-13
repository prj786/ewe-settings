//! The parts the System pages share that the page grammar (`crate::parts`)
//! does not have yet — kept here so the slice touches no shared file (the
//! lead may lift them into `parts` at the merge):
//!
//! - [`kv`]: KV.svelte, a read-only fact as a row (the value at the right in
//!   `text-secondary`, one line).
//! - [`value`]: `.kv-value` / a row's plain trail text ("None installed",
//!   "…", "Running").
//! - [`pick_list`]: PickList.svelte in a sheet — a search field over rows
//!   to pick one from, the picked one in `accent-subtle`.
//! - [`face`]: an avatar in the person's shape (circle, rounded, square) —
//!   a photo cut and rounded in its own pixels, or the first letter.
//! - [`storage`]: the Storage meter of an account (`.ewe-meter` as app.css
//!   reads it in a page: the figure in sans, `text-secondary`).

use ewe::iced::widget::{Column, button as iced_button, column, container, row, rule, scrollable};
use ewe::iced::{Pixels, widget::Id};
use ewe::prelude::*;
use ewe::theme::{Container, Text as TextClass, bg, color, rounded};
use ewe::widget::image::{Corner, Fit, ImageSource, Images, image};
use ewe::widget::{Thresholds, ellipsis, meter, search_field, tooltip};

use crate::app::Message;
use crate::parts::{Choice, Row, row_of};

/// KV.svelte: `k` on the left like any row, `v` in the control column. The
/// full text shows on hover (`title`), `hint` when the value is shortened.
pub fn kv<'a>(k: impl Into<String>, v: impl Into<String>) -> Row<'a> {
    let v = v.into();
    row_of(k).trail(tooltip(value(v.clone()), v))
}

/// [`kv`] whose value stands for a longer text (`hint`): Hyprland's build
/// line, the full kernel name.
pub fn kv_hint<'a>(k: impl Into<String>, v: impl Into<String>, hint: impl Into<String>) -> Row<'a> {
    let (v, hint) = (v.into(), hint.into());
    let tip = if hint.is_empty() { v.clone() } else { hint };
    row_of(k).trail(tooltip(value(v), tip))
}

/// `.kv-value` (and a row's plain trail): 12/16, `text-secondary`, one line
/// ending in an ellipsis.
pub fn value<'a>(v: impl Into<String>) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    ellipsis(v.into())
        .size(s.font_s)
        .line_height(Pixels(s.line_s))
        .font(ewe::font::SANS)
        .class(TextClass::Secondary)
        .into()
}

/// SelectRow.svelte: `parts::select_row`, with the trigger saying "—" when
/// the value is none of the options (a zone or an app the lists don't have).
pub fn select_row<'a>(
    label: &'a str,
    options: Vec<Choice>,
    value: &str,
    dim: bool,
    picked: impl Fn(String) -> Message + 'a,
) -> Row<'a> {
    let s = ewe::theme::tokens().size;
    let current = options.iter().find(|o| o.value == value).cloned();
    let mut sel = ewe::widget::select(options, current)
        .placeholder("—")
        .width(Length::Shrink);
    if dim {
        sel = sel.disabled(true);
    } else {
        sel = sel.on_change(move |c: Choice| picked(c.value));
    }
    let sel = ewe::widget::bounded(sel)
        .min_width(4.0 * s.control_md)
        .max_width(10.0 * s.control_md);
    row_of(label).setting(label).dim(dim).trail(sel)
}

// ---------------------------------------------------------------------------
// PickList
// ---------------------------------------------------------------------------

/// One row of a pick list: what it says and whether it is the one in use.
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub id: String,
    pub title: String,
    pub trail: String,
    pub selected: bool,
}

/// The pick list's search field (the sheet focuses it when it opens).
pub fn pick_field_id() -> Id {
    Id::new("pick-field")
}

/// PickList.svelte: the search field (`autofocus`), then the rows in a list
/// at most `8 × control-lg` tall that scrolls; a row is a button, the
/// picked one `accent-subtle`; no rows: "Nothing matches “…”." or `empty`.
/// `busy`: the rows take no clicks (`pointer-events-none` while a pick runs).
#[allow(clippy::too_many_arguments)]
pub fn pick_list<'a>(
    query: &str,
    placeholder: &str,
    items: Vec<Pick>,
    empty: &str,
    busy: bool,
    on_query: impl Fn(String) -> Message + 'a,
    on_clear: Message,
    on_pick: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let field = search_field(placeholder.to_string(), query.to_string())
        .id(pick_field_id())
        .on_input(on_query)
        .on_clear(on_clear)
        .width(Length::Fill);
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    if items.is_empty() {
        let q = query.trim();
        let words = if q.is_empty() {
            empty.to_string()
        } else {
            format!("Nothing matches “{q}”.")
        };
        rows.push(
            container(styled(Type::Caption, words).class(TextClass::Muted))
                .padding(Padding::from([s.space_xxs, s.space_s]))
                .center_y(s.control_xl)
                .width(Length::Fill)
                .into(),
        );
    }
    for it in items {
        rows.push(pick_row(it, busy, &on_pick));
    }
    let mut col = Column::new().width(Length::Fill);
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            col = col.push(
                container(rule::horizontal(t.shape.border_1)).padding(Padding {
                    top: s.space_xxs,
                    bottom: s.space_xxs,
                    left: s.space_s,
                    right: s.space_s,
                }),
            );
        }
        col = col.push(r);
    }
    let list = scrollable(
        container(ewe::focus::group(col).axis(ewe::focus::Axis::Vertical))
            .padding(s.space_xs + t.shape.border_1)
            .width(Length::Fill),
    )
    .direction(scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(s.space_xs)
            .scroller_width(s.space_xs)
            .margin(s.space_xxs),
    ))
    .width(Length::Fill);
    let list = container(list)
        .max_height(8.0 * s.control_lg)
        .width(Length::Fill)
        .class(Container::ListRaised);
    container(column![field, list].spacing(s.space_s))
        .padding(s.space_xs)
        .width(Length::Fill)
        .into()
}

fn pick_row<'a>(
    it: Pick,
    busy: bool,
    on_pick: &(impl Fn(String) -> Message + 'a),
) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let mut line = row![
        styled(Type::Body, it.title)
            .class(TextClass::Primary)
            .width(Length::Fill)
    ]
    .spacing(s.space_s)
    .align_y(Alignment::Center);
    if !it.trail.is_empty() {
        line = line.push(
            ellipsis(it.trail)
                .size(s.font_s)
                .line_height(Pixels(s.line_s))
                .font(ewe::font::SANS)
                .class(TextClass::Muted),
        );
    }
    // 40px rows (`.ewe-sheet__body .ewe-list > .ewe-row`): a strut beside
    // the line, 1px wide (iced drops a zero-width spacer)
    let pad_y = s.space_xxs;
    let line = row![
        ewe::iced::widget::space()
            .width(1)
            .height(s.control_xl - 2.0 * pad_y),
        line
    ]
    .align_y(Alignment::Center);
    iced_button(line)
        .padding(Padding {
            top: pad_y,
            bottom: pad_y,
            left: s.space_s - 1.0,
            right: s.space_s,
        })
        .width(Length::Fill)
        .class(crate::style::row_button(it.selected))
        .on_press_maybe((!busy).then(|| on_pick(it.id)))
        .into()
}

// ---------------------------------------------------------------------------
// Avatars
// ---------------------------------------------------------------------------

/// The shape a person picked for their picture (`prefs.avatarShape`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    #[default]
    Circle,
    /// `.ewe-avatar--square`: `primary` corners.
    Rounded,
    /// `rounded-none`: no corners.
    Square,
}

impl Shape {
    pub fn from_pref(v: &str) -> Shape {
        match v {
            "rounded" => Shape::Rounded,
            "square" => Shape::Square,
            _ => Shape::Circle,
        }
    }

    /// The corner radius at `side`.
    pub fn radius(self, side: f32) -> f32 {
        match self {
            Shape::Circle => side / 2.0,
            Shape::Rounded => ewe::theme::tokens().shape.primary,
            Shape::Square => 0.0,
        }
    }
}

/// The pixels a picture of `side` is decoded at (twice the side: sharp on a
/// 2× display), cut to cover it and rounded in its own pixels — tiny-skia
/// ignores an image's corner radius.
pub fn face_source(path: &str, side: f32, shape: Shape) -> ImageSource {
    let px = (2.0 * side).round() as u32;
    let r = (2.0 * shape.radius(side)).round() as u32;
    ImageSource::cover(path.to_string(), px, px).rounded(r)
}

/// `.ewe-avatar`: the picture (`src`, loading in `images`) or `letter` on
/// `accent-subtle` in `accent-text`, semibold at `font`.
pub fn face<'a>(
    images: &Images,
    src: Option<&ImageSource>,
    letter: String,
    side: f32,
    font: f32,
    shape: Shape,
) -> Element<'a, Message> {
    if let Some(src) = src {
        let corner = match shape {
            Shape::Square => Corner::Square,
            _ => Corner::Primary,
        };
        return image(images.get(src))
            .width(side)
            .height(side)
            .fit(Fit::Cover)
            .corner(corner)
            .into();
    }
    let radius = shape.radius(side);
    container(
        ewe::iced::widget::text(letter)
            .size(font)
            .line_height(Pixels(font))
            .font(ewe::font::sans(ewe::iced::font::Weight::Semibold))
            .wrapping(ewe::iced::widget::text::Wrapping::None),
    )
    .center(side)
    .class(Container::custom(move |th: &Theme| {
        let c = &th.tokens().color;
        ewe::iced::widget::container::Style {
            background: Some(bg(c.accent_subtle)),
            text_color: Some(color(c.accent_text)),
            border: rounded(radius),
            ..Default::default()
        }
    }))
    .into()
}

/// The first letter, upper-cased (`(name || "?").slice(0, 1).toUpperCase()`).
pub fn letter(name: &str) -> String {
    let first: String = name.chars().next().map_or("?".into(), |c| c.to_string());
    first.to_uppercase()
}

// ---------------------------------------------------------------------------
// Meter
// ---------------------------------------------------------------------------

/// `.ewe-meter` in a page: "Storage" and the figure (12/16, `text-secondary`,
/// sans — app.css' `.page .ewe-meter__value`), the track under them; the
/// fill turns `warning` from 90 %.
pub fn storage<'a>(label: &str, figure: String, pct: f32) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let small = |w: String| {
        ewe::iced::widget::text(w)
            .size(s.font_s)
            .line_height(Pixels(s.line_s))
            .font(ewe::font::SANS)
            .class(TextClass::Secondary)
    };
    let head = row![small(label.to_string()).width(Length::Fill), small(figure)]
        .spacing(s.space_xs)
        .align_y(Alignment::Center);
    let track = meter("", pct)
        .thresholds(Thresholds::high(89.5, f32::MAX))
        .bare();
    column![head, track]
        .spacing(s.space_xs)
        .width(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_and_a_shape() {
        assert_eq!(letter("nino"), "N");
        assert_eq!(letter(""), "?");
        assert_eq!(Shape::from_pref("rounded"), Shape::Rounded);
        assert_eq!(Shape::from_pref(""), Shape::Circle);
        assert_eq!(Shape::Circle.radius(64.0), 32.0);
        assert_eq!(Shape::Square.radius(64.0), 0.0);
    }
}
