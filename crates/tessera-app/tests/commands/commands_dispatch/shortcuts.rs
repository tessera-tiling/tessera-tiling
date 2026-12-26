// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn vanished_window_in_apply_frames_does_not_skip_later_placements() {
    // Four windows share output A, so the layout change gives each a new
    // frame: an unchanged frame order would not be sent again.
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, off_plan_frame()));
    for window in &mut inventory.windows {
        window.frame = off_plan_frame();
        window.client = window.frame;
        window.output = Some(SCREEN_A);
    }
    let mut fx = fixture_with(CONFIG, Some(inventory));
    *fx.shared.faults.fail_geometry_window.lock().unwrap() = Some(WindowId::new(2));

    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();

    let log = fx.shared.take();
    assert!(log.iter().any(|entry| entry.starts_with("geometry:1:")));
    assert!(log.iter().any(|entry| entry.starts_with("geometry:3:")));
}

/// A window that refuses its frame (hung, elevated) is that window's problem:
/// the other placements are sent, the tick does not fail (so it never feeds
/// the backend failure streak), the refusal is reported, and the refused
/// frame is never recorded as applied.
#[test]
fn a_window_that_denies_its_frame_does_not_fail_the_tick() {
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, off_plan_frame()));
    for window in &mut inventory.windows {
        window.frame = off_plan_frame();
        window.client = window.frame;
        window.output = Some(SCREEN_A);
    }
    let mut fx = fixture_with(CONFIG, Some(inventory));
    *fx.shared.faults.deny_geometry_window.lock().unwrap() = Some(WindowId::new(2));
    fx.shared.take();
    fx.session.drain_feedback();

    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    let mut feedback = fx.session.drain_feedback();
    for _ in 0..3 {
        let handled = fx.session.handle(Input::Tick);
        handled.result.unwrap();
        feedback.extend(handled.feedback);
    }

    let log = fx.shared.take();
    assert!(
        log.iter().any(|entry| entry == "geometry-denied:2"),
        "{log:?}"
    );
    assert!(log.iter().any(|entry| entry.starts_with("geometry:1:")));
    assert!(log.iter().any(|entry| entry.starts_with("geometry:3:")));
    assert!(
        !log.iter().any(|entry| entry.starts_with("geometry:2:")),
        "a denied frame is not an applied one: {log:?}"
    );
    assert!(!feedback.is_empty(), "the refusal must be reported");
}

#[test]
fn backend_connection_failure_during_frame_application_remains_fatal() {
    let mut fx = fixture_off_plan(CONFIG);
    *fx.shared.faults.fail_geometry_connection.lock().unwrap() = true;

    let error = fx
        .handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
            tessera_core::layout::LayoutId::Wide,
        )))
        .map(drop)
        .unwrap_err();

    assert_eq!(error.message_id(), message_ids::OPERATION_REQUEST_FAILED);
    assert!(error.detail().unwrap().contains("mock connection lost"));

    *fx.shared.faults.fail_geometry_connection.lock().unwrap() = false;
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Tall,
    )))
    .map(drop)
    .unwrap();
    let retry_log = fx.shared.take();
    assert!(
        retry_log
            .iter()
            .any(|entry| entry.starts_with("geometry:1:"))
    );
    assert!(
        retry_log
            .iter()
            .any(|entry| entry.starts_with("geometry:2:"))
    );
}

#[test]
fn swapped_tiling_order_survives_reobservation_restack_and_intermediate_removal() {
    let mut inventory = snapshot();
    inventory.windows[2].output = Some(SCREEN_A);
    inventory
        .windows
        .push(window(4, SCREEN_A, rect(750, 0, 250, 800)));
    let mut fx = fixture_with(CONFIG, Some(inventory));
    // The windows take their frames: one that kept its height would not fit the stack.
    *fx.shared.apply_frames.lock().unwrap() = true;
    let edit = |shared: &Shared, change: fn(&mut Vec<tessera_backend::WindowInfo>)| {
        change(&mut shared.inventory.lock().unwrap().as_mut().unwrap().windows);
    };
    let order = |session: &App| {
        let state = session.state();
        state
            .area_members(state.workspace, state.ordered_outputs()[0])
            .into_iter()
            .map(WindowId::raw)
            .collect::<Vec<_>>()
    };
    assert_eq!(order(&fx.session), vec![1, 2, 3, 4]);
    fx.handle(tessera_app::wiring::Input::Command(Command::SwapWindows {
        left: WindowId::new(1),
        right: WindowId::new(3),
    }))
    .map(drop)
    .unwrap();
    assert_eq!(order(&fx.session), vec![3, 2, 1, 4]);

    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(1)));
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(order(&fx.session), vec![3, 2, 1, 4]);

    edit(&fx.shared, |windows| windows.reverse());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(1)));
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(order(&fx.session), vec![3, 2, 1, 4]);

    edit(&fx.shared, |windows| {
        windows.retain(|w| w.window != WindowId::new(2));
    });
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(WindowId::new(2)));
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(order(&fx.session), vec![3, 1, 4]);
}

