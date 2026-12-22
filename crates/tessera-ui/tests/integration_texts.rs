// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_i18n::{FluentArgs, Localizer};

const LOCALES: [&str; 10] = [
    "de", "en", "es", "fr", "it", "ja", "ko", "pt-BR", "ru", "zh-CN",
];

fn text(locale: &str, id: &str) -> String {
    let mut args = FluentArgs::new();
    args.set("path", "/PATH");
    args.set("detail", "DETAIL");
    Localizer::with_locale(locale)
        .text_with(id, &args)
        .replace(['\u{2068}', '\u{2069}'], "")
}

/// The spec: the question names "what the integration does".
#[test]
fn the_install_question_says_what_the_integration_does() {
    let mut faults = vec![];
    for (locale, verbs) in [
        ("en", ["focus", "move", "resize"]),
        ("pt-BR", ["focar", "mover", "redimensionar"]),
    ] {
        for id in [
            "ui-integration-consent-install",
            "ui-integration-script-consent-install",
        ] {
            let question = text(locale, id);
            if !verbs.iter().all(|verb| question.contains(verb)) {
                faults.push(format!("{locale} {id}: {question}"));
            }
        }
    }
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

/// The question to remove is about the script of Tessera, not about KWin.
#[test]
fn the_removal_question_on_plasma_does_not_ask_to_remove_kwin() {
    let mut faults = vec![];
    for locale in LOCALES {
        let question = text(locale, "ui-integration-script-consent-remove");
        let object = question.split("/PATH").next().unwrap_or_default();
        if !object.contains("Tessera") {
            faults.push(format!("{locale}: {question}"));
        }
    }
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

/// A finished removal is a sentence, not the label of the button with a mark.
#[test]
fn the_result_of_a_removal_is_a_sentence() {
    let mut faults = vec![];
    for locale in LOCALES {
        let result = text(locale, "ui-integration-result-removed");
        if result.contains('✓') {
            faults.push(format!("{locale}: {result}"));
        }
    }
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

/// The spec: "Tessera gives the reason and names the page \"KWin Scripts\" of System Settings".
#[test]
fn a_script_that_kwin_did_not_turn_on_names_the_page_of_system_settings() {
    let result = text("en", "ui-integration-result-installed-unenabled");
    assert!(result.contains("Installed"), "{result}");
    assert!(result.contains("KWin Scripts"), "{result}");
}
