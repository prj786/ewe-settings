//! The rail (App.svelte's `.settings-nav`, the Side navigation card): the
//! sheep and the name, Find a setting under it, then the four groups with
//! sentence-case headings and label-only items 26px tall — or, while the
//! search has words, its results — and ewe's version at the foot. Below 720px
//! of window it folds to icons (and opens up again while searching).

use ewe::focus::{Axis, Ring, focusable};
use ewe::iced::widget::{
    Column, button as iced_button, column, container, row, scrollable, space, text,
};
use ewe::iced::{Pixels, widget::Id};
use ewe::prelude::*;
use ewe::theme::{Button as BtnClass, Text as TextClass};
use ewe::typography::apply;
use ewe::widget::shell::mark;
use ewe::widget::{ellipsis, search_field, tooltip};
use settings_core::pages::GROUPS;

use crate::app::{Message, Settings};
use crate::find::{self, FindMsg};
use crate::pages::PageId;

/// A page's rail item (focus comes back to it when the search closes).
pub fn nav_id(p: PageId) -> Id {
    Id::from(format!("nav-{}", p.id()))
}

/// The rail's height with nothing squeezed: the padding, the brand, the
/// search (field or button), the four groups and the foot, 10px apart.
fn natural_height(compact: bool) -> f32 {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let gap = s.space_s + s.space_xxs;
    let item = if compact {
        s.control_md
    } else {
        s.control_md - s.space_xxs
    };
    let mut h = 2.0 * (s.space_s + s.space_xs) + if compact { s.control_md } else { s.control_lg };
    h += gap + if compact { s.control_md } else { s.control_sm };
    for g in GROUPS {
        let n = PageId::ALL.iter().filter(|p| p.info().group == g).count() as f32;
        let heading = if compact {
            0.0
        } else {
            s.line_xs + 2.0 * s.space_xs + s.space_xxs
        };
        h += gap + heading + n * item + (n - 1.0) * s.space_xxs;
    }
    h + gap + if compact { 0.0 } else { s.space_xs + s.line_xs }
}

/// The rail in a window `height` tall. Like the page's flex column: when the
/// rail is taller than the window the brand gives up its spare height (down
/// to the sheep's 24px) and the rest scrolls, the version below the fold.
pub fn view<'a>(app: &'a Settings, compact: bool, height: f32) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let cx = &app.cx;
    let searching = app.find.showing() && !compact;
    let brand_full = if compact { s.control_md } else { s.control_lg };
    let brand_h = if searching {
        // the results shrink with the brand (`flex: 1 1 auto`), each by its
        // share of the overflow, the brand no further than the sheep
        let n = app.find.results.len().max(1) as f32;
        let results = n * (2.0 * s.space_xs + s.line_md + s.line_xs) + (n - 1.0) * s.space_xxs;
        let gap = s.space_s + s.space_xxs;
        let total = 2.0 * (s.space_s + s.space_xs)
            + brand_full
            + s.control_sm
            + results
            + s.space_xs
            + s.line_xs
            + 3.0 * gap;
        let over = (total - height).max(0.0);
        (brand_full - over * brand_full / (brand_full + results)).max(s.icon_xl)
    } else {
        (brand_full - (natural_height(compact) - height).max(0.0)).max(s.icon_xl)
    };
    let scrolls = !searching && natural_height(compact) - (brand_full - brand_h) > height;
    let mut col = Column::new().spacing(s.space_s + s.space_xxs);
    if !scrolls {
        col = col.height(Length::Fill);
    }

    // the brand: the bold sheep (its strokes hold at 24px) and the name
    let brand: Element<'a, Message> = if compact {
        container(mark(s.icon_xl, true, TextClass::Primary))
            .center_x(Length::Fill)
            .center_y(brand_h)
            .into()
    } else {
        container(
            row![
                mark(s.icon_xl, true, TextClass::Primary),
                apply(text("ewe Settings"), Type::H4)
                    .class(TextClass::Primary)
                    .wrapping(text::Wrapping::None)
            ]
            .spacing(s.space_s)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([0.0, s.space_s]))
        .center_y(brand_h)
        .into()
    };
    col = col.push(brand);

    if compact {
        // the narrow rail has no room for the field: a button opens it
        let b = iced_button(container(icon("search")).center(Length::Fill))
            .padding(0)
            .height(s.control_md)
            .width(Length::Fill)
            .class(BtnClass::Nav { selected: false })
            .on_press(Message::Find(FindMsg::Open));
        let b = focusable(b)
            .on_activate(Message::Find(FindMsg::Open))
            .ring(Ring::Inside)
            .radius(t.shape.secondary);
        col = col.push(tooltip(b, "Find a setting (Ctrl+F)"));
    } else {
        let f = search_field("Find a setting", &app.find.query)
            .size(ControlSize::Sm)
            .id(find::field_id())
            .on_input(|q| Message::Find(FindMsg::Query(q)))
            .on_clear(Message::Find(FindMsg::Clear))
            .on_submit(Message::Find(FindMsg::Submit));
        let has_results = !app.find.results.is_empty();
        let empty = app.find.query.is_empty();
        let f = f.on_key(move |key, mods| {
            use ewe::iced::keyboard::{Key, key::Named};
            if !mods.is_empty() {
                return None;
            }
            match key {
                Key::Named(Named::ArrowDown) if has_results => Some(Message::Find(FindMsg::Down)),
                Key::Named(Named::Escape) if empty => Some(Message::Find(FindMsg::Close)),
                _ => None,
            }
        });
        col = col.push(container(f).padding(Padding::from([0.0, s.space_xs])));
    }

    if app.find.showing() && !compact {
        col = col.push(results(app));
    } else {
        // every group in one roving focus group: Up and Down walk every page
        // across the headings, and the page follows (App.svelte navKey)
        let mut groups = Column::new().spacing(s.space_s + s.space_xxs);
        for g in GROUPS {
            let mut gc = Column::new().spacing(s.space_xxs);
            if !compact {
                gc = gc.push(
                    container(styled(Type::Overline, g).class(TextClass::Muted))
                        .padding(Padding::from([s.space_xs, s.space_s])),
                );
            }
            for p in PageId::ALL.iter().filter(|p| p.info().group == g) {
                gc = gc.push(nav_item(*p, cx.page == *p, compact));
            }
            groups = groups.push(gc);
        }
        let groups = ewe::focus::group(groups)
            .axis(Axis::Vertical)
            .on_move(|i| Message::Go(PageId::ALL[i % 19]));
        col = col.push(groups);
    }

    // the foot (`margin-top: auto`): ewe's version, not this app's —
    // Settings is part of the desktop
    let version: Element<'a, Message> = if compact {
        space().into()
    } else {
        container(
            text(format!("ewe {}", cx.version))
                .size(s.font_xs)
                .line_height(Pixels(s.line_xs))
                .font(ewe::font::MONO)
                .class(TextClass::Muted),
        )
        .padding(Padding {
            top: s.space_xs,
            right: s.space_s,
            bottom: 0.0,
            left: s.space_s,
        })
        .into()
    };
    // while searching the results fill the rail (`flex: 1 1 auto`) and the
    // version follows them; a second Fill here split the height in half
    col = col.push(if scrolls || searching {
        version
    } else {
        container(version)
            .height(Length::Fill)
            .align_bottom(Length::Fill)
            .into()
    });

    let width = if compact {
        s.control_2xl
    } else {
        7.0 * s.control_md + s.space_md
    };
    let pad = Padding::from([
        s.space_s + s.space_xs,
        if compact { s.space_xs } else { s.space_s },
    ]);
    let body = container(col).width(width).padding(pad);
    if scrolls {
        scrollable(body)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::hidden(),
            ))
            .width(width)
            .height(Length::Fill)
            .into()
    } else {
        body.height(Length::Fill).into()
    }
}