#[test]
fn configured_shortcut_override_and_disabled_binding_are_applied() {
    let mut fx = fixture(
        "layouts:\n  - tall\n  - wide\nmod1: [control, shift]\ncycle-layout: {mod: mod1, key: q}\ntoggle-float: false\n",
    );

    let collisions = start_shortcuts(&mut fx.session).unwrap();
    assert!(collisions.is_empty());
    let registered = fx.shared.shortcut_registrations.lock().unwrap();
    let registered = registered.last().unwrap();
    assert!(registered.contains(&KeyBinding {
        chord: KeyChord {
            key: "q".into(),
            modifiers: Modifiers {
                control: true,
                shift: true,
                ..Modifiers::NONE
            },
        },
        action: ShortcutAction::CycleLayoutForward,
    }));
    assert!(
        !registered
            .iter()
            .any(|binding| binding.action == ShortcutAction::ToggleFloat)
    );
}

#[test]
fn preference_shortcut_updates_yaml_and_regrabs_without_dropping_extensions() {
    let mut fx = fixture(
        "layouts:\n  - tall\n  - wide\nfuture-setting: keep-me\ncycle-layout: {mod: mod1, key: space, vendor-field: preserve-me}\nfocus-cw: {mod: mod2, key: j, vendor-field: keep-too}\n",
    );

    apply_change(
        &mut fx.session,
        PreferencesChange::SetShortcut {
            shortcut: UiShortcutAction::CycleLayoutForward,
            accelerator: "<Control><Shift>q".into(),
        },
    )
    .unwrap();

    let configured_bindings = fx.session.config().bindings().unwrap();
    let binding = match &configured_bindings.commands["cycle-layout"] {
        tessera_settings::shortcuts::CommandBinding::Key(binding) => binding,
        tessera_settings::shortcuts::CommandBinding::Disabled => {
            panic!("shortcut should be enabled")
        }
    };
    assert_eq!(binding.key, "q");
    assert!(fx.session.config().extra.contains_key("future-setting"));

    let saved = std::fs::read_to_string(&fx.config).unwrap();
    assert!(saved.contains("future-setting: keep-me"));
    assert!(saved.contains("vendor-field: preserve-me"));
    assert!(saved.contains("vendor-field: keep-too"));

    let registered = fx.shared.shortcut_registrations.lock().unwrap();
    let bindings = registered.last().unwrap();
    assert!(bindings.iter().any(|binding| {
        binding.action == ShortcutAction::CycleLayoutForward
            && binding.chord.key == "q"
            && binding.chord.modifiers.control
            && binding.chord.modifiers.shift
    }));
}

#[test]
fn empty_preference_shortcut_disables_only_that_action_and_regrabs() {
    let mut fx = fixture(CONFIG);

    apply_change(
        &mut fx.session,
        PreferencesChange::SetShortcut {
            shortcut: UiShortcutAction::FloatFocused,
            accelerator: String::new(),
        },
    )
    .unwrap();

    assert!(matches!(
        fx.session.config().bindings().unwrap().commands["toggle-float"],
        tessera_settings::shortcuts::CommandBinding::Disabled
    ));
    let registered = fx.shared.shortcut_registrations.lock().unwrap();
    let bindings = registered.last().unwrap();
    assert!(
        !bindings
            .iter()
            .any(|binding| binding.action == ShortcutAction::ToggleFloat)
    );
    assert!(
        bindings
            .iter()
            .any(|binding| binding.action == ShortcutAction::CycleLayoutForward)
    );
}

#[test]
fn failed_shortcut_regrab_restores_persisted_config_and_old_live_bindings() {
    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    let original = fx.shared.shortcut_registrations.lock().unwrap()[0].clone();
    *fx.shared.faults.fail_shortcut_register_once.lock().unwrap() = true;

    let error = apply_change(
        &mut fx.session,
        PreferencesChange::SetShortcut {
            shortcut: UiShortcutAction::CycleLayoutForward,
            accelerator: "<Control><Shift>q".into(),
        },
    )
    .unwrap_err();

    assert_eq!(error.message_id(), message_ids::OPERATION_REQUEST_FAILED);
    assert!(matches!(
        fx.session.config().bindings().unwrap().commands["cycle-layout"],
        tessera_settings::shortcuts::CommandBinding::Key(ref binding) if binding.key == "space"
    ));
    assert!(matches!(
        tessera_config::load_config(&fx.config)
            .unwrap()
            .0
            .bindings()
            .unwrap()
            .commands["cycle-layout"],
        tessera_settings::shortcuts::CommandBinding::Key(ref binding) if binding.key == "space"
    ));
    assert_eq!(
        fx.shared
            .shortcut_registrations
            .lock()
            .unwrap()
            .last()
            .unwrap(),
        &original
    );
}

