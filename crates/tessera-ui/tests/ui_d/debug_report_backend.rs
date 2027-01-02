// SPDX-License-Identifier: GPL-3.0-or-later
//! The copyable report names the window-management backend as `tessera --debug-info` does:
//! its id, the experimental status in the session's language, and each operation's closed
//! availability code. A session that reports no backend prints none of the three lines.

use tessera_i18n::Localizer;
use tessera_ui::preferences::{BackendFacts, DebugRuntimeFacts};
use tessera_ui::{PreferencesModel, debug_summary};

fn report(locale: &str, backend: Option<BackendFacts>) -> String {
    let localizer = Localizer::with_locale(locale);
    let mut model = PreferencesModel::new(&localizer);
    model.debug.backend = backend;
    debug_summary(&model, &localizer, &DebugRuntimeFacts::default())
}

fn gnome() -> BackendFacts {
    BackendFacts {
        id: "gnome-wayland".to_owned(),
        experimental: true,
        capabilities: vec![
            ("window-focus".to_owned(), "integration"),
            ("window-minimize".to_owned(), "unavailable"),
        ],
    }
}

#[test]
fn an_experimental_backend_is_named_with_its_status_in_both_languages() {
    for locale in ["en", "pt-BR"] {
        let text = report(locale, Some(gnome()));
        assert!(
            text.contains("- backend: gnome-wayland\n"),
            "{locale}: {text}"
        );
        let status = text
            .lines()
            .find(|line| line.starts_with("- backend-status: "))
            .unwrap_or_else(|| panic!("{locale}: no backend-status in\n{text}"));
        assert!(
            !status.contains("log-info"),
            "{locale}: key leaked: {status}"
        );
        assert!(
            text.contains("- capabilities: window-focus=integration window-minimize=unavailable"),
            "{locale}: {text}"
        );
    }
}

#[test]
fn a_supported_backend_states_no_experimental_status() {
    let backend = BackendFacts {
        experimental: false,
        ..gnome()
    };
    let text = report("en", Some(backend));
    assert!(text.contains("- backend: gnome-wayland"), "{text}");
    assert!(!text.contains("backend-status"), "{text}");
}

#[test]
fn a_session_without_a_backend_prints_no_backend_lines() {
    let text = report("en", None);
    for label in ["- backend: ", "- backend-status: ", "- capabilities: "] {
        assert!(!text.contains(label), "{label} in\n{text}");
    }
}
