//! The Desktop pages' own parts that no shared part has yet (**shared asks**
//! for the lead: lift them into `parts.rs` / `style.rs` at the merge — the
//! devices slice's Add a keyboard layout and the system slice's pick lists
//! are the same PickList):
//!
//! - [`pick_list`]: PickList.svelte — a search field over a list of rows to
//!   pick one from (Add an app, Add a rule for…), in a sheet;
//! - [`danger_x`]: IconBtn.svelte's `danger` "x" (Remove …): a ghost small
//!   icon button whose hover is a danger menu row's;
//! - [`sheet_well`]: `.ewe-sheet__body .ewe-list` — a list well on
//!   `surface-raised` (the sheet's own surface, not the pane's overlay);
//! - [`empty`]: `.ewe-empty` in a group's well (No rules yet, Nothing starts
//!   by itself, No shortcuts to show, No displays reported);
//! - [`add_button`]: the page action "Add …" with its plus.

use ewe::focus::{self, Ring};
use ewe::iced::widget::{Column, button as iced_button, container, row, rule, space, text};
use ewe::iced::{Pixels, Shadow, widget::Id};
use ewe::prelude::*;
use ewe::theme::{Button, Container, Text as TextClass, Theme, bg, color, outline, rounded};
use ewe::widget::{button, empty_state, search_field, tooltip};

use crate::app::Message;

/// The pick list's search field (focused when its sheet opens).
pub fn pick_field_id() -> Id {
    Id::new("picklist-search")
}

/// One row of a pick list: its title and a muted trail (the app's comment).
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub title: String,
    pub trail: String,
}

/// PickList.svelte: the search field, then the rows (at most 8 × control-lg
/// tall, scrolling), Up and Down between them; `empty` with no query, "Nothing
/// matches “…”." with one.
pub fn pick_list<'a>(
    query: &str,
    placeholder: &str,
    empty: &str,
    items: Vec<Pick>,
    on_query: impl Fn(String) -> Message + 'a,
    on_clear: Message,
    pick: impl Fn(usize) -> Message + 'a,
) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let field = search_field(placeholder.to_string(), query.to_string())
        .id(pick_field_id())
        .on_input(on_query)
        .on_clear(on_clear);
    let mut cells: Vec<Element<'a, Message>> = Vec::new();
    if items.is_empty() {
        let trimmed = settings_core::js::trim(query);
        let words = if trimmed.is_empty() {
            empty.to_string()
        } else {
            format!("Nothing matches “{trimmed}”.")
        };
        cells.push(dense_row(
            styled(Type::Caption, words)
                .class(TextClass::Muted)
                .width(Length::Fill)
                .into(),
        ));
    }
    for (i, it) in items.into_iter().enumerate() {
        let mut line = row![
            ewe::widget::ellipsis(it.title)
                .style(Type::Body)
                .class(TextClass::Primary)
                .width(Length::Fill)
        ]
        .spacing(s.space_s)
        .align_y(Alignment::Center);
        if !it.trail.is_empty() {
            line = line.push(
                ewe::widget::bounded(
                    ewe::widget::ellipsis(it.trail)
                        .size(s.font_s)
                        .line_height(Pixels(s.line_s))
                        .font(ewe::font::SANS)
                        .class(TextClass::Muted),
                )
                .max_width(0.45 * (t.size.panel_md - 2.0 * (s.space_s + s.space_xs))),
            );
        }
        let strut = row![
            space().width(1).height(s.control_xl - 2.0 * s.space_xxs),
            line
        ]
        .align_y(Alignment::Center);
        let b = iced_button(strut)
            .padding(Padding {
                top: s.space_xxs,
                bottom: s.space_xxs,
                left: s.space_s - 1.0,
                right: s.space_s,
            })
            .width(Length::Fill)
            .class(pick_row())
            .on_press(pick(i));
        cells.push(
            focus::focusable(b)
                .on_activate(pick(i))
                .ring(Ring::Inside)
                .radius(t.shape.secondary)
                .into(),
        );
    }
    let rows = ewe::iced::widget::scrollable(sheet_well(cells))
        .direction(ewe::iced::widget::scrollable::Direction::Vertical(
            ewe::iced::widget::scrollable::Scrollbar::new()
                .width(s.space_xs)
                .scroller_width(s.space_xs)
                .margin(s.space_xxs),
        ))
        .width(Length::Fill);
    let rows = ewe::widget::bounded(rows).max_height(8.0 * s.control_lg);
    container(
        Column::new()
            .push(field)
            .push(rows)
            .spacing(s.space_s)
            .width(Length::Fill),
    )
    .padding(s.space_xs)
    .width(Length::Fill)
    .into()
}