#[test]
fn all_six_ui_actions_convert_to_bindings_and_persist_transactionally() {
    let mut fx = fixture(CONFIG);

    // Each action takes its own chord: a chord already assigned to another
    // command is refused before it is saved.
    let actions = [
        (UiShortcutAction::CycleLayoutForward, "cycle-layout", "p"),
        (
            UiShortcutAction::CycleLayoutBackward,
            "cycle-layout-backward",
            "o",
        ),
        (UiShortcutAction::TileFocused, "toggle-tiling", "u"),
        (UiShortcutAction::FloatFocused, "toggle-float", "i"),
        (UiShortcutAction::FocusMain, "focus-main", "y"),
        (UiShortcutAction::SwapFocused, "swap-cw", "b"),
    ];

    for (action, command, key) in actions {
        apply_change(
            &mut fx.session,
            PreferencesChange::SetShortcut {
                shortcut: action,
                accelerator: format!("<Control><Alt>{key}"),
            },
        )
        .unwrap();

        let bindings = fx.session.config().bindings().unwrap();
        match &bindings.commands[command] {
            tessera_settings::shortcuts::CommandBinding::Key(binding) => {
                assert_eq!(binding.key, key, "key must match for {command}");
            }
            tessera_settings::shortcuts::CommandBinding::Disabled => {
                panic!("command {command} should be KeyBinding");
            }
        }

        // Verify disk persistence
        let reloaded = tessera_config::load_config(&fx.config).unwrap().0;
        let reloaded_bindings = reloaded.bindings().unwrap();
        match &reloaded_bindings.commands[command] {
            tessera_settings::shortcuts::CommandBinding::Key(binding) => {
                assert_eq!(binding.key, key, "reloaded key must match for {command}");
            }
            tessera_settings::shortcuts::CommandBinding::Disabled => {
                panic!("reloaded command {command} should be KeyBinding");
            }
        }
    }
}

#[test]
fn order_independent_modifiers_match_existing_mod_groups() {
    let mut fx = fixture(CONFIG);

    // mod1 default is [option, shift]
    apply_change(
        &mut fx.session,
        PreferencesChange::SetShortcut {
            shortcut: UiShortcutAction::FocusMain,
            accelerator: "<Shift><Alt>y".into(),
        },
    )
    .unwrap();

    let bindings = fx.session.config().bindings().unwrap();
    match &bindings.commands["focus-main"] {
        tessera_settings::shortcuts::CommandBinding::Key(binding) => {
            assert_eq!(binding.modifier, "mod1");
            assert_eq!(binding.key, "y");
        }
        _ => panic!("expected KeyBinding"),
    }
}

#[test]
fn invalid_accelerators_are_refused_with_preferences_change_error() {
    let mut fx = fixture(CONFIG);

    let invalid_cases = [
        "no-modifiers-key",
        "<BogusModifier>a",
        "<Control><Alt>",
        "<Control><Alt>invalid_key_name",
        "<Control><Alt>a extra",
        "<Control><Control>a",
    ];

    for case in invalid_cases {
        let err = apply_change(
            &mut fx.session,
            PreferencesChange::SetShortcut {
                shortcut: UiShortcutAction::FocusMain,
                accelerator: case.into(),
            },
        )
        .unwrap_err();

        assert_eq!(
            err.message_id(),
            message_ids::PREFERENCES_CHANGE,
            "expected PREFERENCES_CHANGE for {case}"
        );
        let localizer = tessera_i18n::Localizer::with_locale("en");
        assert_eq!(
            err.render_cause(&localizer),
            Some(localizer.text("error-config-shortcut-accelerator-invalid")),
            "cause for {case}"
        );
    }
}

/// With `mod3` and `mod4` both defined and each used by another command, no
/// group can represent a new chord; the accelerator must still be parsed first.
#[test]
fn shortcut_without_a_free_modifier_group_is_refused_after_parsing() {
    let mut fx = fixture(
        "layouts:\n  - tall\n  - wide\n\
         mod3:\n  - command\n\
         mod4:\n  - control\n  - command\n\
         focus-screen-1: {mod: mod3, key: a}\n\
         focus-screen-2: {mod: mod4, key: b}\n",
    );

    let err = apply_change(
        &mut fx.session,
        PreferencesChange::SetShortcut {
            shortcut: UiShortcutAction::FocusMain,
            accelerator: "<Super><Alt>x".into(),
        },
    )
    .unwrap_err();
    assert_eq!(err.message_id(), message_ids::PREFERENCES_CHANGE);
    let localizer = tessera_i18n::Localizer::with_locale("en");
    assert_eq!(
        err.render_cause(&localizer),
        Some(localizer.text("error-config-shortcut-no-free-modifier-group"))
    );

    let err = apply_change(
        &mut fx.session,
        PreferencesChange::SetShortcut {
            shortcut: UiShortcutAction::FocusMain,
            accelerator: "<Super><Alt>no-such-key".into(),
        },
    )
    .unwrap_err();
    assert_eq!(err.message_id(), message_ids::PREFERENCES_CHANGE);
    let localizer = tessera_i18n::Localizer::with_locale("en");
    assert_eq!(
        err.render_cause(&localizer),
        Some(localizer.text("error-config-shortcut-accelerator-invalid"))
    );
}

