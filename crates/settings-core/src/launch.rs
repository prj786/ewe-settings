//! The launch flags, shared by both builds (public API, house rule 4).
//!
//! | flag | what | callers |
//! |---|---|---|
//! | `--page <id>`, `--page=<id>` | open that page (an id [`crate::pages`] does not know is ignored by the window) | the desktop's "Change wallpaper…" (`wallpaper`), the bar's menus (`network`, `bluetooth`, `displays` …), Komble, Shaun |
//!
//! A second launch while Settings runs hands its arguments to the running
//! one (single instance), which goes to the page.

/// `--page <id>` / `--page=<id>` from a command line; an empty id is none.
pub fn page_arg(args: &[String]) -> Option<String> {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--page" {
            return it.next().filter(|p| !p.is_empty()).cloned();
        }
        if let Some(p) = a.strip_prefix("--page=") {
            return (!p.is_empty()).then(|| p.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::page_arg;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn page_arg_reads_both_spellings() {
        assert_eq!(
            page_arg(&v(&["ewe-settings", "--page", "wallpaper"])).as_deref(),
            Some("wallpaper")
        );
        assert_eq!(
            page_arg(&v(&["ewe-settings", "--page=displays"])).as_deref(),
            Some("displays")
        );
    }

    #[test]
    fn page_arg_none_when_missing_or_empty() {
        assert_eq!(page_arg(&v(&["ewe-settings"])), None);
        assert_eq!(page_arg(&v(&["ewe-settings", "--page"])), None);
        assert_eq!(page_arg(&v(&["ewe-settings", "--page="])), None);
    }
}
