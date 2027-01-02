// SPDX-License-Identifier: GPL-3.0-or-later
//! What the integration asks and reports, in the ten languages.
use tessera_i18n::{Localizer, ids};
use tessera_ui::integration::{
    IntegrationAction, IntegrationKind, IntegrationOutcome, IntegrationState, IntegrationStatus,
    outcome_text,
};
use tessera_ui::preferences::pages::dialogs::{consent, window_id};

/// Each language with its verbs for focus, move and resize, and the names of the page of
/// System Settings that lists the scripts of KWin.
const LOCALES: [(&str, [&str; 3], &str); 10] = [
    (
        "de",
        ["fokussieren", "verschieben", "Größe"],
        "KWin-Skripte",
    ),
    ("en", ["focus", "move", "resize"], "KWin Scripts"),
    (
        "es",
        ["enfoque", "mueva", "redimensione"],
        "Guiones de KWin",
    ),
    (
        "fr",
        ["activer", "déplacer", "redimensionner"],
        "Scripts KWin",
    ),
    (
        "it",
        ["mettere a fuoco", "spostare", "ridimensionare"],
        "Script di KWin",
    ),
    (
        "ja",
        ["フォーカス", "移動", "サイズ変更"],
        "KWin スクリプト",
    ),
    ("ko", ["포커스", "이동", "크기"], "KWin 스크립트"),
    (
        "pt-BR",
        ["focar", "mover", "redimensionar"],
        "Scripts do KWin",
    ),
    (
        "ru",
        ["фокусировать", "перемещать", "размер"],
        "Сценарии KWin",
    ),
    ("zh-CN", ["聚焦", "移动", "大小"], "KWin 脚本"),
];

const GNOME: IntegrationKind = IntegrationKind::new(
    ids::UI_INTEGRATION_GNOME_TITLE,
    ids::UI_INTEGRATION_GNOME_DESCRIPTION,
    ids::UI_SECTION_INTEGRATION,
);

fn text(locale: &str, id: &str) -> String {
    Localizer::with_locale(locale).text_with_pairs(
        id,
        &[
            ("path", "/PATH".to_owned()),
            ("detail", "DETAIL".to_owned()),
        ],
    )
}

fn results(kind: IntegrationKind, locale: &str) -> [String; 4] {
    let l = Localizer::with_locale(locale);
    [
        IntegrationOutcome::Enabled,
        IntegrationOutcome::NotEnabled("DETAIL".to_owned()),
        IntegrationOutcome::Removed {
            cleanup_failures: vec![],
        },
        IntegrationOutcome::Removed {
            cleanup_failures: vec!["DETAIL".to_owned()],
        },
    ]
    .map(|outcome| outcome_text(kind, &outcome, &l))
}

