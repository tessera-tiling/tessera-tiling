// SPDX-License-Identifier: GPL-3.0-or-later
//! The one rule set that makes text safe to paste into a public report: control characters
//! neutralized and every path replaced. The plugin refusals and the debug report both apply
//! it, so a hole closed here is closed for both.

use percent_encoding::percent_decode_str;

/// Placeholder that replaces anything a report must not disclose; it matches the
/// `tessera debug windows --redact-window-titles` marker.
pub const REDACTED: &str = "<redacted>";

fn is_dangerous_char(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{202A}'..='\u{202E}' // Bidi embeddings and overrides
            | '\u{2066}'..='\u{2069}' // Bidi isolates
            | '\u{2028}' | '\u{2029}' // Line and paragraph separators
            | '\u{200E}' | '\u{200F}' | '\u{061C}' // Bidi marks
        )
}

/// `text` with every control character, Bidi override or isolate, and line separator replaced
/// by `?`, without any length limit.
#[must_use]
pub fn sanitize_chars(text: &str) -> String {
    text.chars()
        .map(|c| if is_dangerous_char(c) { '?' } else { c })
        .collect()
}

/// The first characters of `rest`, percent-decoded (up to three rounds, so a
/// doubly encoded path is seen too): what a path or URI test looks at. The
/// text itself is never decoded; only this look-ahead is.
fn lookahead(rest: &str) -> std::borrow::Cow<'_, str> {
    const WINDOW: usize = 32;
    let end = rest
        .char_indices()
        .nth(WINDOW)
        .map_or(rest.len(), |(index, _)| index);
    let mut head = std::borrow::Cow::Borrowed(&rest[..end]);
    for _ in 0..3 {
        if !head.contains('%') {
            break;
        }
        let decoded = percent_decode_str(&head).decode_utf8_lossy().into_owned();
        if decoded == *head {
            break;
        }
        head = std::borrow::Cow::Owned(decoded);
    }
    head
}

/// Whether `head` (the look-ahead at a position) is `%NAME%`, a Windows
/// environment variable of at least four letters.
fn starts_environment_variable(head: &str) -> bool {
    head.strip_prefix('%').is_some_and(|tail| {
        tail.find('%').is_some_and(|end| {
            end >= 4
                && tail[..end]
                    .chars()
                    .all(|c| c.is_ascii_alphabetic() || c == '_')
        })
    })
}

/// Whether a path or a `file:` URI starts at `head`. `token_start` says the
/// position follows a separator, `previous` is the character before it.
fn starts_path(head: &str, token_start: bool, previous: Option<char>) -> bool {
    // `file:` in any case, one slash or none: RFC 8089 allows `file:/p`.
    if let Some((scheme, after)) = head.split_at_checked(5)
        && scheme.eq_ignore_ascii_case("file:")
        && let Some(next) = after.chars().next()
        && !next.is_whitespace()
        && (matches!(next, '/' | '\\') || previous.is_none_or(|p| !p.is_alphanumeric()))
    {
        return true;
    }
    if !token_start {
        return false;
    }
    let mut chars = head.chars();
    let (Some(first), second, third) = (chars.next(), chars.next(), chars.next()) else {
        return false;
    };
    match first {
        // Absolute, UNC (`\\server\share`) or drive-relative root.
        '/' | '\\' => second.is_some_and(|c| !c.is_whitespace()),
        '~' => matches!(second, Some('/' | '\\')),
        '%' => starts_environment_variable(head),
        // A drive: `C:\` or `C:/`.
        letter if letter.is_ascii_alphabetic() => {
            second == Some(':') && matches!(third, Some('/' | '\\'))
        }
        _ => false,
    }
}

/// Characters that end a redacted path.
const PATH_END: [char; 4] = [';', '"', '\'', '\n'];

/// A Windows device name such as `\\.\DISPLAY1`: the `\\.\` namespace and one
/// name with no further separator before the end of the value (`,` ends an
/// item of a list). Backend output names, not paths; `\\.\C:\x`, `\\?\` and
/// `\\server\share` are paths. Percent-encoded text is decoded first.
fn is_device_name(rest: &str) -> bool {
    if !rest.starts_with(['\\', '%']) {
        return false;
    }
    let end = rest.find(PATH_END).unwrap_or(rest.len());
    let decoded = percent_decode_str(&rest[..end]).decode_utf8_lossy();
    decoded.strip_prefix("\\\\.\\").is_some_and(|tail| {
        let name = &tail[..tail.find(',').unwrap_or(tail.len())];
        !name.is_empty() && !name.contains(['\\', '/', ':', ' '])
    })
}

