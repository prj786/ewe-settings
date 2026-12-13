//! A launch, as the window acts on it: the page asked for (`--page <id>`,
//! settings_core::launch — public API) and the screenshot flags.

use ewe::app::Args;

use crate::pages::PageId;

/// What a launch asks for.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Launch {
    /// `--page <id>` / `--page=<id>`; an id the rail does not know is ignored.
    pub page: Option<PageId>,
    /// `--shot=<scene>` (scripts/shot.sh): the demo's answers, that scene.
    pub shot: Option<String>,
    /// `--shot-width=` / `--shot-height=`: the root laid out at that size
    /// inside cage's output (scripts/shots.sh crops to it).
    pub shot_width: Option<f32>,
    pub shot_height: Option<f32>,
}

impl Launch {
    pub fn parse(args: &Args) -> Launch {
        let num = |k: &str| {
            args.value(k)
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|v| *v > 0.0)
        };
        Launch {
            page: settings_core::launch::page_arg(&args.raw).and_then(|id| PageId::from_id(&id)),
            shot: args.value("--shot").map(String::from),
            shot_width: num("--shot-width"),
            shot_height: num("--shot-height"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn launch(raw: &[&str]) -> Launch {
        Launch::parse(&Args::parse(
            raw.iter().map(|s| s.to_string()).collect(),
            PathBuf::from("/home/a"),
        ))
    }

    #[test]
    fn the_page_flag_in_both_spellings_and_the_shot_flags() {
        assert_eq!(
            launch(&["--page", "wallpaper"]).page,
            Some(PageId::Wallpaper)
        );
        assert_eq!(launch(&["--page=network"]).page, Some(PageId::Network));
        assert_eq!(launch(&["--page=nope"]).page, None);
        assert_eq!(launch(&[]).page, None);
        let l = launch(&["--shot=appearance-glass", "--shot-width=700"]);
        assert_eq!(l.shot.as_deref(), Some("appearance-glass"));
        assert_eq!(l.shot_width, Some(700.0));
    }
}
