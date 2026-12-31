//! The grammar every page is made of — Page.svelte, Group.svelte, Row,
//! ToggleRow, SliderRow, SelectRow, Seg, Alert and app.css' page rules —
//! built from libewe components and tokens.
//!
//! - [`page`]: the header (title, one-line description, at most one action)
//!   stays put; the groups scroll under it in a column at most 768px wide
//!   (720 of content), 24px sides (16 in a narrow window), 32px under.
//! - [`Group`]: an overline title 8px in, a line of description, a list
//!   well of rows divided by 1px lines — or bare content (cards, grids).
//! - [`Row`]: the setting's name and what it does on the left, its control
//!   on the right; 40px tall, 48 with a description; `dim`, `indent`,
//!   `on_row` (a click anywhere acts like the control).
//!
//! Find a setting marks a row by its title (`setting`, the title by
//! default) inside its group (the group's title): [`Group::view`] asks `cx`.

use std::time::Instant;

use ewe::iced::widget::{
    Column, button as iced_button, column, container, row, rule, scrollable, space, text,
};
use ewe::iced::{Pixels, widget::Id};
use ewe::prelude::*;
use ewe::theme::{Container, Text as TextClass};
use ewe::typography::apply;
use ewe::widget::image::{Corner, Fit, ImageSource, Images, image};
use ewe::widget::{
    MenuAt, Segment, ellipsis, menu, menu_at, menu_item, search_field, segmented, slider, spinner,
    switch, tooltip,
};

use crate::grid::capped;

use crate::app::Message;
use crate::cx::{Cx, Hit};
use crate::pages::PageId;
use crate::style;

/// A minimum height is a strut this wide beside a row's content: iced has no
/// min-height, and iced_widget 0.14 drops a spacer with a zero side.
pub const STRUT: f32 = 1.0; // ewe-lint: allow — the narrowest spacer iced keeps
/// iced sets a row's text a pixel further in than WebKit: the row's left
/// padding gives that pixel back (rows line up with 0.27.1's).
pub const NUDGE: f32 = 1.0; // ewe-lint: allow — cosmic-text's 1px offset against WebKit
/// `.page .ewe-row__trail { max-width: 60% }`.
pub const TRAIL_SHARE: f32 = 0.6; // ewe-lint: allow — app.css' 60%
/// `.picklist__trail { max-width: 45% }`.
pub const PICK_TRAIL_SHARE: f32 = 0.45; // ewe-lint: allow — app.css' 45%

/// The page's scroll area (Find a setting scrolls it; scenes scroll it).
pub const PAGE_SCROLL: &str = "page-scroll";
/// What Find a setting opened: the row (or group) the reveal scrolls to.
pub const FOUND: &str = "found";

pub fn page_scroll_id() -> Id {
    Id::new(PAGE_SCROLL)
}

pub fn found_id() -> Id {
    Id::new(FOUND)
}

/// A group, by its title (scenes scroll to one).
pub fn group_id(title: &str) -> Id {
    Id::from(format!("group:{title}"))
}

/// Page.svelte: the header, then the groups scrolling under it, the shell's
/// alert first when the shell is not answering.
pub fn page<'a>(
    cx: &'a Cx,
    title: &'a str,
    desc: &'a str,
    action: Option<Element<'a, Message>>,
    blocks: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let side = if cx.tier().narrow {
        s.space_md
    } else {
        s.space_md + s.space_s
    };
    // `.page-head`: the title and its one-line description, the action on
    // the right — or under them when the titles would keep less than
    // 6 × control-md (CSS `flex-wrap: wrap`)
    let mut titles = Column::new().width(Length::Fill);
    titles = titles.push(
        ewe::widget::ellipsis(title.to_string())
            .style(Type::H2)
            .class(TextClass::Primary)
            .width(Length::Fill),
    );
    if !desc.is_empty() {
        titles = titles.push(
            styled(Type::Body, desc)
                .class(TextClass::Secondary)
                .width(Length::Fill),
        );
    }
    let line: Element<'a, Message> = match action {
        Some(a) => crate::grid::fold(titles.into(), a, 6.0 * s.control_md, s.space_s).into(),
        None => titles.into(),
    };
    let head = container(line).padding(Padding {
        top: s.space_md,
        right: side,
        bottom: s.space_s + s.space_xs,
        left: side,
    });

    let mut col = Column::new()
        .spacing(s.space_s)
        .width(Length::Fill)
        .max_width(24.0 * s.space_lg - 2.0 * side);
    if !cx.shell_up {
        col = col.push(shell_down(cx));
    }
    for (i, b) in blocks.into_iter().enumerate() {
        let _ = i;
        col = col.push(b);
    }
    let body = container(col).padding(Padding {
        top: 0.0,
        right: side,
        bottom: s.space_lg,
        left: side,
    });
    let scroll = scrollable(body)
        .id(page_scroll_id())
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(s.space_xs)
                .scroller_width(s.space_xs)
                .margin(s.space_xxs),
        ))
        .width(Length::Fill)
        .height(Length::Fill);
    column![head, scroll]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// "The shell isn't running" with Start the shell (Page.svelte).
fn shell_down<'a>(cx: &'a Cx) -> Element<'a, Message> {
    let b = ewe::widget::button(if cx.shell_restarting {
        "Starting…"
    } else {
        "Start the shell"
    })
    .size(ControlSize::Sm)
    .on_press_maybe((!cx.shell_restarting).then_some(Message::StartShell));
    alert(
        Tone::Warning,
        Some("The shell isn't running"),
        Some("Changes are saved and apply when it starts again."),
    )
    .action(b)
    .into()
}

/// A page that is not ported yet: its title and a plain note (the phase-2
/// slices replace these).
pub fn placeholder<'a>(cx: &'a Cx, id: PageId) -> Element<'a, Message> {
    let empty = ewe::widget::empty_state(id.info().icon, "Not here yet")
        .description("This page comes in a later step of the libewe port.")
        .compact();
    page(
        cx,
        id.label(),
        "",
        None,
        vec![
            container(empty)
                .width(Length::Fill)
                .class(Container::List)
                .into(),
        ],
    )
}

// ---------------------------------------------------------------------------
// Groups
// ---------------------------------------------------------------------------

/// One thing in a group: a row, or any block (a picker, a grid, an alert)
/// Find a setting may name.
pub enum Item<'a> {
    Row(Row<'a>),
    Block {
        setting: Option<&'a str>,
        el: Element<'a, Message>,
    },
}

/// Group.svelte. Build with [`group`], show with [`Group::view`].
pub struct Group<'a> {
    title: &'a str,
    desc: String,
    well: bool,
    first: bool,
    items: Vec<Item<'a>>,
    action: Option<Element<'a, Message>>,
    after: Vec<Element<'a, Message>>,
}

/// A group titled `title` ("" for none): its rows in a list well.
pub fn group<'a>(title: &'a str) -> Group<'a> {
    Group {
        title,
        desc: String::new(),
        well: true,
        first: false,
        items: Vec::new(),
        action: None,
        after: Vec::new(),
    }
}

