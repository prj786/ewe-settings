//! Scroll the scrollable a container sits in — libewe's sheet body has no
//! id of its own, so a scene that shows the details sheet scrolled
//! (`network-details-end`, `network-details-manual`: mock-shots.sh's
//! `$end` and `scrollTo('.ewe-sheet [data-section="IPv4"]')`) finds it by
//! what it holds. Two passes over the widget tree, as `crate::reveal`: the
//! first finds the target container and the innermost scrollable around it
//! (the sheet is drawn after the page, so its body comes last), the second
//! scrolls that one.

use ewe::iced::advanced::widget::operation::{Operation, Outcome, Scrollable};
use ewe::iced::advanced::widget::{Id, operate};
use ewe::iced::widget::operation::AbsoluteOffset;
use ewe::iced::{Rectangle, Task, Vector};

/// Where the scrollable goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum To {
    /// The container at the top of the view.
    Top,
    /// The end of what it scrolls.
    End,
}

/// Scroll the scrollable around the container `target`. `true` when both
/// were there.
pub fn within(target: Id, to: To) -> Task<bool> {
    operate(Find {
        target,
        to,
        found: None,
        views: Vec::new(),
    })
}

struct Find {
    target: Id,
    to: To,
    found: Option<Rectangle>,
    /// Every scrollable in traversal order: its bounds and its content's.
    views: Vec<(Rectangle, Rectangle)>,
}

impl Operation<bool> for Find {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<bool>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if self.found.is_none() && id == Some(&self.target) {
            self.found = Some(bounds);
        }
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        _translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.views.push((bounds, content));
    }

    fn finish(&self) -> Outcome<bool> {
        let Some(t) = self.found else {
            return Outcome::Some(false);
        };
        // the last (innermost, topmost) scrollable whose content holds it
        let Some((index, (bounds, content))) = self
            .views
            .iter()
            .enumerate()
            .rev()
            .find(|(_, (_, c))| c.contains(t.position()))
        else {
            return Outcome::Some(false);
        };
        let max = (content.height - bounds.height).max(0.0);
        let y = match self.to {
            To::Top => (t.y - content.y).clamp(0.0, max),
            To::End => max,
        };
        Outcome::Chain(Box::new(Apply { index, y, seen: 0 }))
    }
}

struct Apply {
    index: usize,
    y: f32,
    seen: usize,
}

impl Operation<bool> for Apply {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<bool>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        _content: Rectangle,
        _translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if self.seen == self.index {
            state.scroll_to(AbsoluteOffset {
                x: None,
                y: Some(self.y),
            });
        }
        self.seen += 1;
    }

    fn finish(&self) -> Outcome<bool> {
        Outcome::Some(true)
    }
}
