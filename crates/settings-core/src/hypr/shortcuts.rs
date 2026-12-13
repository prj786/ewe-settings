//! hypr.js, the shortcuts part — **the desktop slice ports it**:
//! `shortcutsModel(md)` (hypr/SHORTCUTS.md → headings and key/action rows).

use crate::js::{self, Val};

/// One line of SHORTCUTS.md that the page shows: a `## ` heading (`h`, its
/// words in `a`) or a table row (`a` the keys, `b` what they do).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub h: bool,
    pub a: String,
    pub b: String,
}

impl Line {
    /// As JavaScript holds it (`{ h, a, b }`).
    pub fn to_val(&self) -> Val {
        Val::from_pairs([
            ("h", Val::Bool(self.h)),
            ("a", Val::Str(self.a.clone())),
            ("b", Val::Str(self.b.clone())),
        ])
    }
}

/// `shortcutsModel(md)`: the `## ` headings and the `| keys | what |` rows
/// (not the `---` line, not a header row whose first cell is "Shortcut"),
/// backticks and `**` taken out.
pub fn shortcuts_model(md: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for raw in md.split('\n') {
        let t = js::trim(raw);
        if let Some(h) = t.strip_prefix("## ") {
            out.push(Line {
                h: true,
                a: h.to_string(),
                b: String::new(),
            });
        } else if t.starts_with('|') && !t.contains("---") {
            let cells: Vec<&str> = t
                .split('|')
                .map(js::trim)
                .filter(|x| !x.is_empty())
                .collect();
            if cells.len() >= 2 && js::lower(cells[0]) != "shortcut" {
                out.push(Line {
                    h: false,
                    a: cells[0].replace('`', ""),
                    b: cells[1].replace("**", "").replace('`', ""),
                });
            }
        }
    }
    out
}
