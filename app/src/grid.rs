//! CSS `display: grid; grid-template-columns: repeat(auto-fill, minmax(<min>,
//! 1fr))` — the scheme cards, the Character cards, the wallpapers: as many
//! columns of at least `min` as fit, sharing the width, `gap` apart; each row
//! as tall as its tallest cell (`stretch`: every cell that tall, the CSS
//! default `align-items: stretch`; off: cells keep their height at the top).
//! iced has no grid that fills like this.

use ewe::iced::advanced::layout::{self, Layout};
use ewe::iced::advanced::widget::{Operation, Tree};
use ewe::iced::advanced::{Clipboard, Shell, Widget, mouse, overlay, renderer};
use ewe::iced::{Event, Length, Point, Rectangle, Size, Vector};
use ewe::theme::Theme;
use ewe::{Element, Renderer};

/// A filling grid. Build with [`fill_grid`].
pub struct FillGrid<'a, Message> {
    cells: Vec<Element<'a, Message>>,
    min: f32,
    gap: f32,
    stretch: bool,
    /// Every cell this tall for its width (`aspect-ratio`).
    aspect: Option<f32>,
}

/// `cells` in columns at least `min` wide, `gap` apart.
pub fn fill_grid<'a, Message>(
    cells: Vec<Element<'a, Message>>,
    min: f32,
    gap: f32,
) -> FillGrid<'a, Message> {
    FillGrid {
        cells,
        min,
        gap,
        stretch: true,
        aspect: None,
    }
}

impl<Message> FillGrid<'_, Message> {
    /// Cells keep their own height (`align-items: flex-start`).
    pub fn start(mut self) -> Self {
        self.stretch = false;
        self
    }
    /// Every cell `height / width` of its width (`aspect-ratio: 16 / 10`
    /// is `10.0 / 16.0`).
    pub fn aspect(mut self, ratio: f32) -> Self {
        self.aspect = Some(ratio);
        self
    }
}

/// How many columns of at least `min` fit in `width`, `gap` apart.
pub fn columns(width: f32, min: f32, gap: f32) -> usize {
    (((width + gap) / (min + gap)).floor() as usize).max(1)
}

