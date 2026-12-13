//! What the old page asked of the browser's `Intl` and `Date`: dates, times
//! and numbers written the way a region writes them (Time and place's clock,
//! Example and Calendar rows, the Formats sheet; User's "last synced"), and
//! the clock itself.
//!
//! The words come from CLDR through ICU4X — the data WebKit's ICU used — so
//! "13/12/2026 · 10:30" (en-GB), "12/13/26 · 10:30 AM" (en-US) and
//! "13.12.26 · 10:30" (de-DE) read as they did. The JavaScript's option bags
//! map onto ICU4X's field sets:
//!
//! | the page | here |
//! |---|---|
//! | `{ hour: "numeric", minute: "2-digit" }` | `T::hm()` |
//! | `{ hour: "2-digit", minute: "2-digit" }` | `T::hm()`, column alignment (09:05) |
//! | `{ dateStyle: "short" }` | `YMD::short()` |
//! | `{ weekday: "long", day, month: "long", year }` | `YMDE::long()` |
//! | `{ weekday: "long", month: "long", day }` | `MDE::long()` |
//! | `{ month: "short", day, [year,] hour, minute: "2-digit" }` | `MDT` / `YMDT::medium()`, minutes |
//! | `NumberFormat({ maximumFractionDigits: 1 }).format(1234.5)` | `DecimalFormatter` |
//! | `Intl.Locale(..).getWeekInfo().firstDay` | `WeekInformation::first_weekday` |
//!
//! Like the browsers, a date or time says U+0020 where CLDR has U+202F.
//! A few long forms differ from the browser's ICU in punctuation for some
//! regions (Georgian, Serbian, Thai, Persian long dates): CLDR versions, not
//! the port. Nothing here reads the system but [`now`] and [`default_tag`].

use std::cmp::Ordering;

use icu_calendar::Date;
use icu_calendar::types::Weekday;
use icu_calendar::week::WeekInformation;
use icu_datetime::fieldsets::{MDE, MDT, T, YMD, YMDE, YMDT};
use icu_datetime::input::{DateTime, Time};
use icu_datetime::options::{Alignment, TimePrecision};
use icu_datetime::{DateTimeFormatter, DateTimeFormatterPreferences};
use icu_decimal::DecimalFormatter;
use icu_decimal::input::Decimal;
use icu_locale_core::Locale;

/// A wall-clock time in the computer's zone: what `new Date()` read in the
/// page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Moment {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// The shots' pinned clock: 2026-12-13 10:30, Asia/Tbilisi (mock-shots.sh).
pub const DEMO_NOW: Moment = Moment {
    year: 2026,
    month: 12,
    day: 13,
    hour: 10,
    minute: 30,
    second: 0,
};

/// The demo's zone: Asia/Tbilisi, UTC+4 all year.
const DEMO_OFFSET_HOURS: i8 = 4;

/// The time now — the demo's pinned clock in `--shot` and tests, never the
/// machine's there.
pub fn now(demo: bool) -> Moment {
    if demo {
        return DEMO_NOW;
    }
    moment(&jiff::ZonedDateTime::now())
}

fn moment(z: &jiff::ZonedDateTime) -> Moment {
    Moment {
        year: i32::from(z.year()),
        month: z.month() as u8,
        day: z.day() as u8,
        hour: z.hour() as u8,
        minute: z.minute() as u8,
        second: z.second() as u8,
    }
}

/// `new Date(iso)` read in the computer's zone (the demo's: Tbilisi).
pub fn local(iso: &str, demo: bool) -> Option<Moment> {
    let ts: jiff::Timestamp = iso.trim().parse().ok()?;
    let tz = if demo {
        jiff::tz::TimeZone::fixed(jiff::tz::offset(DEMO_OFFSET_HOURS))
    } else {
        jiff::tz::TimeZone::system()
    };
    Some(moment(&ts.to_zoned_datetime(tz)))
}

/// The page's default locale (`navigator.language`, what `[]` and an
/// `undefined` tag meant): en-US in the demo (the shots ran with
/// `LANG=en_US.UTF-8`), else the session's language.
pub fn default_tag(demo: bool) -> String {
    if demo {
        return "en-US".into();
    }
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .find(|v| !v.is_empty())
        .map(|v| bcp47(&v))
        .filter(|t| parse(t).is_some())
        .unwrap_or_else(|| "en-US".into())
}

/// `bcp47(code)`: a glibc locale name as Intl takes it — "sr_RS.UTF-8@latin"
/// → "sr-Latn-RS", "en_GB.UTF-8" → "en-GB".
pub fn bcp47(code: &str) -> String {
    let (base, modifier) = match code.split_once('@') {
        Some((b, m)) => (b, Some(m)),
        None => (code, None),
    };
    let base = base.split('.').next().unwrap_or("");
    let mut parts = base.split('_');
    let lang = parts.next().unwrap_or("");
    let region = parts.next().unwrap_or("");
    let script = match modifier {
        Some("latin") => "Latn",
        Some("cyrillic") => "Cyrl",
        Some("devanagari") => "Deva",
        _ => "",
    };
    [lang, script, region]
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("-")
}

