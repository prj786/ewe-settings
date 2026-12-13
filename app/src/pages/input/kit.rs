//! The parts the devices pages use that `crate::parts` does not have (yet):
//! KV.svelte (a read-only fact as a row), SliderRow.svelte with JavaScript's
//! readout (`Number(v.toFixed(decimals(step)))`), SelectRow's "—" when no
//! option matches, a row with a lead (the layout's code badge, an input
//! method's mark), PickList.svelte (a search field over rows to pick one) —
//! all from libewe components and tokens. Kept here because the slices own
//! only their page files; the lead may move them into `parts` at the merge.

use std::time::Instant;

use ewe::iced::advanced::layout::{self, Layout};
use ewe::iced::advanced::widget::{Operation, Tree};
use ewe::iced::advanced::{Clipboard, Shell, Widget, mouse, overlay, renderer};
use ewe::iced::widget::{
    Column, button as iced_button, column, container, row, rule, scrollable, space, text,
};
use ewe::iced::{Event, Pixels, Rectangle, Size, Vector};
use ewe::prelude::*;
use ewe::theme::{Container, Text as TextClass};
use ewe::widget::{ellipsis, search_field, select, slider, tooltip};
use ewe::{Element as El, Renderer};
use settings_core::js;

use crate::app::Message;
use crate::parts::{Choice, Row, row_of};
use crate::style;

// ---------------------------------------------------------------------------
// A value at most a share of the row (`.page .ewe-row__trail { max-width: 60% }`)
// ---------------------------------------------------------------------------

/// One child laid out at most `share` of the width it is offered.
pub struct Capped<'a, Message> {
    child: El<'a, Message>,
    share: f32,
}

