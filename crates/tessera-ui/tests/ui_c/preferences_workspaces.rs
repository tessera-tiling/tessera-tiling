// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_i18n::Localizer;
use tessera_ui::preferences::{PreferencesModel, monitor_display_name, workspace_display_name};

#[test]
fn the_toggle_is_reflected_in_the_model() {
    let mut config = tessera_settings::Settings::default();
    let mut preferences = config.preferences.clone();
    preferences.per_workspace_layouts = true;
    config.preferences = preferences;
    let model = PreferencesModel::from_config(config, &Localizer::with_locale("en"));
    assert!(model.per_workspace_layouts);
}

/// The controller and the window name a workspace through one helper: the name
/// the window manager gave it, as given, or the localized numbered fallback
/// when that name is missing or blank.
#[test]
fn one_helper_names_a_workspace_or_falls_back_to_its_number() {
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let fallback = tessera_i18n::workspace_name(&localizer, 2);

        assert_eq!(
            workspace_display_name(&localizer, 1, Some("Web")),
            "Web",
            "{locale}"
        );
        assert_eq!(
            workspace_display_name(&localizer, 1, Some(" Web ")),
            " Web ",
            "{locale}"
        );
        for blank in [None, Some(""), Some("  ")] {
            assert_eq!(
                workspace_display_name(&localizer, 1, blank),
                fallback,
                "{locale}: {blank:?}"
            );
        }
    }
}

#[test]
fn workspace_controls_are_searchable_in_every_locale() {
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let index = tessera_ui::build_search_index(&localizer);
        for (anchor, id) in [
            (
                "workspaces.per-workspace-layouts",
                "ui-label-per-workspace-layouts",
            ),
            ("rules.list", "ui-label-rules-list"),
        ] {
            assert!(
                index.entries().iter().any(|entry| entry.anchor == anchor),
                "{locale}: missing {id}"
            );
        }
    }
}

#[test]
fn a_monitor_without_a_name_gets_the_localized_numbered_label() {
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let fallback =
            localizer.text_with_pairs("ui-monitor-fallback-name", &[("number", "7".to_owned())]);
        assert_eq!(
            monitor_display_name(&localizer, 7, "LG UltraFine"),
            "LG UltraFine"
        );
        assert_eq!(
            monitor_display_name(&localizer, 7, ""),
            fallback,
            "{locale}"
        );
        assert_eq!(
            monitor_display_name(&localizer, 7, "  "),
            fallback,
            "{locale}"
        );
    }
}
