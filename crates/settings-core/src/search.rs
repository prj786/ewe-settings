//! `src/lib/search.js`: Find a setting, the search at the top of the rail.
//!
//! The index is written out here rather than scraped from the pages, because
//! most rows only exist once their page has loaded its data (Network waits
//! for NetworkManager, Displays for Hyprland). Each row names its page (a pane
//! id from [`crate::pages`]), the row's title exactly as the page shows it
//! (`label` — the row the window marks and scrolls to), the group it sits in
//! (`section`, the group's title) and the words people search with (`keys`).
//!
//! The rows live in one table per page, below, in nav order (the order
//! search.js listed them in, which ranks ties). **A phase-2 slice fills the
//! tables of its own pages** — copy its lines from search.js verbatim — and
//! the parity test (`tests/hypr_parity.rs`, the `search` cases) holds the
//! results to search.js for the rows this crate has.

use std::sync::OnceLock;

use unicode_normalization::UnicodeNormalization;

use crate::pages::{self, PAGES};

/// One row of the index: `[page, label, section, keys]` in search.js.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub page: &'static str,
    pub label: &'static str,
    pub section: &'static str,
    pub keys: &'static str,
}

const fn r(
    page: &'static str,
    label: &'static str,
    section: &'static str,
    keys: &'static str,
) -> Row {
    Row {
        page,
        label,
        section,
        keys,
    }
}

// ── Look (phase 1) ──────────────────────────────────────────────────────────

/// Appearance.
const APPEARANCE: &[Row] = &[
    r(
        "appearance",
        "Scheme",
        "Scheme",
        "theme dark light mode night palette colors ewe dark ewe light",
    ),
    r(
        "appearance",
        "From wallpaper",
        "Scheme",
        "wallpaper colors picture generate",
    ),
    r(
        "appearance",
        "Import scheme",
        "",
        "base16 base24 catppuccin omarchy gogh yaml theme",
    ),
    r(
        "appearance",
        "Accent color",
        "Accent color",
        "colour highlight ewellow custom",
    ),
    r(
        "appearance",
        "Corners",
        "Look",
        "radius rounded square round shape",
    ),
    r(
        "appearance",
        "Density",
        "Look",
        "compact comfortable roomy spacing size",
    ),
    r("appearance", "Outlines", "Look", "border stroke lines"),
    r(
        "appearance",
        "Glass",
        "Glass",
        "transparency transparent blur see-through bar dock panels",
    ),
    r(
        "appearance",
        "Opacity",
        "Glass",
        "bar opacity transparency solid",
    ),
    r(
        "appearance",
        "Tint window borders",
        "Windows",
        "border accent color",
    ),
    r(
        "appearance",
        "App blur",
        "Windows",
        "blur transparency see-through windows",
    ),
    r(
        "appearance",
        "Window transparency",
        "Windows",
        "opacity transparent inactive",
    ),
    r(
        "appearance",
        "Event sounds",
        "Sound",
        "sound chime audio notification beep",
    ),
];

/// Wallpaper.
const WALLPAPER: &[Row] = &[
    r(
        "wallpaper",
        "Choose file",
        "",
        "picture image video background",
    ),
    r("wallpaper", "Set for", "Options", "display monitor screen"),
    r("wallpaper", "Fit", "Options", "fill center tile stretch"),
    r(
        "wallpaper",
        "Mute video wallpapers",
        "Options",
        "sound audio video",
    ),
];

/// Animations.
const ANIMATIONS: &[Row] = &[
    r("animations", "Animations", "Overall", "motion effects off"),
    r("animations", "Speed", "Overall", "fast slow"),
    r(
        "animations",
        "Character",
        "Character",
        "snappy smooth minimal style feel",
    ),
    r(
        "animations",
        "Window open",
        "Fine-tune",
        "duration curve style",
    ),
    r(
        "animations",
        "Window close",
        "Fine-tune",
        "duration curve style",
    ),
    r("animations", "Window fade", "Fine-tune", "duration curve"),
    r(
        "animations",
        "Workspace switch",
        "Fine-tune",
        "duration curve slide",
    ),
    r(
        "animations",
        "Panels and popups",
        "Fine-tune",
        "duration curve menus",
    ),
    r("animations", "Border color", "Fine-tune", "duration colour"),
];

