//! Find a setting's reveal (search.js `reveal`): the row the view gave the
//! id [`crate::parts::FOUND`] is scrolled to the middle of the page and its
//! own control takes the focus, so Space or the arrows change it at once.
//!
//! Two passes over the widget tree, as libewe's own scroll-into-view: the
//! first finds the page's scrollable and the row (and the first focusable
//! inside the row), the second scrolls and focuses. The task answers
//! whether the row was there — the window asks again while a page's data is
//! still coming (up to four seconds, as the page did).

use ewe::iced::advanced::widget::operation::{Focusable, Operation, Outcome, Scrollable};
use ewe::iced::advanced::widget::{Id, operate};
use ewe::iced::widget::operation::AbsoluteOffset;
use ewe::iced::{Rectangle, Task, Vector};

/// Scroll the scrollable `scroll` so the container `target` sits in the
/// middle of it, and focus the target's first control. `true` when `target`
/// was on screen to reveal.
pub fn reveal(target: Id, scroll: Id) -> Task<bool> {
    operate(Locate {
        target,
        scroll,
        top: false,
        focus: true,
        view: None,
        found: None,
        focusables: 0,
        control: None,
    })
}

/// Scroll `scroll` so the container `target` is at its top (a scene's
/// "that group at the top"); focus stays where it is.
pub fn to_top(target: Id, scroll: Id) -> Task<bool> {
    operate(Locate {
        target,
        scroll,
        top: true,
        focus: false,
        view: None,
        found: None,
        focusables: 0,
        control: None,
    })
}

struct Locate {
    target: Id,
    scroll: Id,
    /// At the top of the view instead of its middle.
    top: bool,
    /// Focus the target's first control.
    focus: bool,
    /// The scrollable's bounds, its content's, and how far it is scrolled.
    view: Option<(Rectangle, Rectangle, Vector)>,
    found: Option<Rectangle>,
    focusables: usize,
    /// The first focusable inside the target, by its place in the traversal.
    control: Option<usize>,
}

impl Operation<bool> for Locate {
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
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id == Some(&self.scroll) {
            self.view = Some((bounds, content, translation));
        }
    }

    fn focusable(&mut self, _id: Option<&Id>, bounds: Rectangle, _state: &mut dyn Focusable) {
        if let (Some(t), None) = (self.found, self.control)
            && t.contains(bounds.center())
        {
            self.control = Some(self.focusables);
        }
        self.focusables += 1;
    }

    fn finish(&self) -> Outcome<bool> {
        let (Some(target), Some((bounds, content, _))) = (self.found, self.view) else {
            return Outcome::Some(false);
        };
        // the row in the middle of the view (`block: "center"`), within what
        // the page can scroll
        let rel = target.y - content.y;
        let max = (content.height - bounds.height).max(0.0);
        let y = if self.top {
            rel
        } else {
            rel - (bounds.height - target.height) / 2.0
        }
        .clamp(0.0, max);
        let control = self.control.filter(|_| self.focus);
        Outcome::Chain(Box::new(Apply {
            scroll: self.scroll.clone(),
            y,
            control,
            seen: 0,
        }))
    }
}

struct Apply {
    scroll: Id,
    y: f32,
    control: Option<usize>,
    seen: usize,
}

impl Operation<bool> for Apply {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<bool>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        _bounds: Rectangle,
        _content: Rectangle,
        _translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if id == Some(&self.scroll) {
            state.scroll_to(AbsoluteOffset {
                x: None,
                y: Some(self.y),
            });
        }
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if let Some(n) = self.control {
            if n == self.seen {
                state.focus();
            } else {
                state.unfocus();
            }
        }
        self.seen += 1;
    }

    fn finish(&self) -> Outcome<bool> {
        Outcome::Some(true)
    }
}