fn none(faults: &[String]) {
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

#[test]
fn the_install_question_says_what_the_integration_does_and_what_it_changes() {
    let mut faults = vec![];
    for (locale, verbs, _) in LOCALES {
        for (id, setting) in [
            ("ui-integration-consent-install", "enabled-extensions"),
            ("cli-gnome-ext-consent-install", "enabled-extensions"),
            ("ui-integration-script-consent-install", "kwinrc"),
            ("cli-kwin-script-consent-install", "kwinrc"),
        ] {
            let question = text(locale, id);
            for part in verbs.into_iter().chain([setting, "/PATH"]) {
                if !question.contains(part) {
                    faults.push(format!("{locale} {id} has no {part:?}: {question}"));
                }
            }
        }
    }
    none(&faults);
}

/// The title asks what the button does, about the integration that the page names.
#[test]
fn the_title_of_the_question_names_the_desktop_and_the_change() {
    const QUESTIONS: [(IntegrationAction, IntegrationState); 4] = [
        (IntegrationAction::Install, IntegrationState::Absent),
        (IntegrationAction::Install, IntegrationState::Outdated),
        (IntegrationAction::Install, IntegrationState::Installed),
        (IntegrationAction::Remove, IntegrationState::Installed),
    ];
    let titles = |locale: &str, kind: IntegrationKind| {
        QUESTIONS.map(|(action, state)| {
            let status = IntegrationStatus {
                kind,
                state,
                location: "/PATH".to_owned(),
            };
            let question = consent(&window_id(), action, &status);
            question
                .text
                .expect("a question has a title")
                .resolve(&Localizer::with_locale(locale))
        })
    };
    assert_eq!(
        titles("en", GNOME),
        [
            "Install the GNOME integration?",
            "Update the GNOME integration?",
            "Turn on the GNOME integration?",
            "Remove the GNOME integration?"
        ]
    );
    for (locale, ..) in LOCALES {
        for (kind, desktop) in [(GNOME, "GNOME"), (IntegrationKind::script(), "KDE Plasma")] {
            let titles = titles(locale, kind);
            for (at, title) in titles.iter().enumerate() {
                assert!(title.contains(desktop), "{locale}: {title}");
                assert!(!titles[..at].contains(title), "{locale}: {title} twice");
            }
        }
    }
}

/// The group names the desktop it integrates with, and never the window manager in general.
#[test]
fn the_group_of_the_integration_names_its_desktop() {
    let mut faults = vec![];
    for (locale, ..) in LOCALES {
        for (kind, desktop) in [(GNOME, "GNOME"), (IntegrationKind::script(), "KDE Plasma")] {
            let title = kind.group_title_id().text(&Localizer::with_locale(locale));
            if !title.contains(desktop) {
                faults.push(format!("{locale} has no {desktop:?}: {title}"));
            }
        }
    }
    none(&faults);
}

/// The question to remove is about the integration of Tessera, not about KWin.
#[test]
fn the_removal_question_names_tessera_before_the_path() {
    let mut faults = vec![];
    for (locale, ..) in LOCALES {
        for id in [
            "ui-integration-consent-remove",
            "ui-integration-script-consent-remove",
        ] {
            let question = text(locale, id);
            let object = question.split("/PATH").next().unwrap_or_default();
            if !object.contains("Tessera") {
                faults.push(format!("{locale} {id}: {question}"));
            }
        }
    }
    none(&faults);
}

/// The installed copy can also be the one of a newer Tessera, so the title claims no age.
#[test]
fn a_copy_that_differs_is_said_to_differ_from_this_version() {
    let mut faults = vec![];
    for (locale, ..) in LOCALES {
        for id in ["ui-integration-script-old", "ui-integration-shell-old"] {
            let title = text(locale, id);
            if !title.contains("Tessera") {
                faults.push(format!("{locale} {id}: {title}"));
            }
        }
    }
    none(&faults);
}

/// A finished change is a sentence, not the label of the button with a mark.
#[test]
fn each_result_is_a_sentence_about_the_desktop_of_the_person() {
    let mut faults = vec![];
    for (locale, ..) in LOCALES {
        for (kind, other) in [
            (GNOME, ["KWin", "KDE"]),
            (IntegrationKind::script(), ["GNOME", "extension"]),
        ] {
            for result in results(kind, locale) {
                if result.contains('✓') || other.iter().any(|name| result.contains(name)) {
                    faults.push(format!("{locale}: {result}"));
                }
            }
        }
    }
    none(&faults);
}

/// The person changes one switch of GNOME, so the sentence is a failure in words, without a detail.
#[test]
fn an_install_while_all_extensions_are_off_names_gnome() {
    use tessera_ui::toolkit::component::Level;
    use tessera_ui::view_model::integration_outcome;
    for (locale, ..) in LOCALES {
        let result = Ok(IntegrationOutcome::AllOff);
        let (level, said) = integration_outcome(GNOME, &result, &Localizer::with_locale(locale));
        assert_eq!(level, Level::Failure, "{locale}");
        assert!(said.contains("GNOME"), "{locale}: {said}");
        let english = text("en", "ui-integration-result-all-off");
        assert_eq!(said == english, locale == "en", "{locale}: {said}");
    }
}

#[test]
fn a_script_that_kwin_did_not_turn_on_names_the_page_of_system_settings() {
    let mut faults = vec![];
    for (locale, _, page) in LOCALES {
        let [_, off, _, warning] = results(IntegrationKind::script(), locale);
        for text in [
            off,
            warning,
            text(locale, "cli-kwin-script-enable-failed"),
            text(locale, "cli-kwin-script-cleanup-warning"),
        ] {
            if !(text.contains(page) && text.contains("DETAIL")) {
                faults.push(format!("{locale}: {text}"));
            }
        }
    }
    none(&faults);
}
