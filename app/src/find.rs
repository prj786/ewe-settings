//! Find a setting (App.svelte's search): the query, its results (which replace
//! the rail's groups while there is a query), the result last opened, and
//! whether the narrow rail is widened for it.

use ewe::iced::widget::Id;
use settings_core::search::{self, Entry};

/// The search field.
pub const FIELD: &str = "find-field";

pub fn field_id() -> Id {
    Id::new(FIELD)
}

/// The `i`-th result's button.
pub fn result_id(i: usize) -> Id {
    Id::from(format!("find-result-{i}"))
}

/// What happens in Find a setting.
#[derive(Debug, Clone, PartialEq)]
pub enum FindMsg {
    /// The words changed.
    Query(String),
    /// The clear button, or the field's first Esc.
    Clear,
    /// Ctrl+F, or the narrow rail's search button: open and focus the field.
    Open,
    /// Esc on an empty field: the rail goes back to its pages.
    Close,
    /// Down in the field: to the first result.
    Down,
    /// Enter in the field: open the first result.
    Submit,
    /// A result clicked (or Enter on it).
    Pick(usize),
}

/// The search's state.
#[derive(Debug, Clone, Default)]
pub struct Find {
    pub query: String,
    /// The field was opened (focused): the narrow rail stays wide.
    pub open: bool,
    /// The result last opened, marked like the current page.
    pub picked: Option<usize>,
    pub results: Vec<&'static Entry>,
}

impl Find {
    /// New words: the results again, nothing picked.
    pub fn set(&mut self, q: String) {
        self.results = search::find(&q, 40);
        self.query = q;
        self.picked = None;
    }

    /// `is-searching`: the narrow rail widens.
    pub fn searching(&self) -> bool {
        self.open || !self.query.is_empty()
    }

    /// The results replace the groups while the query has words.
    pub fn showing(&self) -> bool {
        !settings_core::js::trim(&self.query).is_empty()
    }

    /// `closeSearch()`.
    pub fn close(&mut self) {
        self.query.clear();
        self.results.clear();
        self.open = false;
        self.picked = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_find_results_and_a_new_word_forgets_the_pick() {
        let mut f = Find::default();
        f.set("glass".into());
        assert!(f.showing());
        assert_eq!(f.results[0].label, "Glass");
        f.picked = Some(0);
        f.set("glas".into());
        assert_eq!(f.picked, None);
        f.set("   ".into());
        assert!(!f.showing());
        assert!(f.searching(), "spaces still keep the rail wide");
        f.close();
        assert!(!f.searching());
    }
}
