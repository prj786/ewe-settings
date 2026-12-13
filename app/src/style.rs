//! The looks of ewe Settings' stylesheet (`app.css`) no design-system card
//! has, from tokens only: each a `Button::custom` / `Container::custom` over
//! the theme's colours and shapes.

use ewe::iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use ewe::iced::widget::{button, container};
use ewe::iced::{Border, Point, Rectangle, Renderer, Shadow, Size, mouse};
use ewe::theme::{Button, Container, Rgba, Theme, Tone, bg, color, outline, rounded};

/// `.is-found`: Find a setting's mark — `accent-subtle`, `secondary` corners.
pub fn found() -> Container<'static> {
    Container::custom(|t: &Theme| {
        let tk = t.tokens();
        container::Style {
            background: Some(bg(tk.color.accent_subtle)),
            border: rounded(tk.shape.secondary),
            ..Default::default()
        }
    })
}

/// A row a click anywhere toggles (`.row-clickable`): nothing at rest,
/// `surface-hover` under the pointer, `secondary` corners; Find's mark.
pub fn row_button(found: bool) -> Button<'static> {
    Button::custom(move |t: &Theme, status| {
        let tk = t.tokens();
        let c = &tk.color;
        let fill = match status {
            button::Status::Hovered | button::Status::Pressed => Some(c.surface_hover),
            _ if found => Some(c.accent_subtle),
            _ => None,
        };
        button::Style {
            background: fill.map(bg),
            text_color: color(c.text_primary),
            border: rounded(tk.shape.secondary),
            shadow: Shadow::default(),
            snap: true,
        }
    })
}

/// `.ewe-alert--banner`: the tone's wash edge to edge, no corners, a 1px
/// bottom edge (transparent for a tone, as the CSS draws it).
pub fn banner(tone: Tone) -> Container<'static> {
    Container::custom(move |t: &Theme| {
        let tk = t.tokens();
        let c = &tk.color;
        container::Style {
            background: Some(bg(if tone == Tone::Neutral {
                c.surface_raised
            } else {
                tone.subtle(c)
            })),
            text_color: Some(color(c.text_primary)),
            ..Default::default()
        }
    })
}

/// A fill of any role (a swatch, a scheme preview's part) with corners.
pub fn fill(c: Rgba, radius: f32) -> Container<'static> {
    Container::custom(move |_t: &Theme| container::Style {
        background: Some(bg(c)),
        border: rounded(radius),
        ..Default::default()
    })
}

/// A fill with a 1px outline (a scheme preview's window and popup).
pub fn fill_outlined(c: Rgba, edge: Rgba, radius: f32) -> Container<'static> {
    Container::custom(move |t: &Theme| container::Style {
        background: Some(bg(c)),
        border: outline(edge, t.tokens().shape.border_1, radius),
        ..Default::default()
    })
}

/// `.scheme-grid .ewe-scheme`: on `surface-overlay` in the pane,
/// `surface-hover` under the pointer, a 2px edge — transparent, `accent`
/// when the scheme is in use; `rounded`.
pub fn scheme_card(selected: bool) -> Button<'static> {
    Button::custom(move |t: &Theme, status| {
        let tk = t.tokens();
        let c = &tk.color;
        let fill = match status {
            button::Status::Hovered | button::Status::Pressed => c.surface_hover,
            _ => c.surface_overlay,
        };
        button::Style {
            background: Some(bg(fill)),
            text_color: color(c.text_primary),
            border: Border {
                color: color(if selected {
                    c.accent
                } else {
                    Rgba::TRANSPARENT
                }),
                width: tk.shape.border_2,
                radius: tk.shape.rounded.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    })
}

/// `.scheme-add` and `.ewe-drop`: no fill (or `surface-sunken`) at rest,
/// `surface-hover` under the pointer, `rounded`; the dashed edge is drawn
/// over it ([`dashed`]).
pub fn dashed_button(sunken: bool) -> Button<'static> {
    Button::custom(move |t: &Theme, status| {
        let tk = t.tokens();
        let c = &tk.color;
        let fill = match status {
            button::Status::Hovered | button::Status::Pressed => Some(c.surface_hover),
            _ if sunken => Some(c.surface_sunken),
            _ => None,
        };
        button::Style {
            background: fill.map(bg),
            text_color: color(c.text_primary),
            border: rounded(tk.shape.rounded),
            shadow: Shadow::default(),
            snap: true,
        }
    })
}