/// Accessibility.
const ACCESSIBILITY: &[Row] = &[
    r(
        "accessibility",
        "Increase contrast",
        "Seeing",
        "high contrast vision",
    ),
    r(
        "accessibility",
        "Reduce transparency",
        "Seeing",
        "solid opaque blur glass",
    ),
    r(
        "accessibility",
        "Text size",
        "Seeing",
        "font bigger larger zoom scale",
    ),
    r(
        "accessibility",
        "Reduce motion",
        "Motion",
        "animations movement",
    ),
];

// ── Desktop (the desktop slice fills these) ─────────────────────────────────

/// Layout.
const LAYOUT: &[Row] = &[
    r("layout", "Tiling", "Windows", "floating tile stacking"),
    r(
        "layout",
        "Tiling style",
        "Windows",
        "dwindle master scrolling monocle",
    ),
    r("layout", "Column width", "Windows", "scrolling"),
    r(
        "layout",
        "Inner gaps",
        "Gaps and borders",
        "gap space padding",
    ),
    r(
        "layout",
        "Outer gaps",
        "Gaps and borders",
        "gap space margin",
    ),
    r(
        "layout",
        "Border width",
        "Gaps and borders",
        "border thickness",
    ),
    r(
        "layout",
        "Corner radius",
        "Gaps and borders",
        "rounding rounded corners",
    ),
    r("layout", "Top bar", "Top bar", "panel bar hide"),
    r(
        "layout",
        "Bar and dock",
        "Top bar",
        "merged merge taskbar windows bottom full width one bar dock combine",
    ),
    r("layout", "Bar icons", "Top bar", "size bar height"),
    r(
        "layout",
        "Fold the extras",
        "Top bar",
        "fold collapse hide tray icons arrow chevron overloaded minimize",
    ),
    r("layout", "Sound", "Status row", "volume bar"),
    r("layout", "Microphone in use", "Status row", "mic bar"),
    r("layout", "Network", "Status row", "wifi bar"),
    r("layout", "Bluetooth", "Status row", "bar"),
    r("layout", "Battery", "Status row", "bar percentage"),
    r("layout", "Power profile", "Status row", "bar"),
    r("layout", "Keyboard layout", "Status row", "bar language"),
    r("layout", "System tray", "Status row", "tray bar icons"),
    r("layout", "Tiling or floating", "Status row", "bar"),
    r(
        "layout",
        "Plugins in the bar",
        "Status row",
        "plugins widgets komble",
    ),
    r(
        "layout",
        "Dock",
        "Dock",
        "dock taskbar launcher plugin displays monitors primary",
    ),
];

/// Window rules.
const WINDOWRULES: &[Row] = &[r("windowrules", "Add rule", "", "workspace float tile app")];

/// Displays.
const DISPLAYS: &[Row] = &[
    r(
        "displays",
        "Arrangement",
        "Arrangement",
        "arrange position drag monitors multiple",
    ),
    r(
        "displays",
        "Workspaces",
        "Workspaces",
        "separate shared multiple monitors",
    ),
    r("displays", "Resolution", "", "screen size pixels"),
    r("displays", "Refresh rate", "", "hz fps"),
    r("displays", "Scale", "", "hidpi zoom size fractional"),
    r("displays", "Rotation", "", "rotate portrait orientation"),
    r("displays", "Mirror", "", "duplicate clone projector"),
    r(
        "displays",
        "Variable refresh rate",
        "",
        "vrr adaptive sync freesync gsync",
    ),
    r("displays", "10-bit color", "", "hdr color depth banding"),
    r("displays", "Primary display", "", "main"),
    r(
        "displays",
        "Reset displays",
        "",
        "wake profile black screen",
    ),
];

/// Startup apps.
const STARTUP: &[Row] = &[r("startup", "Add app", "", "autostart login launch")];

/// Keyboard shortcuts (search.js lists no rows for it).
const SHORTCUTS: &[Row] = &[];

// ── Devices (Network, Bluetooth: the net slice; the rest: the devices slice) ─

/// Network.
const NETWORK: &[Row] = &[
    r(
        "network",
        "Wi-Fi",
        "Wi-Fi",
        "wifi wireless internet ssid hotspot",
    ),
    r("network", "Wired", "Wired", "ethernet cable lan"),
    r(
        "network",
        "Active connections",
        "Active connections",
        "ip address connected",
    ),
    r(
        "network",
        "Saved networks",
        "Saved networks",
        "dns ip mac mtu static manual",
    ),
    r("network", "VPN", "VPN", "wireguard openvpn l2tp ipsec work"),
    r("network", "Add VPN", "VPN", "wireguard openvpn import"),
    r(
        "network",
        "Name on the network",
        "This computer",
        "hostname computer name rename",
    ),
    r("network", "SSH hosts", "SSH hosts", "ssh servers"),
];