impl<Message> Widget<Message, Theme, Renderer> for FillGrid<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.cells.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.cells);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let width = limits.max().width;
        let width = if width.is_finite() {
            width
        } else {
            3.0 * self.min + 2.0 * self.gap
        };
        let n = columns(width, self.min, self.gap);
        let cell_w = ((width - self.gap * (n as f32 - 1.0)) / n as f32).max(0.0);
        let mut nodes = Vec::with_capacity(self.cells.len());
        let mut y = 0.0;
        let count = self.cells.len();
        let mut i = 0;
        while i < count {
            let end = (i + n).min(count);
            let mut row: Vec<layout::Node> = Vec::with_capacity(end - i);
            for k in i..end {
                let lim = match self.aspect {
                    Some(r) => layout::Limits::new(
                        Size::new(cell_w, cell_w * r),
                        Size::new(cell_w, cell_w * r),
                    ),
                    None => layout::Limits::new(
                        Size::new(cell_w, 0.0),
                        Size::new(cell_w, f32::INFINITY),
                    ),
                };
                row.push(self.cells[k].as_widget_mut().layout(
                    &mut tree.children[k],
                    renderer,
                    &lim,
                ));
            }
            let h = row.iter().map(|r| r.size().height).fold(0.0, f32::max);
            if self.stretch {
                // every cell of the row as tall as the tallest
                for (j, k) in (i..end).enumerate() {
                    if row[j].size().height < h {
                        let lim = layout::Limits::new(Size::new(cell_w, h), Size::new(cell_w, h));
                        row[j] = self.cells[k].as_widget_mut().layout(
                            &mut tree.children[k],
                            renderer,
                            &lim,
                        );
                    }
                }
            }
            for (j, node) in row.into_iter().enumerate() {
                let x = j as f32 * (cell_w + self.gap);
                nodes.push(node.move_to(Point::new(x, y)));
            }
            y += h;
            i = end;
            if i < count {
                y += self.gap;
            }
        }
        layout::Node::with_children(Size::new(width, y), nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            for ((child, state), layout) in self
                .cells
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                child
                    .as_widget_mut()
                    .operate(state, layout, renderer, operation);
            }
        });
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
        for ((child, state), layout) in self
            .cells
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child.as_widget_mut().update(
                state, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        self.cells
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((child, state), layout)| {
                child
                    .as_widget()
                    .mouse_interaction(state, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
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
        for ((child, state), layout) in self.cells.iter().zip(&tree.children).zip(layout.children())
        {
            if layout.bounds().intersects(viewport) {
                child
                    .as_widget()
                    .draw(state, renderer, theme, style, layout, cursor, viewport);
            }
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
            &mut self.cells,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<FillGrid<'a, Message>> for Element<'a, Message> {
    fn from(g: FillGrid<'a, Message>) -> Self {
        Element::new(g)
    }
}

/// A line that folds like CSS `flex-wrap: wrap` with the lead's `flex: 1 1
/// <basis>`: the lead takes what the trail leaves while that is at least
/// `basis`, the trail at the end (bottom-aligned, as `align-items:
/// flex-end`); narrower, the trail drops under the lead, at the start, `gap`
/// below it. The page header's title and its action (`.page-head`).
pub struct Fold<'a, Message> {
    parts: [Element<'a, Message>; 2],
    basis: f32,
    gap: f32,
}

/// `lead` and `trail` on one line while the lead keeps `basis`, else two.
pub fn fold<'a, Message>(
    lead: Element<'a, Message>,
    trail: Element<'a, Message>,
    basis: f32,
    gap: f32,
) -> Fold<'a, Message> {
    Fold {
        parts: [lead, trail],
        basis,
        gap,
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Fold<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.parts);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let max = limits.max();
        let width = if max.width.is_finite() {
            max.width
        } else {
            2.0 * self.basis
        };
        let loose = layout::Limits::new(Size::ZERO, Size::new(width, f32::INFINITY));
        let [lead, trail] = &mut self.parts;
        let (lt, rest) = tree.children.split_at_mut(1);
        let t = trail.as_widget_mut().layout(&mut rest[0], renderer, &loose);
        let tw = t.size().width;
        let one_line = width - tw - self.gap >= self.basis;
        let lead_w = if one_line {
            width - tw - self.gap
        } else {
            width
        };
        let l = lead.as_widget_mut().layout(
            &mut lt[0],
            renderer,
            &layout::Limits::new(Size::new(lead_w, 0.0), Size::new(lead_w, f32::INFINITY)),
        );
        let (lh, th) = (l.size().height, t.size().height);
        if one_line {
            let h = lh.max(th);
            let nodes = vec![
                l.move_to(Point::new(0.0, h - lh)),
                t.move_to(Point::new(width - tw, h - th)),
            ];
            layout::Node::with_children(Size::new(width, h), nodes)
        } else {
            let nodes = vec![l, t.move_to(Point::new(0.0, lh + self.gap))];
            layout::Node::with_children(Size::new(width, lh + self.gap + th), nodes)
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            for ((child, state), layout) in self
                .parts
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                child
                    .as_widget_mut()
                    .operate(state, layout, renderer, operation);
            }
        });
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
        for ((child, state), layout) in self
            .parts
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child.as_widget_mut().update(
                state, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        self.parts
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((child, state), layout)| {
                child
                    .as_widget()
                    .mouse_interaction(state, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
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
        for ((child, state), layout) in self.parts.iter().zip(&tree.children).zip(layout.children())
        {
            child
                .as_widget()
                .draw(state, renderer, theme, style, layout, cursor, viewport);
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
            &mut self.parts,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Fold<'a, Message>> for Element<'a, Message> {
    fn from(f: Fold<'a, Message>) -> Self {
        Element::new(f)
    }
}

#[cfg(test)]
mod tests {
    use super::columns;

    #[test]
    fn auto_fill_columns() {
        // 720px of page, 140px tiles 12 apart: four; 196px cards 8 apart: three
        assert_eq!(columns(720.0, 140.0, 12.0), 4);
        assert_eq!(columns(720.0, 196.0, 8.0), 3);
        assert_eq!(columns(100.0, 140.0, 12.0), 1);
    }
}
