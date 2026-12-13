//! `src/lib/pages.js`: the sections of ewe Settings, in nav order, in the four
//! groups of the side navigation. The label is the nav item AND the page's
//! title; they never differ. `id` is the pane id the rest of the app (Ctrl+1…9,
//! Find a setting, `--page <id>`, the shell's menus) uses — public API, kept
//! from before the regrouping so nothing that names a pane breaks.
//!
//! Icons are Lucide names (the font's own: `saver` was U+E410, `moon-star`).

/// One page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageInfo {
    /// The pane id (`--page <id>`).
    pub id: &'static str,
    pub label: &'static str,
    /// A Lucide name.
    pub icon: &'static str,
    /// The group heading it sits under.
    pub group: &'static str,
}

const fn p(
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    group: &'static str,
) -> PageInfo {
    PageInfo {
        id,
        label,
        icon,
        group,
    }
}

/// The four groups, in order.
pub const GROUPS: [&str; 4] = ["Look", "Desktop", "Devices", "System"];

/// Every page in nav order (`PAGES`: Up/Down and Ctrl+1…9 walk this).
pub const PAGES: [PageInfo; 19] = [
    p("appearance", "Appearance", "palette", "Look"),
    p("wallpaper", "Wallpaper", "image", "Look"),
    p("animations", "Animations", "gauge", "Look"),
    p("accessibility", "Accessibility", "accessibility", "Look"),
    p("layout", "Layout", "layout-dashboard", "Desktop"),
    p("windowrules", "Window rules", "layout-grid", "Desktop"),
    p("displays", "Displays", "monitor", "Desktop"),
    p("startup", "Startup apps", "rocket", "Desktop"),
    p("shortcuts", "Keyboard shortcuts", "command", "Desktop"),
    p("network", "Network", "wifi", "Devices"),
    p("bluetooth", "Bluetooth", "bluetooth", "Devices"),
    p("input", "Keyboard and mouse", "keyboard", "Devices"),
    p("power", "Power", "power", "Devices"),
    p("saver", "Screensaver", "moon-star", "Devices"),
    p("defaults", "Default apps", "app-window", "System"),
    p("time", "Time and place", "globe", "System"),
    p("language", "Language", "languages", "System"),
    p("user", "User", "user", "System"),
    p("system", "About this computer", "cpu", "System"),
];

/// `pageById(id)`.
pub fn page_by_id(id: &str) -> Option<&'static PageInfo> {
    PAGES.iter().find(|p| p.id == id)
}

/// The pages of one group, in order.
pub fn group_pages(group: &str) -> impl Iterator<Item = &'static PageInfo> + '_ {
    PAGES.iter().filter(move |p| p.group == group)
}

/// Where page `id` is in nav order.
pub fn index_of(id: &str) -> Option<usize> {
    PAGES.iter().position(|p| p.id == id)
}

/// The page `d` steps from `id` in nav order, wrapping (Up/Down on the rail).
pub fn step(id: &str, d: i32) -> &'static PageInfo {
    let n = PAGES.len() as i32;
    let i = index_of(id).map_or(0, |i| i as i32);
    &PAGES[((i + d) % n + n) as usize % PAGES.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nav_order_and_steps() {
        assert_eq!(PAGES.len(), 19);
        assert_eq!(group_pages("Look").count(), 4);
        assert_eq!(step("appearance", -1).id, "system");
        assert_eq!(step("system", 1).id, "appearance");
        assert_eq!(step("accessibility", 1).id, "layout");
        assert!(page_by_id("nope").is_none());
    }
}