/// `child`, never wider than `share` of what its row has.
pub fn capped<'a, Message>(child: impl Into<El<'a, Message>>, share: f32) -> Capped<'a, Message> {
    Capped {
        child: child.into(),
        share,
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Capped<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.child));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let max = limits.max();
        let w = if max.width.is_finite() {
            max.width * self.share
        } else {
            max.width
        };
        let node = self.child.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &layout::Limits::new(Size::ZERO, Size::new(w, max.height)),
        );
        let size = node.size();
        layout::Node::with_children(size, vec![node])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(l) = layout.children().next() {
            self.child
                .as_widget_mut()
                .operate(&mut tree.children[0], l, renderer, operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Some(l) = layout.children().next() {
            self.child.as_widget_mut().update(
                &mut tree.children[0],
                event,
                l,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        layout
            .children()
            .next()
            .map_or_else(mouse::Interaction::default, |l| {
                self.child.as_widget().mouse_interaction(
                    &tree.children[0],
                    l,
                    cursor,
                    viewport,
                    renderer,
                )
            })
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if let Some(l) = layout.children().next() {
            self.child.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                l,
                cursor,
                viewport,
            );
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(
            std::slice::from_mut(&mut self.child),
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Capped<'a, Message>> for El<'a, Message> {
    fn from(c: Capped<'a, Message>) -> Self {
        El::new(c)
    }
}

// ---------------------------------------------------------------------------
// Rows
// ---------------------------------------------------------------------------

/// KV.svelte: the fact's name like any row's, its value in the control
/// column in `text-secondary` on one line (ending in "…", the whole of it
/// in a tooltip — `title={hint || v}`).
pub fn kv_row<'a>(k: &str, v: impl Into<String>, sub: &str, hint: &str) -> Row<'a> {
    let v = v.into();
    let tip = if hint.is_empty() {
        v.clone()
    } else {
        hint.to_string()
    };
    let value = ellipsis(v)
        .style(Type::Body)
        .class(TextClass::Secondary)
        .width(Length::Shrink);
    row_of(k).sub(sub).trail(capped(tooltip(value, tip), 0.6))
}

/// A row whose control is plain words on the right (`<Row title sub>words</Row>`):
/// `text-secondary`, one line.
pub fn words_row<'a>(title: &str, sub: &str, words: impl Into<String>) -> Row<'a> {
    let w = ellipsis(words.into())
        .style(Type::Body)
        .class(TextClass::Secondary)
        .width(Length::Shrink);
    row_of(title).sub(sub).trail(capped(w, 0.6))
}

/// How many decimals a step carries (`String(step)` after the point).
fn decimals(step: f64) -> usize {
    let s = js::num(step);
    s.find('.').map_or(0, |i| s.len() - i - 1)
}

/// What SliderRow.svelte holds between the drag and the write: the value
/// while dragging, then the released one until the value comes back (or
/// 6 s pass).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Hold {
    pub live: Option<f64>,
    pub committed: Option<(f64, Instant)>,
}

impl Hold {
    /// `Number(Number(live ?? committed ?? value).toFixed(decimals(step)))`.
    pub fn shown(&self, value: f64, step: f64) -> f64 {
        let v = self.live.or(self.committed.map(|c| c.0)).unwrap_or(value);
        js::parse_float(&js::to_fixed(v, decimals(step)))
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
        *self = Hold::default();
    }
}

/// The slider's own numbers.
pub struct Range {
    pub from: f64,
    pub to: f64,
    pub step: f64,
    pub unit: &'static str,
}

/// SliderRow.svelte: the slider and its readout (Geist Mono, its own
/// column), 260px wide; writes on release.
#[allow(clippy::too_many_arguments)]
pub fn slider_row<'a>(
    label: &'a str,
    sub: &str,
    value: f64,
    r: Range,
    hold: &Hold,
    dim: bool,
    moved: impl Fn(f64) -> Message + 'a,
    released: Message,
) -> Row<'a> {
    let s = ewe::theme::tokens().size;
    let shown = hold.shown(value, r.step);
    let mut sl = slider(r.from as f32..=r.to as f32, shown as f32)
        .step(r.step as f32)
        .value_label(format!("{}{}", js::num(shown), r.unit))
        .width(8.0 * s.control_lg + s.space_xs);
    if dim {
        sl = sl.disabled(true);
    } else {
        sl = sl
            .on_change(move |v: f32| moved(f64::from(v)))
            .on_release(released);
    }
    row_of(label).setting(label).sub(sub).dim(dim).trail(sl)
}

/// SelectRow.svelte: the trigger sized to its value (4 to 10 × control-md);
/// "—" when no option is the value.
pub fn select_row<'a>(
    label: &'a str,
    sub: &str,
    options: Vec<Choice>,
    value: &str,
    dim: bool,
    picked: impl Fn(String) -> Message + 'a,
) -> Row<'a> {
    row_of(label)
        .setting(label)
        .sub(sub)
        .dim(dim)
        .trail(select_box_with(
            options,
            value,
            "—",
            dim,
            ControlSize::Md,
            picked,
        ))
}

/// A select (bits-ui Select's trigger) sized to its value: `shown` when no
/// option is `value`.
pub fn select_box_with<'a>(
    options: Vec<Choice>,
    value: &str,
    shown: &str,
    dim: bool,
    size: ControlSize,
    picked: impl Fn(String) -> Message + 'a,
) -> El<'a, Message> {
    let s = ewe::theme::tokens().size;
    let current = options.iter().find(|o| o.value == value).cloned();
    let label = current
        .as_ref()
        .map_or(shown, |c| c.label.as_str())
        .to_string();
    let m = size.field();
    let probe: El<'a, Message> = text(label)
        .size(m.font_size)
        .line_height(Pixels(m.line_height))
        .font(ewe::font::SANS)
        .wrapping(text::Wrapping::None)
        .into();
    let mut sel = select(options, current)
        .placeholder(shown.to_string())
        .size(size)
        .width(Length::Shrink);
    if dim {
        sel = sel.disabled(true);
    } else {
        // bits-ui's onValueChange fires only for another value: picking the
        // one shown writes nothing
        let now = value.to_string();
        sel = sel.on_change(move |c: Choice| {
            if c.value == now {
                Message::Nothing
            } else {
                picked(c.value)
            }
        });
    }
    // pick_list's own Shrink width is its widest option's; the trigger is
    // as wide as the value it shows (`text + text size + 3 × padding`, the
    // CSS box's `padding + text + gap + chevron + padding` to a pixel)
    Fit {
        probe,
        select: sel.into(),
        extra: m.font_size + 3.0 * m.padding_x,
        min: 4.0 * s.control_md,
        max: 10.0 * s.control_md,
    }
    .into()
}

