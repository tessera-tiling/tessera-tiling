// SPDX-License-Identifier: GPL-3.0-or-later
//! Glossary terms: the tray state, the canonical "request" word and the retired tiling and pt-BR terms.

use tessera_i18n::{manifest, shipped_locales};

use super::text_by_id;

/// The tooltip joins the window-organisation state and the layout label, so
/// the state must not reuse the word the catalog gives the layout ("layout
/// active" instead of "organizing windows").
#[test]
fn the_tray_state_does_not_reuse_the_layout_word() {
    for locale in shipped_locales() {
        let text = text_by_id(
            manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} is shipped")),
        );
        let layout = &text["ui-tray-layout"];
        let word = layout
            .split([':', '：', '{'])
            .next()
            .expect("a split has a first part")
            .trim();
        for id in ["ui-tray-state-on", "ui-tray-state-off"] {
            assert!(
                !text[id].starts_with(word),
                "{locale}: {id} '{}' starts with the layout word '{word}'",
                text[id]
            );
        }
    }
}

/// The words the pt-BR catalog no longer shows: the design's terminology
/// table (§Termos) gives the concept a single word, "organização", in every
/// visible message, and the old words survive only as search synonyms.
const RETIRED_PT_BR_TERMS: &[&str] = &["mosaic", "ladrilh"];

/// Whether `text` holds `term` anywhere, case-folded: the term also counts
/// inside a compound ("Automosaico", "Автотайлинг") or an inflected form
/// ("mosaicos", "타일을").
fn holds(text: &str, term: &str) -> bool {
    text.to_lowercase().contains(&term.to_lowercase())
}

/// One canonical term per locale for the noun "request" (GLOSSARY.md): the
/// word a message must hold, and the synonym the locale does not use for it.
struct CanonicalTerm {
    locale: &'static str,
    term: &'static str,
    synonym: &'static str,
}

const CANONICAL_REQUEST_TERMS: &[CanonicalTerm] = &[
    CanonicalTerm {
        locale: "pt-BR",
        term: "solicitação",
        synonym: "pedido",
    },
    CanonicalTerm {
        locale: "es",
        term: "solicitud",
        synonym: "petición",
    },
    CanonicalTerm {
        locale: "fr",
        term: "requête",
        synonym: "demande",
    },
    CanonicalTerm {
        locale: "de",
        term: "anforderung",
        synonym: "anfrage",
    },
];

/// The messages whose English text says "request".
const REQUEST_IDS: &[&str] = &[
    "error-app-operation-extension-disabled",
    "error-app-operation-stale-epoch",
    "error-app-operation-superseded",
    "error-app-backend-unusable-observation",
];

#[test]
fn the_request_messages_use_the_canonical_term_of_their_locale() {
    for CanonicalTerm {
        locale,
        term,
        synonym,
    } in CANONICAL_REQUEST_TERMS
    {
        let text = text_by_id(
            manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} is shipped")),
        );
        for id in REQUEST_IDS {
            let value = text
                .get(*id)
                .unwrap_or_else(|| panic!("{locale}: {id} is missing"));
            assert!(
                holds(value, term),
                "{locale}: {id} '{value}' does not use the canonical term '{term}'"
            );
            assert!(
                !holds(value, synonym),
                "{locale}: {id} '{value}' uses '{synonym}' instead of '{term}'"
            );
        }
    }
}

/// The maximal runs of katakana in `text`. Japanese does not separate words
/// with spaces, so a borrowed word is a run of its own.
fn katakana_runs(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !('\u{30a0}'..='\u{30ff}').contains(&c))
        .filter(|run| !run.is_empty())
}

/// The design's terminology table (§Termos) gives one term per concept: the
/// pt-BR catalog says "organização" in every visible message, and "mosaico",
/// "ladrilhamento" and "ladrilhar" survive only as search synonyms. Every
/// other language writes the concept in its own word, never as a borrowing of
/// "tiling" — in Latin letters, in katakana or in hangul. A visible message
/// is every message but the search synonyms, which exist so a user who types
/// the old word still finds the setting.
#[test]
fn the_retired_tiling_terms_appear_only_as_search_synonyms() {
    for locale in shipped_locales() {
        let text = text_by_id(
            manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} is shipped")),
        );
        for (id, value) in &text {
            if id.starts_with("ui-search-synonym") {
                continue;
            }
            if locale == "pt-BR" {
                for term in RETIRED_PT_BR_TERMS {
                    assert!(
                        !holds(value, term),
                        "{locale}: {id} '{value}' uses the retired term '{term}'"
                    );
                }
            }
            if locale != "en" {
                // The name of the site and the name of a setting in the file are no words of a text.
                let words = value
                    .replace("tesseratiling", "")
                    .replace("tiling-enabled", "");
                assert!(
                    !holds(&words, "tiling"),
                    "{locale}: {id} '{value}' borrows the English word 'tiling'"
                );
            }
            if locale == "ja" {
                assert!(
                    !katakana_runs(value)
                        .any(|run| run.starts_with("タイル") || run.starts_with("タイリング")),
                    "{locale}: {id} '{value}' borrows the Japanese word for tiling"
                );
            }
            if locale == "ko" {
                assert!(
                    // "스타일" (style) ends with the hangul of "타일" (tile).
                    !holds(&value.replace("스타일", ""), "타일"),
                    "{locale}: {id} '{value}' borrows the Korean word for tiling"
                );
            }
            if locale == "ru" {
                assert!(
                    !holds(value, "тайл"),
                    "{locale}: {id} '{value}' borrows the Russian word for tiling"
                );
            }
        }
    }
}