/// Replaces every path wherever it appears with [`REDACTED`]: absolute
/// (`/p`, also after a `:` as in `cfg:/p`), home-relative (`~/p`), Windows
/// (`C:\p`, `\\server\share`, `%USERPROFILE%\p`) and every `file:` URI in any
/// case, one slash or more, plain or percent-encoded. A Windows device name
/// (`\\.\DISPLAY1`) is not a path.
///
/// A path may contain spaces, so redaction runs to the next `;`, quote or
/// newline: over-redacting is the safe side for a public report.
#[must_use]
pub fn redact_paths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut previous: Option<char> = None;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let token_start = previous.is_none_or(|p| {
            p.is_whitespace() || matches!(p, '=' | ';' | ',' | '"' | '\'' | ':' | '(' | '[' | '<')
        });
        // The raw text is tested for `%NAME%` too: decoding first would turn a
        // name that starts with two hex digits (`%DEVENVDIR%`) into other bytes.
        let raw_head = &rest[..rest.floor_char_boundary(32)];
        let is_path = !is_device_name(rest)
            && (starts_path(&lookahead(rest), token_start, previous)
                || (token_start && starts_environment_variable(raw_head)));
        if is_path {
            out.push_str(REDACTED);
            let end = rest.find(PATH_END).unwrap_or(rest.len());
            rest = &rest[end..];
            previous = Some(';');
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
            previous = Some(c);
        }
    }
    out
}

/// `path` for a report meant to be pasted: the leading `home` directory (a whole path
/// component, never a prefix of a longer name) becomes `~`, so the user name and the layout
/// of the home directory stay out of the text. An empty, relative or root `home` is unusable
/// and leaves the path as it is.
#[must_use]
pub fn redact_home(path: &std::path::Path, home: Option<&std::path::Path>) -> String {
    if let Some(home) = home.filter(|home| home.is_absolute() && home.parent().is_some())
        && let Ok(rest) = path.strip_prefix(home)
    {
        return if rest.as_os_str().is_empty() {
            "~".to_owned()
        } else {
            format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display())
        };
    }
    path.display().to_string()
}

/// Replaces occurrences of `home` in free-form `text` (such as dynamic loader error messages)
/// with `~`. Every spelling of `home` is redacted: the raw one (as `$HOME` holds it, and as
/// path APIs copy it into messages, e.g. `/home//ana`) and the normalized one (a trailing `/`,
/// a doubled `/` and `/./` dropped). A non-UTF-8 name is spelled lossily like `Path::display`
/// does, and a spelling only matches when followed by a path separator or end of string.
#[must_use]
pub fn redact_home_in_text(text: &str, home: Option<&std::path::Path>) -> String {
    let Some(home) = home.filter(|home| home.is_absolute() && home.parent().is_some()) else {
        return text.to_owned();
    };
    let normalized: std::path::PathBuf = home.components().collect();
    let mut spellings: Vec<String> = Vec::with_capacity(2);
    for spelling in [home.to_string_lossy(), normalized.to_string_lossy()] {
        // The host separators: `\` counts only where it is one (Windows).
        let spelling = spelling.trim_end_matches(std::path::is_separator);
        if !spelling.is_empty() && !spellings.iter().any(|known| known == spelling) {
            spellings.push(spelling.to_owned());
        }
    }
    // Longest first: a spelling is replaced before a shorter prefix of it could split it.
    spellings.sort_by_key(|spelling| std::cmp::Reverse(spelling.len()));
    spellings.iter().fold(text.to_owned(), |text, spelling| {
        redact_spelling(&text, spelling)
    })
}

/// Replaces each occurrence of `home_str` in `text` that ends at a path separator or at the
/// end of the string with `~`.
fn redact_spelling(text: &str, home_str: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut remainder = text;
    while let Some(pos) = remainder.find(home_str) {
        result.push_str(&remainder[..pos]);
        let after = &remainder[pos + home_str.len()..];
        if after.is_empty() || after.starts_with('/') || after.starts_with('\\') {
            result.push('~');
        } else {
            result.push_str(home_str);
        }
        remainder = after;
    }
    result.push_str(remainder);
    result
}