/// A select laid out as wide as `probe` (its shown value) plus `extra`,
/// between `min` and `max`; the probe is measured, never drawn.
struct Fit<'a> {
    probe: El<'a, Message>,
    select: El<'a, Message>,
    extra: f32,
    min: f32,
    max: f32,
}

impl Widget<Message, Theme, Renderer> for Fit<'_> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.probe), Tree::new(&self.select)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.probe, &self.select]);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let loose = layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, f32::INFINITY));
        let probe = self
            .probe
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, &loose);
        let w = (probe.size().width.ceil() + self.extra)
            .clamp(self.min, self.max)
            .min(limits.max().width);
        let sel = self.select.as_widget_mut().layout(
            &mut tree.children[1],
            renderer,
            &layout::Limits::new(Size::new(w, 0.0), Size::new(w, limits.max().height)),
        );
        layout::Node::with_children(sel.size(), vec![probe, sel])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(l) = layout.children().nth(1) {
            self.select
                .as_widget_mut()
                .operate(&mut tree.children[1], l, renderer, operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Some(l) = layout.children().nth(1) {
            self.select.as_widget_mut().update(
                &mut tree.children[1],
                event,
                l,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        layout
            .children()
            .nth(1)
            .map_or_else(mouse::Interaction::default, |l| {
                self.select.as_widget().mouse_interaction(
                    &tree.children[1],
                    l,
                    cursor,
                    viewport,
                    renderer,
                )
            })
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if let Some(l) = layout.children().nth(1) {
            self.select.as_widget().draw(
                &tree.children[1],
                renderer,
                theme,
                style,
                l,
                cursor,
                viewport,
            );
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let l = layout.children().nth(1)?;
        self.select.as_widget_mut().overlay(
            &mut tree.children[1],
            l,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a> From<Fit<'a>> for El<'a, Message> {
    fn from(f: Fit<'a>) -> Self {
        El::new(f)
    }
}

/// `.ewe-badge.layout-code`: the neutral badge, at least `control-lg -
/// space-xs` wide, its words in Geist Mono (`mono`) or the text face (an
/// input method's mark: 拼 あ 한).
pub fn code_badge<'a>(words: impl Into<String>, mono: bool) -> El<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let h = s.line_xs + 2.0 * t.shape.border_1;
    let w = ewe::iced::font::Weight::Medium;
    let font = if mono {
        ewe::font::mono(w)
    } else {
        ewe::font::sans(w)
    };
    let label = text(words.into())
        .size(s.font_xs)
        .line_height(Pixels(s.line_xs))
        .font(font)
        .wrapping(text::Wrapping::None);
    let min_inner = s.control_lg - s.space_xs - 2.0 * s.space_xs;
    container(column![space().width(min_inner), label].align_x(Alignment::Center))
        .padding(Padding::from([0.0, s.space_xs]))
        .height(h)
        .center_y(h)
        .class(Container::Badge {
            tone: Tone::Neutral,
            solid: false,
        })
        .into()
}

/// A settings row with a lead before its words (the layout rows, the input
/// methods): as `parts::Row` draws a row — 40px, 48 with a description —
/// with the lead `space-s + space-xs` from the words.
pub fn lead_row<'a>(
    lead: El<'a, Message>,
    title: El<'a, Message>,
    sub: &str,
    dim: bool,
    trail: Vec<El<'a, Message>>,
) -> El<'a, Message> {
    let s = ewe::theme::tokens().size;
    let mut texts = Column::new().width(Length::Fill).push(title);
    if !sub.is_empty() {
        texts = texts.push(
            styled(Type::Caption, sub.to_string())
                .class(if dim {
                    TextClass::Disabled
                } else {
                    TextClass::Muted
                })
                .width(Length::Fill),
        );
    }
    let min_h = if sub.is_empty() {
        s.control_xl
    } else {
        s.control_2xl
    };
    let pad_y = s.space_xs;
    let mut content = row![lead, texts]
        .spacing(s.space_s + s.space_xs)
        .align_y(Alignment::Center);
    if !trail.is_empty() {
        content = content.push(row(trail).spacing(s.space_s).align_y(Alignment::Center));
    }
    // iced has no min-height: a 1px strut of the minimum height beside it
    let line =
        row![space().width(1).height(min_h - 2.0 * pad_y), content].align_y(Alignment::Center);
    container(line)
        .padding(Padding {
            top: pad_y,
            bottom: pad_y,
            right: s.space_s,
            left: s.space_s - 1.0,
        })
        .width(Length::Fill)
        .into()
}

// ---------------------------------------------------------------------------
// PickList.svelte
// ---------------------------------------------------------------------------

/// One row of a pick list.
pub struct Pick {
    pub title: String,
    pub desc: String,
    pub trail: String,
    pub on: Message,
}

/// A search field over a list of rows to pick one from (adding a keyboard
/// layout, a language): the rows are buttons in a well at most `8 ×
/// control-lg` tall that scrolls; with none, "Nothing matches “q”." (or
/// `empty` with no query).
pub fn pick_list<'a>(
    field: &'static str,
    query: &str,
    placeholder: &str,
    empty: &str,
    items: Vec<Pick>,
    on_query: impl Fn(String) -> Message + 'a,
    on_clear: Message,
) -> El<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let search = search_field(placeholder.to_string(), query.to_string())
        .id(field)
        .on_input(on_query)
        .on_clear(on_clear);
    let mut rows = Column::new().width(Length::Fill);
    let n = items.len();
    for (i, it) in items.into_iter().enumerate() {
        if i > 0 {
            rows = rows.push(divider());
        }
        rows = rows.push(pick_row(it));
    }
    if n == 0 {
        let q = js::trim(query);
        let words = if q.is_empty() {
            empty.to_string()
        } else {
            format!("Nothing matches “{q}”.")
        };
        rows = rows.push(
            container(styled(Type::Caption, words).class(TextClass::Muted))
                .padding(Padding::from([s.space_xxs, s.space_s]))
                .height(s.control_xl)
                .center_y(s.control_xl)
                .width(Length::Fill),
        );
    }
    let list = scrollable(
        container(ewe::focus::group(rows).axis(ewe::focus::Axis::Vertical)).padding(s.space_xs),
    )
    .direction(scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(s.space_xs)
            .scroller_width(s.space_xs)
            .margin(s.space_xxs),
    ))
    .height(Length::Shrink)
    .width(Length::Fill);
    let well = container(list)
        .padding(t.shape.border_1)
        .max_height(8.0 * s.control_lg)
        .width(Length::Fill)
        .class(Container::List);
    container(column![search, well].spacing(s.space_s))
        .padding(s.space_xs)
        .width(Length::Fill)
        .into()
}

