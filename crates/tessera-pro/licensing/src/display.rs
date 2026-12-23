// SPDX-License-Identifier: Elastic-2.0
//! Display name of a licence holder. The name comes from a payment provider, so it is untrusted text.

const MAX_NAME_CHARS: usize = 64;

fn is_invisible(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{061C}' | '\u{FEFF}'
        )
}

/// Removes control, bidirectional and invisible characters (keeping the joiners U+200C and
/// U+200D), collapses whitespace and cuts to 64
/// code points. `None` when nothing printable remains.
pub(crate) fn sanitize(name: &str) -> Option<String> {
    let spaced = name
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c });
    let clean: String = spaced.filter(|&c| c == ' ' || !is_invisible(c)).collect();
    let collapsed = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = collapsed.chars().take(MAX_NAME_CHARS).collect();
    let cut = cut.trim_end();
    (!cut.is_empty()).then(|| cut.to_owned())
}