#[test]
fn a_shortcut_whose_save_failed_is_registered() {
    let mut fx = fixture(CONFIG);
    let original_config = fx.session.config().clone();
    let original_reg_count = fx.shared.shortcut_registrations.lock().unwrap().len();

    // Make config path unwriteable by creating a directory with its name
    std::fs::remove_file(&fx.config).unwrap();
    std::fs::create_dir(&fx.config).unwrap();

    let err = apply_change(
        &mut fx.session,
        PreferencesChange::SetShortcut {
            shortcut: UiShortcutAction::FocusMain,
            accelerator: "<Control><Alt>p".into(),
        },
    )
    .unwrap_err();

    assert_eq!(err.message_id(), message_ids::CONFIG_SAVE);
    assert!(fx.session.config() != &original_config);
    assert_eq!(
        fx.shared.shortcut_registrations.lock().unwrap().len(),
        original_reg_count + 1
    );

    std::fs::remove_dir(&fx.config).unwrap();
}

/// The shortcut went back, so no later save may try to write it or say that it failed. A window
/// limit that waits for its save is still written.
#[rstest::rstest]
#[case::nothing_else_waits(None)]
#[case::an_older_change_waits(Some(3))]
fn a_refused_shortcut_leaves_no_save_open(#[case] window_limit: Option<u32>) {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    block_saves(&fx.config);
    if let Some(limit) = window_limit {
        let change = PreferencesChange::SetWindowMaxCount(limit);
        let error = apply_change(&mut fx.session, change).unwrap_err();
        assert!(error.is_config_save(), "{error}");
    }
    let before = fx.session.config().clone();
    *fx.shared.faults.fail_shortcut_register_once.lock().unwrap() = true;

    let change = PreferencesChange::SetShortcut {
        shortcut: UiShortcutAction::FocusMain,
        accelerator: "<Control><Alt>p".into(),
    };
    let refused = apply_change(&mut fx.session, change).unwrap_err();

    assert!(!refused.is_config_save(), "{refused}");
    assert_eq!(fx.session.config(), &before);
    clock.advance(Duration::from_secs(60));
    if window_limit.is_some() {
        std::fs::remove_dir(&fx.config).unwrap();
        std::fs::write(&fx.config, CONFIG).unwrap();
    }
    let ticked = fx.session.handle(Input::Tick);
    ticked.result.unwrap();
    let told: Vec<_> = ticked.feedback.into_iter().map(|told| told.text).collect();
    assert_eq!(told, Vec::<String>::new());
    if let Some(limit) = window_limit {
        let saved = tessera_config::load_config(&fx.config).unwrap().0;
        assert_eq!(saved.window_max_count, limit);
    }
}

#[test]
fn explicit_disabled_actions_with_whitespace_are_supported() {
    let mut fx = fixture(CONFIG);

    apply_change(
        &mut fx.session,
        PreferencesChange::SetShortcut {
            shortcut: UiShortcutAction::FocusMain,
            accelerator: "   \t  ".into(),
        },
    )
    .unwrap();

    let bindings = fx.session.config().bindings().unwrap();
    assert_eq!(
        bindings.commands["focus-main"],
        tessera_settings::shortcuts::CommandBinding::Disabled
    );
}

#[test]
fn modifier_group_exhaustion_is_refused_without_mutating_config() {
    // Config with all 4 modifier groups mod1..mod4 allocated to different modifier combinations
    let yaml = r#"layouts:
  - tall
mod1:
  - option
  - shift
mod2:
  - option
  - shift
  - control
mod3:
  - option
  - control
mod4:
  - shift
  - control
command1: {mod: mod3, key: a}
command2: {mod: mod4, key: b}
"#;
    let mut fx = fixture(yaml);
    let before_config = fx.session.config().clone();

    // Request a 5th unique combination: Super (command) alone
    let err = apply_change(
        &mut fx.session,
        PreferencesChange::SetShortcut {
            shortcut: UiShortcutAction::FocusMain,
            accelerator: "<Super>k".into(),
        },
    )
    .unwrap_err();

    assert_eq!(err.message_id(), message_ids::PREFERENCES_CHANGE);
    assert_eq!(fx.session.config(), &before_config);
}

#[test]
fn keyboard_layout_change_registers_configured_shortcuts_again() {
    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    let previous_count = fx.shared.shortcut_registrations.lock().unwrap().len();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::KeyboardLayoutChanged);

    assert!(matches!(
        fx.session.handle(Input::Tick).result,
        Ok(Reply::Ticked {
            inventory_failure: None
        })
    ));
    // The adapter's `register` releases the old grabs itself; the session
    // asks for no separate release.
    assert!(
        !fx.shared
            .take()
            .contains(&"shortcuts:unregister".to_owned())
    );
    assert_eq!(
        fx.shared.shortcut_registrations.lock().unwrap().len(),
        previous_count + 1
    );
}