impl<'a> Group<'a> {
    /// The line under the title.
    pub fn desc(mut self, d: impl Into<String>) -> Self {
        self.desc = d.into();
        self
    }
    /// Bare content: no well (cards, grids).
    pub fn bare(mut self) -> Self {
        self.well = false;
        self
    }
    /// The page's first block: no extra space above it.
    pub fn first(mut self, first: bool) -> Self {
        self.first = first;
        self
    }
    pub fn row(mut self, r: Row<'a>) -> Self {
        self.items.push(Item::Row(r));
        self
    }
    pub fn rows(mut self, rows: impl IntoIterator<Item = Row<'a>>) -> Self {
        self.items.extend(rows.into_iter().map(Item::Row));
        self
    }
    /// A block in the group (in the well when it has one).
    pub fn block(mut self, el: impl Into<Element<'a, Message>>) -> Self {
        self.items.push(Item::Block {
            setting: None,
            el: el.into(),
        });
        self
    }
    /// A block Find a setting knows by `setting`.
    pub fn setting(mut self, setting: &'a str, el: impl Into<Element<'a, Message>>) -> Self {
        self.items.push(Item::Block {
            setting: Some(setting),
            el: el.into(),
        });
        self
    }
    pub fn push_if(self, yes: bool, f: impl FnOnce(Self) -> Self) -> Self {
        if yes { f(self) } else { self }
    }
    /// The header's small button on the right.
    pub fn action(mut self, e: impl Into<Element<'a, Message>>) -> Self {
        self.action = Some(e.into());
        self
    }
    /// After the well (a note).
    pub fn after(mut self, e: impl Into<Element<'a, Message>>) -> Self {
        self.after.push(e.into());
        self
    }

    pub fn view(self, cx: &'a Cx) -> Element<'a, Message> {
        let s = ewe::theme::tokens().size;
        let found = cx
            .found
            .as_ref()
            .filter(|f| f.page == cx.page && !f.is_page);
        // the row this group holds (Find a setting), and whether the group
        // itself is the fallback
        let mark = |setting: Option<&str>| {
            found.is_some_and(|f| {
                f.hit == Some(Hit::Row)
                    && setting == Some(f.label)
                    && (f.section.is_empty() || f.section == self.title)
            })
        };
        let group_hit = found.is_some_and(|f| f.hit == Some(Hit::Group) && f.section == self.title);
        let marked = found.is_some_and(|f| f.marked.is_some());

        let mut col = Column::new().spacing(s.space_s).width(Length::Fill);
        if !self.title.is_empty() || !self.desc.is_empty() || self.action.is_some() {
            let mut texts = Column::new().spacing(s.space_xxs).width(Length::Fill);
            if !self.title.is_empty() {
                texts = texts.push(styled(Type::Overline, self.title).class(TextClass::Muted));
            }
            if !self.desc.is_empty() {
                texts = texts.push(small(self.desc, TextClass::Muted));
            }
            let mut line = row![texts].spacing(s.space_s).align_y(Alignment::End);
            if let Some(a) = self.action {
                line = line.push(a);
            }
            col = col.push(container(line).padding(Padding::from([0.0, s.space_s])));
        }
        let mut cells: Vec<Element<'a, Message>> = Vec::new();
        for item in self.items {
            let (setting, el) = match item {
                Item::Row(r) => {
                    let setting = r
                        .setting
                        .map(String::from)
                        .unwrap_or_else(|| r.title.clone());
                    let hit = mark(Some(&setting));
                    (hit, r.view(hit && marked))
                }
                Item::Block { setting, el } => {
                    let hit = mark(setting);
                    let el = if hit && marked {
                        container(el)
                            .width(Length::Fill)
                            .class(style::found())
                            .into()
                    } else {
                        el
                    };
                    (hit, el)
                }
            };
            let el = if setting {
                container(el).id(found_id()).width(Length::Fill).into()
            } else {
                el
            };
            cells.push(el);
        }
        if self.well {
            col = col.push(well(cells));
        } else {
            for c in cells {
                col = col.push(c);
            }
        }
        for a in self.after {
            col = col.push(a);
        }
        // `.page > * + .group`: 12px more than the page's gap above a group
        // (a margin: outside the box a scene or a search scrolls to)
        let top = if self.first && cx.shell_up {
            0.0
        } else {
            s.space_s + s.space_xs
        };
        let mut inner = container(col).width(Length::Fill);
        if !self.title.is_empty() {
            inner = inner.id(group_id(self.title));
        }
        let inner: Element<'a, Message> = if group_hit {
            let inner = if marked {
                inner.class(style::found())
            } else {
                inner
            };
            container(inner).id(found_id()).width(Length::Fill).into()
        } else {
            inner.into()
        };
        container(inner)
            .padding(Padding {
                top,
                ..Padding::ZERO
            })
            .width(Length::Fill)
            .into()
    }
}

/// `.ewe-list` in the pane: `surface-overlay`, a 1px `border-subtle` edge,
/// `rounded`, 4px inside the edge, rows divided by a 1px line 8px in from
/// each side with 2px above and below it. libewe's `list` draws the same
/// but its padding starts under the border (iced's borders take no room),
/// a pixel short on every side of the CSS box.
pub fn well<'a>(cells: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    container(ewe::focus::group(divided(cells)).axis(ewe::focus::Axis::Vertical))
        .padding(t.size.space_xs + t.shape.border_1)
        .width(Length::Fill)
        .class(Container::List)
        .into()
}

/// Text at `font-size-s` (12/16), regular: a group's description.
pub fn small<'a>(
    words: impl text::IntoFragment<'a>,
    class: TextClass,
) -> ewe::iced::widget::Text<'a, Theme> {
    let s = ewe::theme::tokens().size;
    text(words)
        .size(s.font_s)
        .line_height(Pixels(s.line_s))
        .font(ewe::font::SANS)
        .class(class)
}

/// `.note`: an explanatory line under a group, 8px in.
pub fn note<'a>(words: impl Into<String>) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    container(styled(Type::Caption, words.into()).class(TextClass::Muted))
        .padding(Padding::from([0.0, s.space_s]))
        .into()
}

/// `.row-pad`: inline content in a well that is not a row (an alert, a form).
pub fn row_pad<'a>(el: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    container(el).padding(s.space_xs).width(Length::Fill).into()
}

// ---------------------------------------------------------------------------
// Rows
// ---------------------------------------------------------------------------

/// Row.svelte. Build with [`row_of`] (or [`toggle_row`], [`slider_row`],
/// [`select_row`], [`seg_row`]).
pub struct Row<'a> {
    title: String,
    sub: String,
    one_line: bool,
    setting: Option<&'a str>,
    dim: bool,
    indent: bool,
    block: bool,
    on_row: Option<Message>,
    trail: Vec<Element<'a, Message>>,
}

/// A row titled `title` ("" for a row with only a description).
pub fn row_of<'a>(title: impl Into<String>) -> Row<'a> {
    Row {
        title: title.into(),
        sub: String::new(),
        one_line: false,
        setting: None,
        dim: false,
        indent: false,
        block: false,
        on_row: None,
        trail: Vec::new(),
    }
}

