// SPDX-License-Identifier: GPL-3.0-or-later
//! Pattern matching for rules: application-id globs, title regular expressions and the
//! literal patterns the editor writes for a class or a title.

use std::borrow::Cow;

use super::WindowRule;
use crate::model::{ApplicationIdentity, WindowRole};

/// Whether the rule's identifier names an application, whatever its title
/// filter and role say. A selector reads `identity`; the legacy `id` globs
/// against any of `id_names`.
pub(super) fn rule_names(
    rule: &WindowRule,
    identity: &ApplicationIdentity,
    id_names: &[&str],
) -> bool {
    // No `..`: a new field must be decided here and in `rule_decides`.
    let WindowRule {
        id,
        window_titles: _,
        selector,
        role,
        enabled,
        open_in_main: _,
        sticky: _,
        open_fullscreen: _,
        float_placement: _,
    } = rule;
    if !enabled {
        return false;
    }
    if !id.is_empty() && selector.is_some() {
        // An ambiguous rule names the application in two ways: it is rejected,
        // so it names nothing and the rules after it decide.
        return false;
    }
    if let Some(selector) = selector {
        return selector.matches(identity);
    }
    if !id.is_empty() {
        return id_names.iter().any(|name| glob_matches(id, name));
    }
    role.is_some()
}

/// Whether the rule matches an application of `role` and optional `title`:
/// it names the application, admits the role, and passes its title filter.
/// An `id` together with a selector is ambiguous and matches nothing.
pub(super) fn rule_decides(
    rule: &WindowRule,
    identity: &ApplicationIdentity,
    id_names: &[&str],
    role: WindowRole,
    title: Option<&str>,
) -> bool {
    // No `..`: a new field must be decided here and in `rule_names`.
    let WindowRule {
        id: _,
        window_titles,
        selector: _,
        role: _,
        enabled: _,
        open_in_main: _,
        sticky: _,
        open_fullscreen: _,
        float_placement: _,
    } = rule;
    rule.admits(role)
        && rule_names(rule, identity, id_names)
        && (window_titles.is_empty()
            || title.is_some_and(|t| window_titles.iter().any(|p| regex_matches(p, t))))
}

/// A title pattern that contains the title it was made from literally.
///
/// Title rules are unanchored regular expressions (`regex_matches`), so the
/// pattern matches any title that contains this one (`Mail` matches
/// `Mail - Inbox`), and a title copied from a window must be escaped:
/// unescaped, `Document (1)` would not match itself and `a.b` would match
/// `axb`. Two characters are written as hex escapes of themselves, which match
/// only that character. A comma becomes `\x2C`, because the preferences
/// editors keep the patterns of a rule in one comma-separated field. A `*`
/// becomes `\x2A`, because the configuration reports any title pattern that
/// contains `*` as a leftover glob, even an escaped `\*`.
pub fn literal_title_pattern(title: &str) -> String {
    // `regex::escape` writes every `*` as `\*` and leaves commas alone, so
    // each `\*` it returns is exactly one escaped star.
    regex::escape(title)
        .replace(',', r"\x2C")
        .replace(r"\*", r"\x2A")
}

/// A title pattern that matches only a title equal to `title`: the
/// [`literal_title_pattern`] anchored at both ends.
pub fn exact_title_pattern(title: &str) -> String {
    format!("^{}$", literal_title_pattern(title))
}

/// The inverse of [`literal_title_pattern`] and [`exact_title_pattern`].
///
/// Returns `(title, exact)` when `pattern` is exactly what one of them would
/// produce for some title, and `None` for any other pattern (a hand-written
/// regular expression), so a caller can show it read-only.
pub fn literal_title_text(pattern: &str) -> Option<(String, bool)> {
    let anchored = pattern
        .strip_prefix('^')
        .and_then(|rest| rest.strip_suffix('$'));
    let candidates = anchored
        .map(|body| (body, true))
        .into_iter()
        .chain(std::iter::once((pattern, false)));
    for (body, exact) in candidates {
        if let Some(title) = unescape_literal_title(body) {
            let made = if exact {
                exact_title_pattern(&title)
            } else {
                literal_title_pattern(&title)
            };
            // Re-making the pattern rejects any spelling the makers never write.
            if made == pattern {
                return Some((title, exact));
            }
        }
    }
    None
}