#[test]
fn a_failing_reregister_after_a_layout_change_keeps_the_old_shortcuts() {
    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    fx.shared.take();
    // The adapter cannot read the new keymap or the XFCE inventory: its
    // register fails before it touches the grabs Tessera holds.
    *fx.shared.faults.fail_shortcut_register.lock().unwrap() = true;
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::KeyboardLayoutChanged);

    // A failed re-registration does not fail the tick; geometry continues.
    let handled = fx.session.handle(Input::Tick);
    assert!(
        handled.result.is_ok(),
        "tick must succeed despite reregister failure"
    );
    let expected_warning = fx
        .session
        .localizer()
        .text("log-warning-events-shortcut-reregister-failed");
    assert!(
        handled.feedback.contains(&failure(&expected_warning)),
        "handled feedback must report the shortcut reregistration failure to HUD ({expected_warning}): {:?}",
        handled.feedback
    );
    assert!(
        !fx.shared
            .take()
            .contains(&"shortcuts:unregister".to_owned()),
        "the shortcuts in force are not released before the new ones exist"
    );
}

fn failure(text: &str) -> tessera_ui::hud::HudNotice {
    tessera_ui::hud::HudNotice::told(
        tessera_ui::toolkit::component::Level::Failure,
        text.to_owned(),
    )
}

#[test]
fn asynchronous_reregistration_failure_is_reported_on_an_empty_tick() {
    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    *fx.shared.faults.shortcut_poll_failure.lock().unwrap() = true;
    let expected = fx
        .session
        .localizer()
        .text("log-warning-events-shortcut-reregister-failed");
    let handled = fx.session.handle(Input::Tick);
    assert!(handled.result.is_ok());
    assert!(handled.feedback.contains(&failure(&expected)));
    let model = tessera_app::wiring::preferences_model(&fx.session);
    assert_eq!(
        model.shortcuts.registration,
        tessera_ui::preferences::ShortcutRegistration::NotRegistered
    );
}

#[test]
fn the_model_tells_whether_the_shortcuts_were_registered() {
    use tessera_ui::preferences::ShortcutRegistration;

    let mut fx = fixture(CONFIG);
    assert_eq!(
        tessera_app::wiring::preferences_model(&fx.session)
            .shortcuts
            .registration,
        ShortcutRegistration::NotRegistered,
        "nothing was registered yet, so no conflict is known"
    );

    start_shortcuts(&mut fx.session).unwrap();
    let model = tessera_app::wiring::preferences_model(&fx.session);
    assert_eq!(
        model.shortcuts.registration,
        ShortcutRegistration::Registered
    );
    assert!(model.shortcuts.collisions.is_empty());

    *fx.shared.faults.fail_shortcut_register.lock().unwrap() = true;
    start_shortcuts(&mut fx.session).unwrap_err();
    let model = tessera_app::wiring::preferences_model(&fx.session);
    assert_eq!(
        model.shortcuts.registration,
        ShortcutRegistration::NotRegistered,
        "a failed registration is not 'no collisions'"
    );
    assert!(model.shortcuts.collisions.is_empty());
}

#[test]
fn a_layout_change_refreshes_the_registration_the_model_reports() {
    use tessera_ui::preferences::ShortcutRegistration;

    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .shortcuts
            .collisions
            .is_empty()
    );

    // The new keymap makes a key collide: the model shows it.
    *fx.shared.faults.shortcut_collision.lock().unwrap() = true;
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::KeyboardLayoutChanged);
    fx.session.handle(Input::Tick).result.unwrap();
    let model = tessera_app::wiring::preferences_model(&fx.session);
    assert_eq!(
        model.shortcuts.registration,
        ShortcutRegistration::Registered
    );
    assert_eq!(model.shortcuts.collisions.len(), 1);

    // A re-registration that fails updates the model to NotRegistered and clears collisions.
    *fx.shared.faults.fail_shortcut_register.lock().unwrap() = true;
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::KeyboardLayoutChanged);
    let result = fx.session.handle(Input::Tick).result;
    assert!(
        result.is_ok(),
        "tick must succeed despite reregister failure"
    );
    let model = tessera_app::wiring::preferences_model(&fx.session);
    assert_eq!(
        model.shortcuts.registration,
        ShortcutRegistration::NotRegistered
    );
    assert!(model.shortcuts.collisions.is_empty());
}

