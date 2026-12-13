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
use ewe::widget::{Segment, segmented, slider, switch};

use crate::app::Message;
use crate::cx::{Cx, Hit};
use crate::pages::PageId;
use crate::style;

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
    container(ewe::focus::group(col).axis(ewe::focus::Axis::Vertical))
        .padding(s.space_xs + t.shape.border_1)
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
        if !self.sub.is_empty() {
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
        let line =
            row![space().width(1).height(min_h - 2.0 * pad_y), content].align_y(Alignment::Center);
        let pad = Padding {
            top: pad_y,
            bottom: pad_y,
            right: s.space_s,
            left: if self.indent {
                s.space_md + s.space_s
            } else {
                s.space_s
            } - 1.0,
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
/// answer brings it back (or 6 s pass).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SliderHold {
    pub live: Option<f32>,
    pub committed: Option<(f32, Instant)>,
}

impl SliderHold {
    /// What the row shows for `value`, snapped to the step's decimals.
    pub fn shown(&self, value: f32, step: f32) -> f32 {
        let v = self.live.or(self.committed.map(|c| c.0)).unwrap_or(value);
        let d = decimals(step);
        let p = 10f32.powi(d as i32);
        (v * p).round() / p
    }
    pub fn moved(&mut self, v: f32) {
        self.live = Some(v);
    }
    /// The drag ended: the value to write.
    pub fn released(&mut self) -> Option<f32> {
        let v = self.live.take()?;
        self.committed = Some((v, Instant::now()));
        Some(v)
    }
    /// The value came back from the write (or the hold ran out).
    pub fn settle(&mut self, value: f32) {
        if let Some((c, at)) = self.committed
            && (c == value || at.elapsed().as_secs() >= 6)
        {
            self.committed = None;
        }
    }
}

/// How many decimals a step carries (`0.05` → 2).
fn decimals(step: f32) -> usize {
    // f32's own shortest digits (0.05 stays 0.05; widened to f64 it is not)
    let s = format!("{step}");
    s.find('.').map_or(0, |i| s.len() - i - 1)
}

/// SliderRow.svelte: the slider and its value in Geist Mono, 260px wide.
#[allow(clippy::too_many_arguments)]
pub fn slider_row<'a>(
    label: &'a str,
    shown: f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    unit: &'a str,
    dim: bool,
    moved: impl Fn(f32) -> Message + 'a,
    released: Message,
) -> Row<'a> {
    let s = ewe::theme::tokens().size;
    let value = format!("{}{unit}", settings_core::js::num(f64::from(shown)));
    let mut sl = slider(range, shown)
        .step(step)
        .value_label(value)
        .width(8.0 * s.control_lg + s.space_xs);
    if dim {
        sl = sl.disabled(true);
    } else {
        sl = sl.on_change(moved).on_release(released);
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

/// SelectRow.svelte: the select trigger sized to its value (at least
/// `4 × control-md`, at most `10 ×`).
pub fn select_row<'a>(
    label: &'a str,
    options: Vec<Choice>,
    value: &str,
    dim: bool,
    picked: impl Fn(String) -> Message + 'a,
) -> Row<'a> {
    let s = ewe::theme::tokens().size;
    let current = options.iter().find(|o| o.value == value).cloned();
    let mut sel = ewe::widget::select(options, current).width(Length::Shrink);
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

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}