/// Undoes the escapes of [`literal_title_pattern`]; `None` on a raw regex
/// metacharacter or an escape it does not write.
fn unescape_literal_title(body: &str) -> Option<String> {
    let mut title = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(character) = rest.chars().next() {
        rest = &rest[character.len_utf8()..];
        if character != '\\' {
            title.push(character);
            continue;
        }
        if let Some(after) = rest.strip_prefix("x2C") {
            title.push(',');
            rest = after;
        } else if let Some(after) = rest.strip_prefix("x2A") {
            title.push('*');
            rest = after;
        } else {
            let escaped = rest.chars().next()?;
            title.push(escaped);
            rest = &rest[escaped.len_utf8()..];
        }
    }
    Some(title)
}

/// An application-id pattern that matches the class it was made from, and
/// only that class (case aside, as every application id).
///
/// Application ids are globs (`glob_matches`, the `glob-match` syntax): `*`,
/// `?`, `[…]` and `{…}` are wildcards and a leading `!` negates, so a class
/// copied from a window must be escaped, or `Weird*App[1]` would match
/// `WeirdXApp1`. `glob-match` reads `\` followed by any of those characters
/// as that character; letters are never escaped, because it reads `\b`,
/// `\n`, `\r` and `\t` as control characters. A comma needs no escape: it is
/// special only between braces, and every brace is escaped.
pub fn literal_class_pattern(class: &str) -> String {
    let mut pattern = String::with_capacity(class.len());
    for character in class.chars() {
        if matches!(character, '\\' | '*' | '?' | '[' | ']' | '{' | '}' | '!') {
            pattern.push('\\');
        }
        pattern.push(character);
    }
    pattern
}

/// Case-sensitive, unanchored regular expression match.
fn regex_matches(pattern: &str, value: &str) -> bool {
    if pattern.is_empty() {
        return false;
    }
    compiled_title_pattern(pattern).is_some_and(|re| re.is_match(value))
}

/// The most title patterns [`compiled_title_pattern`] keeps; past it the cache
/// starts over, so a configuration edited many times cannot grow it forever.
const TITLE_PATTERN_CACHE_LIMIT: usize = 256;

/// The compiled form of a title pattern, built once per pattern instead of on
/// every tick that re-evaluates the rules. An invalid pattern is remembered as
/// `None`, so it is not recompiled either. `Regex` clones share the compiled
/// program, so handing out a clone is cheap.
fn compiled_title_pattern(pattern: &str) -> Option<regex::Regex> {
    static CACHE: std::sync::LazyLock<
        std::sync::Mutex<std::collections::HashMap<String, Option<regex::Regex>>>,
    > = std::sync::LazyLock::new(Default::default);
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(compiled) = cache.get(pattern) {
        return compiled.clone();
    }
    let compiled = regex::Regex::new(pattern).ok();
    if cache.len() >= TITLE_PATTERN_CACHE_LIMIT {
        cache.clear();
    }
    cache.insert(pattern.to_owned(), compiled.clone());
    compiled
}

/// Case-insensitive pattern match where `*` stands for any run of characters,
/// using the battle-tested `glob_match` library.
fn glob_matches(pattern: &str, value: &str) -> bool {
    let pattern = lowercased(pattern);
    let value = lowercased(value);
    glob_match::glob_match(&pattern, &value)
}

/// The lowercase form of `text`, borrowed when it already is one.
///
/// A text without an ASCII uppercase letter is its own lowercase form, so the
/// patterns of a normalized rule set are matched without copying them.
pub(super) fn lowercased(text: &str) -> Cow<'_, str> {
    if text.bytes().any(|byte| byte.is_ascii_uppercase()) {
        Cow::Owned(text.to_ascii_lowercase())
    } else {
        Cow::Borrowed(text)
    }
}