#[test]
fn shortcut_collisions_are_returned_and_registration_failures_are_errors() {
    let mut fx = fixture(CONFIG);
    *fx.shared.faults.shortcut_collision.lock().unwrap() = true;
    let collisions = start_shortcuts(&mut fx.session).unwrap();
    assert_eq!(collisions.len(), 1);
    assert!(matches!(collisions[0].owner, BindingOwner::Occupied { .. }));

    *fx.shared.faults.fail_shortcut_register.lock().unwrap() = true;
    let error = start_shortcuts(&mut fx.session).unwrap_err();
    assert_eq!(error.message_id(), message_ids::OPERATION_REQUEST_FAILED);
    assert!(
        error
            .detail()
            .unwrap()
            .contains("mock registration failure")
    );

    // A registration failure during a tick (layout change) is logged as a
    // warning, not returned as a tick failure.
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::KeyboardLayoutChanged);
    let tick_result = fx.session.handle(Input::Tick).result;
    assert!(
        tick_result.is_ok(),
        "tick must succeed and not fail when reregister fails"
    );
}
#[test]
fn every_registered_action_dispatches_without_breaking_the_session() {
    let ids = tessera_core::actions::action_ids();
    assert_eq!(
        ids,
        [
            "cycle-layout",
            "cycle-layout-backward",
            "select-tall-layout",
            "select-wide-layout",
            "select-maximized-layout",
            "select-column-layout",
            "shrink-main",
            "expand-main",
            "increase-main",
            "decrease-main",
            "focus-cw",
            "focus-ccw",
            "swap-cw",
            "swap-ccw",
            "focus-main",
            "swap-main",
            "focus-screen-cw",
            "focus-screen-ccw",
            "swap-screen-cw",
            "swap-screen-ccw",
            "throw-space-left",
            "throw-space-right",
            "toggle-float",
            "toggle-sticky",
            "toggle-tiling",
            "enable-tiling",
            "disable-tiling",
            "reevaluate-windows",
            "show-shortcuts",
            "restore-window-positions",
            "display-current-layout",
            "toggle-focus-follows-mouse",
            "toggle-new-windows-to-main",
            "relaunch-controller",
            "increase-window-max-count",
            "decrease-window-max-count",
            "toggle-zoom-focused",
            "assign-scratchpad",
            "toggle-scratchpad",
            "focus-left",
            "focus-right",
            "focus-up",
            "focus-down",
            "swap-left",
            "swap-right",
            "swap-up",
            "swap-down",
            "focus-previous-window",
            "select-previous-workspace",
            "toggle-presentation-mode",
            "equalize-splits",
            "flip-bsp-split",
            "focus-mru-back",
            "focus-next-same-app",
            "focus-prev-same-app",
            "save-focused-window-rule",
            "command1",
            "command2",
            "command3",
            "command4",
            "focus-screen-1",
            "throw-screen-1",
            "swap-screen-1",
            "focus-screen-2",
            "throw-screen-2",
            "swap-screen-2",
            "focus-screen-3",
            "throw-screen-3",
            "swap-screen-3",
            "focus-screen-4",
            "throw-screen-4",
            "swap-screen-4",
            "focus-screen-5",
            "throw-screen-5",
            "swap-screen-5",
            "throw-space-1",
            "throw-space-2",
            "throw-space-3",
            "throw-space-4",
            "throw-space-5",
            "throw-space-6",
            "throw-space-7",
            "throw-space-8",
            "throw-space-9",
            "throw-space-10",
            "throw-space-11",
            "throw-space-12",
            "throw-space-13",
            "throw-space-14",
            "throw-space-15",
            "throw-space-16",
        ]
    );

    for id in ids {
        let mut fx = fixture(CONFIG);
        let command = tessera_core::actions::action_command(&id)
            .unwrap_or_else(|| panic!("registry id `{id}` has no command"));

        match fx
            .handle(tessera_app::wiring::Input::Command(command))
            .map(drop)
        {
            Ok(()) => {}
            // Typed refusals (a command with nothing to act on, a facet the
            // backend lacks) are allowed; panics and untyped errors are not.
            Err(error) => assert!(
                error
                    .message_id()
                    .as_str()
                    .starts_with("error-app-command-")
                    || [
                        message_ids::BACKEND_RUNTIME,
                        message_ids::BACKEND_UNSUPPORTED,
                        message_ids::PLATFORM_UNSUPPORTED,
                    ]
                    .contains(&error.message_id()),
                "`{id}` failed with {error}"
            ),
        }
        // The session is still usable afterwards.
        fx.session
            .handle(Input::Action("display-current-layout".into()))
            .result
            .unwrap();
    }
}

#[test]
fn every_registered_action_id_is_a_shortcut_action_that_reaches_the_same_command() {
    for id in tessera_core::actions::action_ids() {
        let action = ShortcutAction::from_key(&id)
            .unwrap_or_else(|| panic!("registry id `{id}` can never fire from a chord"));
        // The backend event travels as `action.as_str()`; it must decode to the
        // same core command as the id the user configured.
        assert_eq!(
            tessera_core::actions::action_command(&action.as_str()),
            tessera_core::actions::action_command(&id),
            "`{id}` fires a different command from its chord"
        );
    }
}

#[test]
fn default_chords_for_the_eight_formerly_dead_actions_are_grabbed_and_fire() {
    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    let grabbed: Vec<ShortcutAction> = fx
        .shared
        .shortcut_registrations
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .iter()
        .map(|binding| binding.action)
        .collect();
    for action in [
        ShortcutAction::ToggleTiling,
        ShortcutAction::ReevaluateWindows,
        ShortcutAction::ShowShortcuts,
        ShortcutAction::ToggleFocusFollowsMouse,
        ShortcutAction::SelectLayout(tessera_core::layout::LayoutId::Tall),
        ShortcutAction::SelectLayout(tessera_core::layout::LayoutId::Wide),
        ShortcutAction::SelectLayout(tessera_core::layout::LayoutId::Maximized),
        ShortcutAction::SelectLayout(tessera_core::layout::LayoutId::Column),
    ] {
        assert!(
            grabbed.contains(&action),
            "{action:?} is configured by default but was never registered"
        );
    }
    assert!(grabbed.contains(&ShortcutAction::RelaunchController));

    // Firing the chord executes the action instead of discarding it.
    let fire = |fx: &mut Fixture, action| {
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::ShortcutTriggered(action));
        fx.session.handle(Input::Tick).result.unwrap();
    };

    assert!(!fx.session.state().policy.focus_follows_mouse);
    fire(&mut fx, ShortcutAction::ToggleFocusFollowsMouse);
    assert!(fx.session.state().policy.focus_follows_mouse);

    assert!(fx.session.state().policy.tiling_enabled);
    fire(&mut fx, ShortcutAction::ToggleTiling);
    assert!(!fx.session.state().policy.tiling_enabled);

    fire(
        &mut fx,
        ShortcutAction::SelectLayout(tessera_core::layout::LayoutId::Column),
    );
    assert_eq!(
        fx.session.state().effective(None).layout(),
        tessera_core::layout::LayoutId::Column
    );

    assert!(!fx.session.relaunch_requested());
    fire(&mut fx, ShortcutAction::RelaunchController);
    assert!(fx.session.relaunch_requested());
}