/// Bluetooth.
const BLUETOOTH: &[Row] = &[
    r(
        "bluetooth",
        "Bluetooth",
        "This computer",
        "bt wireless on off",
    ),
    r(
        "bluetooth",
        "Visible to other devices",
        "This computer",
        "discoverable",
    ),
    r(
        "bluetooth",
        "My devices",
        "My devices",
        "paired headphones keyboard mouse connect",
    ),
    r(
        "bluetooth",
        "Nearby devices",
        "Nearby devices",
        "pair search scan",
    ),
];

/// Keyboard and mouse (with Typing in other languages).
const INPUT: &[Row] = &[
    r(
        "input",
        "Keyboard layouts",
        "Keyboard layouts",
        "keyboard language layout input us georgian russian",
    ),
    r(
        "input",
        "Switch layouts with",
        "Typing",
        "keyboard alt shift caps toggle language",
    ),
    r(
        "input",
        "Remember the layout for each window",
        "Typing",
        "keyboard per window",
    ),
    r(
        "input",
        "Num Lock on at start",
        "Typing",
        "keyboard numlock numpad",
    ),
    r(
        "input",
        "Key repeat rate",
        "Typing",
        "keyboard repeat",
    ),
    r(
        "input",
        "Repeat delay",
        "Typing",
        "keyboard repeat",
    ),
    r(
        "input",
        "Typing in other languages",
        "Typing in other languages",
        "input method ime fcitx chinese japanese korean vietnamese hindi pinyin mozc hangul cjk 中文 日本語 한국어",
    ),
    r(
        "input",
        "Language options",
        "Typing in other languages",
        "fcitx5 configtool fuzzy pinyin dictionary candidates cloud online suggestions privacy",
    ),
    r(
        "input",
        "Pointer speed",
        "Mouse",
        "mouse sensitivity cursor",
    ),
    r(
        "input",
        "Acceleration",
        "Mouse",
        "mouse flat adaptive",
    ),
    r(
        "input",
        "Natural scrolling",
        "Mouse",
        "mouse reverse scroll direction",
    ),
    r(
        "input",
        "Left-handed buttons",
        "Mouse",
        "mouse left hand",
    ),
    r(
        "input",
        "Scroll speed",
        "Mouse",
        "mouse wheel",
    ),
    r(
        "input",
        "Cursor style",
        "Cursor",
        "pointer mouse arrow theme ewe delta sight facet spine mocu",
    ),
    r(
        "input",
        "Cursor size",
        "Cursor",
        "pointer mouse arrow big bigger large accessibility",
    ),
    r(
        "input",
        "Cursor color",
        "Cursor",
        "pointer mouse arrow colour white black",
    ),
    r(
        "input",
        "Click effect",
        "Cursor",
        "pointer mouse animation press shrink",
    ),
    r(
        "input",
        "Tap to click",
        "Touchpad",
        "touchpad trackpad tap",
    ),
    r(
        "input",
        "Natural scrolling",
        "Touchpad",
        "touchpad trackpad reverse scroll",
    ),
    r(
        "input",
        "Turn off while typing",
        "Touchpad",
        "touchpad trackpad palm",
    ),
    r(
        "input",
        "Two-finger right-click",
        "Touchpad",
        "touchpad trackpad clickfinger",
    ),
    r(
        "input",
        "Middle-button emulation",
        "Touchpad",
        "touchpad trackpad middle click",
    ),
    r(
        "input",
        "Tap and drag",
        "Touchpad",
        "touchpad trackpad",
    ),
    r(
        "input",
        "Drag lock",
        "Touchpad",
        "touchpad trackpad",
    ),
    r(
        "input",
        "Scroll speed",
        "Touchpad",
        "touchpad trackpad",
    ),
];