/// One page in the rail: its label (wide) or its icon (narrow, with the
/// label as a tooltip).
fn nav_item<'a>(p: PageId, selected: bool, compact: bool) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let content: Element<'a, Message> = if compact {
        let glyph = icon(p.info().icon).class(if selected {
            TextClass::Accent
        } else {
            TextClass::Inherit
        });
        container(glyph).center(Length::Fill).into()
    } else {
        let label = ellipsis(p.label())
            .style(if selected {
                Type::BodyStrong
            } else {
                Type::Body
            })
            .width(Length::Fill);
        container(label).center_y(Length::Fill).into()
    };
    let h = if compact {
        s.control_md
    } else {
        s.control_md - s.space_xxs
    };
    let b = iced_button(content)
        .padding(Padding::from([0.0, if compact { 0.0 } else { s.space_s }]))
        .height(h)
        .width(Length::Fill)
        .class(BtnClass::Nav { selected })
        .on_press(Message::Go(p));
    let b = focusable(b)
        .id(nav_id(p))
        .on_activate(Message::Go(p))
        .ring(Ring::Inside)
        .radius(t.shape.secondary);
    if compact {
        tooltip(b, p.label()).into()
    } else {
        b.into()
    }
}

/// The results in place of the groups: the row's title and where it is.
fn results<'a>(app: &'a Settings) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    if app.find.results.is_empty() {
        let q = settings_core::js::trim(&app.find.query).to_string();
        let words = format!("Nothing matches “{q}”. Try another word, like “dark” or “wifi”.");
        return container(
            styled(Type::Caption, words)
                .class(TextClass::Muted)
                .width(Length::Fill),
        )
        .padding(Padding::from([s.space_xs, s.space_s]))
        .height(Length::Fill)
        .into();
    }
    let mut col = Column::new().spacing(s.space_xxs).width(Length::Fill);
    for (i, e) in app.find.results.iter().enumerate() {
        let picked = app.find.picked == Some(i);
        let label = ellipsis(e.label)
            .style(if picked { Type::BodyStrong } else { Type::Body })
            .class(TextClass::Primary)
            .width(Length::Fill);
        let place = ellipsis(e.place.clone())
            .style(Type::Caption)
            .class(TextClass::Muted)
            .width(Length::Fill);
        let b = iced_button(column![label, place].width(Length::Fill))
            .padding(Padding::from([s.space_xs, s.space_s]))
            .width(Length::Fill)
            .class(BtnClass::Nav { selected: picked })
            .on_press(Message::Find(FindMsg::Pick(i)));
        let b = focusable(b)
            .id(find::result_id(i))
            .on_activate(Message::Find(FindMsg::Pick(i)))
            .ring(Ring::Inside)
            .radius(t.shape.secondary);
        col = col.push(b);
    }
    let list = ewe::focus::group(col).axis(Axis::Vertical);
    scrollable(list)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(s.space_xs)
                .scroller_width(s.space_xs)
                .margin(s.space_xxs),
        ))
        .height(Length::Fill)
        .into()
}