impl<'a> Row<'a> {
    /// What the setting does, under its name (Row.svelte's `sub`).
    #[allow(clippy::should_implement_trait)]
    pub fn sub(mut self, s: impl Into<String>) -> Self {
        self.sub = s.into();
        self
    }
    /// The description on one line ending in "…", its whole text on hover (as
    /// [`fact`] has it): for text the page did not write, a command say.
    pub fn one_line(mut self, o: bool) -> Self {
        self.one_line = o;
        self
    }
    /// What Find a setting looks for (the title by default).
    pub fn setting(mut self, s: &'a str) -> Self {
        self.setting = Some(s);
        self
    }
    /// Unavailable: the text in `text-disabled` (the control is off too).
    pub fn dim(mut self, d: bool) -> Self {
        self.dim = d;
        self
    }
    /// Nested under the row above (Glass → Opacity): 24px in.
    pub fn indent(mut self, i: bool) -> Self {
        self.indent = i;
        self
    }
    /// The control under the text instead of beside it.
    pub fn block(mut self, b: bool) -> Self {
        self.block = b;
        self
    }
    /// A click anywhere on the row acts like its control.
    pub fn on_row(mut self, m: Message) -> Self {
        self.on_row = Some(m);
        self
    }
    pub fn trail(mut self, e: impl Into<Element<'a, Message>>) -> Self {
        self.trail.push(e.into());
        self
    }

    /// The row; `found`: Find a setting's mark on it.
    pub fn view(self, found: bool) -> Element<'a, Message> {
        let t = ewe::theme::tokens();
        let s = &t.size;
        let tc = if self.dim {
            TextClass::Disabled
        } else {
            TextClass::Primary
        };
        let dc = if self.dim {
            TextClass::Disabled
        } else {
            TextClass::Muted
        };
        let mut texts = Column::new().width(Length::Fill);
        if !self.title.is_empty() {
            texts = texts.push(styled(Type::Body, self.title).class(tc).width(Length::Fill));
        }
        if self.one_line && !self.sub.is_empty() {
            texts = texts.push(tooltip(
                ellipsis(self.sub.clone())
                    .style(Type::Caption)
                    .class(dc)
                    .width(Length::Fill),
                self.sub.clone(),
            ));
        } else if !self.sub.is_empty() {
            texts = texts.push(
                styled(Type::Caption, self.sub.clone())
                    .class(dc)
                    .width(Length::Fill),
            );
        }
        // 40px, 48 with a description (`.page .ewe-list > .ewe-row`)
        let min_h = if self.sub.is_empty() {
            s.control_xl
        } else {
            s.control_2xl
        };
        let pad_y = s.space_xs;
        let content: Element<'a, Message> = if self.block {
            let mut c = column![texts].spacing(s.space_s).width(Length::Fill);
            if !self.trail.is_empty() {
                c = c.push(
                    row(self.trail)
                        .spacing(s.space_s)
                        .align_y(Alignment::Center),
                );
            }
            c.into()
        } else {
            let mut r = row![texts]
                .spacing(s.space_s + s.space_xs)
                .align_y(Alignment::Center);
            if !self.trail.is_empty() {
                r = r.push(
                    row(self.trail)
                        .spacing(s.space_s)
                        .align_y(Alignment::Center),
                );
            }
            r.into()
        };
        // iced has no min-height: a strut of the minimum height (1px wide —
        // a zero side drops it) beside the content, outside any spacing
        let line = row![space().width(STRUT).height(min_h - 2.0 * pad_y), content]
            .align_y(Alignment::Center);
        let pad = Padding {
            top: pad_y,
            bottom: pad_y,
            right: s.space_s,
            left: if self.indent {
                s.space_md + s.space_s
            } else {
                s.space_s
            } - NUDGE,
        };
        let clickable = self.on_row.is_some() && !self.dim;
        if clickable {
            iced_button(line)
                .padding(pad)
                .width(Length::Fill)
                .class(style::row_button(found))
                .on_press_maybe(self.on_row)
                .into()
        } else {
            let c = container(line).padding(pad).width(Length::Fill);
            if found {
                c.class(style::found()).into()
            } else {
                c.into()
            }
        }
    }
}

/// ToggleRow.svelte: a row whose switch a click anywhere toggles.
pub fn toggle_row<'a>(
    title: &'a str,
    sub: impl Into<String>,
    on: bool,
    dim: bool,
    toggled: impl Fn(bool) -> Message + 'a,
) -> Row<'a> {
    let next = toggled(!on);
    let sw = switch(on);
    let sw = if dim { sw } else { sw.on_toggle(toggled) };
    row_of(title)
        .setting(title)
        .sub(sub)
        .dim(dim)
        .on_row(next)
        .trail(sw)
}

/// What a slider row holds between the drag and the write (SliderRow.svelte):
/// the value while dragging, then the released value until the write's
/// answer brings it back (or 6 s pass). Numbers are JavaScript's (f64).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SliderHold {
    pub live: Option<f64>,
    pub committed: Option<(f64, Instant)>,
}

impl SliderHold {
    /// What the row shows for `value`:
    /// `Number(Number(live ?? committed ?? value).toFixed(decimals(step)))`.
    pub fn shown(&self, value: f64, step: f64) -> f64 {
        let v = self.live.or(self.committed.map(|c| c.0)).unwrap_or(value);
        settings_core::js::parse_float(&settings_core::js::to_fixed(v, decimals(step)))
    }
    pub fn moved(&mut self, v: f64) {
        self.live = Some(v);
    }
    /// The drag ended: the value to write.
    pub fn released(&mut self) -> Option<f64> {
        let v = self.live.take()?;
        self.committed = Some((v, Instant::now()));
        Some(v)
    }
    /// `value` came back from the write (`Number(value) === Number(committed)`),
    /// or the hold ran out.
    pub fn settle(&mut self, value: f64) {
        if let Some((c, at)) = self.committed
            && (c == value || at.elapsed().as_secs() >= 6)
        {
            self.committed = None;
        }
    }
    /// The page holds the new value already (it changed it at once).
    pub fn clear(&mut self) {
        *self = SliderHold::default();
    }
}

/// How many decimals a step carries (`String(step)` after the point: `0.05`
/// → 2).
fn decimals(step: f64) -> usize {
    let s = settings_core::js::num(step);
    s.find('.').map_or(0, |i| s.len() - i - 1)
}

/// The slider's own numbers (SliderRow's `from`, `to`, `step`, `unit`).
#[derive(Debug, Clone, Copy)]
pub struct Range {
    pub from: f64,
    pub to: f64,
    pub step: f64,
    pub unit: &'static str,
}

/// A value from the slider widget (f32) as the number it shows: the f32's
/// own shortest digits (0.1f32 is 0.1, not 0.10000000149011612).
fn from_widget(v: f32) -> f64 {
    format!("{v}").parse().unwrap_or(f64::from(v))
}

