// SPDX-License-Identifier: GPL-3.0-or-later
//! Catalog text holds no corruption and non-Latin catalogs are written in their script.

use tessera_i18n::{manifest, shipped_locales};

use super::{SHARED_TEXT_KEYS, text_by_id, translations};

/// Unicode format characters (`Cf`) a translator could paste in unseen: the bidi controls
/// (U+202E reverses the text that follows), joiners, the byte order mark and soft hyphen.
fn is_format_char(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}' | '\u{180e}'
        | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}'
        | '\u{2066}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}')
}

/// What must never ship in a message: control and invisible format characters, the replacement
/// character and the sequences UTF-8 turns into when read as Latin-1 (`GÃ¼ltige`, `â€™`). Tab and
/// line feed stay: multi-line values keep the latter.
fn corruption(text: &str) -> Option<String> {
    if let Some(c) = text.chars().find(|c| {
        (c.is_control() && !matches!(c, '\t' | '\n')) || is_format_char(*c) || *c == '\u{fffd}'
    }) {
        return Some(format!("U+{:04X}", c as u32));
    }
    ["Ã", "â€"]
        .into_iter()
        .find(|sequence| text.contains(sequence))
        .map(str::to_owned)
}

#[test]
fn no_catalog_text_holds_control_format_or_mojibake_characters() {
    for locale in shipped_locales() {
        let corrupt: Vec<_> = text_by_id(
            manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} is shipped")),
        )
        .into_iter()
        .filter_map(|(id, text)| corruption(&text).map(|found| format!("{id}: {found}")))
        .collect();
        assert!(
            corrupt.is_empty(),
            "{locale} messages with corrupt characters: {corrupt:?}"
        );
    }
}

#[test]
fn corrupt_message_text_is_detected() {
    assert_eq!(corruption("Gültige\tWerte\nzwei"), None);
    for bad in [
        "Ab\u{202e}c",
        "Ab\u{7}c",
        "Ab\u{fffd}c",
        "GÃ¼ltige",
        "Itâ€™s",
    ] {
        assert!(corruption(bad).is_some(), "{bad:?} must be rejected");
    }
}

/// The code point ranges (inclusive) the language is written in; `None` for Latin-script locales.
fn script_ranges(locale: &str) -> Option<&'static [(char, char)]> {
    const HAN: (char, char) = ('\u{4e00}', '\u{9fff}');
    match locale {
        "ja" => Some(&[('\u{3040}', '\u{30ff}'), HAN]),
        "zh-CN" => Some(&[HAN]),
        "ko" => Some(&[('\u{ac00}', '\u{d7af}'), ('\u{1100}', '\u{11ff}')]),
        "ru" => Some(&[('\u{400}', '\u{4ff}')]),
        _ => None,
    }
}

fn is_written_in(text: &str, ranges: &[(char, char)]) -> bool {
    text.chars()
        .any(|c| ranges.iter().any(|&(low, high)| (low..=high).contains(&c)))
}

/// Messages that hold only the product name and the acronym HUD, which every non-Latin language
/// keeps in Latin letters (Russian only reorders them).
const LATIN_ONLY_KEYS: &[&str] = &["hud-window-title"];

#[test]
fn non_latin_catalogs_write_every_message_in_their_script() {
    for locale in translations() {
        let Some(ranges) = script_ranges(locale) else {
            continue;
        };
        let latin: Vec<_> = text_by_id(
            manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} is shipped")),
        )
        .into_iter()
        .filter(|(id, text)| {
            !SHARED_TEXT_KEYS.contains(&id.as_str())
                && !LATIN_ONLY_KEYS.contains(&id.as_str())
                && !is_written_in(text, ranges)
        })
        .map(|(id, _)| id)
        .collect();
        assert!(
            latin.is_empty(),
            "{locale} messages with no {locale} script (an English text left in): {latin:?}"
        );
    }
}

#[test]
fn english_text_in_a_japanese_message_is_detected() {
    let ranges = script_ranges("ja").expect("ja has a script");
    assert!(is_written_in("{$count} 件の結果", ranges));
    assert!(!is_written_in("{$count} results", ranges));
}