/// `.ewe-wallitem__img`: black behind the picture, a 1px `border-subtle`
/// edge (2px `accent` with a `surface-base` ring inside when chosen),
/// `primary` corners.
pub fn wall_frame(selected: bool) -> Container<'static> {
    Container::custom(move |t: &Theme| {
        let tk = t.tokens();
        let c = &tk.color;
        container::Style {
            background: Some(bg(c.black)),
            border: if selected {
                outline(c.accent, tk.shape.border_2, tk.shape.primary)
            } else {
                outline(c.border_subtle, tk.shape.border_1, tk.shape.primary)
            },
            ..Default::default()
        }
    })
}

/// The 2px `surface-base` ring inside a chosen wallpaper's edge.
pub fn wall_ring() -> Container<'static> {
    Container::custom(|t: &Theme| {
        let tk = t.tokens();
        container::Style {
            border: outline(
                tk.color.surface_base,
                tk.shape.border_2,
                (tk.shape.primary - tk.shape.border_2).max(0.0),
            ),
            ..Default::default()
        }
    })
}

/// `.wall-fallback`: `surface-hover`, `text-secondary` (a video's tile).
pub fn wall_fallback() -> Container<'static> {
    Container::custom(|t: &Theme| {
        let tk = t.tokens();
        container::Style {
            background: Some(bg(tk.color.surface_hover)),
            text_color: Some(color(tk.color.text_secondary)),
            border: rounded(tk.shape.primary),
            ..Default::default()
        }
    })
}

/// `.ewe-wallitem__check`: a round `accent` disc with an `on-accent` check.
pub fn check_disc() -> Container<'static> {
    Container::custom(|t: &Theme| {
        let tk = t.tokens();
        container::Style {
            background: Some(bg(tk.color.accent)),
            text_color: Some(color(tk.color.on_accent)),
            border: rounded(tk.shape.full),
            ..Default::default()
        }
    })
}

/// `.ewe-file`: a picked file's row — `surface-raised`, 1px `border-subtle`,
/// `primary` corners.
pub fn file_row() -> Container<'static> {
    Container::custom(|t: &Theme| {
        let tk = t.tokens();
        container::Style {
            background: Some(bg(tk.color.surface_raised)),
            border: outline(tk.color.border_subtle, tk.shape.border_1, tk.shape.primary),
            ..Default::default()
        }
    })
}

/// A dashed edge of `border-strong`, 1px, `rounded` corners, drawn over its
/// box (`.scheme-add`, `.ewe-drop`): iced's borders are solid only.
pub fn dashed<'a, Message: 'a>() -> ewe::Element<'a, Message> {
    canvas::Canvas::new(Dashed)
        .width(ewe::iced::Length::Fill)
        .height(ewe::iced::Length::Fill)
        .into()
}

struct Dashed;

impl<Message> canvas::Program<Message, Theme> for Dashed {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let tk = theme.tokens();
        let w = tk.shape.border_1;
        let mut frame = Frame::new(renderer, bounds.size());
        let r = tk.shape.rounded;
        let rect = Path::rounded_rectangle(
            Point::new(w / 2.0, w / 2.0),
            Size::new(bounds.width - w, bounds.height - w),
            r.into(),
        );
        // the CSS dash of a 1px border: 3px on, 3px off
        let dash = 3.0 * w;
        let stroke = Stroke {
            line_dash: canvas::LineDash {
                segments: &[dash, dash],
                offset: 0,
            },
            ..Stroke::default()
                .with_color(color(tk.color.border_strong))
                .with_width(w)
        };
        frame.stroke(&rect, stroke);
        vec![frame.into_geometry()]
    }
}

/// `.choice-grid > .ewe-card` (compact, interactive) in the pane:
/// `surface-overlay`, `surface-hover` under the pointer, `surface-pressed`
/// pressed; chosen: `accent-subtle` with an `accent-text` edge; 1px edge,
/// `rounded`.
pub fn choice_card(selected: bool) -> Button<'static> {
    Button::custom(move |t: &Theme, status| {
        let tk = t.tokens();
        let c = &tk.color;
        let fill = match (selected, status) {
            (true, _) => c.accent_subtle,
            (false, button::Status::Hovered) => c.surface_hover,
            (false, button::Status::Pressed) => c.surface_pressed,
            _ => c.surface_overlay,
        };
        button::Style {
            background: Some(bg(fill)),
            text_color: color(c.text_primary),
            border: outline(
                if selected {
                    c.accent_text
                } else {
                    c.border_subtle
                },
                tk.shape.border_1,
                tk.shape.rounded,
            ),
            shadow: Shadow::default(),
            snap: true,
        }
    })
}

