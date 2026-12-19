// SPDX-License-Identifier: GPL-3.0-or-later
//! App wiring for per-rule switches: UI changes persist to YAML and rehydrate in a fresh session.

#[allow(unused_imports)]
use crate::config::common;
use common::*;

use tessera_app::wiring::preferences_model;
use tessera_config::load_config;
use tessera_ui::preferences::{PreferencesChange, RuleSource};

#[test]
fn a_floating_rule_switch_persists_and_rehydrates() {
    let mut fx = fixture("floating:\n  - Calculator\n  - id: Mail\n    future-option: keep\n");

    let source = RuleSource::Floating { index: 0 };
    apply_change(
        &mut fx.session,
        PreferencesChange::SetRuleEnabled {
            source,
            enabled: false,
        },
    )
    .unwrap();

    let yaml = std::fs::read_to_string(&fx.config).unwrap();
    assert!(yaml.contains("enabled: false"), "{yaml}");
    assert!(yaml.contains("future-option: keep"), "{yaml}");

    let restarted = reopen(&fx.config, &fx.shared);
    let model = preferences_model(&restarted);
    assert!(!model.floating.applications[0].enabled);
    assert!(model.floating.applications[1].enabled);

    apply_change(
        &mut fx.session,
        PreferencesChange::SetRuleEnabled {
            source,
            enabled: true,
        },
    )
    .unwrap();
    let yaml = std::fs::read_to_string(&fx.config).unwrap();
    assert!(
        !yaml.contains("enabled"),
        "an enabled rule writes no field: {yaml}"
    );
}

#[test]
fn a_workspace_assignment_switched_off_is_saved_and_restored() {
    let mut fx = fixture(
        "workspace-assignments:\n  - id: Browser\n    workspace: 1\n    future-option: keep\n",
    );
    apply_change(
        &mut fx.session,
        PreferencesChange::SetRuleEnabled {
            source: RuleSource::Assignment { index: 0 },
            enabled: false,
        },
    )
    .unwrap();

    let yaml = std::fs::read_to_string(&fx.config).unwrap();
    assert!(yaml.contains("enabled: false"), "{yaml}");
    assert!(yaml.contains("future-option: keep"), "{yaml}");
    let (config, _) = load_config(&fx.config).unwrap();
    assert!(!config.window_workspaces()[0].enabled);

    let restarted = reopen(&fx.config, &fx.shared);
    assert!(!preferences_model(&restarted).workspace_assignment_rows[0].enabled);
}

#[test]
fn switching_a_rule_that_does_not_exist_is_refused() {
    let mut fx = fixture("floating:\n  - Calculator\n");
    assert!(
        apply_change(
            &mut fx.session,
            PreferencesChange::SetRuleEnabled {
                source: RuleSource::Floating { index: 7 },
                enabled: false,
            },
        )
        .is_err()
    );
}