/// SliderRow.svelte: the slider and its readout in Geist Mono (its own
/// column), 260px wide, showing `value` as `hold` has it
/// ([`SliderHold::shown`]); writes on release.
#[allow(clippy::too_many_arguments)]
pub fn slider_row<'a>(
    label: &'a str,
    hold: &SliderHold,
    value: f64,
    r: Range,
    dim: bool,
    moved: impl Fn(f64) -> Message + 'a,
    released: Message,
) -> Row<'a> {
    let s = ewe::theme::tokens().size;
    let shown = hold.shown(value, r.step);
    let value = format!("{}{}", settings_core::js::num(shown), r.unit);
    let mut sl = slider(r.from as f32..=r.to as f32, shown as f32)
        .step(r.step as f32)
        .value_label(value)
        .width(8.0 * s.control_lg + s.space_xs);
    if dim {
        sl = sl.disabled(true);
    } else {
        sl = sl
            .on_change(move |v: f32| moved(from_widget(v)))
            .on_release(released);
    }
    row_of(label).setting(label).dim(dim).trail(sl)
}

/// A choice in a select (SelectRow's options): the value and its label.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

pub fn choices(pairs: &[(&str, &str)]) -> Vec<Choice> {
    pairs
        .iter()
        .map(|(v, l)| Choice {
            value: v.to_string(),
            label: l.to_string(),
        })
        .collect()
}

/// A select (SelectRow's bits-ui Select): libewe's select, its trigger as
/// wide as the value it shows (`.select-trigger`: at least `4 ×
/// control-md`, at most `10 ×`) — iced's pick list at `Shrink` takes its
/// widest option's width instead. "—" when no option is the value;
/// picking the value it shows writes nothing (bits-ui's `onValueChange`
/// fires only for another value). Build with [`select`].
pub struct Select<'a> {
    options: Vec<Choice>,
    value: String,
    none: String,
    dim: bool,
    size: ControlSize,
    label: Option<String>,
    picked: Box<dyn Fn(String) -> Message + 'a>,
}

/// A select over `options` showing `value`; `picked` gets another value.
pub fn select<'a>(
    options: Vec<Choice>,
    value: &str,
    picked: impl Fn(String) -> Message + 'a,
) -> Select<'a> {
    Select {
        options,
        value: value.to_string(),
        none: "—".into(),
        dim: false,
        size: ControlSize::Md,
        label: None,
        picked: Box::new(picked),
    }
}

impl<'a> Select<'a> {
    /// What the trigger says when no option is the value ("—").
    pub fn none(mut self, words: impl Into<String>) -> Self {
        self.none = words.into();
        self
    }
    /// Unavailable (the row is dim).
    pub fn dim(mut self, dim: bool) -> Self {
        self.dim = dim;
        self
    }
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }
    /// A field's label above it (a sheet's form: the VPN's Type).
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }
}

impl<'a> From<Select<'a>> for Element<'a, Message> {
    fn from(sel: Select<'a>) -> Self {
        let t = ewe::theme::tokens();
        let s = &t.size;
        // a select in a row (`.ewe-row__trail > .ewe-select`, `font: inherit`)
        // speaks the trail's 12/16 in the Text field's 28px box; a form's
        // (a label above it) and the small ones are libewe's as they are
        let in_row = sel.label.is_none() && sel.size == ControlSize::Md;
        let m = sel.size.field();
        let (font, line) = if in_row {
            (s.font_s, s.line_s)
        } else {
            (m.font_size, m.line_height)
        };
        let current = sel.options.iter().find(|o| o.value == sel.value).cloned();
        let label = current
            .as_ref()
            .map_or(sel.none.as_str(), |c| c.label.as_str())
            .to_string();
        let probe = text(label.clone())
            .size(font)
            .line_height(Pixels(line))
            .font(ewe::font::SANS)
            .wrapping(text::Wrapping::None);
        let inner: Element<'a, Message> = if in_row && sel.dim {
            row_select_dim(label)
        } else if in_row {
            let chevron = |name: &str| ewe::iced::widget::pick_list::Icon {
                font: ewe::font::ICONS,
                code_point: ewe::icon::codepoint(name).unwrap_or('?'),
                size: Some(Pixels(s.icon_md)),
                line_height: text::LineHeight::Absolute(Pixels(s.icon_md)),
                shaping: text::Shaping::Basic,
            };
            let pad_y = ((m.height - line) / 2.0).max(0.0);
            ewe::iced::widget::pick_list(sel.options, current, another(sel.value, sel.picked))
                .placeholder(sel.none)
                .text_size(font)
                .text_line_height(Pixels(line))
                .font(ewe::font::SANS)
                .padding(Padding {
                    top: pad_y,
                    bottom: pad_y,
                    left: m.padding_x,
                    right: m.padding_x,
                })
                .handle(ewe::iced::widget::pick_list::Handle::Dynamic {
                    closed: chevron("chevron-down"),
                    open: chevron("chevron-up"),
                })
                .width(Length::Fill)
                .into()
        } else {
            let mut list = ewe::widget::select(sel.options, current)
                .placeholder(sel.none)
                .size(sel.size)
                .width(Length::Shrink);
            if let Some(l) = sel.label {
                list = list.label(l);
            }
            if sel.dim {
                list = list.disabled(true);
            } else {
                list = list.on_change(another(sel.value, sel.picked));
            }
            list.into()
        };
        // the CSS box: `padding + text + gap + chevron + padding` inside its
        // 1px border, to a pixel
        crate::grid::fit(
            probe,
            inner,
            2.0 * m.padding_x + s.space_xs + s.icon_md + 2.0 * t.shape.border_1,
            4.0 * s.control_md,
            10.0 * s.control_md,
        )
        .into()
    }
}

/// A row's select while it is unavailable (`.ewe-input.is-disabled`):
/// `surface-raised`, a `border-subtle` edge, the value in `text-disabled` —
/// the chevron stays `text-secondary` (`.ewe-select > .ewe-icon:last-child`).
fn row_select_dim<'a>(label: String) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let m = ControlSize::Md.field();
    container(
        row![
            text(label)
                .size(s.font_s)
                .line_height(Pixels(s.line_s))
                .font(ewe::font::SANS)
                .wrapping(text::Wrapping::None)
                .width(Length::Fill)
                .class(TextClass::Disabled),
            icon("chevron-down")
                .px(s.icon_md)
                .class(TextClass::Secondary)
        ]
        .spacing(s.space_xs)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([0.0, m.padding_x]))
    .height(m.height)
    .center_y(m.height)
    .width(Length::Fill)
    .class(style::field_disabled())
    .into()
}

/// What picking `c` sends: nothing for the value already shown (iced's pick
/// list reports every click; bits-ui's `onValueChange` only another value —
/// re-picking a Resolution re-applied it and opened the revert dialog, a
/// Zone ran timedatectl and asked for a password), else `picked(value)`.
fn another<'a>(
    now: String,
    picked: Box<dyn Fn(String) -> Message + 'a>,
) -> impl Fn(Choice) -> Message + 'a {
    move |c: Choice| {
        if c.value == now {
            Message::Nothing
        } else {
            picked(c.value)
        }
    }
}

