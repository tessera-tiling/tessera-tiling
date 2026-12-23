// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless accessibility name tests for `tessera-ui`: layout and scope-output names are complete,
//! distinct and free of unformatted placeholders in every shipped locale, without a GTK display.

use std::collections::HashSet;

use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::{
    ArrangementChoice, LAYOUT_ENTRIES, PreferencesModel, ScopeChoice, layout_display_names,
    layout_label, scope_output_label,
};

#[test]
fn layout_selector_options_accessible_names_are_complete_and_distinct() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let names = layout_display_names(&localizer);

        assert_eq!(
            names.len(),
            LAYOUT_ENTRIES.len(),
            "layout count must match entries catalog"
        );

        let mut seen = HashSet::new();
        for (id, name) in names {
            assert!(
                !name.trim().is_empty(),
                "layout {:?} has empty display name in locale {}",
                id,
                locale
            );
            assert_eq!(
                name,
                layout_label(id, &localizer),
                "layout_display_names and layout_label disagree for {:?}",
                id
            );
            assert!(
                seen.insert(name.clone()),
                "duplicate layout accessible name '{}' in locale {}",
                name,
                locale
            );
        }
    }
}

#[test]
fn dynamic_scope_output_labels_resolve_accessible_names_safely() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);

        // Named outputs.
        for name in ["eDP-1", "HDMI-1", "DP-2", "VGA-1"] {
            let label = scope_output_label(&localizer, name);
            assert!(
                label.contains(name),
                "scope output label '{}' does not include output name '{}'",
                label,
                name
            );
            assert!(
                !label.contains('{') && !label.contains('}'),
                "scope output label '{}' contains unformatted placeholders",
                label
            );
        }
    }
}

#[test]
fn headless_preferences_model_preserves_accessibility_mappings() {
    // Verifies full headless instantiation of PreferencesModel across locales
    // without requiring an active GTK/X11 display.
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let mut model = PreferencesModel::new(&localizer);
        model.outputs = vec!["eDP-1".to_owned(), "HDMI-1".to_owned()];
        model.scope = ScopeChoice::Output("eDP-1".to_owned());
        model.arrangement = ArrangementChoice::IndependentPerOutput;

        // Layouts in model must have non-empty localized accessible names.
        assert_eq!(model.layouts.entries.len(), LAYOUT_ENTRIES.len());
        for (id, display_name) in &model.layouts {
            assert!(
                !display_name.trim().is_empty(),
                "model layout {:?} has empty display name in locale {}",
                id,
                locale
            );
        }
    }
}