/// The words of `text` in NFD with the combining marks dropped and lowercased,
/// so "Saída", "SAÍDA" and "Sai\u{301}da" (NFD) all read "saida".
pub(super) fn folded_words(text: &str) -> Vec<String> {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    let folded: String = text
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect();
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether `words` holds the consecutive words that start with `stems`, one
/// stem per word, so a plural ("painéis principais") or a trailing letter
/// ("HUDs") is caught as well as the singular.
pub(super) fn holds_stem_phrase(words: &[String], stems: &[&str]) -> bool {
    words.windows(stems.len()).any(|window| {
        window
            .iter()
            .zip(stems)
            .all(|(word, stem)| word.starts_with(stem))
    })
}

/// The one visible message allowed to say "saída": the log stream, not a
/// display.
const LOG_OUTPUT_EXCEPTION: (&str, &[&str]) = ("error-app-logging-init", &["saida", "de", "logs"]);

/// The retired pt-BR terms as stems, matched on folded words: "HUD" (now
/// "sobreposição na tela"), "saída" for a display (now "monitor") and "espaço
/// de trabalho" (now "área de trabalho"). "Painel principal" is not retired:
/// the approved prototype uses it for the window badge in Areas, next to "área
/// principal" for the layout region.
const RETIRED_PT_BR_PHRASES: &[&[&str]] = &[&["hud"], &["saida"], &["espac", "de", "trabalho"]];

fn retired_pt_br_terms_in(id: &str, value: &str) -> Vec<String> {
    let mut words = folded_words(value);
    if id == LOG_OUTPUT_EXCEPTION.0 {
        let phrase = LOG_OUTPUT_EXCEPTION.1;
        while let Some(at) = words.windows(phrase.len()).position(|w| w == phrase) {
            words.drain(at..at + phrase.len());
        }
    }
    RETIRED_PT_BR_PHRASES
        .iter()
        .filter(|stems| holds_stem_phrase(&words, stems))
        .map(|stems| stems.join(" "))
        .collect()
}

/// The design's terminology table (§Termos) retires more pt-BR words than the
/// tiling ones. Only the search synonyms may keep them; the log-stream "saída
/// de logs" is exempt in its own message only.
#[test]
fn the_retired_pt_br_terms_appear_only_as_search_synonyms() {
    let text = text_by_id(manifest::catalog_source("pt-BR").expect("pt-BR is shipped"));
    for (id, value) in &text {
        if id.starts_with("ui-search-synonym") {
            continue;
        }
        let found = retired_pt_br_terms_in(id, value);
        assert!(
            found.is_empty(),
            "pt-BR: {id} '{value}' uses the retired terms {found:?}"
        );
    }
}

/// The retired-term check must not miss inflections, accents in any
/// normalization form, or a log-stream exception copied into another message.
#[test]
fn the_retired_pt_br_check_catches_inflections_and_scopes_its_exception() {
    for (id, value) in [
        ("m", "Exibição em tela (HUDs)"),
        ("m", "Exibição em tela (HUD)"),
        ("m", "Sai\u{301}da"),
        ("m", "SAÍDAS"),
        ("m", "Espaços de trabalho"),
        ("ui-label-output", "Saída de logs"),
    ] {
        assert!(
            !retired_pt_br_terms_in(id, value).is_empty(),
            "'{value}' in {id} must be caught"
        );
    }
    assert!(
        retired_pt_br_terms_in(
            "error-app-logging-init",
            "não foi possível iniciar a saída de logs"
        )
        .is_empty()
    );
    for value in [
        "Área principal",
        "Painel principal",
        "Sobreposição na tela",
        "Monitores",
        "Painel de controle",
    ] {
        assert!(retired_pt_br_terms_in("m", value).is_empty(), "'{value}'");
    }
}