/// SelectRow.svelte: a row whose control is a [`select`].
pub fn select_row<'a>(
    label: &'a str,
    options: Vec<Choice>,
    value: &str,
    dim: bool,
    picked: impl Fn(String) -> Message + 'a,
) -> Row<'a> {
    row_of(label)
        .setting(label)
        .dim(dim)
        .trail(select(options, value, picked).dim(dim))
}

/// A select whose list the page holds open or shut — so a scene can open it
/// — drawn as bits-ui drew it: the trigger (`.select-trigger`, the Text
/// field box, its chevron up while open) and under it a Menu with a check on
/// the chosen item (libewe's `menu_at`). For short lists only: a menu does
/// not scroll (iced's pick list, [`select`], does). `toggle` opens or shuts
/// it, `close` is what every way of closing sends; picking the value shown
/// writes nothing.
#[allow(clippy::too_many_arguments)]
pub fn menu_select<'a>(
    id: Id,
    options: &[Choice],
    value: &str,
    none: &str,
    open: bool,
    toggle: Message,
    close: Message,
    picked: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let label = options
        .iter()
        .find(|o| o.value == value)
        .map_or(none, |o| o.label.as_str())
        .to_string();
    let items: Vec<_> = options
        .iter()
        .map(|o| {
            let chosen = o.value == value;
            menu_item(o.label.clone())
                .checked(chosen)
                .on_press(if chosen {
                    Message::Nothing
                } else {
                    picked(o.value.clone())
                })
        })
        .collect();
    let base = container(select_trigger(label, open, toggle)).id(id.clone());
    let list = open.then(|| {
        (
            MenuAt::Widget(id),
            menu()
                .items(items)
                .width(4.0 * s.control_md + 2.0 * s.space_s),
        )
    });
    menu_at(base, list).on_close(close).into()
}

/// `.select-trigger` (SelectRow's box) for [`menu_select`]: the Text field
/// box, its value, a chevron pointing up while the list is open; at least
/// `4 × control-md` wide.
fn select_trigger<'a>(label: String, open: bool, on: Message) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    // the value, with room kept for the chevron (drawn over the box's right
    // end: a box held to its minimum width packs its content at the start)
    let face = container(
        ewe::widget::ellipsis(label)
            .size(s.font_md)
            .line_height(Pixels(s.line_md))
            .font(ewe::font::SANS),
    )
    .center_y(Length::Fill);
    let b = iced_button(face)
        .padding(Padding {
            top: 0.0,
            bottom: 0.0,
            left: s.space_s,
            right: s.space_s + s.space_xs + s.icon_md,
        })
        .height(s.control_md)
        .on_press(on.clone())
        .class(style::select_trigger(open));
    let b = ewe::focus::focusable(b)
        .on_activate(on)
        .ring(ewe::focus::Ring::Outside)
        .radius(ewe::theme::tokens().shape.primary);
    let chevron = container(
        icon(if open { "chevron-up" } else { "chevron-down" })
            .px(s.icon_md)
            .class(TextClass::Secondary),
    )
    .padding(Padding {
        right: s.space_s,
        ..Padding::ZERO
    })
    .align_right(Length::Fill)
    .center_y(Length::Fill);
    ewe::widget::bounded(ewe::iced::widget::Stack::new().push(b).push(chevron))
        .min_width(4.0 * s.control_md)
        .max_width(10.0 * s.control_md)
        .into()
}

/// Seg.svelte in a row: the small segmented control.
pub fn seg<'a, V: Clone + PartialEq + 'a>(
    options: Vec<(V, &'a str)>,
    value: V,
    disabled: bool,
    picked: impl Fn(V) -> Message + 'a,
) -> Element<'a, Message> {
    let segs: Vec<Segment<'a, V>> = options
        .into_iter()
        .map(|(v, l)| Segment::new(v, l))
        .collect();
    let mut c = segmented(segs, value).size(ControlSize::Sm);
    if !disabled {
        c = c.on_change(picked);
    }
    c.into()
}

// ---------------------------------------------------------------------------
// Alerts
// ---------------------------------------------------------------------------

/// Alert.svelte (the Inline alert card): the tone's glyph, an optional title
/// in the tone, the description in `text-primary` (components.css overrides itself), actions under them.
pub struct Alert<'a> {
    tone: Tone,
    title: Option<String>,
    desc: Option<String>,
    actions: Vec<Element<'a, Message>>,
    dismiss: Option<Message>,
    banner: bool,
}

pub fn alert<'a>(tone: Tone, title: Option<&str>, desc: Option<&str>) -> Alert<'a> {
    Alert {
        tone,
        title: title.map(String::from),
        desc: desc.map(String::from),
        actions: Vec::new(),
        dismiss: None,
        banner: false,
    }
}

impl<'a> Alert<'a> {
    pub fn action(mut self, e: impl Into<Element<'a, Message>>) -> Self {
        self.actions.push(e.into());
        self
    }
    pub fn dismiss(mut self, m: Message) -> Self {
        self.dismiss = Some(m);
        self
    }
    /// Edge to edge across the pane (the error banner): one line.
    pub fn banner(mut self) -> Self {
        self.banner = true;
        self
    }
}

/// The alert glyph per tone (Alert.svelte's `glyph`).
fn alert_glyph(tone: Tone) -> &'static str {
    match tone {
        Tone::Success => "check-circle-2",
        Tone::Warning => "alert-triangle",
        Tone::Danger => "alert-circle",
        _ => "info",
    }
}

impl<'a> From<Alert<'a>> for Element<'a, Message> {
    fn from(a: Alert<'a>) -> Self {
        let t = ewe::theme::tokens();
        let s = &t.size;
        let tone_class = if a.tone == Tone::Neutral {
            TextClass::Secondary
        } else {
            TextClass::Tone(a.tone)
        };
        let mut body = Column::new().spacing(s.space_xxs).width(Length::Fill);
        if let Some(title) = a.title {
            body = body.push(
                styled(Type::BodyStrong, title).class(if a.tone == Tone::Neutral {
                    TextClass::Primary
                } else {
                    tone_class
                }),
            );
        }
        if let Some(d) = a.desc {
            // `.ewe-alert .ewe-alert__desc { color: var(--text-primary) }`
            // (components.css overrides its own text-secondary)
            let d: Element<'a, Message> = if a.banner {
                ewe::widget::ellipsis(d)
                    .style(Type::Body)
                    .class(TextClass::Primary)
                    .width(Length::Fill)
                    .into()
            } else {
                styled(Type::Body, d)
                    .class(TextClass::Primary)
                    .width(Length::Fill)
                    .into()
            };
            body = body.push(d);
        }
        if !a.actions.is_empty() {
            body = body.push(
                container(
                    ewe::iced::widget::Row::with_children(a.actions)
                        .spacing(s.space_s)
                        .wrap(),
                )
                .padding(Padding {
                    top: s.space_xs,
                    ..Padding::ZERO
                }),
            );
        }
        // the glyph sits 1px down, beside the first line
        let glyph = container(icon(alert_glyph(a.tone)).class(tone_class)).padding(Padding {
            top: t.shape.border_1,
            ..Padding::ZERO
        });
        let mut line = row![glyph, body]
            .spacing(s.space_s)
            .align_y(Alignment::Start);
        let dismissible = a.dismiss.is_some();
        if let Some(m) = a.dismiss {
            line = line.push(
                container(
                    ewe::widget::icon_button("x", "Dismiss")
                        .size(ControlSize::Sm)
                        .on_press(m),
                )
                .padding(Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                }),
            );
        }
        // padding inside the 1px border (box-sizing: border-box; transparent
        // in a tone); a banner has only its bottom edge
        let b = t.shape.border_1;
        let (edge, foot) = if a.banner { (0.0, b) } else { (b, b) };
        let side = s.space_s + s.space_xs + edge;
        // the dismiss button's `margin: -2px -4px 0 0` takes 2px off the
        // banner's line, which centres it: a pixel off each side here
        let trim = if a.banner && dismissible {
            s.space_xxs / 2.0
        } else {
            0.0
        };
        let pad = Padding {
            top: s.space_s + edge - trim,
            bottom: s.space_s + foot - trim,
            right: if a.banner || dismissible {
                side - s.space_xs
            } else {
                side
            },
            left: side,
        };
        let c = container(line).padding(pad).width(Length::Fill);
        if a.banner {
            c.class(style::banner(a.tone)).into()
        } else {
            c.class(Container::Alert(a.tone)).into()
        }
    }
}

