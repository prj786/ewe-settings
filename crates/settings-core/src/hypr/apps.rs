//! hypr.js, the shared app data — `APP_CATS` (Default apps' categories and
//! their MIME types; **the system slice**) and `cleanExec` (a desktop entry's
//! Exec without its %-codes; **the desktop slice**, Startup apps).

// ── APP_CATS (the system slice: Default apps) ───────────────────────────────

/// One kind of file Default apps sets an app for (`APP_CATS` entry): the
/// `key` (its row, in sentence case on the page), the `mime` asked about
/// (`xdg-mime query default`, `gio mime`) and every `mimes` the chosen app
/// takes over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppCat {
    pub key: &'static str,
    pub mime: &'static str,
    pub mimes: &'static [&'static str],
}

/// `APP_CATS`, in order (the page's rows).
pub const APP_CATS: &[AppCat] = &[
    AppCat {
        key: "Browser",
        mime: "x-scheme-handler/https",
        mimes: &[
            "x-scheme-handler/https",
            "x-scheme-handler/http",
            "text/html",
        ],
    },
    AppCat {
        key: "Mail",
        mime: "x-scheme-handler/mailto",
        mimes: &["x-scheme-handler/mailto"],
    },
    AppCat {
        key: "Text Editor",
        mime: "text/plain",
        mimes: &["text/plain"],
    },
    AppCat {
        key: "Image Viewer",
        mime: "image/png",
        mimes: &["image/png", "image/jpeg", "image/gif", "image/webp"],
    },
    AppCat {
        key: "Video Player",
        mime: "video/mp4",
        mimes: &[
            "video/mp4",
            "video/x-matroska",
            "video/webm",
            "video/quicktime",
            "video/x-msvideo",
            "video/mpeg",
            "video/x-ms-wmv",
        ],
    },
    // 0.44: ewe Player plays music too, ewe Viewer opens PDFs and books, ewe Files opens archives
    AppCat {
        key: "Music Player",
        mime: "audio/mpeg",
        mimes: &[
            "audio/mpeg",
            "audio/flac",
            "audio/ogg",
            "audio/x-vorbis+ogg",
            "audio/opus",
            "audio/mp4",
            "audio/x-m4a",
            "audio/aac",
            "audio/x-wav",
            "audio/wav",
        ],
    },
    AppCat {
        key: "Document Viewer",
        mime: "application/pdf",
        mimes: &["application/pdf", "application/epub+zip"],
    },
    AppCat {
        key: "Archives",
        mime: "application/zip",
        mimes: &[
            "application/zip",
            "application/x-tar",
            "application/gzip",
            "application/x-xz",
            "application/x-bzip2",
            "application/x-7z-compressed",
            "application/x-rar",
            "application/vnd.rar",
            "application/zstd",
            "application/x-compressed-tar",
        ],
    },
    AppCat {
        key: "File Manager",
        mime: "inode/directory",
        mimes: &["inode/directory"],
    },
];

/// The category whose row is `key` (`APP_CATS.find((x) => x.key === key)`).
pub fn app_cat(key: &str) -> Option<&'static AppCat> {
    APP_CATS.iter().find(|c| c.key == key)
}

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