fn parse(tag: &str) -> Option<Locale> {
    if tag.is_empty() {
        return None;
    }
    tag.parse::<Locale>().ok()
}

fn input(at: Moment) -> Option<DateTime<icu_calendar::Iso>> {
    Some(DateTime {
        date: Date::try_new_iso(at.year, at.month, at.day).ok()?,
        time: Time::try_new(at.hour, at.minute, at.second, 0).ok()?,
    })
}

/// One formatter's answer for `at` in `loc`, "" when the region has none
/// (the page's `catch { return "" }`).
macro_rules! fmt {
    ($loc:expr, $set:expr, $at:expr) => {{
        let prefs: DateTimeFormatterPreferences = ($loc).into();
        match (DateTimeFormatter::try_new(prefs, $set), input($at)) {
            // the browsers' compatibility fix: a date or time never carries
            // CLDR's narrow no-break space ("10:30 AM", not "10:30\u{202f}AM");
            // numbers keep theirs
            (Ok(f), Some(dt)) => f.format(&dt).to_string().replace('\u{202f}', " "),
            _ => String::new(),
        }
    }};
}

/// `new Intl.NumberFormat(tag, { maximumFractionDigits: 1 }).format(1234.5)`.
fn sample_number(loc: &Locale) -> String {
    let Ok(f) = DecimalFormatter::try_new(loc.into(), Default::default()) else {
        return String::new();
    };
    let mut n = Decimal::from(12345);
    n.multiply_pow10(-1);
    f.format(&n).to_string()
}

/// `example(code, d, short)`: what apps will show, written by the region
/// itself — "13/12/2026 · 10:30" (short) or "Sunday, 13 December 2026 ·
/// 10:30 · 1,234.5". A code without a tag (`bcp47` says "") is the default
/// locale's; one Intl would refuse is "".
pub fn example(code: &str, at: Moment, short: bool, default: &str) -> String {
    let tag = bcp47(code);
    let tag = if tag.is_empty() { default } else { &tag };
    let Some(loc) = parse(tag) else {
        return String::new();
    };
    let time = fmt!(&loc, T::hm(), at);
    if short {
        let date = fmt!(&loc, YMD::short(), at);
        return format!("{date} · {time}");
    }
    let date = fmt!(&loc, YMDE::long(), at);
    let num = sample_number(&loc);
    format!("{date} · {time} · {num}")
}

/// `weekStart(code)`: "Weeks start on Monday", "" when Intl would refuse the
/// tag.
pub fn week_start(code: &str) -> String {
    let Some(loc) = parse(&bcp47(code)) else {
        return String::new();
    };
    let Ok(w) = WeekInformation::try_new((&loc).into()) else {
        return String::new();
    };
    let day = match w.first_weekday {
        Weekday::Monday => "Monday",
        Weekday::Tuesday => "Tuesday",
        Weekday::Wednesday => "Wednesday",
        Weekday::Thursday => "Thursday",
        Weekday::Friday => "Friday",
        Weekday::Saturday => "Saturday",
        Weekday::Sunday => "Sunday",
    };
    format!("Weeks start on {day}")
}

/// The tag of the formats in use (`fmtTag(f)`): the Formats region, else the
/// display language, else (nothing read yet) the default locale.
pub fn formats_tag(formats: &str, lang: &str, default: &str) -> String {
    let code = if formats.is_empty() { lang } else { formats };
    let tag = bcp47(code);
    if tag.is_empty() {
        default.to_string()
    } else {
        tag
    }
}

/// `dateText(d, f)`: `toLocaleDateString(tag, { weekday: "long", month:
/// "long", day: "numeric" })` — "Sunday 13 December".
pub fn date_text(at: Moment, tag: &str) -> String {
    parse(tag).map_or_else(String::new, |loc| fmt!(&loc, MDE::long(), at))
}

/// `timeText(d, f)`: `toLocaleTimeString(tag, { hour: "2-digit", minute:
/// "2-digit" })` — "10:30", "09:05 AM".
pub fn time_text(at: Moment, tag: &str) -> String {
    parse(tag).map_or_else(String::new, |loc| {
        fmt!(&loc, T::hm().with_alignment(Alignment::Column), at)
    })
}

/// User's `fmtSync(iso)`: "Oct 10, 1:00 PM", the year only when it isn't
/// this one; "never" for none; "Invalid Date" for a date `Date` can't read.
pub fn sync_text(iso: &str, now: Moment, tag: &str, demo: bool) -> String {
    if iso.is_empty() {
        return "never".into();
    }
    let Some(at) = local(iso, demo) else {
        return "Invalid Date".into();
    };
    let Some(loc) = parse(tag) else {
        return String::new();
    };
    if at.year == now.year {
        fmt!(
            &loc,
            MDT::medium().with_time_precision(TimePrecision::Minute),
            at
        )
    } else {
        fmt!(
            &loc,
            YMDT::medium().with_time_precision(TimePrecision::Minute),
            at
        )
    }
}