#[test]
fn unknown_actions_are_refused_as_usage_errors() {
    let mut fx = fixture(CONFIG);
    let error = fx
        .session
        .handle(Input::Action("no-such-action".into()))
        .result
        .unwrap_err();
    assert_eq!(error.message_id(), message_ids::USAGE);
    assert_eq!(error.detail(), Some("no-such-action"));
}

/// An extension backend loses its hotkey facet while its script is gone (a KWin script reload):
/// a chord recorded meanwhile is saved, not refused, the model says the integration is
/// disconnected, and the validated snapshot after the reconnect grabs every binding again,
/// the new chord included.
#[test]
fn a_shortcut_saved_while_the_integration_is_gone_is_registered_when_it_comes_back() {
    reconnect_edit(true);
}

#[test]
fn reconnect_edit_survives_a_visible_but_unsupported_facet() {
    reconnect_edit(false);
}

fn reconnect_edit(hidden: bool) {
    use tessera_ui::preferences::ShortcutRegistration;

    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    *fx.shared.faults.hide_hotkeys.lock().unwrap() = hidden;
    *fx.shared.faults.unsupported_hotkeys.lock().unwrap() = true;
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::SessionInvalidated {
            epoch: tessera_core::SessionEpoch::initial(),
            reason: tessera_backend::SessionInvalidation::IntegrationLost,
        });
    fx.session.handle(Input::Tick).result.unwrap();
    let registrations = fx.shared.shortcut_registrations.lock().unwrap().len();

    apply_change(
        &mut fx.session,
        PreferencesChange::SetShortcut {
            shortcut: UiShortcutAction::CycleLayoutForward,
            accelerator: "<Control><Shift>q".into(),
        },
    )
    .expect("a chord recorded while the integration is gone is saved");
    let saved = std::fs::read_to_string(&fx.config).unwrap();
    assert!(saved.contains("key: q"), "{saved}");
    assert_eq!(
        tessera_app::wiring::preferences_model(&fx.session)
            .shortcuts
            .registration,
        ShortcutRegistration::Disconnected
    );
    assert_eq!(
        fx.shared.shortcut_registrations.lock().unwrap().len(),
        registrations,
        "nothing can be grabbed while the integration is gone"
    );

    *fx.shared.faults.hide_hotkeys.lock().unwrap() = false;
    *fx.shared.faults.unsupported_hotkeys.lock().unwrap() = false;
    *fx.shared.faults.shortcut_collision.lock().unwrap() = true;
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::SnapshotReady {
            epoch: tessera_core::SessionEpoch::initial(),
            sequence: 1,
        });
    fx.session.handle(Input::Tick).result.unwrap();

    let model = tessera_app::wiring::preferences_model(&fx.session);
    assert_eq!(model.shortcuts.collisions.len(), 1);
    fx.session.handle(Input::Tick).result.unwrap();
    let registered = fx.shared.shortcut_registrations.lock().unwrap();
    assert_eq!(registered.len(), registrations + 1, "registered again once");
    assert!(registered.last().unwrap().iter().any(|binding| {
        binding.action == ShortcutAction::CycleLayoutForward && binding.chord.key == "q"
    }));
    drop(registered);
    assert_eq!(
        tessera_app::wiring::preferences_model(&fx.session)
            .shortcuts
            .registration,
        ShortcutRegistration::Registered
    );
}

#[test]
fn an_edit_after_a_reopened_backend_is_registered() {
    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    for reason in [
        tessera_backend::SessionInvalidation::IntegrationLost,
        tessera_backend::SessionInvalidation::PermissionGranted,
    ] {
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::SessionInvalidated {
                epoch: tessera_core::SessionEpoch::initial(),
                reason,
            });
        fx.session.handle(Input::Tick).result.unwrap();
    }
    fx.session.handle(Input::Tick).result.unwrap();
    let before = fx.shared.shortcut_registrations.lock().unwrap().len();
    assert_eq!(
        tessera_app::wiring::preferences_model(&fx.session)
            .shortcuts
            .registration,
        tessera_ui::preferences::ShortcutRegistration::Registered,
        "the reopened backend holds the grabs"
    );

    apply_change(
        &mut fx.session,
        PreferencesChange::SetShortcut {
            shortcut: UiShortcutAction::CycleLayoutForward,
            accelerator: "<Control><Shift>q".into(),
        },
    )
    .unwrap();
    fx.session.handle(Input::Tick).result.unwrap();

    assert_eq!(
        fx.shared.shortcut_registrations.lock().unwrap().len(),
        before + 1,
        "the edited chord is grabbed"
    );
}

