//! hypr.js, the shared app data — `APP_CATS` (Default apps' categories and
//! their MIME types; **the system slice**) and `cleanExec` (a desktop entry's
//! Exec without its %-codes; **the desktop slice**, Startup apps).

// ── cleanExec (the desktop slice: Startup apps) ─────────────────────────────

/// `cleanExec(s)`: a desktop entry's Exec without its field codes (`%U`,
/// `%f` …), trimmed — what Startup apps runs (`sh -c`) and compares. The
/// caller passes `String(s || "")`.
pub fn clean_exec(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' && chars.peek().is_some_and(char::is_ascii_alphabetic) {
            chars.next();
            continue;
        }
        out.push(c);
    }
    crate::js::trim(&out).to_string()
}