/// The 1px line between rows, 8px in, 2px above and below.
fn divider<'a>() -> El<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    container(rule::horizontal(t.shape.border_1))
        .padding(Padding {
            top: s.space_xxs,
            bottom: s.space_xxs,
            left: s.space_s,
            right: s.space_s,
        })
        .into()
}

/// `.ewe-row--dense.ewe-row--interactive` in a sheet's list: 40px (48 with
/// a description), the title and description on one line each, the trail
/// muted at most 45% wide.
fn pick_row<'a>(it: Pick) -> El<'a, Message> {
    let s = ewe::theme::tokens().size;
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
    let min_h = if tall { s.control_2xl } else { s.control_xl };
    let pad_y = s.space_xxs;
    let mut content = row![texts].spacing(s.space_s).align_y(Alignment::Center);
    if !it.trail.is_empty() {
        content = content.push(capped(
            ellipsis(it.trail)
                .size(s.font_s)
                .line_height(Pixels(s.line_s))
                .class(TextClass::Muted)
                .width(Length::Shrink),
            0.45,
        ));
    }
    let line =
        row![space().width(1).height(min_h - 2.0 * pad_y), content].align_y(Alignment::Center);
    iced_button(line)
        .padding(Padding {
            top: pad_y,
            bottom: pad_y,
            right: s.space_s,
            left: s.space_s - 1.0,
        })
        .width(Length::Fill)
        .class(style::row_button(false))
        .on_press(it.on)
        .into()
}