/// Power.
const POWER: &[Row] = &[
    r(
        "power",
        "Suspend even when docked",
        "When the lid closes",
        "lid laptop close sleep",
    ),
    r("power", "Charge", "Battery", "battery percent"),
    r("power", "Health", "Battery", "battery cycles wear"),
    r(
        "power",
        "Charge limit",
        "Battery",
        "battery threshold 80 longevity",
    ),
    r(
        "power",
        "Brightness",
        "Keyboard backlight",
        "keyboard light backlight",
    ),
    r(
        "power",
        "Power profile",
        "Performance",
        "performance balanced power saver",
    ),
    r(
        "power",
        "Quiet power limits",
        "Performance",
        "watts pl1 tdp fan noise loud hot laptop processor cpu intel",
    ),
    r("power", "Low power mode", "On battery", "battery saver"),
    r(
        "power",
        "Game mode",
        "Gaming",
        "game gaming games steam fps boost gamemode performance ultra",
    ),
    r(
        "power",
        "Game mode level",
        "Gaming",
        "auto ultra balanced game gaming fps performance",
    ),
    r(
        "power",
        "Turn on while a game runs",
        "Gaming",
        "automatic game steam gamescope",
    ),
    r(
        "power",
        "Close background apps",
        "Gaming",
        "game kill processes memory ram ultra",
    ),
    r(
        "power",
        "Games open on",
        "Gaming",
        "game gaming display monitor screen external steam",
    ),
    r(
        "power",
        "Open games fullscreen",
        "Gaming",
        "game gaming full screen display",
    ),
    r(
        "power",
        "Frame rate cap",
        "Gaming",
        "fps frames limit mangohud vrr refresh hz stutter tearing smooth game gaming",
    ),
];

/// Screensaver.
const SAVER: &[Row] = &[
    r("saver", "Screensaver", "Screensaver", "idle clock blank"),
    r(
        "saver",
        "Start after",
        "Screensaver",
        "idle minutes timeout",
    ),
    r("saver", "Style", "Screensaver", "clock blank"),
    r("saver", "Require password", "Locking", "lock password"),
    r(
        "saver",
        "Lock after the screensaver starts",
        "Locking",
        "lock timeout",
    ),
    r("saver", "Preview", "", "screensaver show"),
];

// ── System (the system slice fills these) ───────────────────────────────────

/// Default apps.
const DEFAULTS: &[Row] = &[
    r("defaults", "Browser", "", "default web links"),
    r("defaults", "Mail", "", "default email mailto"),
    r("defaults", "Text editor", "", "default text notes"),
    r("defaults", "Image viewer", "", "default pictures photos"),
    r("defaults", "Video player", "", "default videos movies"),
    r("defaults", "File manager", "", "default folders files"),
];

/// Time and place.
const TIME: &[Row] = &[
    r("time", "Date and time", "Clock", "clock now"),
    r("time", "Network time", "Clock", "ntp sync clock"),
    r("time", "Set the time zone automatically", "Time zone", "timezone automatic location"),
    r("time", "Region", "Time zone", "timezone continent"),
    r("time", "Zone", "Time zone", "timezone city"),
    r("time", "Region", "Formats", "formats date time number decimal 24-hour 12-hour clock week monday sunday metric imperial currency paper locale"),
];

/// Language.
const LANGUAGE: &[Row] = &[
    r(
        "language",
        "Display language",
        "Display language",
        "language locale translation",
    ),
    r(
        "language",
        "Check spelling as you type",
        "Spell checking",
        "spelling spell checker dictionary hunspell typos",
    ),
    r(
        "language",
        "Spelling languages",
        "Spell checking",
        "spelling dictionary add language hunspell",
    ),
];

/// User.
const USER: &[Row] = &[
    r(
        "user",
        "Picture and name",
        "",
        "avatar photo face full name",
    ),
    r("user", "Picture shape", "", "avatar circle rounded square"),
    r(
        "user",
        "Nextcloud account",
        "Nextcloud account",
        "account cloud sign in login",
    ),
    r(
        "user",
        "Sync status",
        "Settings sync",
        "backup restore sync",
    ),
    r("user", "Google", "Google", "gmail drive"),
];

/// About this computer.
const SYSTEM: &[Row] = &[
    r("system", "ewe", "", "version"),
    r("system", "Hyprland", "", "compositor version"),
    r("system", "Memory", "", "ram"),
    r("system", "Disk", "", "storage space"),
    r("system", "Plugins", "Plugins", "komble extensions add-ons"),
    r(
        "system",
        "Session health",
        "Session health",
        "portal services",
    ),
    r(
        "system",
        "Restart the shell",
        "Shell",
        "restart reload bar dock panels",
    ),
];

