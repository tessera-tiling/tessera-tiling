// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless coverage for the overflow policy controls of the preferences.
//!
//! The window that does not fit its tiled slot is handled by a policy the
//! reader picks in the preferences. The model has to carry that policy from
//! the configuration into the selector, and the selector has to offer exactly the
//! four policies the core knows about.

use tessera_core::overflow::OverflowPolicy;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::OVERFLOW_POLICY_OPTIONS;

#[test]
fn the_overflow_selector_offers_exactly_the_four_policies() {
    assert_eq!(OVERFLOW_POLICY_OPTIONS.len(), 4);

    // The default policy is the first one the reader sees.
    assert_eq!(OVERFLOW_POLICY_OPTIONS[0], OverflowPolicy::MoveToOutput);

    // Every policy the core knows about is offered exactly once.
    for policy in [
        OverflowPolicy::MoveToOutput,
        OverflowPolicy::Float,
        OverflowPolicy::ShrinkNeighbors,
        OverflowPolicy::Minimize,
    ] {
        let matches = OVERFLOW_POLICY_OPTIONS
            .iter()
            .filter(|option| **option == policy)
            .count();
        assert_eq!(matches, 1, "policy {policy:?} must be offered once");
    }
}

#[test]
fn the_preferences_model_carries_the_configured_overflow_policy() {
    let localizer = Localizer::with_locale("en");

    // The default configuration keeps the default policy.
    let default_model =
        tessera_ui::preferences::PreferencesModel::from_config(Settings::default(), &localizer);
    assert_eq!(
        default_model.general.overflow_policy,
        OverflowPolicy::MoveToOutput
    );
    assert!(!default_model.general.overflow_hud_warning);

    // A configured policy reaches the model.
    let mut config = Settings::default();
    config.preferences.overflow_policy = OverflowPolicy::ShrinkNeighbors;
    config.preferences.overflow_hud_warning = true;

    let model = tessera_ui::preferences::PreferencesModel::from_config(config, &localizer);
    assert_eq!(
        model.general.overflow_policy,
        OverflowPolicy::ShrinkNeighbors
    );
    assert!(model.general.overflow_hud_warning);
}