/// A dense row in a sheet's list (`.ewe-row--dense`, 40px tall there).
fn dense_row<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    container(
        row![
            space().width(1).height(s.control_xl - 2.0 * s.space_xxs),
            content
        ]
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: s.space_xxs,
        bottom: s.space_xxs,
        left: s.space_s - 1.0,
        right: s.space_s,
    })
    .width(Length::Fill)
    .into()
}

/// `.ewe-row--interactive` in a pick list: nothing at rest, `surface-hover`
/// under the pointer, `surface-pressed` held; `secondary` corners.
fn pick_row() -> Button<'static> {
    Button::custom(|t: &Theme, status| {
        let tk = t.tokens();
        let c = &tk.color;
        let fill = match status {
            ewe::iced::widget::button::Status::Hovered => Some(c.surface_hover),
            ewe::iced::widget::button::Status::Pressed => Some(c.surface_pressed),
            _ => None,
        };
        ewe::iced::widget::button::Style {
            background: fill.map(bg),
            text_color: color(c.text_primary),
            border: rounded(tk.shape.secondary),
            shadow: Shadow::default(),
            snap: true,
        }
    })
}

/// `.ewe-sheet__body .ewe-list`: `surface-raised`, a 1px `border-subtle`
/// edge, `rounded`, 4px inside, rows divided by a 1px line 8px in.
pub fn sheet_well<'a>(cells: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let mut col = Column::new().width(Length::Fill);
    for (i, c) in cells.into_iter().enumerate() {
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
        col = col.push(c);
    }
    container(focus::group(col).axis(focus::Axis::Vertical))
        .padding(s.space_xs + t.shape.border_1)
        .width(Length::Fill)
        .class(Container::custom(|th: &Theme| {
            let tk = th.tokens();
            container::Style {
                background: Some(bg(tk.color.surface_raised)),
                border: outline(tk.color.border_subtle, tk.shape.border_1, tk.shape.rounded),
                ..Default::default()
            }
        }))
        .into()
}

/// IconBtn.svelte `name="x" danger`: a small ghost icon button, its hover
/// `danger-subtle` with a `danger` glyph; the label is its tooltip.
pub fn danger_x<'a>(label: String, on: Message) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let b = iced_button(container(icon("x").px(s.icon_sm)).center(Length::Fill))
        .padding(0)
        .width(s.control_sm)
        .height(s.control_sm)
        .on_press(on.clone())
        .class(Button::custom(|th: &Theme, status| {
            let tk = th.tokens();
            let c = &tk.color;
            let hot = matches!(
                status,
                ewe::iced::widget::button::Status::Hovered
                    | ewe::iced::widget::button::Status::Pressed
            );
            ewe::iced::widget::button::Style {
                background: hot.then(|| bg(c.danger_subtle)),
                text_color: color(if hot { c.danger } else { c.text_secondary }),
                border: outline(
                    ewe::theme::Rgba::TRANSPARENT,
                    tk.shape.border_1,
                    tk.shape.primary,
                ),
                shadow: Shadow::default(),
                snap: true,
            }
        }));
    let b = focus::focusable(b)
        .on_activate(on)
        .ring(Ring::Outside)
        .radius(t.shape.primary);
    tooltip(b, label).into()
}

/// `.ewe-empty` in a group's well: the icon in a disc, the title, the
/// description, at most one action.
pub fn empty<'a>(
    glyph: &'a str,
    title: &'a str,
    desc: &'a str,
    action: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut e = empty_state(glyph, title).description(desc);
    if let Some(a) = action {
        e = e.action(a);
    }
    container(e).width(Length::Fill).into()
}

/// The page action "Add …" (a secondary button with its plus).
pub fn add_button<'a>(label: &'a str, on: Message) -> ewe::widget::button::Button<'a, Message> {
    button(label).icon("plus").on_press(on)
}

/// `text-muted` 11px mono (`.arrange__res`, `.rule-class` at rest).
pub fn mono_xs<'a>(words: impl text::IntoFragment<'a>) -> ewe::iced::widget::Text<'a, Theme> {
    let s = ewe::theme::tokens().size;
    text(words)
        .size(s.font_xs)
        .line_height(Pixels(s.line_xs))
        .font(ewe::font::MONO)
        .class(TextClass::Muted)
}