/// A title for a page action button that is a plain secondary button.
pub fn action_button<'a>(label: &'a str, on: Option<Message>) -> Element<'a, Message> {
    ewe::widget::button(label).on_press_maybe(on).into()
}

/// The tone class of a body line (`apply` with a class).
pub fn body<'a>(
    words: impl text::IntoFragment<'a>,
    class: TextClass,
) -> ewe::iced::widget::Text<'a, Theme> {
    apply(text(words), Type::Body).class(class)
}

/// Whether a Find mark should still show at `now`.
pub fn mark_live(marked: Option<Instant>) -> bool {
    marked.is_some_and(|m| m.elapsed().as_millis() < 2400)
}

/// The libewe Container used for a plain list well (re-export for pages).
pub fn well_class() -> Container<'static> {
    Container::List
}

/// A page header's action Find a setting may name (`data-setting` on the
/// button: "Import scheme", "Choose file"): marked like a row.
pub fn page_action<'a>(
    cx: &'a Cx,
    setting: &str,
    el: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let hit = cx.found.as_ref().is_some_and(|f| {
        f.page == cx.page && !f.is_page && f.hit == Some(Hit::Row) && f.label == setting
    });
    if !hit {
        return el.into();
    }
    let marked = cx.found.as_ref().is_some_and(|f| f.marked.is_some());
    let c = container(el).id(found_id());
    if marked {
        c.class(style::found()).into()
    } else {
        c.into()
    }
}

// ---------------------------------------------------------------------------
// Facts and words (KV.svelte, a row's plain trail)
// ---------------------------------------------------------------------------

/// A row's words on the right (`.ewe-row__trail` in a page: 12/16,
/// `text-secondary`, at most 60% of the row, one line ending in "…"):
/// "None installed", "Running", "…".
pub fn words<'a>(v: impl Into<String>) -> Element<'a, Message> {
    capped(trail_text(v.into(), false), TRAIL_SHARE).into()
}

/// KV.svelte's value: 12/16 `text-secondary` on one line ending in "…", its
/// whole text (or `hint`, the longer text it stands for) on hover; `mono` in
/// Geist Mono (`.ewe-kv__mono`). Not capped: a sheet's rows have no 60%
/// rule ([`kv`] caps it in a page).
pub fn fact<'a>(v: impl Into<String>, hint: &str, mono: bool) -> Element<'a, Message> {
    let v = v.into();
    let tip = if hint.is_empty() {
        v.clone()
    } else {
        hint.to_string()
    };
    tooltip(trail_text(v, mono), tip).into()
}

fn trail_text(v: String, mono: bool) -> ewe::widget::Ellipsis {
    let s = ewe::theme::tokens().size;
    ellipsis(v)
        .size(s.font_s)
        .line_height(Pixels(s.line_s))
        .font(if mono {
            ewe::font::MONO
        } else {
            ewe::font::SANS
        })
        .class(TextClass::Secondary)
}

/// KV.svelte: a read-only fact as a settings row — `k` like any row's title,
/// `v` in the control column (never the muted "disabled" look).
pub fn kv<'a>(k: impl Into<String>, v: impl Into<String>) -> Row<'a> {
    row_of(k).trail(capped(fact(v, "", false), TRAIL_SHARE))
}

/// [`kv`] in Geist Mono (an address, a resolution).
pub fn kv_mono<'a>(k: impl Into<String>, v: impl Into<String>) -> Row<'a> {
    row_of(k).trail(capped(fact(v, "", true), TRAIL_SHARE))
}

/// [`kv`] whose value stands for a longer text (`hint`, on hover): the
/// Hyprland build line, the whole kernel name.
pub fn kv_hint<'a>(k: impl Into<String>, v: impl Into<String>, hint: &str) -> Row<'a> {
    row_of(k).trail(capped(fact(v, hint, false), TRAIL_SHARE))
}

/// `text-muted` 11px Geist Mono (`.arrange__res`, `.rule-class` at rest).
pub fn mono_xs<'a>(words: impl text::IntoFragment<'a>) -> ewe::iced::widget::Text<'a, Theme> {
    let s = ewe::theme::tokens().size;
    text(words)
        .size(s.font_xs)
        .line_height(Pixels(s.line_xs))
        .font(ewe::font::MONO)
        .class(TextClass::Muted)
}

// ---------------------------------------------------------------------------
// A row with a lead (`.ewe-row__lead`)
// ---------------------------------------------------------------------------

/// A row with something before its words (`.ewe-row` with `.ewe-row__lead`):
/// a 16px glyph (the saved networks, the SSH hosts, the Bluetooth devices),
/// a layout's code badge, an input method's mark. 40px tall, 48 with a
/// description; the lead `space-s + space-xs` from the words; `active` sets
/// the title in weight 500 (`.ewe-row.is-active`); `on_press` makes it a
/// button that lights under the pointer (`.ewe-row--interactive`). Build
/// with [`lead_row`], show with [`LeadRow::view`].
pub struct LeadRow<'a> {
    lead: Element<'a, Message>,
    title: Option<Element<'a, Message>>,
    title_words: String,
    sub: String,
    mono: bool,
    active: bool,
    dim: bool,
    wrap: bool,
    trail: Vec<Element<'a, Message>>,
    on_press: Option<Message>,
}

/// A row led by `lead` ([`glyph`] for a 16px icon), titled `title`.
pub fn lead_row<'a>(
    lead: impl Into<Element<'a, Message>>,
    title: impl Into<String>,
) -> LeadRow<'a> {
    LeadRow {
        lead: lead.into(),
        title: None,
        title_words: title.into(),
        sub: String::new(),
        mono: false,
        active: false,
        dim: false,
        wrap: false,
        trail: Vec::new(),
        on_press: None,
    }
}