/// The rows of one page, in search.js' order.
pub fn rows_of(page: &str) -> &'static [Row] {
    match page {
        "appearance" => APPEARANCE,
        "wallpaper" => WALLPAPER,
        "animations" => ANIMATIONS,
        "accessibility" => ACCESSIBILITY,
        "layout" => LAYOUT,
        "windowrules" => WINDOWRULES,
        "displays" => DISPLAYS,
        "startup" => STARTUP,
        "shortcuts" => SHORTCUTS,
        "network" => NETWORK,
        "bluetooth" => BLUETOOTH,
        "input" => INPUT,
        "power" => POWER,
        "saver" => SAVER,
        "defaults" => DEFAULTS,
        "time" => TIME,
        "language" => LANGUAGE,
        "user" => USER,
        "system" => SYSTEM,
        _ => &[],
    }
}

/// A page's own words (`PAGE_KEYS`): its name finds it, and so do these.
pub fn page_keys(page: &str) -> &'static str {
    match page {
        "appearance" => "theme dark light mode colors accent look",
        "wallpaper" => "background picture image video desktop",
        "animations" => "motion effects speed",
        "accessibility" => "a11y contrast text size motion vision",
        "layout" => "tiling gaps bar dock windows",
        "windowrules" => "workspace float rules apps",
        "displays" => "monitor screen resolution scale",
        "startup" => "autostart login sign in",
        "shortcuts" => "keybindings hotkeys keys keyboard",
        "network" => "wifi wi-fi wireless internet ethernet vpn",
        "bluetooth" => "headphones pair devices",
        "input" => "keyboard mouse touchpad trackpad typing layout",
        "power" => "battery lid suspend sleep",
        "saver" => "screensaver lock idle sleep",
        "defaults" => {
            "default apps browser mail open with music pdf documents archives zip files video"
        }
        "time" => "date clock timezone region formats locale",
        "language" => {
            "language locale spelling dictionary translation firefox libreoffice language pack"
        }
        "user" => "account avatar name nextcloud google",
        "system" => "about version info hardware system",
        _ => "",
    }
}

/// `norm(s)`: lower case, accents folded (NFKD without the combining marks),
/// anything but a–z and 0–9 a space, trimmed.
pub fn norm(s: &str) -> String {
    let lower = s.to_lowercase();
    let folded: String = lower
        .nfkd()
        .filter(|c| !('\u{300}'..='\u{36F}').contains(c))
        .collect();
    let mut out = String::new();
    let mut gap = false;
    for c in folded.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}

/// `words(s)`.
pub fn words(s: &str) -> Vec<String> {
    norm(s)
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

/// One searchable thing: a page or a row.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub page: &'static str,
    pub label: &'static str,
    pub section: &'static str,
    pub keys: &'static str,
    pub is_page: bool,
    /// `page:section:label`.
    pub key: String,
    /// Its place in the index (ties rank by it).
    pub order: usize,
    /// What the result's second line says: the page's group for a page,
    /// "Page › Section" (or the page) for a row.
    pub place: String,
    label_words: Vec<String>,
    compact: String,
    all: Vec<String>,
}

/// `INDEX`: every page, then the rows.
pub fn index() -> &'static [Entry] {
    static INDEX: OnceLock<Vec<Entry>> = OnceLock::new();
    INDEX.get_or_init(build)
}

fn build() -> Vec<Entry> {
    let pages = PAGES
        .iter()
        .map(|p| (p.id, p.label, "", page_keys(p.id), true));
    let rows = PAGES
        .iter()
        .flat_map(|p| rows_of(p.id))
        .map(|r| (r.page, r.label, r.section, r.keys, false));
    pages
        .chain(rows)
        .enumerate()
        .map(|(order, (page, label, section, keys, is_page))| {
            let p = pages::page_by_id(page).expect("an index row names a page pages.rs has");
            let place = if is_page {
                p.group.to_string()
            } else if !section.is_empty() && section != label {
                format!("{} › {section}", p.label)
            } else {
                p.label.to_string()
            };
            Entry {
                page,
                label,
                section,
                keys,
                is_page,
                key: format!("{page}:{section}:{label}"),
                order,
                place,
                label_words: words(label),
                compact: norm(label).replace(' ', ""),
                all: words(&format!("{label} {section} {} {keys}", p.label)),
            }
        })
        .collect()
}

/// `findSettings(query, limit = 40)`: best first. Every word of the query has
/// to start some word of the entry (its title, group, page or keywords); the
/// row's own title starting with the query ranks highest, then title words,
/// then pages, then keywords. "wi" finds Wi-Fi, "dark" the schemes.
pub fn find(query: &str, limit: usize) -> Vec<&'static Entry> {
    find_in(index(), query, limit)
}

