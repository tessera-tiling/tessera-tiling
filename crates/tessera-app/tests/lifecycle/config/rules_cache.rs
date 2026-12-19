// SPDX-License-Identifier: GPL-3.0-or-later
//! The window rules the observation applies are cached per configuration. A
//! floating-rule edit made while the session runs must reach the very next
//! observation, through each path that edits the rules.

#[allow(unused_imports)]
use crate::config::common;

use tessera_app::wiring::{App, preferences_model};
use tessera_backend::{BackendEvent, WindowId, WindowMetadata};
use tessera_core::rules::literal_class_pattern;
use tessera_ui::preferences::{PreferencesChange, floating_rule_fields};

use common::{CONFIG, Fixture, apply_change, fixture};

fn window() -> WindowId {
    WindowId::new(1)
}

/// Gives window 1 the class `Gimp` and the title `Canvas`.
fn name_window(fx: &Fixture) {
    fx.shared.metadata.lock().unwrap().insert(
        window(),
        WindowMetadata {
            title: "Canvas".into(),
            instance: "gimp".into(),
            class: "Gimp".into(),
            ..WindowMetadata::default()
        },
    );
}

/// Observes the windows once more and reports whether window 1 floats.
fn floats_after_observation(fx: &mut Fixture) -> bool {
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(window()));
    fx.tick();
    fx.session.state().window(window()).unwrap().is_floating()
}

/// Adds a floating rule for the application `Gimp`, the way the editor does.
fn float_gimp(session: &mut App) {
    let mut model = preferences_model(session);
    model
        .floating
        .add_application(literal_class_pattern("Gimp"));
    let rules = floating_rule_fields(
        &model.floating,
        (
            model.floating.float_small_windows,
            model.floating.small_window_threshold,
        ),
    );
    apply_change(session, PreferencesChange::SetRules(rules)).unwrap();
}

#[test]
fn a_rule_added_while_running_applies_on_the_next_observation() {
    let mut fx = fixture(CONFIG);
    name_window(&fx);
    assert!(!floats_after_observation(&mut fx));

    float_gimp(&mut fx.session);

    assert!(floats_after_observation(&mut fx));
}

#[test]
fn a_rule_removed_while_running_stops_applying_on_the_next_observation() {
    let mut fx = fixture(CONFIG);
    name_window(&fx);
    float_gimp(&mut fx.session);
    assert!(floats_after_observation(&mut fx));

    apply_change(
        &mut fx.session,
        PreferencesChange::RemoveFloatingRule { index: 0 },
    )
    .unwrap();

    assert!(!floats_after_observation(&mut fx));
}

#[test]
fn a_rule_restored_while_running_applies_on_the_next_observation() {
    let mut fx = fixture(CONFIG);
    name_window(&fx);
    float_gimp(&mut fx.session);
    let removed = fx
        .session
        .config()
        .clone()
        .remove_floating_rule(0)
        .expect("the rule must be removable");
    apply_change(
        &mut fx.session,
        PreferencesChange::RemoveFloatingRule { index: 0 },
    )
    .unwrap();
    assert!(!floats_after_observation(&mut fx));

    apply_change(
        &mut fx.session,
        PreferencesChange::RestoreFloatingRule { removed },
    )
    .unwrap();

    assert!(floats_after_observation(&mut fx));
}

#[test]
fn retitled_rule_applies_on_the_next_observation() {
    let mut fx = fixture(CONFIG);
    name_window(&fx);
    float_gimp(&mut fx.session);
    assert!(floats_after_observation(&mut fx));

    apply_change(
        &mut fx.session,
        PreferencesChange::SetFloatingRuleTitles {
            index: 0,
            titles: vec!["Other".into()],
        },
    )
    .unwrap();

    assert!(!floats_after_observation(&mut fx));
}

#[test]
fn title_change_matching_floating_rule_triggers_relayout_and_retiles_survivor_same_tick() {
    // Window 1 (Gimp) has a title-specific float rule.
    // Window 2 (Editor) tiles alongside Window 1 on Screen A.
    // When Window 1's title changes to match the rule and only WindowMetadataChanged arrives,
    // the survivor (Window 2) MUST be re-tiled to take over the freed workspace area in the same tick!
    let config =
        "layouts:\n  - tall\nfloating:\n  - id: Gimp\n    window-titles: [SpecialCanvas]\n";
    let mut fx = fixture(config);
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(1),
        WindowMetadata {
            title: "Normal Canvas".into(),
            instance: "gimp".into(),
            class: "Gimp".into(),
            ..WindowMetadata::default()
        },
    );
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(2),
        WindowMetadata {
            title: "Document".into(),
            instance: "editor".into(),
            class: "Editor".into(),
            ..WindowMetadata::default()
        },
    );
    // Initial tick tiles both windows
    fx.tick();
    assert!(
        !fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .is_floating()
    );
    assert!(
        !fx.session
            .state()
            .window(WindowId::new(2))
            .unwrap()
            .is_floating()
    );
    fx.shared.take();

    // Change title to match the rule: ONLY WindowMetadataChanged is pushed
    fx.shared
        .metadata
        .lock()
        .unwrap()
        .get_mut(&WindowId::new(1))
        .unwrap()
        .title = "SpecialCanvas".into();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowMetadataChanged(WindowId::new(1)));

    fx.tick();

    // Window 1 must now be floating
    assert!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .is_floating()
    );
    let output_frame = fx.session.state().outputs[0]
        .frame
        .expect("the fixture reports output geometry");
    assert_eq!(common::requested_frame(&fx, 2), output_frame);
}