/// `.ewe-row__lead`'s glyph: 16px, `text-secondary`.
pub fn glyph<'a>(name: &'a str) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    icon(name).px(s.icon_md).class(TextClass::Secondary).into()
}

impl<'a> LeadRow<'a> {
    /// The line under the title ("" for none: the row is 40px).
    #[allow(clippy::should_implement_trait)]
    pub fn sub(mut self, s: impl Into<String>) -> Self {
        self.sub = s.into();
        self
    }
    /// A title of its own making (a name and its native name) instead of the
    /// words.
    pub fn title_el(mut self, e: impl Into<Element<'a, Message>>) -> Self {
        self.title = Some(e.into());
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
    /// Unavailable: the description in `text-disabled`.
    pub fn dim(mut self, d: bool) -> Self {
        self.dim = d;
        self
    }
    /// The description wraps (an input method's sizes) instead of ending in
    /// "…" on one line (a network's, a device's: what 0.27.1's shots show).
    pub fn wrap(mut self, w: bool) -> Self {
        self.wrap = w;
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
        let t = ewe::theme::tokens();
        let s = &t.size;
        let title = self.title.unwrap_or_else(|| {
            let face = if self.mono {
                ewe::font::MONO
            } else {
                ewe::font::sans(if self.active {
                    ewe::iced::font::Weight::Medium
                } else {
                    ewe::iced::font::Weight::Normal
                })
            };
            ellipsis(self.title_words)
                .size(s.font_md)
                .line_height(Pixels(s.line_md))
                .font(face)
                .class(TextClass::Primary)
                .width(Length::Fill)
                .into()
        });
        let mut texts = Column::new().width(Length::Fill).push(title);
        let tall = !self.sub.is_empty();
        if tall {
            let class = if self.dim {
                TextClass::Disabled
            } else {
                TextClass::Muted
            };
            let sub: Element<'a, Message> = if self.wrap {
                styled(Type::Caption, self.sub)
                    .class(class)
                    .width(Length::Fill)
                    .into()
            } else {
                ellipsis(self.sub)
                    .style(Type::Caption)
                    .class(class)
                    .width(Length::Fill)
                    .into()
            };
            texts = texts.push(sub);
        }
        let min_h = if tall { s.control_2xl } else { s.control_xl };
        let mut inner = row![self.lead, texts]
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
        // spacing (as [`Row`])
        let line = row![space().width(STRUT).height(min_h - 2.0 * s.space_xs), inner]
            .align_y(Alignment::Center);
        let pad = Padding {
            top: s.space_xs,
            bottom: s.space_xs,
            right: s.space_s,
            left: s.space_s - NUDGE,
        };
        match self.on_press {
            Some(m) => {
                let b = iced_button(line)
                    .padding(pad)
                    .width(Length::Fill)
                    .class(style::row_button(false))
                    .on_press(m.clone());
                ewe::focus::focusable(b)
                    .on_activate(m)
                    .ring(ewe::focus::Ring::Inside)
                    .radius(t.shape.secondary)
                    .into()
            }
            None => container(line).padding(pad).width(Length::Fill).into(),
        }
    }
}

// ---------------------------------------------------------------------------
// Sheets
// ---------------------------------------------------------------------------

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
    let line = row![
        space().width(STRUT).height(min_h - 2.0 * s.space_xs),
        content
    ]
    .align_y(Alignment::Center);
    container(line)
        .padding(Padding {
            top: s.space_xs,
            bottom: s.space_xs,
            right: s.space_s,
            left: s.space_s - NUDGE,
        })
        .width(Length::Fill)
        .into()
}

/// `.ewe-sheet__body .ewe-list`: a [`well`] on `surface-raised` (a sheet is
/// portalled out of the pane, so its lists are not the pane's overlay).
pub fn sheet_well<'a>(cells: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    container(ewe::focus::group(divided(cells)).axis(ewe::focus::Axis::Vertical))
        .padding(t.size.space_xs + t.shape.border_1)
        .width(Length::Fill)
        .class(Container::ListRaised)
        .into()
}

/// Cells one under the other, a 1px line 8px in from each side between them
/// with 2px above and below it (`.ewe-list > * + *::before`).
fn divided<'a>(cells: Vec<Element<'a, Message>>) -> Column<'a, Message, Theme> {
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
    col
}

// ---------------------------------------------------------------------------
// PickList.svelte
// ---------------------------------------------------------------------------

/// One row of a pick list: its title, a line under it, a muted trail (at
/// most 45% wide), whether it is the one in use (`accent-subtle`), and what
/// picking it sends (`None`: it takes no clicks — a pick is running).
#[derive(Debug, Clone)]
pub struct Pick {
    pub title: String,
    pub desc: String,
    pub trail: String,
    pub selected: bool,
    pub on: Option<Message>,
}

impl Pick {
    /// A row titled `title` that sends `on`.
    pub fn new(title: impl Into<String>, on: Message) -> Pick {
        Pick {
            title: title.into(),
            desc: String::new(),
            trail: String::new(),
            selected: false,
            on: Some(on),
        }
    }
    pub fn desc(mut self, d: impl Into<String>) -> Self {
        self.desc = d.into();
        self
    }
    pub fn trail(mut self, t: impl Into<String>) -> Self {
        self.trail = t.into();
        self
    }
    pub fn selected(mut self, s: bool) -> Self {
        self.selected = s;
        self
    }
    /// The row takes no clicks while `busy`.
    pub fn busy(mut self, busy: bool) -> Self {
        if busy {
            self.on = None;
        }
        self
    }
}

/// The pick list's search field (its sheet focuses it when it opens; one
/// pick list is on screen at a time).
pub fn pick_field_id() -> Id {
    Id::new("pick-field")
}

/// PickList.svelte: the search field (`autofocus`), then the rows in a list
/// at most `8 × control-lg` tall that scrolls inside its edge; a row is a
/// button (Up and Down move between them), the picked one `accent-subtle`;
/// no rows: "Nothing matches “…”." with a query, `empty` without one.
pub fn pick_list<'a>(
    query: &str,
    placeholder: &str,
    empty: &str,
    items: Vec<Pick>,
    on_query: impl Fn(String) -> Message + 'a,
    on_clear: Message,
) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let field = search_field(placeholder.to_string(), query.to_string())
        .id(pick_field_id())
        .on_input(on_query)
        .on_clear(on_clear)
        .width(Length::Fill);
    let mut cells: Vec<Element<'a, Message>> = Vec::new();
    if items.is_empty() {
        let q = settings_core::js::trim(query);
        let words = if q.is_empty() {
            empty.to_string()
        } else {
            format!("Nothing matches “{q}”.")
        };
        // a dense row like the others, not a button
        cells.push(
            container(pick_line(
                styled(Type::Caption, words)
                    .class(TextClass::Muted)
                    .width(Length::Fill)
                    .into(),
                false,
            ))
            .padding(pick_pad())
            .width(Length::Fill)
            .into(),
        );
    }
    for it in items {
        cells.push(pick_row(it));
    }
    let list = scrollable(
        container(ewe::focus::group(divided(cells)).axis(ewe::focus::Axis::Vertical))
            .padding(s.space_xs)
            .width(Length::Fill),
    )
    .direction(scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(s.space_xs)
            .scroller_width(s.space_xs)
            .margin(s.space_xxs),
    ))
    .width(Length::Fill);
    // `.picklist__rows` is the list itself: its edge stays, its rows scroll
    let list = container(list)
        .padding(t.shape.border_1)
        .max_height(8.0 * s.control_lg)
        .width(Length::Fill)
        .class(Container::ListRaised);
    container(column![field, list].spacing(s.space_s))
        .padding(s.space_xs)
        .width(Length::Fill)
        .into()
}

