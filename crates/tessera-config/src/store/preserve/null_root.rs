// SPDX-License-Identifier: GPL-3.0-or-later
//! Documents whose root is a bare null.

/// Writes out the null root of a document that holds one, so the settings can
/// take its place.
pub(super) fn strip_null_root(existing: &str) -> Option<String> {
    let mut stripped = String::with_capacity(existing.len());
    let mut found = false;
    for line in existing.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let token = if found { None } else { null_token(trimmed) };
        let Some(token) = token else {
            stripped.push_str(line);
            continue;
        };
        found = true;
        let rest = &trimmed[token.len()..];
        if rest.trim().is_empty() {
            // The line holds nothing else: it goes with the root.
            continue;
        }
        stripped.push_str(rest);
    }
    found.then_some(stripped)
}

/// The null a line holds as the whole of its content, if it holds one.
pub(super) fn null_token(trimmed: &str) -> Option<&str> {
    for token in ["~", "null", "Null", "NULL"] {
        if let Some(rest) = trimmed.strip_prefix(token)
            && (rest.is_empty() || rest.starts_with(char::is_whitespace))
        {
            return Some(token);
        }
    }
    None
}