/// A wallpaper tile (`.ewe-wallitem`): no paint of its own; the frame inside
/// it draws the picture's edge.
pub fn bare_button() -> Button<'static> {
    Button::custom(|t: &Theme, _status| button::Style {
        background: None,
        text_color: color(t.tokens().color.text_primary),
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    })
}

/// An accent swatch (`.ewe-swatch`): its colour, a 1px `border-subtle` edge,
/// round.
pub fn swatch(c: Rgba) -> Container<'static> {
    Container::custom(move |t: &Theme| {
        let tk = t.tokens();
        container::Style {
            background: Some(bg(c)),
            border: outline(tk.color.border_subtle, tk.shape.border_1, tk.shape.full),
            ..Default::default()
        }
    })
}

/// A selected swatch's ring (`.ewe-swatch.is-selected`): 2px `text-primary`
/// around a 2px gap.
pub fn swatch_ring() -> Container<'static> {
    Container::custom(|t: &Theme| {
        let tk = t.tokens();
        container::Style {
            border: outline(tk.color.text_primary, tk.shape.border_2, tk.shape.full),
            ..Default::default()
        }
    })
}

/// `.select-trigger` drawn by the page ([`crate::parts::menu_select`]): the
/// Text field box — `surface-sunken`, a 1px `border-strong` edge
/// (`text-muted` under the pointer, `focus-ring` while its list is open),
/// `primary` corners.
pub fn select_trigger(open: bool) -> Button<'static> {
    Button::custom(move |t: &Theme, status| {
        let tk = t.tokens();
        let c = &tk.color;
        let line = match status {
            _ if open => c.focus_ring,
            button::Status::Hovered => c.text_muted,
            _ => c.border_strong,
        };
        button::Style {
            background: Some(bg(c.surface_sunken)),
            text_color: color(c.text_primary),
            border: outline(line, tk.shape.field_border_width, tk.shape.primary),
            shadow: Shadow::default(),
            snap: true,
        }
    })
}

/// `.picklist .ewe-row`: nothing at rest, `surface-hover` under the pointer,
/// `surface-pressed` held, `accent-subtle` when it is the one in use;
/// `secondary` corners.
pub fn pick_row(selected: bool) -> Button<'static> {
    Button::custom(move |t: &Theme, status| {
        let tk = t.tokens();
        let c = &tk.color;
        let fill = match status {
            button::Status::Pressed => Some(c.surface_pressed),
            button::Status::Hovered => Some(c.surface_hover),
            _ if selected => Some(c.accent_subtle),
            _ => None,
        };
        button::Style {
            background: fill.map(bg),
            text_color: color(c.text_primary),
            border: rounded(tk.shape.secondary),
            shadow: Shadow::default(),
            snap: true,
        }
    })
}

/// IconBtn.svelte's `danger`: a ghost icon button whose hover is a danger
/// menu row's — `danger-subtle` with a `danger` glyph; `text-secondary` at
/// rest; `primary` corners.
pub fn danger_icon_button() -> Button<'static> {
    Button::custom(|t: &Theme, status| {
        let tk = t.tokens();
        let c = &tk.color;
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: hot.then(|| bg(c.danger_subtle)),
            text_color: color(if hot { c.danger } else { c.text_secondary }),
            border: outline(Rgba::TRANSPARENT, tk.shape.border_1, tk.shape.primary),
            shadow: Shadow::default(),
            snap: true,
        }
    })
}

/// `.ewe-avatar` without a picture: `accent-subtle`, the letter in
/// `accent-text`, the person's shape (`radius`).
pub fn letter_avatar(radius: f32) -> Container<'static> {
    Container::custom(move |t: &Theme| {
        let c = &t.tokens().color;
        container::Style {
            background: Some(bg(c.accent_subtle)),
            text_color: Some(color(c.accent_text)),
            border: rounded(radius),
            ..Default::default()
        }
    })
}

/// `.ewe-input.is-disabled`: `surface-raised`, a `border-subtle` edge,
/// `primary` corners (a row's select while it is unavailable).
pub fn field_disabled() -> Container<'static> {
    Container::custom(|t: &Theme| {
        let tk = t.tokens();
        container::Style {
            background: Some(bg(tk.color.surface_raised)),
            border: outline(
                tk.color.border_subtle,
                tk.shape.field_border_width,
                tk.shape.primary,
            ),
            ..Default::default()
        }
    })
}