/// `a.localeCompare(b)` for app and language names: letters before their
/// case (lower case first on a tie), as the root collation orders them.
pub fn compare(a: &str, b: &str) -> Ordering {
    let fold = |s: &str| s.to_lowercase();
    fold(a).cmp(&fold(b)).then_with(|| {
        // a tie in letters: lower case sorts first ("a" < "A")
        for (x, y) in a.chars().zip(b.chars()) {
            if x != y {
                return match (x.is_lowercase(), y.is_lowercase()) {
                    (true, false) => Ordering::Less,
                    (false, true) => Ordering::Greater,
                    _ => x.cmp(&y),
                };
            }
        }
        a.len().cmp(&b.len())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // The expected words are what node 26 (ICU 78, CLDR 48) answers for the
    // old page's calls at the shots' clock.
    #[test]
    fn regions_write_the_clock_their_own_way() {
        let at = DEMO_NOW;
        assert_eq!(
            example("en_US.UTF-8", at, true, "en-US"),
            "12/13/26 · 10:30 AM"
        );
        assert_eq!(
            example("en_GB.UTF-8", at, true, "en-US"),
            "13/12/2026 · 10:30"
        );
        assert_eq!(
            example("de_DE.UTF-8", at, true, "en-US"),
            "13.12.26 · 10:30"
        );
        assert_eq!(
            example("ka_GE.UTF-8", at, true, "en-US"),
            "13.12.26 · 10:30"
        );
        assert_eq!(
            example("fr_FR.UTF-8", at, true, "en-US"),
            "13/12/2026 · 10:30"
        );
        assert_eq!(
            example("ja_JP.UTF-8", at, true, "en-US"),
            "2026/12/13 · 10:30"
        );
        assert_eq!(
            example("en_GB.UTF-8", at, false, "en-US"),
            "Sunday, 13 December 2026 · 10:30 · 1,234.5"
        );
        assert_eq!(
            example("de_DE.UTF-8", at, false, "en-US"),
            "Sonntag, 13. Dezember 2026 · 10:30 · 1.234,5"
        );
        // "" (no tag) is the default locale's; a tag Intl refuses is ""
        assert_eq!(example("", at, true, "en-US"), "12/13/26 · 10:30 AM");
        assert_eq!(example("C.UTF-8", at, true, "en-US"), "");
        assert_eq!(week_start("en_GB.UTF-8"), "Weeks start on Monday");
        assert_eq!(week_start("en_US.UTF-8"), "Weeks start on Sunday");
        assert_eq!(week_start("ar_EG.UTF-8"), "Weeks start on Saturday");
        assert_eq!(week_start(""), "");
        assert_eq!(date_text(at, "en-GB"), "Sunday 13 December");
        assert_eq!(date_text(at, "en-US"), "Sunday, December 13");
        assert_eq!(time_text(at, "en-GB"), "10:30");
        let early = Moment {
            hour: 9,
            minute: 5,
            ..at
        };
        assert_eq!(time_text(early, "en-US"), "09:05 AM");
        // a number keeps its own spaces (fr groups with U+202F)
        assert_eq!(
            example("fr_FR.UTF-8", at, false, "en-US"),
            "dimanche 13 décembre 2026 · 10:30 · 1\u{202f}234,5"
        );
    }

    #[test]
    fn glibc_names_become_tags() {
        assert_eq!(bcp47("sr_RS.UTF-8@latin"), "sr-Latn-RS");
        assert_eq!(bcp47("en_GB.UTF-8"), "en-GB");
        assert_eq!(bcp47("ca_ES.UTF-8@valencia"), "ca-ES");
        assert_eq!(bcp47("uz_UZ@cyrillic"), "uz-Cyrl-UZ");
        assert_eq!(bcp47(""), "");
        assert_eq!(formats_tag("", "en_US.UTF-8", "en-GB"), "en-US");
        assert_eq!(formats_tag("de_DE.UTF-8", "en_US.UTF-8", "x"), "de-DE");
        assert_eq!(formats_tag("", "", "en-GB"), "en-GB");
    }

    #[test]
    fn last_synced_reads_in_the_local_zone() {
        // 09:00 UTC is 13:00 in Tbilisi
        let s = sync_text("2026-10-10T09:00:00Z", DEMO_NOW, "en-US", true);
        assert_eq!(s, "Oct 10, 1:00 PM");
        let s = sync_text("2025-10-10T09:00:00Z", DEMO_NOW, "en-US", true);
        assert_eq!(s, "Oct 10, 2025, 1:00 PM");
        assert_eq!(sync_text("", DEMO_NOW, "en-US", true), "never");
        assert_eq!(sync_text("soon", DEMO_NOW, "en-US", true), "Invalid Date");
    }

    #[test]
    fn names_sort_as_locale_compare_does() {
        let mut v = vec!["Zen Browser", "kitty URL Launcher", "Helium"];
        v.sort_by(|a, b| compare(a, b));
        assert_eq!(v, ["Helium", "kitty URL Launcher", "Zen Browser"]);
        assert_eq!(compare("a", "A"), Ordering::Less);
    }
}
