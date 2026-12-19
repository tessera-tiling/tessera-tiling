// SPDX-License-Identifier: GPL-3.0-or-later
//! Behaviour of the preferences tab messages in every shipped locale.

use tessera_i18n::{FluentArgs, Localizer, shipped_locales};

const MOUSE_LABELS: [&str; 4] = [
    "ui-label-mouse-follows-focus",
    "ui-label-focus-follows-mouse",
    "ui-label-mouse-swaps-windows",
    "ui-label-mouse-resizes-windows",
];

#[test]
fn mouse_labels_describe_the_action() {
    let en = Localizer::with_locale("en");
    for key in MOUSE_LABELS {
        let label = en.text(key);
        assert!(
            !label.starts_with("Mouse "),
            "{key} names the device, not the action: {label}"
        );
    }
}

/// The resize step and per-workspace memory have short text in every locale.
#[test]
fn layouts_texts_are_one_short_line_in_every_locale() {
    for key in [
        "ui-label-window-resize-interval",
        "ui-tooltip-window-resize-interval",
        "ui-label-per-workspace-layouts",
        "ui-help-workspace-layouts",
    ] {
        for locale in shipped_locales() {
            let text = Localizer::with_locale(locale).text(key);
            assert_ne!(text, key, "{key} is missing in {locale}");
            assert!(!text.contains("(%)"), "{key} in {locale}: {text}");
            assert!(
                text.chars().count() <= 80,
                "{key} in {locale} is one short line: {text}"
            );
        }
    }
}

#[test]
fn placeholders_of_the_n01b_ids_are_substituted() {
    let pt = Localizer::with_locale("pt-BR");
    let mut args = FluentArgs::new();
    args.set("app", "Terminal");
    assert!(
        pt.text_with("ui-areas-create-rule-for", &args)
            .contains("Terminal")
    );

    let mut args = FluentArgs::new();
    args.set("license", "LicenseRef-Tessera-EULA");
    args.set("copyright", "© 2026 Fábio Luciano Nogueira de Góis");
    let note = pt.text_with("ui-about-fold-license-note", &args);
    assert!(
        note.contains("LicenseRef-Tessera-EULA")
            && note.contains("© 2026 Fábio Luciano Nogueira de Góis")
    );
}