#[test]
fn an_edit_is_saved_while_the_reopened_backend_waits_for_the_integration() {
    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    *fx.shared.faults.hide_hotkeys.lock().unwrap() = true;
    for reason in [
        tessera_backend::SessionInvalidation::IntegrationLost,
        tessera_backend::SessionInvalidation::PermissionGranted,
    ] {
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::SessionInvalidated {
                epoch: tessera_core::SessionEpoch::initial(),
                reason,
            });
        let _ = fx.session.handle(Input::Tick);
    }

    apply_change(
        &mut fx.session,
        PreferencesChange::SetShortcut {
            shortcut: UiShortcutAction::CycleLayoutForward,
            accelerator: "<Control><Shift>q".into(),
        },
    )
    .expect("the edit is saved for later");
}

#[test]
fn quit_releases_a_timed_out_registration_once_and_an_unsupported_one_never() {
    for (timeout, reason, releases) in [
        (true, "error-app-operation-confirmation-timeout", 1),
        (false, "error-app-backend-capability-unavailable", 0),
    ] {
        let mut fx = fixture(CONFIG);
        *fx.shared
            .faults
            .shortcut_confirmation_timeout
            .lock()
            .unwrap() = timeout;
        *fx.shared.faults.unsupported_hotkeys.lock().unwrap() = !timeout;
        let error = start_shortcuts(&mut fx.session).unwrap_err();
        assert_eq!(error.message_id().as_str(), reason);
        assert_eq!(
            fx.session.handle(Input::Shutdown).result,
            Ok(tessera_app::wiring::Reply::Applied)
        );
        assert_eq!(
            fx.shared
                .take()
                .iter()
                .filter(|entry| *entry == "shortcuts:unregister")
                .count(),
            releases,
            "{reason}"
        );
    }
}

#[test]
fn every_builtin_layout_shortcut_registers_shows_and_selects_its_layout() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::preferences::sections::describe_command_shortcuts;

    let localizer = tessera_i18n::Localizer::with_locale("en");
    for layout in LayoutId::ALL {
        let id = format!("select-{}-layout", layout.key());
        let initial = if layout == LayoutId::Tall {
            "wide"
        } else {
            "tall"
        };
        let mut fx = fixture(&format!(
            "layouts: [{initial}, {}]\nmod1: [control, shift]\n{id}: {{mod: mod1, key: q}}\n",
            layout.key()
        ));
        let (_, diagnostics) = tessera_config::load_config(&fx.config).unwrap();
        assert!(diagnostics.is_empty(), "{id}: {diagnostics:?}");
        start_shortcuts(&mut fx.session).unwrap();
        let action = fx
            .shared
            .shortcut_registrations
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .iter()
            .find(|binding| {
                binding.chord.key == "q"
                    && binding.chord.modifiers.control
                    && binding.chord.modifiers.shift
            })
            .unwrap_or_else(|| panic!("missing binding for {id}"))
            .action;
        assert_eq!(action.as_str(), id);
        let model = tessera_app::wiring::preferences_model(&fx.session);
        let rows = describe_command_shortcuts(&localizer, &model);
        let row = rows.iter().find(|row| row.command == id).unwrap();
        assert_eq!(row.accelerator, "<Control><Shift>q");
        let hint = tessera_ui::tray::TrayShortcut::parse(&row.accelerator).unwrap();
        assert!(
            tessera_app::wiring::tray_model(&fx.session)
                .layout_shortcuts
                .contains(&(layout, hint))
        );
        assert_ne!(fx.session.state().effective(None).layout(), layout);
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::ShortcutTriggered(action));
        fx.session.handle(Input::Tick).result.unwrap();
        assert_eq!(fx.session.state().effective(None).layout(), layout, "{id}");
    }
}

#[test]
fn unknown_layout_shortcut_names_the_setting_in_the_window_and_config_report() {
    let key = "select-missing-layout";
    let fx = fixture(&format!("{key}: {{mod: mod1, key: q}}\n"));
    let summary = tessera_app::wiring::preferences_model(&fx.session)
        .debug
        .diagnostic_summary
        .unwrap();
    for locale in tessera_i18n::shipped_locales() {
        let localizer = tessera_i18n::Localizer::with_locale(locale);
        assert!(
            summary
                .config_warnings
                .iter()
                .any(|row| tessera_ui::preferences::diagnostic_text(row, &localizer).contains(key)),
            "{locale}"
        );
    }
    for json in [false, true] {
        let mut report = Vec::new();
        tessera_app::cli::config_cli::run_doctor_at(&fx.config, json, &mut report).unwrap();
        let report = String::from_utf8(report).unwrap();
        assert!(
            report.contains(key) && report.contains("error-config-unknown-layout-shortcut"),
            "{report}"
        );
    }
}