/// [`find`] over any index (the parity test's).
pub fn find_in<'a>(index: &'a [Entry], query: &str, limit: usize) -> Vec<&'a Entry> {
    let q = words(query);
    if q.is_empty() {
        return Vec::new();
    }
    let joined = q.join(" ");
    let compact = q.concat();
    let mut hits: Vec<(i32, &Entry)> = Vec::new();
    for e in index {
        if !q
            .iter()
            .all(|w| e.all.iter().any(|x| x.starts_with(w.as_str())))
            && !e.compact.starts_with(&compact)
        {
            continue;
        }
        let label = e.label_words.join(" ");
        let mut score = if label == joined || e.compact == compact {
            100
        } else if label.starts_with(&joined) || e.compact.starts_with(&compact) {
            90
        } else if q
            .iter()
            .all(|w| e.label_words.iter().any(|x| x.starts_with(w.as_str())))
        {
            70
        } else {
            30
        };
        if e.is_page {
            score += 15;
        }
        hits.push((score, e));
    }
    // a stable sort: equal scores keep the index order, as Array.sort does
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.order.cmp(&b.1.order)));
    hits.into_iter().take(limit).map(|(_, e)| e).collect()
}

/// How a result count is said (the rail's live region: "No settings found",
/// "1 setting found", "N settings found").
pub fn count_words(n: usize) -> String {
    match n {
        0 => "No settings found".into(),
        1 => "1 setting found".into(),
        n => format!("{n} settings found"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn norm_folds_accents_and_punctuation() {
        assert_eq!(norm("  Wi-Fi  "), "wi fi");
        assert_eq!(norm("Frappé"), "frappe");
        assert_eq!(words("Ewe Dark!"), vec!["ewe", "dark"]);
        assert_eq!(norm("中文"), "");
    }

    #[test]
    fn the_index_is_the_pages_then_the_rows() {
        let ix = index();
        assert_eq!(ix[0].key, "appearance::Appearance");
        assert_eq!(ix[0].place, "Look");
        assert_eq!(ix.iter().filter(|e| e.is_page).count(), 19);
        let opacity = ix.iter().find(|e| e.label == "Opacity").unwrap();
        assert_eq!(opacity.place, "Appearance › Glass");
        let scheme = ix.iter().find(|e| e.label == "Scheme").unwrap();
        assert_eq!(
            scheme.place, "Appearance",
            "a row that names its group says the page alone"
        );
    }

    #[test]
    fn people_find_what_they_type() {
        let top = |q: &str| find(q, 40).first().map(|e| e.key.clone());
        // a page's keyword outranks a row's (pages +15)
        let dark: Vec<_> = find("dark", 40).iter().map(|e| e.key.clone()).collect();
        assert_eq!(
            dark[..2],
            ["appearance::Appearance", "appearance:Scheme:Scheme"]
        );
        assert_eq!(top("glass").as_deref(), Some("appearance:Glass:Glass"));
        assert_eq!(top("anim").as_deref(), Some("animations::Animations"));
        assert_eq!(
            top("contrast").as_deref(),
            Some("accessibility:Seeing:Increase contrast")
        );
        assert!(find("   ", 40).is_empty());
        assert!(find("zzzz", 40).is_empty());
    }

    #[test]
    fn the_gaming_rows_are_found_by_their_words() {
        let top = |q: &str| find(q, 40).first().map(|e| e.key.clone());
        let all = |q: &str| {
            find(q, 40)
                .iter()
                .map(|e| e.key.clone())
                .collect::<Vec<_>>()
        };
        // "fps" ties with Displays' Refresh rate, which comes first in the index
        assert!(all("fps").contains(&"power:Gaming:Frame rate cap".to_string()));
        assert_eq!(
            top("mangohud").as_deref(),
            Some("power:Gaming:Frame rate cap")
        );
        assert_eq!(
            top("frame rate").as_deref(),
            Some("power:Gaming:Frame rate cap")
        );
        assert_eq!(
            top("fullscreen").as_deref(),
            Some("power:Gaming:Open games fullscreen")
        );
        assert_eq!(
            top("games open").as_deref(),
            Some("power:Gaming:Games open on")
        );
        assert_eq!(
            top("watts").as_deref(),
            Some("power:Performance:Quiet power limits")
        );
        assert_eq!(
            top("quiet power").as_deref(),
            Some("power:Performance:Quiet power limits")
        );
        assert!(all("fan").contains(&"power:Performance:Quiet power limits".to_string()));
    }
}