/// `.ewe-row--dense` in a sheet's list: 40px (48 with a description), the
/// words 2px from the top and bottom.
fn pick_line<'a>(content: Element<'a, Message>, tall: bool) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let min_h = if tall { s.control_2xl } else { s.control_xl };
    row![
        space().width(STRUT).height(min_h - 2.0 * s.space_xxs),
        content
    ]
    .align_y(Alignment::Center)
    .into()
}

/// `.ewe-row--dense`'s padding (the text a pixel in, as [`Row`]).
fn pick_pad() -> Padding {
    let s = ewe::theme::tokens().size;
    Padding {
        top: s.space_xxs,
        bottom: s.space_xxs,
        left: s.space_s - NUDGE,
        right: s.space_s,
    }
}

fn pick_row<'a>(it: Pick) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let mut texts = Column::new().width(Length::Fill).push(
        ellipsis(it.title)
            .style(Type::Body)
            .class(TextClass::Primary)
            .width(Length::Fill),
    );
    let tall = !it.desc.is_empty();
    if tall {
        texts = texts.push(
            ellipsis(it.desc)
                .style(Type::Caption)
                .class(TextClass::Muted)
                .width(Length::Fill),
        );
    }
    let mut line = row![texts].spacing(s.space_s).align_y(Alignment::Center);
    if !it.trail.is_empty() {
        line = line.push(capped(
            ellipsis(it.trail)
                .size(s.font_s)
                .line_height(Pixels(s.line_s))
                .font(ewe::font::SANS)
                .class(TextClass::Muted)
                .width(Length::Shrink),
            PICK_TRAIL_SHARE,
        ));
    }
    let b = iced_button(pick_line(line.into(), tall))
        .padding(pick_pad())
        .width(Length::Fill)
        .class(style::pick_row(it.selected))
        .on_press_maybe(it.on.clone());
    match it.on {
        Some(on) => ewe::focus::focusable(b)
            .on_activate(on)
            .ring(ewe::focus::Ring::Inside)
            .radius(t.shape.secondary)
            .into(),
        None => b.into(),
    }
}

// ---------------------------------------------------------------------------
// Buttons, empty states
// ---------------------------------------------------------------------------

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
        .class(ewe::theme::Button::Secondary)
        .into()
}

/// The page action "Add …" (a secondary button with its plus).
pub fn add_button<'a>(label: &'a str, on: Message) -> ewe::widget::button::Button<'a, Message> {
    ewe::widget::button(label).icon("plus").on_press(on)
}

/// IconBtn.svelte `name="x" danger` (Remove …): a small ghost icon button
/// whose hover is a danger menu row's (`danger-subtle`, a `danger` glyph);
/// the label is its tooltip.
pub fn danger_x<'a>(label: String, on: Message) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let b = iced_button(container(icon("x").px(s.icon_sm)).center(Length::Fill))
        .padding(0)
        .width(s.control_sm)
        .height(s.control_sm)
        .on_press(on.clone())
        .class(style::danger_icon_button());
    let b = ewe::focus::focusable(b)
        .on_activate(on)
        .ring(ewe::focus::Ring::Outside)
        .radius(t.shape.primary);
    tooltip(b, label).into()
}

/// `.ewe-empty` in a group's well (No rules yet, Nothing starts by itself,
/// No shortcuts to show, No displays reported): the icon in a disc, the
/// title, the description, at most one action.
pub fn empty<'a>(
    glyph: &'a str,
    title: &'a str,
    desc: &'a str,
    action: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut e = ewe::widget::empty_state(glyph, title).description(desc);
    if let Some(a) = action {
        e = e.action(a);
    }
    container(e).width(Length::Fill).into()
}

// ---------------------------------------------------------------------------
// Avatars, meters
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
    container(
        text(letter)
            .size(font)
            .line_height(Pixels(font))
            .font(ewe::font::sans(ewe::iced::font::Weight::Semibold))
            .wrapping(text::Wrapping::None),
    )
    .center(side)
    .class(style::letter_avatar(shape.radius(side)))
    .into()
}

/// The first letter, upper-cased (`(name || "?").slice(0, 1).toUpperCase()`).
pub fn letter(name: &str) -> String {
    let first: String = name.chars().next().map_or("?".into(), |c| c.to_string());
    first.to_uppercase()
}

/// `.ewe-meter` in a page: its label and the figure (12/16,
/// `text-secondary`, sans — app.css' `.page .ewe-meter__value`), the track
/// under them; the fill turns `warning` from 90 %.
pub fn meter<'a>(label: &str, figure: String, pct: f32) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let head = row![
        small(label.to_string(), TextClass::Secondary).width(Length::Fill),
        small(figure, TextClass::Secondary)
    ]
    .spacing(s.space_xs)
    .align_y(Alignment::Center);
    let track = ewe::widget::meter("", pct)
        .thresholds(ewe::widget::Thresholds::high(89.5, f32::MAX))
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
    fn picking_the_value_shown_sends_nothing() {
        let pick = another("b".into(), Box::new(Message::Copy));
        let c = |v: &str| Choice {
            value: v.into(),
            label: v.to_uppercase(),
        };
        assert!(matches!(pick(c("b")), Message::Nothing));
        assert!(matches!(pick(c("a")), Message::Copy(v) if v == "a"));
    }

    #[test]
    fn a_slider_shows_the_steps_decimals() {
        let mut h = SliderHold::default();
        assert_eq!(h.shown(85.0, 1.0), 85.0);
        h.moved(42.4);
        assert_eq!(h.shown(85.0, 1.0), 42.0);
        assert_eq!(h.released(), Some(42.4));
        assert_eq!(h.shown(85.0, 1.0), 42.0, "held until the write comes back");
        h.settle(42.4);
        assert_eq!(h.shown(85.0, 1.0), 85.0);
        assert_eq!(decimals(0.05), 2);
        assert_eq!(decimals(20.0), 0);
        // f32 noise never reaches the readout or the write
        let mut h = SliderHold::default();
        h.moved(from_widget(0.2f32));
        assert_eq!(h.shown(0.0, 0.1), 0.2);
        assert_eq!(h.released(), Some(0.2));
        assert_eq!(settings_core::js::num(from_widget(0.2f32)), "0.2");
    }
}
