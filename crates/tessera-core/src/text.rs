// SPDX-License-Identifier: GPL-3.0-or-later
//! Untrusted text that Tessera shows or forwards verbatim: window class,
//! instance and title (any X client sets them, up to 64 KiB), layout-script
//! diagnostics. One filter drops the same characters on every sink: the HUD,
//! the notifications, the log, the MCP replies and the worker's error frames.
//!
//! It lives in `tessera-core` because the worker, the app and the MCP server
//! all depend on this crate and none of them on each other, and it needs
//! nothing from GTK, i18n or any transport.

use unicode_segmentation::UnicodeSegmentation;

/// The most characters of a window class, instance or title that the HUD, the
/// diagnostics and the MCP replies keep.
pub const WINDOW_LABEL_MAX_CHARS: usize = 64;

/// Marker used when an inspected window title is redacted.
pub const REDACTED_TITLE: &str = "<redacted>";

/// Characters that forge lines or reorder text when rendered: every control
/// character (ESC, BEL, newlines, C1), the Unicode line and paragraph
/// separators (Pango breaks lines on them), the zero-width marks U+200B..U+200D,
/// the directional marks LRM/RLM U+200E..U+200F and ALM U+061C, the BiDi
/// embeddings and overrides U+202A..U+202E, the BiDi isolates U+2066..U+2069
/// and the byte order mark U+FEFF.
#[must_use]
pub fn is_hostile(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{061C}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

/// `text` without hostile characters, cut to `max_chars` characters and marked
/// with `…` when longer.
///
/// The limit counts Unicode scalar values, but the cut never falls inside a
/// grapheme cluster: the kept prefix ends on a cluster boundary, so a composed
/// emoji (a skin tone, a flag), a base letter with its combining mark and every
/// other multi-code-point cluster is kept whole or dropped whole, never shown
/// half. When the first cluster alone needs more than `max_chars` characters,
/// nothing is kept and only `…` is shown.
///
/// The zero-width joiner and non-joiner U+200C/U+200D are dropped
/// unconditionally, so ZWJ emoji sequences and scripts that need them are
/// shown decomposed.
#[must_use]
pub fn sanitize_text(text: &str, max_chars: usize) -> String {
    // One character past the limit is taken so a cut that lands exactly on
    // `max_chars` can still tell that more text follows.
    let mut clean: String = text
        .chars()
        .filter(|c| !is_hostile(*c))
        .take(max_chars.saturating_add(1))
        .collect();
    let mut kept = 0;
    let mut end = 0;
    for cluster in clean.graphemes(true) {
        let width = cluster.chars().count();
        if width > max_chars - kept {
            break;
        }
        kept += width;
        end += cluster.len();
    }
    let more = clean.len() > end;
    clean.truncate(end);
    if more {
        clean.push('…');
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_range_is_dropped_and_its_neighbours_are_kept() {
        for hostile in [
            '\u{0007}', '\u{001b}', '\n', '\u{007f}', '\u{0085}', '\u{2028}', '\u{2029}',
            '\u{200B}', '\u{200F}', '\u{061C}', '\u{202A}', '\u{202E}', '\u{2066}', '\u{2069}',
            '\u{FEFF}',
        ] {
            assert!(
                is_hostile(hostile),
                "U+{:04X} must be dropped",
                hostile as u32
            );
        }
        for kept in [
            'a', ' ', 'é', '\u{200A}', '\u{2010}', '\u{2027}', '\u{202F}', '\u{2065}', '\u{206A}',
            '\u{FEFE}',
        ] {
            assert!(!is_hostile(kept), "U+{:04X} must be kept", kept as u32);
        }
    }

    #[test]
    fn separators_bidi_and_zero_width_marks_are_dropped() {
        assert_eq!(
            sanitize_text(
                "a\u{2028}b\u{2029}c\u{202E}d\u{2066}e\u{200B}f\u{FEFF}g",
                64
            ),
            "abcdefg"
        );
    }

    #[test]
    fn long_text_is_cut_and_marked_with_an_ellipsis() {
        let clean = sanitize_text(&"x".repeat(64 * 1024), 8);
        assert_eq!(clean, "xxxxxxxx…");
        assert_eq!(sanitize_text("exact", 5), "exact");
    }

    /// A composed emoji is one grapheme but several code points: the cut must
    /// land on a grapheme boundary, so the cluster is kept whole or dropped
    /// whole, never shown half.
    #[test]
    fn a_composed_emoji_is_never_cut_in_half() {
        // Thumbs up + medium skin tone, the U and S regional indicators and
        // "e" + combining acute are each one grapheme of two code points.
        for cluster in ["\u{1F44D}\u{1F3FD}", "\u{1F1FA}\u{1F1F8}", "e\u{0301}"] {
            let twice = format!("{cluster}{cluster}");
            // Three code points would end inside the second cluster.
            assert_eq!(sanitize_text(&twice, 3), format!("{cluster}…"));
        }
    }

    /// The limit counts code points, the cut lands on a grapheme boundary, and
    /// ZWJ/ZWNJ are dropped even where they join.
    #[test]
    fn the_cut_is_on_a_grapheme_boundary_and_joiners_are_always_dropped() {
        // "e" + combining acute needs two code points, so a one character
        // budget cannot keep it whole and only the marker is shown.
        assert_eq!(sanitize_text("e\u{0301}x", 1), "…");
        assert_eq!(sanitize_text("e\u{0301}", 2), "e\u{0301}");
        // Man + ZWJ + woman renders as one glyph; without the ZWJ it is two.
        assert_eq!(
            sanitize_text("\u{1F468}\u{200D}\u{1F469}", 64),
            "\u{1F468}\u{1F469}"
        );
        assert_eq!(sanitize_text("a\u{200C}b", 64), "ab");
        // Dropped characters do not count toward the limit.
        assert_eq!(
            sanitize_text("\u{200D}\u{1F468}\u{200D}\u{1F469}", 2),
            "\u{1F468}\u{1F469}"
        );
    }
}
