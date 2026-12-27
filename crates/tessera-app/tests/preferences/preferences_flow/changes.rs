// SPDX-License-Identifier: GPL-3.0-or-later
//! Preference changes the session accepts or refuses, and what each one
//! leaves in memory, on disk and in the windows.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use super::{common, create_test_session, load_headless_session};
use common::{Silent, apply_change};
use tessera_app::message_ids;
use tessera_app::wiring::{
    Announcement, App, Input, Reply, preferences_model, preferences_on_change,
};
use tessera_backend::WindowId;
use tessera_core::layout::LayoutId;
use tessera_core::model::{ArrangementMode, TilingScope};
use tessera_i18n::{Localizer, shipped_locales};
use tessera_settings::NotificationStyle;
use tessera_ui::preferences::DiagnosticsState;
use tessera_ui::{
    ArrangementChoice, ChangeFailure, Margins, NotificationStrategy, Notifier, PreferencesChange,
    RuleCondition, RuleEffect, RuleFields, ScopeChoice, ShortcutAction,
};

#[test]
fn test_session_preferences_change_handling_and_refusals() {
    let (mut session, config_path, _dir) =
        create_test_session().expect("test backend must be available");

    // 1. SelectLayout
    let res = apply_change(
        &mut session,
        PreferencesChange::SelectLayout(LayoutId::Wide),
    );
    assert_eq!(res, Ok(Some(Announcement::Layout(LayoutId::Wide))));
    assert_eq!(session.state().effective(None).layout(), LayoutId::Wide);

    // 2. CycleLayout forward
    let res = apply_change(
        &mut session,
        PreferencesChange::CycleLayout { forward: true },
    );
    assert!(matches!(res, Ok(Some(Announcement::Layout(_)))));

    // 3. SetArrangement
    let res = apply_change(
        &mut session,
        PreferencesChange::SetArrangement(ArrangementChoice::IndependentPerOutput),
    );
    assert_eq!(
        res,
        Ok(Some(Announcement::Arrangement(
            ArrangementChoice::IndependentPerOutput
        )))
    );
    assert_eq!(
        session.state().policy.arrangement,
        ArrangementMode::IndependentPerOutput
    );

    // 4. SelectScope AllOutputs
    let res = apply_change(
        &mut session,
        PreferencesChange::SelectScope(ScopeChoice::AllOutputs),
    );
    assert_eq!(res, Ok(Some(Announcement::Scope(None))));
    assert_eq!(session.state().policy.scope, TilingScope::AllOutputs);

    // 5. SelectScope unknown output -> Refusal
    let res = apply_change(
        &mut session,
        PreferencesChange::SelectScope(ScopeChoice::Output("NONEXISTENT_SCREEN".to_string())),
    );
    let err = res.expect_err("unknown output must be refused");
    assert_eq!(err.message_id(), message_ids::PREFERENCES_CHANGE);
    assert_eq!(err.detail(), Some("NONEXISTENT_SCREEN"));

    // 6. SetMargins uniform -> accepted
    let uniform_margins = Margins {
        top: 14,
        right: 14,
        bottom: 14,
        left: 14,
    };
    let res = apply_change(&mut session, PreferencesChange::SetMargins(uniform_margins));
    assert_eq!(res, Ok(None));
    assert_eq!(session.config().window_margin_size, 14);
    assert!(session.config().window_margins);

    // 7. SetMargins non-uniform -> Refusal
    let non_uniform_margins = Margins {
        top: 10,
        right: 15,
        bottom: 10,
        left: 10,
    };
    let res = apply_change(
        &mut session,
        PreferencesChange::SetMargins(non_uniform_margins),
    );
    let err = res.expect_err("non-uniform margins must be refused");
    assert_eq!(err.message_id(), message_ids::PREFERENCES_CHANGE);
    assert_eq!(err.detail(), Some("window-margin-size"));

    // 8. SetPadding
    let res = apply_change(&mut session, PreferencesChange::SetPadding(20));
    assert_eq!(res, Ok(None));
    assert_eq!(session.config().screen_padding_top, 20);
    assert_eq!(session.config().screen_padding_right, 20);

    // 9. SetMainPaneCount and SetMainPaneRatio
    let res = apply_change(&mut session, PreferencesChange::SetMainPaneCount(3));
    assert_eq!(res, Ok(None));
    let output = session.state().focused_output().expect("a focused output");
    let layout = session.state().layouts()[&session.state().layout_slot(Some(output))].clone();
    assert_eq!(layout.options.main_pane_count, 3);

    let res = apply_change(&mut session, PreferencesChange::SetMainPaneRatio(70));
    assert_eq!(res, Ok(None));
    let layout = session.state().layouts()[&session.state().layout_slot(Some(output))].clone();
    assert!((layout.options.main_pane_ratio - 0.70).abs() < 1e-4);

    // 10. SetRules with include/exclude -> Refusal
    let invalid_rules = RuleFields {
        float_rules: "gimp".to_string(),
        include_rules: "forbidden_include".to_string(),
        exclude_rules: String::new(),
        small_window_threshold: None,
    };
    let res = apply_change(&mut session, PreferencesChange::SetRules(invalid_rules));
    let err = res.expect_err("include rules must be refused");
    assert_eq!(err.message_id(), message_ids::PREFERENCES_CHANGE);
    assert_eq!(err.detail(), Some("floating"));

    // 11. SetShortcut -> Accepted and updates bindings
    let res = apply_change(
        &mut session,
        PreferencesChange::SetShortcut {
            shortcut: ShortcutAction::FocusMain,
            accelerator: "<Control><Alt>Return".to_string(),
        },
    );
    assert_eq!(res, Ok(None));
    let bindings = session.config().bindings().expect("valid bindings");
    let binding = match &bindings.commands["focus-main"] {
        tessera_settings::shortcuts::CommandBinding::Key(binding) => binding,
        tessera_settings::shortcuts::CommandBinding::Disabled => {
            panic!("shortcut should be enabled")
        }
    };
    assert_eq!(binding.key, "Return");

    // 11b. SetShortcut invalid accelerator -> Refusal
    let res = apply_change(
        &mut session,
        PreferencesChange::SetShortcut {
            shortcut: ShortcutAction::FocusMain,
            accelerator: "invalid-shortcut".to_string(),
        },
    );
    let err = res.expect_err("invalid shortcut accelerator must be refused");
    assert_eq!(err.message_id(), message_ids::PREFERENCES_CHANGE);

    // 11c. Mouse changes persist to YAML on disk
    assert_eq!(
        apply_change(&mut session, PreferencesChange::SetMouseFollowsFocus(true)),
        Ok(None)
    );
    assert_eq!(
        apply_change(&mut session, PreferencesChange::SetFocusFollowsMouse(true)),
        Ok(None)
    );
    // Swap and resize default to on, so the change that has to reach the file turns them off.
    assert_eq!(
        apply_change(&mut session, PreferencesChange::SetMouseSwapsWindows(false)),
        Ok(None)
    );
    assert_eq!(
        apply_change(
            &mut session,
            PreferencesChange::SetMouseResizesWindows(false)
        ),
        Ok(None)
    );

    let written = std::fs::read_to_string(&config_path).expect("config file exists");
    assert!(
        written.contains("mouse-follows-focus: true"),
        "must contain mouse-follows-focus in YAML"
    );
    assert!(
        written.contains("focus-follows-mouse: true"),
        "must contain focus-follows-mouse in YAML"
    );
    assert!(
        written.contains("mouse-swaps-windows: false"),
        "must contain mouse-swaps-windows in YAML"
    );
    assert!(
        written.contains("mouse-resizes-windows: false"),
        "must contain mouse-resizes-windows in YAML"
    );

    // 12. Window actions and OpenPreferences
    assert_eq!(
        apply_change(&mut session, PreferencesChange::OpenPreferences),
        Ok(None)
    );
    assert_eq!(
        apply_change(&mut session, PreferencesChange::FocusMain),
        Ok(None)
    );
    // Toggle commands are not configuration changes: they reach the reducer
    // through the action registry, the same path the GAction takes.
    assert_eq!(
        session.handle(Input::Action("toggle-tiling".into())).result,
        Ok(Reply::Applied)
    );
    assert_eq!(
        session.handle(Input::Action("toggle-float".into())).result,
        Ok(Reply::Applied)
    );
    assert_eq!(
        apply_change(&mut session, PreferencesChange::SwapFocused),
        Ok(None)
    );
}

#[test]
fn a_small_window_threshold_of_zero_from_preferences_applies_the_default_as_a_reload_does() {
    let (mut session, config_path, _dir) =
        create_test_session().expect("test backend must be available");
    let rules = RuleFields {
        float_rules: String::new(),
        include_rules: String::new(),
        exclude_rules: String::new(),
        small_window_threshold: Some(0),
    };

    assert_eq!(
        apply_change(&mut session, PreferencesChange::SetRules(rules)),
        Ok(None)
    );

    let live = session.config().small_window_size;
    let (reloaded, _) = load_headless_session(config_path, "en")
        .unwrap_or_else(|e| panic!("the headless backend cannot be opened: {e}"));
    assert_eq!(live, tessera_core::window_limit::SMALL_WINDOW_SIZE_DEFAULT);
    assert_eq!(live, reloaded.config().small_window_size);
}

#[test]
fn test_floating_rules_preservation_and_polarity_on_partial_edits() {
    let unique_dir = tempfile::tempdir().unwrap();
    let config_path = unique_dir.path().join("tessera.yml");
    let initial_yaml = r#"layouts:
  - tall
floating:
  - id: app-with-titles
    window-titles:
      - TitleA
      - TitleB
    custom-flag: "keep"
  - id: app-no-titles
    other-attr: 123
floating-is-blacklist: false
small-window-size: 500
float-small-windows: true
"#;
    std::fs::write(&config_path, initial_yaml).unwrap();

    let (mut session, _) = load_headless_session(config_path.clone(), "en")
        .unwrap_or_else(|e| panic!("the headless backend cannot be opened: {e}"));

    // Initial check
    assert!(!session.config().floating_is_blacklist);
    assert_eq!(session.config().floating.len(), 2);
    assert_eq!(
        session.config().floating[0].window_titles,
        vec!["TitleA".to_string(), "TitleB".to_string()]
    );

    // 1. Independent edit: SetPadding
    let res = apply_change(&mut session, PreferencesChange::SetPadding(25));
    assert_eq!(res, Ok(None));
    assert!(!session.config().floating_is_blacklist);
    assert_eq!(
        session.config().floating[0].window_titles,
        vec!["TitleA".to_string(), "TitleB".to_string()]
    );

    // 2. Partial edit: SetRules modifying only small_window_threshold with matching rules
    let rules_change = RuleFields {
        float_rules: "app-with-titles, app-no-titles".to_string(),
        include_rules: String::new(),
        exclude_rules: String::new(),
        small_window_threshold: Some(420),
    };
    let res = apply_change(&mut session, PreferencesChange::SetRules(rules_change));
    assert_eq!(res, Ok(None));
    assert_eq!(session.config().small_window_size, 420);
    assert!(
        !session.config().floating_is_blacklist,
        "polarity must be preserved"
    );
    assert_eq!(
        session.config().floating[0].window_titles,
        vec!["TitleA".to_string(), "TitleB".to_string()],
        "titles must be preserved"
    );

    // 3. Unsafe removal attempt via SetRules: dropping app-with-titles must be refused
    let unsafe_rules = RuleFields {
        float_rules: "app-no-titles".to_string(),
        include_rules: String::new(),
        exclude_rules: String::new(),
        small_window_threshold: Some(420),
    };
    let res = apply_change(&mut session, PreferencesChange::SetRules(unsafe_rules));
    assert!(
        res.is_err(),
        "unsafe removal of rules with titles/extensions must be refused"
    );
    assert_eq!(
        session.config().floating.len(),
        2,
        "session data must not be dropped on failure"
    );

    // Clean up
}

#[test]
fn test_set_rules_preserves_duplicate_identifiers_by_occurrence() {
    let unique_dir = tempfile::tempdir().unwrap();
    let config_path = unique_dir.path().join("tessera.yml");
    std::fs::write(
        &config_path,
        "layouts: [tall]\nfloating:\n  - id: duplicate\n    window-titles: [Editor]\n  - id: duplicate\n    window-titles: [Inspector]\nfloating-is-blacklist: false\n",
    )
    .unwrap();
    let (mut session, _) = load_headless_session(config_path.clone(), "en")
        .unwrap_or_else(|e| panic!("the headless backend cannot be opened: {e}"));

    let result = apply_change(
        &mut session,
        PreferencesChange::SetRules(RuleFields {
            float_rules: "duplicate, duplicate".into(),
            include_rules: String::new(),
            exclude_rules: String::new(),
            small_window_threshold: Some(450),
        }),
    );
    assert_eq!(result, Ok(None));
    assert_eq!(
        session.config().floating[0].window_titles,
        vec!["Editor".to_string()]
    );
    assert_eq!(
        session.config().floating[1].window_titles,
        vec!["Inspector".to_string()],
        "SetRules must preserve each duplicate occurrence's titles"
    );

    let (reloaded, _) = tessera_config::load_config(&config_path).unwrap();
    assert_eq!(reloaded.floating, session.config().floating);

    // The text contract identifies only IDs, so it cannot select which
    // duplicate occurrence should disappear. Refusal must preserve memory/disk.
    let confirmed = session.config().clone();
    let bytes_before = std::fs::read(&config_path).unwrap();
    let result = apply_change(
        &mut session,
        PreferencesChange::SetRules(RuleFields {
            float_rules: "duplicate".into(),
            include_rules: String::new(),
            exclude_rules: String::new(),
            small_window_threshold: Some(450),
        }),
    );
    assert!(
        result.is_err(),
        "ambiguous duplicate removal must be refused"
    );
    assert_eq!(session.config(), &confirmed);
    assert_eq!(std::fs::read(&config_path).unwrap(), bytes_before);

    // Distinct IDs remain safely addable and reorderable.
    for float_rules in ["other, duplicate, duplicate", "duplicate, other, duplicate"] {
        assert_eq!(
            apply_change(
                &mut session,
                PreferencesChange::SetRules(RuleFields {
                    float_rules: float_rules.into(),
                    include_rules: String::new(),
                    exclude_rules: String::new(),
                    small_window_threshold: Some(450),
                }),
            ),
            Ok(None)
        );
        assert_eq!(
            session
                .config()
                .floating
                .iter()
                .map(|bundle| bundle.bundle_id.as_str())
                .collect::<Vec<_>>(),
            float_rules.split(", ").collect::<Vec<_>>()
        );
        let duplicate_titles = session
            .config()
            .floating
            .iter()
            .filter(|bundle| bundle.bundle_id == "duplicate")
            .map(|bundle| bundle.window_titles.clone())
            .collect::<Vec<_>>();
        assert_eq!(duplicate_titles[0], vec!["Editor".to_string()]);
        assert_eq!(duplicate_titles[1], vec!["Inspector".to_string()]);
    }
}

#[test]
fn rules_whose_save_failed_stay() {
    let unique_dir = tempfile::tempdir().unwrap();
    let config_path = unique_dir.path().join("tessera.yml");
    std::fs::write(&config_path, "layouts: [tall]\nfloating: [one]\n").unwrap();
    let (mut session, _) = load_headless_session(config_path.clone(), "en")
        .unwrap_or_else(|e| panic!("the headless backend cannot be opened: {e}"));

    // Make the destination unreplaceable after loading, without changing its parent.
    std::fs::remove_file(&config_path).unwrap();
    std::fs::create_dir(&config_path).unwrap();
    let result = apply_change(
        &mut session,
        PreferencesChange::SetRules(RuleFields {
            float_rules: "one".into(),
            include_rules: String::new(),
            exclude_rules: String::new(),
            small_window_threshold: Some(350),
        }),
    );
    assert!(result.is_err(), "saving over a directory must fail");
    assert_eq!(session.config().small_window_size, 350);

    std::fs::remove_dir(&config_path).unwrap();
}

#[test]
fn a_padding_whose_save_failed_stays_and_the_next_save_writes_it() {
    let unique_dir = tempfile::tempdir().unwrap();
    let config_path = unique_dir.path().join("tessera.yml");
    std::fs::write(&config_path, "layouts: [tall]\nscreen_padding: 4\n").unwrap();
    let (mut session, _) = load_headless_session(config_path.clone(), "en")
        .unwrap_or_else(|error| panic!("the headless backend cannot be opened: {error}"));
    std::fs::remove_file(&config_path).unwrap();
    std::fs::create_dir(&config_path).unwrap();

    let result = apply_change(&mut session, PreferencesChange::SetPadding(25));
    assert!(result.is_err(), "saving over a directory must fail");
    assert_eq!(session.config().screen_padding_top, 25);
    assert_eq!(session.state().policy.screen_padding.insets.top, 25);

    std::fs::remove_dir(&config_path).unwrap();
    apply_change(&mut session, PreferencesChange::SetWindowMaxCount(4)).unwrap();
    let (saved, _) = tessera_config::load_config(&config_path).unwrap();
    assert_eq!((saved.screen_padding_top, saved.window_max_count), (25, 4));
}

#[test]
fn test_failed_settings_write_records_last_write_failure_and_the_next_save_clears_it() {
    let unique_dir = tempfile::tempdir().unwrap();
    let config_path = unique_dir.path().join("tessera.yml");
    std::fs::write(&config_path, "layouts: [tall]\nscreen_padding: 4\n").unwrap();
    let (session, _) = load_headless_session(config_path.clone(), "en")
        .unwrap_or_else(|error| panic!("the headless backend cannot be opened: {error}"));
    let session = Rc::new(RefCell::new(session));
    let notifier = Rc::new(RefCell::new(Notifier::with_strategies(
        NotificationStyle::Hud,
        Rc::new(Silent) as Rc<dyn NotificationStrategy>,
        Rc::new(Silent) as Rc<dyn NotificationStrategy>,
    )));
    let on_change = preferences_on_change(
        Rc::clone(&session),
        Rc::default(),
        notifier,
        Rc::new(Cell::new("en")),
        tessera_i18n::LocaleEnv::new(Some("en"), &[]),
    );

    // A write over a directory fails, and the failure is kept.
    std::fs::remove_file(&config_path).unwrap();
    std::fs::create_dir(&config_path).unwrap();
    let failure = on_change(PreferencesChange::SetPadding(25))
        .expect_err("saving over a directory must fail");
    let ChangeFailure::NotSaved { detail, .. } = failure else {
        panic!("an unsaved write answers NotSaved");
    };
    let cause = detail
        .strip_prefix(&format!("{}: ", config_path.display()))
        .expect("the answer names the file, then the cause");
    assert_eq!(
        preferences_model(&session.borrow())
            .debug
            .last_write_failure,
        Some(cause.to_owned()),
        "a failed settings write keeps the cause of the system"
    );

    // The diagnostic banner shows it.
    let localizer = Rc::new(Localizer::with_locale("en"));
    let diagnostics = DiagnosticsState::new(preferences_model(&session.borrow()), localizer);
    let warnings = diagnostics
        .warning_texts()
        .expect("the failure is a warning");
    assert!(
        warnings.iter().any(|warning| warning.contains(cause)),
        "the warning banner shows the write failure: {warnings:?}"
    );
    let path = config_path.display().to_string();
    assert!(
        !warnings.iter().any(|warning| warning.contains(&path)),
        "the warning banner shows no path: {warnings:?}"
    );

    // The next change that writes clears it.
    std::fs::remove_dir(&config_path).unwrap();
    on_change(PreferencesChange::SetPadding(26)).expect("the next change writes");
    assert_eq!(
        preferences_model(&session.borrow())
            .debug
            .last_write_failure,
        None,
        "a written change clears the failure"
    );
}

#[test]
fn test_set_rules_refuses_removing_titled_rule_without_recovery_flow() {
    let unique_dir = tempfile::tempdir().unwrap();
    let config_path = unique_dir.path().join("tessera.yml");
    std::fs::write(
        &config_path,
        "layouts: [tall]\nfloating:\n  - id: titled-app\n    window-titles: [Important Dialog]\nfloating-is-blacklist: false\n",
    )
    .unwrap();
    let (mut session, _) = load_headless_session(config_path.clone(), "en")
        .unwrap_or_else(|e| panic!("the headless backend cannot be opened: {e}"));
    let confirmed = session.config().clone();
    let disk_before = std::fs::read(&config_path).unwrap();

    let result = apply_change(
        &mut session,
        PreferencesChange::SetRules(RuleFields {
            float_rules: String::new(),
            include_rules: String::new(),
            exclude_rules: String::new(),
            small_window_threshold: Some(500),
        }),
    );
    assert!(
        result.is_err(),
        "SetRules must refuse deletion of a titled rule without an undo flow"
    );
    assert_eq!(session.config(), &confirmed);
    assert_eq!(std::fs::read(&config_path).unwrap(), disk_before);

    // A newly added, title-free simple rule remains safely removable.
    for float_rules in ["titled-app, simple-app", "titled-app"] {
        assert_eq!(
            apply_change(
                &mut session,
                PreferencesChange::SetRules(RuleFields {
                    float_rules: float_rules.into(),
                    include_rules: String::new(),
                    exclude_rules: String::new(),
                    small_window_threshold: Some(500),
                }),
            ),
            Ok(None)
        );
    }
    assert_eq!(session.config().floating.len(), 1);
    assert_eq!(session.config().floating[0].bundle_id, "titled-app");
    assert_eq!(
        session.config().floating[0].window_titles,
        vec!["Important Dialog".to_string()]
    );
}

/// A refused change writes nothing and tells the user so in their language.
#[test]
fn a_refused_change_leaves_the_configuration_unchanged_and_is_localized() {
    let (mut session, config_path, _dir) =
        create_test_session().expect("test backend must be available");
    let confirmed = session.config().clone();
    let bytes_before = std::fs::read(&config_path).unwrap();

    let error = apply_change(
        &mut session,
        PreferencesChange::SetMargins(Margins {
            top: 10,
            right: 15,
            bottom: 10,
            left: 10,
        }),
    )
    .expect_err("non-uniform margins must be refused");

    assert_eq!(session.config(), &confirmed);
    assert_eq!(std::fs::read(&config_path).unwrap(), bytes_before);
    let english = error.render(&Localizer::with_locale("en"));
    let portuguese = error.render(&Localizer::with_locale("pt-BR"));
    assert_ne!(english, portuguese, "the refusal must be localized");
    for rendered in [&english, &portuguese] {
        assert!(rendered.contains("window-margin-size"), "{rendered}");
    }
}

#[test]
fn test_partial_failure_after_saved_configuration_reports_the_partial_message() {
    let mut fx = common::fixture("layouts:\n  - tall\n");

    // From now on the runtime effect fails while the configuration still saves.
    *fx.shared.faults.fail_geometry_connection.lock().unwrap() = true;

    let margins = Margins {
        top: 12,
        right: 12,
        bottom: 12,
        left: 12,
    };
    let error = apply_change(&mut fx.session, PreferencesChange::SetMargins(margins))
        .expect_err("a failed runtime effect must not be reported as success");

    // The configuration was saved before the effect failed, so the failure is
    // reported as partial instead of a clean refusal.
    assert_eq!(error.message_id(), message_ids::PREFERENCES_PARTIAL);
    let reloaded = tessera_config::load_config(&fx.config).unwrap().0;
    assert_eq!(reloaded.window_margin_size, 12);
    assert!(reloaded.window_margins);

    // The message is localized in every shipped locale.
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let rendered = error.render(&localizer);
        assert!(!rendered.trim().is_empty());
        assert!(
            rendered.starts_with(&localizer.text(message_ids::PREFERENCES_PARTIAL)),
            "rendered message must begin with the localized partial prefix for {locale}: {rendered}"
        );
    }
}

#[test]
fn minimum_dimensions_are_saved_and_retile_immediately() {
    // The single window fills its output whatever the minimum size, so the
    // re-tile plans no new frame of its own.
    let mut fx = common::fixture_with(
        "layouts:\n  - tall\n",
        Some(one_output_with_windows(
            common::rect(0, 0, 1920, 1080),
            &[common::rect(0, 0, 960, 1080)],
        )),
    );
    let clock = fx.manual_clock();

    apply_change(
        &mut fx.session,
        PreferencesChange::SetWindowMinimumWidth(200),
    )
    .unwrap();
    assert_eq!(fx.session.state().policy.window_minimum_size.width, 200);
    assert_eq!(
        tessera_config::load_config(&fx.config)
            .unwrap()
            .0
            .window_minimum_width,
        200
    );

    *fx.shared.faults.fail_geometry_connection.lock().unwrap() = true;
    // The frames sent at startup are still unconfirmed and now due, so the
    // re-tile sends them again.
    clock.advance(std::time::Duration::from_millis(500));
    let error = apply_change(
        &mut fx.session,
        PreferencesChange::SetWindowMinimumHeight(150),
    )
    .expect_err("changing the height must attempt to retile");
    assert_eq!(error.message_id(), message_ids::PREFERENCES_PARTIAL);
    assert_eq!(fx.session.state().policy.window_minimum_size.height, 150);
    assert_eq!(
        tessera_config::load_config(&fx.config)
            .unwrap()
            .0
            .window_minimum_height,
        150
    );
}

/// One output holding one window per frame, numbered from 1.
fn one_output_with_windows(
    screen: tessera_core::geometry::Rect,
    frames: &[tessera_core::geometry::Rect],
) -> tessera_backend::Snapshot {
    let mut inventory = common::snapshot();
    inventory.screen = screen;
    inventory.outputs.truncate(1);
    inventory.outputs[0].frame = Some(screen);
    inventory.windows = (1..)
        .zip(frames)
        .map(|(id, frame)| common::window(id, common::SCREEN_A, *frame))
        .collect();
    inventory
}

#[test]
fn minimum_dimensions_use_derived_layouts_and_return_to_configured_layout() {
    let fx = common::fixture_with(
        "layouts:\n  - tall\nwindow-margins: true\nwindow-margin-size: 40\nfloat-small-windows: false\n",
        Some(one_output_with_windows(
            common::rect(0, 0, 1000, 800),
            &[common::rect(10, 10, 600, 600); 3],
        )),
    );
    *fx.shared.apply_frames.lock().unwrap() = true;
    let mut session = common::reopen(&fx.config, &fx.shared);
    let config_path = fx.config.clone();
    let frame_of = |window| {
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|inventory| inventory.window(window).map(|info| info.frame))
    };
    let requests = || common::count(&fx.shared.log.lock().unwrap(), "geometry:");

    let output_id = session.state().ordered_outputs()[0];
    let initial_placements = session.state().placements_for_output(output_id).unwrap();
    assert_eq!(initial_placements.len(), 3);
    for window in [WindowId::new(2), WindowId::new(3)] {
        let frame = initial_placements
            .iter()
            .find(|placement| placement.window == window)
            .expect("both side panes must be placed")
            .frame;
        assert_eq!((frame.width(), frame.height()), (440, 340));
    }

    let before_requests = requests();
    apply_change(&mut session, PreferencesChange::SetWindowMinimumHeight(420))
        .expect("the derived columns give each window its own row");
    let derived = session.state().placements_for_output(output_id).unwrap();
    assert_ne!(derived, initial_placements);
    for placement in &derived {
        assert!(placement.frame.height() >= 420, "{placement:?}");
        assert_eq!(frame_of(placement.window), Some(placement.frame));
    }
    for (index, first) in derived.iter().enumerate() {
        for second in derived.iter().skip(index + 1) {
            assert!(
                first.frame.intersection(second.frame).is_none(),
                "derived frames overlap: {first:?}, {second:?}"
            );
        }
    }
    assert!(requests() > before_requests);
    assert_eq!(session.config().window_minimum_height, 420);

    let derived_requests = requests();
    let derived_yaml = std::fs::read_to_string(&config_path).unwrap();
    let error = apply_change(&mut session, PreferencesChange::SetWindowMinimumWidth(600))
        .expect_err("three 600-pixel columns do not fit the output");
    assert!(error.render(session.localizer()).contains("not fit"));
    assert_eq!(
        requests(),
        derived_requests,
        "a refused minimum sends no frames"
    );
    assert_eq!(session.config().window_minimum_width, 0);
    assert_eq!(session.config().window_minimum_height, 420);
    assert_eq!(std::fs::read_to_string(&config_path).unwrap(), derived_yaml);
    assert_eq!(
        session.state().placements_for_output(output_id).unwrap(),
        derived
    );

    apply_change(&mut session, PreferencesChange::SetWindowMinimumHeight(340))
        .expect("the configured Tall layout fits again");
    assert_eq!(
        session.state().placements_for_output(output_id).unwrap(),
        initial_placements
    );
}

/// Writes a configuration file with two floating rules (one titled, one with
/// unknown fields) into a fresh temporary directory and loads a session from it.
fn floating_rule_session(label: &str) -> (App, PathBuf, tempfile::TempDir) {
    let unique_dir = tempfile::Builder::new()
        .prefix(&format!("tessera_pref_test_{label}_"))
        .tempdir()
        .unwrap();
    let config_path = unique_dir.path().join("tessera.yml");
    let initial_yaml = r#"layouts:
  - tall
floating:
  - id: app-with-titles
    window-titles:
      - TitleA
      - TitleB
    custom-flag: "keep"
  - id: app-no-titles
    other-attr: 123
floating-is-blacklist: false
small-window-size: 500
float-small-windows: true
unknown-top-level: "preserve-me"
"#;
    std::fs::write(&config_path, initial_yaml).unwrap();
    let (session, _) = match load_headless_session(config_path.clone(), "en") {
        Ok(session) => session,
        Err(error) => {
            assert!(
                [message_ids::BACKEND, message_ids::BACKEND_RUNTIME].contains(&error.message_id()),
                "{error}"
            );
            panic!("session must load");
        }
    };
    (session, config_path, unique_dir)
}

#[test]
fn test_remove_floating_rule_preserves_other_rules_titles_mode_and_unknown_fields() {
    let (mut session, config_path, _dir) = floating_rule_session("remove_floating");

    assert_eq!(session.config().floating.len(), 2);
    assert!(!session.config().floating_is_blacklist);

    let result = apply_change(
        &mut session,
        PreferencesChange::RemoveFloatingRule { index: 0 },
    );
    assert_eq!(result, Ok(None));

    // Only the requested rule disappears; the other rule keeps its identity.
    assert_eq!(session.config().floating.len(), 1);
    assert_eq!(session.config().floating[0].bundle_id, "app-no-titles");

    // The list mode (blacklist/whitelist) and the small-window settings stay.
    assert!(!session.config().floating_is_blacklist);
    assert_eq!(session.config().small_window_size, 500);
    assert!(session.config().float_small_windows);

    // The removed rule's template is gone from the preserved list, so its
    // titles are recoverable only through the explicit restore path.
    let preserved_ids = session
        .config()
        .extra
        .get("floating")
        .and_then(|value| match value {
            tessera_config::RawValue::Sequence(entries) => Some(
                entries
                    .iter()
                    .filter_map(|entry| match entry {
                        tessera_config::RawValue::Mapping(values) => match values.get("id") {
                            Some(tessera_config::RawValue::String(id)) => Some(id.clone()),
                            _ => None,
                        },
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .expect("the surviving rule keeps its preserved template");
    assert_eq!(
        preserved_ids,
        vec!["app-no-titles".to_string()],
        "only the removed rule's template must be dropped"
    );

    // The surviving rule keeps its own unknown fields and the document keeps
    // the unknown top-level key.
    let (reloaded, _) = tessera_config::load_config(&config_path).unwrap();
    assert_eq!(reloaded.floating.len(), 1);
    assert_eq!(reloaded.floating[0].bundle_id, "app-no-titles");
    assert!(!reloaded.floating_is_blacklist);
    assert!(
        reloaded.extra.contains_key("unknown-top-level"),
        "unknown top-level keys must survive the removal"
    );
    let preserved = reloaded
        .extra
        .get("floating")
        .and_then(|value| match value {
            tessera_config::RawValue::Sequence(entries) => entries.first(),
            _ => None,
        })
        .expect("the surviving rule keeps its preserved template");
    let tessera_config::RawValue::Mapping(preserved) = preserved else {
        panic!("the surviving rule must keep its mapping template");
    };
    assert_eq!(
        preserved.get("id"),
        Some(&tessera_config::RawValue::String(
            "app-no-titles".to_string()
        )),
        "the surviving rule keeps its own template"
    );
    assert_eq!(
        preserved.get("other-attr"),
        Some(&tessera_config::RawValue::Integer(123)),
        "the surviving rule keeps its own unknown fields"
    );
}

#[test]
fn test_set_floating_rule_titles_keeps_order_and_extension_keys_and_refuses_bad_input() {
    let (mut session, config_path, _dir) = floating_rule_session("set_rule_titles");

    let edit = |session: &mut App, index, titles: &[&str]| {
        apply_change(
            session,
            PreferencesChange::SetFloatingRuleTitles {
                index,
                titles: titles.iter().map(|t| (*t).to_owned()).collect(),
            },
        )
    };
    assert_eq!(edit(&mut session, 0, &["New;A", "B|C"]), Ok(None));
    assert_eq!(edit(&mut session, 1, &["Only"]), Ok(None));

    // Refusals are typed errors and leave the memory and the file untouched.
    let before = std::fs::read_to_string(&config_path).unwrap();
    assert!(edit(&mut session, 9, &["x"]).is_err());
    assert!(edit(&mut session, 0, &["  "]).is_err());
    assert_eq!(std::fs::read_to_string(&config_path).unwrap(), before);
    assert_eq!(session.config().floating[0].window_titles, ["New;A", "B|C"]);

    let (reloaded, _) = tessera_config::load_config(&config_path).unwrap();
    let ids: Vec<_> = reloaded
        .floating
        .iter()
        .map(|r| r.bundle_id.as_str())
        .collect();
    assert_eq!(ids, ["app-with-titles", "app-no-titles"]);
    assert_eq!(reloaded.floating[0].window_titles, ["New;A", "B|C"]);
    assert_eq!(reloaded.floating[1].window_titles, ["Only"]);
    assert!(reloaded.extra.contains_key("unknown-top-level"));
    let tessera_config::RawValue::Sequence(templates) = &reloaded.extra["floating"] else {
        panic!("the extension templates must survive");
    };
    let key = |entry: &tessera_config::RawValue, key: &str| match entry {
        tessera_config::RawValue::Mapping(values) => values.get(key).cloned(),
        _ => None,
    };
    assert_eq!(
        key(&templates[0], "custom-flag"),
        Some(tessera_config::RawValue::String("keep".into()))
    );
    assert_eq!(
        key(&templates[1], "other-attr"),
        Some(tessera_config::RawValue::Integer(123))
    );
}

/// The live tiler reads `config.rule_set()`, so an edit through the
/// preferences window must produce the same rules a reload of the saved file
/// would (a cached derivation went stale).
#[test]
fn test_set_floating_rule_titles_updates_the_live_rule_set() {
    let (mut session, config_path, _dir) = floating_rule_session("rules_live_titles");

    apply_change(
        &mut session,
        PreferencesChange::SetFloatingRuleTitles {
            index: 0,
            titles: vec!["Only".to_owned()],
        },
    )
    .unwrap();

    let (reloaded, _) = tessera_config::load_config(&config_path).unwrap();
    assert_eq!(
        session.config().rule_set().floating_rules,
        reloaded.rule_set().floating_rules,
        "the live rule set must match what a reload of the saved file derives"
    );
}

#[test]
fn test_set_rules_updates_the_live_rule_set() {
    let (mut session, config_path, _dir) = floating_rule_session("rules_live_set_rules");

    apply_change(
        &mut session,
        PreferencesChange::SetRules(RuleFields {
            float_rules: "app-with-titles, app-no-titles, brand-new".into(),
            include_rules: String::new(),
            exclude_rules: String::new(),
            small_window_threshold: Some(500),
        }),
    )
    .unwrap();

    let (reloaded, _) = tessera_config::load_config(&config_path).unwrap();
    assert_eq!(
        session.config().rule_set().floating_rules,
        reloaded.rule_set().floating_rules,
        "the live rule set must match what a reload of the saved file derives"
    );
    assert!(
        session
            .config()
            .rule_set()
            .floating_rules
            .iter()
            .any(|rule| rule.id == "brand-new")
    );
}

#[test]
fn test_remove_floating_rule_save_failure_keeps_memory_and_disk_intact() {
    let (mut session, config_path, _dir) = floating_rule_session("remove_floating_rollback");
    let confirmed = session.config().clone();
    let disk_before = std::fs::read(&config_path).unwrap();

    // Make the destination unreplaceable after loading, without changing its parent.
    std::fs::remove_file(&config_path).unwrap();
    std::fs::create_dir(&config_path).unwrap();

    let result = apply_change(
        &mut session,
        PreferencesChange::RemoveFloatingRule { index: 0 },
    );
    assert!(result.is_err(), "saving over a directory must fail");
    assert_eq!(
        session.config(),
        &confirmed,
        "a failed removal save must restore the confirmed configuration"
    );
    assert_eq!(
        session.config().floating.len(),
        2,
        "the removed rule must be back in memory after the failed save"
    );
    assert_eq!(
        session.config().floating[0].window_titles,
        vec!["TitleA".to_string(), "TitleB".to_string()],
        "the removed rule's titles must be back in memory after the failed save"
    );

    // The file was never replaced, so the original bytes are still there.
    std::fs::remove_dir(&config_path).unwrap();
    std::fs::write(&config_path, &disk_before).unwrap();
    assert_eq!(std::fs::read(&config_path).unwrap(), disk_before);
}

#[test]
fn test_restore_floating_rule_puts_the_rule_back_at_its_original_index() {
    let (mut session, config_path, _dir) = floating_rule_session("restore_floating");

    let removed = session
        .config()
        .clone()
        .remove_floating_rule(0)
        .expect("the first rule must be removable");

    // Remove it through the explicit change so the persisted document matches.
    let result = apply_change(
        &mut session,
        PreferencesChange::RemoveFloatingRule { index: 0 },
    );
    assert_eq!(result, Ok(None));
    assert_eq!(session.config().floating.len(), 1);

    let result = apply_change(
        &mut session,
        PreferencesChange::RestoreFloatingRule { removed },
    );
    assert_eq!(result, Ok(None));

    // The rule is back at its original index, with its titles.
    assert_eq!(session.config().floating.len(), 2);
    assert_eq!(session.config().floating[0].bundle_id, "app-with-titles");
    assert_eq!(
        session.config().floating[0].window_titles,
        vec!["TitleA".to_string(), "TitleB".to_string()]
    );
    assert_eq!(session.config().floating[1].bundle_id, "app-no-titles");

    // The restored rule's unknown fields survive the round trip on disk.
    let (reloaded, _) = tessera_config::load_config(&config_path).unwrap();
    assert_eq!(reloaded.floating.len(), 2);
    assert_eq!(reloaded.floating[0].bundle_id, "app-with-titles");
    assert_eq!(
        reloaded.floating[0].window_titles,
        vec!["TitleA".to_string(), "TitleB".to_string()]
    );
    let restored_template = reloaded
        .extra
        .get("floating")
        .and_then(|value| match value {
            tessera_config::RawValue::Sequence(entries) => entries.first(),
            _ => None,
        })
        .expect("the restored rule keeps its preserved template");
    assert!(
        matches!(restored_template, tessera_config::RawValue::Mapping(_)),
        "the restored rule must keep its mapping template"
    );
}

/// A session loaded from `yaml` in its own temporary directory. A backend
/// error fails the test: it is never a silent skip.
fn yaml_session(label: &str, yaml: &str) -> (App, PathBuf, tempfile::TempDir) {
    let unique_dir = tempfile::tempdir().unwrap();
    let config_path = unique_dir.path().join("tessera.yml");
    std::fs::write(&config_path, yaml).unwrap();
    let (session, _) = load_headless_session(config_path.clone(), "en").unwrap_or_else(|error| {
        panic!("preferences_flow {label}: the headless backend cannot be opened: {error}")
    });
    (session, config_path, unique_dir)
}

/// Recording a combination another command holds is refused with the
/// "in use" message, which names the holder, and nothing is saved.
#[test]
fn recording_refuses_a_combination_already_in_use() {
    let (mut session, _config_path, _dir) =
        yaml_session("shortcut_in_use", "layouts: [tall, wide]\n");
    let model = preferences_model(&session);
    let cycle = model
        .shortcuts
        .rows()
        .iter()
        .find(|row| row.action == ShortcutAction::CycleLayoutForward)
        .expect("the model lists the cycle shortcut")
        .accelerator
        .clone();
    assert!(!cycle.is_empty());
    let before = session.config().clone();

    let error = apply_change(
        &mut session,
        PreferencesChange::SetShortcut {
            shortcut: ShortcutAction::FocusMain,
            accelerator: cycle,
        },
    )
    .expect_err("a combination in use is refused");

    assert_eq!(error.message_id(), message_ids::PREFERENCES_CHANGE);
    let localizer = Localizer::with_locale("en");
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("owner", localizer.text("ui-command-cycle-layout"));
    assert_eq!(
        error.render_cause(&localizer),
        Some(localizer.text_with("error-ui-shortcut-in-use", &args))
    );
    assert_eq!(session.config(), &before, "nothing was saved");
}

#[test]
fn editing_the_layout_cycle_changes_what_the_cycle_shortcut_walks() {
    let (mut session, _config_path, _dir) =
        yaml_session("layout_cycle", "layouts: [tall, wide, column]\n");
    apply_change(
        &mut session,
        PreferencesChange::SelectLayout(LayoutId::Tall),
    )
    .unwrap();

    apply_change(
        &mut session,
        PreferencesChange::SetLayoutCycle(vec![LayoutId::Tall, LayoutId::Column]),
    )
    .unwrap();
    apply_change(
        &mut session,
        PreferencesChange::CycleLayout { forward: true },
    )
    .unwrap();

    assert_eq!(
        session.state().effective(None).layout(),
        LayoutId::Column,
        "the cycle shortcut must walk the cycle the user just saved"
    );
}

#[test]
fn editing_the_floating_list_keeps_the_small_window_size_while_it_is_off() {
    let (mut session, config_path, _dir) = yaml_session(
        "small_window_off",
        "layouts: [tall]\nfloating: [one]\nfloat-small-windows: false\nsmall-window-size: 420\n",
    );
    assert_eq!(session.config().small_window_size, 420);

    // With the small-window rule off, no threshold is sent.
    apply_change(
        &mut session,
        PreferencesChange::SetRules(RuleFields {
            float_rules: "one, two".into(),
            include_rules: String::new(),
            exclude_rules: String::new(),
            small_window_threshold: None,
        }),
    )
    .unwrap();

    assert!(!session.config().float_small_windows);
    assert_eq!(
        session.config().small_window_size,
        420,
        "turning the rule off must not overwrite its size"
    );
    let (reloaded, _) = tessera_config::load_config(&config_path).unwrap();
    assert_eq!(reloaded.small_window_size, 420, "the saved size survives");
    assert!(!reloaded.float_small_windows);
}

#[test]
fn toggling_window_margins_on_at_size_zero_saves_the_intent_without_resetting_the_size() {
    let (mut session, config_path, _dir) = yaml_session("margins_toggle_on", "layouts: [tall]\n");
    assert_eq!(session.config().window_margin_size, 0);

    apply_change(&mut session, PreferencesChange::SetWindowMargins(true)).unwrap();

    assert!(session.config().window_margins);
    assert_eq!(session.config().window_margin_size, 0);
    let (reloaded, _) = tessera_config::load_config(&config_path).unwrap();
    assert!(reloaded.window_margins);
    assert_eq!(reloaded.window_margin_size, 0);
    assert!(
        std::fs::read_to_string(&config_path)
            .unwrap()
            .contains("window-margins: true")
    );
}

#[test]
fn toggling_window_margins_off_saves_false_without_resetting_the_size() {
    let (mut session, config_path, _dir) = yaml_session(
        "margins_toggle_off",
        "layouts: [tall]\nwindow-margins: true\nwindow-margin-size: 8\n",
    );

    apply_change(&mut session, PreferencesChange::SetWindowMargins(false)).unwrap();

    assert!(!session.config().window_margins);
    assert_eq!(session.config().window_margin_size, 8);
    let (reloaded, _) = tessera_config::load_config(&config_path).unwrap();
    assert!(!reloaded.window_margins);
    assert_eq!(reloaded.window_margin_size, 8);
}

#[test]
fn a_floating_polarity_whose_save_failed_stays() {
    let (mut session, config_path, _dir) = yaml_session(
        "polarity_kept",
        "layouts: [tall]\nfloating: [one]\nfloating-is-blacklist: false\n",
    );
    std::fs::remove_file(&config_path).unwrap();
    std::fs::create_dir(&config_path).unwrap();

    let result = apply_change(
        &mut session,
        PreferencesChange::SetFloatingIsBlacklist(true),
    );

    assert!(result.is_err(), "saving over a directory must fail");
    assert!(session.config().floating_is_blacklist);
    std::fs::remove_dir(&config_path).unwrap();
}

/// A rule the editor saves reaches the windows that come after it; the open
/// ones stay where they are.
///
/// The open window is a real match of the rule (class `Firefox`, title with
/// `Inbox`), and a second window that opens after the save proves the rule
/// does send a match to its workspace, so the first window staying put is the
/// behaviour under test and not a rule that matches nothing. The backend log
/// records every workspace move the session requested.
#[test]
fn saving_a_rule_does_not_move_open_windows() {
    use tessera_backend::{BackendEvent, WindowId};

    let metadata = |title: &str| tessera_backend::facets::WindowMetadata {
        title: title.into(),
        instance: "firefox".into(),
        class: "Firefox".into(),
        app_names: Vec::new(),
        pid: None,
        own_process: tessera_core::observed::Observed::Known(false),
        parent: tessera_core::observed::ParentRelation::KnownNone,
        window_types: vec![],
        accepts_input: None,
        minimum_size: None,
        maximum_size: None,
    };
    let mut open = common::snapshot();
    open.windows.push(common::window(
        4,
        common::SCREEN_A,
        common::rect(0, 0, 300, 300),
    ));
    let mut fx = common::fixture_with("layouts: [tall]\n", Some(open.clone()));
    fx.shared
        .metadata
        .lock()
        .unwrap()
        .insert(WindowId::new(4), metadata("Inbox (3) - Mozilla Firefox"));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx.handle(Input::Tick).unwrap();
    assert!(
        fx.session.state().window(WindowId::new(4)).is_some(),
        "the Firefox window is open"
    );
    let _ = fx.shared.take();

    apply_change(
        &mut fx.session,
        PreferencesChange::AddRule {
            app: "Firefox".to_owned(),
            condition: RuleCondition::TitleContains("Inbox".to_owned()),
            effect: RuleEffect::Workspace(tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(2),
            )),
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
    )
    .expect("the rule is saved");
    fx.handle(Input::Tick).unwrap();

    let moves = fx.shared.take();
    assert!(
        !moves.iter().any(|line| line.starts_with("workspace:")),
        "a rule for the windows to come does not move the open ones: {moves:?}"
    );
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(4))
            .unwrap()
            .observed
            .membership
            .workspace_or(fx.session.state().workspace)
            .raw(),
        0
    );

    // The rule is live: a matching window that opens now is sent to the
    // workspace, so the silence above is not a rule that matches nothing.
    open.windows.push(common::window(
        5,
        common::SCREEN_A,
        common::rect(0, 0, 200, 200),
    ));
    *fx.shared.inventory.lock().unwrap() = Some(open);
    fx.shared
        .metadata
        .lock()
        .unwrap()
        .insert(WindowId::new(5), metadata("Inbox - Mozilla Firefox"));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(5)));
    fx.handle(Input::Tick).unwrap();
    let moves = fx.shared.take();
    assert!(
        moves.iter().any(|line| line == "workspace:5:2"),
        "a window that opens after the save follows the rule: {moves:?}"
    );
    assert!(
        !moves.iter().any(|line| line.starts_with("workspace:4:")),
        "the open window still stays: {moves:?}"
    );

    let saved = fx.session.config().window_workspaces();
    assert!(
        saved.iter().any(|rule| {
            rule.id == "Firefox"
                && rule.destination.workspace
                    == tessera_core::rules::DestinationWorkspace::Named(
                        tessera_core::model::WorkspaceId::new(2),
                    )
        }),
        "the rule is in the configuration: {saved:?}"
    );
}

/// With a whitelist a listed window is the one that tiles, so a rule the
/// editor labels "Float these windows" would make its windows stop floating:
/// the opposite of what the reader asked. The session refuses it and writes
/// nothing.
#[test]
fn a_float_rule_is_refused_when_the_floating_list_is_a_whitelist() {
    let (mut session, config_path, _dir) = yaml_session(
        "float_rule_whitelist",
        "layouts: [tall]\nfloating-is-blacklist: false\n",
    );
    let before = session.config().clone();

    let result = apply_change(
        &mut session,
        PreferencesChange::AddRule {
            app: "Firefox".to_owned(),
            condition: RuleCondition::App,
            effect: RuleEffect::Float,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
    );

    assert!(
        result.is_err(),
        "a float rule on a whitelist must be refused, not saved as the opposite"
    );
    assert_eq!(session.config(), &before, "nothing is written");
    let (reloaded, _) = tessera_config::load_config(&config_path).unwrap();
    assert!(
        reloaded.floating.is_empty(),
        "no rule reached the file: {:?}",
        reloaded.floating
    );
}

/// The assignment rows the preferences window lists, as `(id, workspace)`.
fn assignment_ids(session: &App) -> Vec<(String, u32)> {
    preferences_model(session)
        .workspace_assignment_rows
        .into_iter()
        .map(|row| {
            let tessera_core::rules::DestinationWorkspace::Named(workspace) =
                row.destination.workspace
            else {
                panic!("a saved workspace assignment has a named destination");
            };
            (row.id, workspace.raw())
        })
        .collect()
}

const ASSIGNMENTS_YAML: &str = "layouts: [tall]
workspace-assignments:
  - id: first
    workspace: 0
  - id: second
    workspace: 1
    note: keep-me
";

#[test]
fn editing_keeps_unknown_fields() {
    let (mut session, config_path, _dir) =
        yaml_session("assignment_unknown_fields", ASSIGNMENTS_YAML);

    let result = apply_change(
        &mut session,
        PreferencesChange::RemoveWorkspaceAssignment { index: 0 },
    );
    assert_eq!(result, Ok(None));

    assert_eq!(assignment_ids(&session), vec![("second".to_owned(), 1)]);
    let saved = std::fs::read_to_string(&config_path).unwrap();
    assert!(
        saved.contains("note: keep-me"),
        "the field of the row that stays is in the saved file: {saved}"
    );
    assert!(!saved.contains("first"), "the removed row is gone: {saved}");
}

#[test]
fn removing_a_workspace_rule_can_be_undone() {
    let text = ASSIGNMENTS_YAML.replace(
        "workspace: 0",
        "workspace: 0\n    monitor: {key: another-machine-output, name: Studio}",
    );
    let (mut session, config_path, _dir) = yaml_session("assignment_undo", &text);
    let before = assignment_ids(&session);
    let removed = preferences_model(&session).workspace_assignment_rows[0].clone();
    let destination = removed.destination.clone();

    apply_change(
        &mut session,
        PreferencesChange::RemoveWorkspaceAssignment { index: 0 },
    )
    .unwrap();
    assert_eq!(assignment_ids(&session).len(), 1);

    let result = apply_change(
        &mut session,
        PreferencesChange::RestoreWorkspaceAssignment {
            index: 0,
            row: removed,
        },
    );
    assert_eq!(result, Ok(None));

    assert_eq!(
        assignment_ids(&session),
        before,
        "the rule is back at its original position"
    );
    let saved = std::fs::read_to_string(&config_path).unwrap();
    let (loaded, _) = tessera_config::load_config(&config_path).unwrap();
    assert_eq!(loaded.window_workspaces()[0].destination, destination);
    assert!(
        saved.contains("note: keep-me"),
        "the other rule kept its field through remove and restore: {saved}"
    );
}

#[test]
fn removing_a_workspace_rule_that_is_not_listed_is_refused_and_changes_nothing() {
    let (mut session, _config_path, _dir) =
        yaml_session("assignment_out_of_range", ASSIGNMENTS_YAML);
    let confirmed = session.config().clone();

    let result = apply_change(
        &mut session,
        PreferencesChange::RemoveWorkspaceAssignment { index: 5 },
    );

    assert!(result.is_err());
    assert_eq!(session.config(), &confirmed);
}

#[test]
fn moving_a_workspace_rule_reorders_the_file_and_keeps_unknown_fields() {
    let (mut session, config_path, _dir) = yaml_session("assignment_move", ASSIGNMENTS_YAML);

    let result = apply_change(
        &mut session,
        PreferencesChange::MoveWorkspaceAssignment { index: 1, to: 0 },
    );
    assert_eq!(result, Ok(None));

    assert_eq!(
        assignment_ids(&session),
        vec![("second".to_owned(), 1), ("first".to_owned(), 0)]
    );
    let saved = std::fs::read_to_string(&config_path).unwrap();
    assert!(
        saved.find("second").unwrap() < saved.find("first").unwrap(),
        "{saved}"
    );
    assert!(saved.contains("note: keep-me"), "{saved}");
}

#[test]
fn moving_a_workspace_rule_outside_the_list_is_refused_and_changes_nothing() {
    let (mut session, _config_path, _dir) = yaml_session("assignment_move_range", ASSIGNMENTS_YAML);
    let confirmed = session.config().clone();

    let result = apply_change(
        &mut session,
        PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 2 },
    );

    assert!(result.is_err());
    assert_eq!(session.config(), &confirmed);
}

/// An edited row that keeps its list is rewritten where it is: the entry keeps
/// its position and the fields the editor does not know.
#[test]
fn replacing_a_rule_in_its_own_list_keeps_its_place_and_fields() {
    let (mut session, config_path, _dir) = yaml_session("replace_rule_in_place", ASSIGNMENTS_YAML);

    let result = apply_change(
        &mut session,
        PreferencesChange::ReplaceRule {
            source: tessera_ui::preferences::RuleSource::Assignment { index: 1 },
            title_position: 0,
            app: "second".to_owned(),
            condition: RuleCondition::TitleContains("Inbox".to_owned()),
            effect: RuleEffect::Workspace(tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(0),
            )),
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
    );
    assert_eq!(result, Ok(None));

    assert_eq!(
        assignment_ids(&session),
        vec![("first".to_owned(), 0), ("second".to_owned(), 0)],
        "the row is rewritten where it was"
    );
    let rows = preferences_model(&session).workspace_assignment_rows;
    assert_eq!(
        rows[1].window_titles,
        [RuleCondition::TitleContains(String::new()).pattern_for("Inbox")],
        "the title the editor sent is saved"
    );
    let saved = std::fs::read_to_string(&config_path).unwrap();
    assert!(
        saved.contains("note: keep-me"),
        "the rewritten row keeps its field: {saved}"
    );
}

/// An edited app name must survive: the row keeps its place and extra fields
/// but the entry takes the new app.
#[test]
fn replacing_a_rule_in_its_own_list_saves_the_edited_app() {
    let (mut session, config_path, _dir) = yaml_session("replace_rule_app", ASSIGNMENTS_YAML);

    let result = apply_change(
        &mut session,
        PreferencesChange::ReplaceRule {
            source: tessera_ui::preferences::RuleSource::Assignment { index: 1 },
            title_position: 0,
            app: "renamed".to_owned(),
            condition: RuleCondition::TitleContains(String::new()),
            effect: RuleEffect::Workspace(tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(1),
            )),
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
    );
    assert_eq!(result, Ok(None));

    assert_eq!(
        assignment_ids(&session),
        vec![("first".to_owned(), 0), ("renamed".to_owned(), 1)],
        "the edited app is saved where the row was"
    );
    let saved = std::fs::read_to_string(&config_path).unwrap();
    assert!(saved.contains("renamed"), "the file holds the app: {saved}");
    assert!(saved.contains("note: keep-me"), "extra field kept: {saved}");
}

/// A row among several titles cannot rename the shared entry: with a changed
/// app it leaves the entry and joins the end of the list as its own entry.
#[test]
fn replacing_the_app_of_a_row_among_several_titles_splits_it_off() {
    let yaml = "layouts: [tall]
workspace-assignments:
  - id: shared
    workspace: 0
    window-titles: [One, Two]
    note: keep-me
";
    let (mut session, config_path, _dir) = yaml_session("replace_rule_split", yaml);

    let result = apply_change(
        &mut session,
        PreferencesChange::ReplaceRule {
            source: tessera_ui::preferences::RuleSource::Assignment { index: 0 },
            title_position: 0,
            app: "renamed".to_owned(),
            condition: RuleCondition::TitleContains("Inbox".to_owned()),
            effect: RuleEffect::Workspace(tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(0),
            )),
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
    );
    assert_eq!(result, Ok(None));

    assert_eq!(
        assignment_ids(&session),
        vec![("shared".to_owned(), 0), ("renamed".to_owned(), 0)],
        "the old entry stays, the edited row joins the end"
    );
    let rows = preferences_model(&session).workspace_assignment_rows;
    assert_eq!(rows[0].window_titles, ["Two"], "the other title stays");
    assert_eq!(
        rows[1].window_titles,
        [RuleCondition::TitleContains(String::new()).pattern_for("Inbox")]
    );
    let saved = std::fs::read_to_string(&config_path).unwrap();
    assert!(saved.contains("note: keep-me"), "extra field kept: {saved}");
}

/// An edited row whose effect belongs to the other list leaves its entry and
/// joins the end of that list, in one write.
#[test]
fn replacing_a_rule_with_another_effect_moves_it_to_the_other_list() {
    let (mut session, config_path, _dir) = yaml_session("replace_rule_moves", ASSIGNMENTS_YAML);

    let result = apply_change(
        &mut session,
        PreferencesChange::ReplaceRule {
            source: tessera_ui::preferences::RuleSource::Assignment { index: 0 },
            title_position: 0,
            app: "first".to_owned(),
            condition: RuleCondition::App,
            effect: RuleEffect::Float,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
    );
    assert_eq!(result, Ok(None));

    assert_eq!(assignment_ids(&session), vec![("second".to_owned(), 1)]);
    assert!(
        session
            .config()
            .floating
            .iter()
            .any(|bundle| bundle.bundle_id == "first" && bundle.window_titles.is_empty()),
        "the row floats now: {:?}",
        session.config().floating
    );
    let (reloaded, _) = tessera_config::load_config(&config_path).unwrap();
    assert!(
        reloaded
            .floating
            .iter()
            .any(|bundle| bundle.bundle_id == "first"),
        "the move reached the file: {:?}",
        reloaded.floating
    );
}

/// Asked to, a saved workspace rule also sends the open windows it matches
/// to its workspace; windows it does not match stay.
#[rstest::rstest]
#[case::legacy_workspace(false)]
#[case::workspace_and_monitor(true)]
fn a_saved_rule_can_be_applied_to_the_open_windows(#[case] monitor: bool) {
    use tessera_backend::{BackendEvent, WindowId};

    let metadata = |title: &str| tessera_backend::facets::WindowMetadata {
        title: title.into(),
        instance: "firefox".into(),
        class: "Firefox".into(),
        app_names: Vec::new(),
        pid: None,
        own_process: tessera_core::observed::Observed::Known(false),
        parent: tessera_core::observed::ParentRelation::KnownNone,
        window_types: vec![],
        accepts_input: None,
        minimum_size: None,
        maximum_size: None,
    };
    let mut open = common::snapshot();
    for id in [4, 5] {
        open.windows.push(common::window(
            id,
            common::SCREEN_A,
            common::rect(0, 0, 300, 300),
        ));
    }
    let mut fx = common::fixture_with("layouts: [tall]\n", Some(open));
    for (id, title) in [
        (4, "Inbox (3) - Mozilla Firefox"),
        (5, "News - Mozilla Firefox"),
    ] {
        fx.shared
            .metadata
            .lock()
            .unwrap()
            .insert(WindowId::new(id), metadata(title));
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowAppeared(WindowId::new(id)));
    }
    fx.handle(Input::Tick).unwrap();
    let _ = fx.shared.take();

    let rule = (
        "Firefox".to_owned(),
        RuleCondition::TitleContains("Inbox".to_owned()),
        RuleEffect::Workspace(tessera_core::RuleDestination {
            workspace: tessera_core::DestinationWorkspace::Named(tessera_core::WorkspaceId::new(2)),
            monitor: if monitor {
                tessera_core::DestinationMonitor::Stable(
                    tessera_core::StableMonitor::new("port-b", "B").unwrap(),
                )
            } else {
                tessera_core::DestinationMonitor::Any
            },
        }),
    );
    apply_change(
        &mut fx.session,
        PreferencesChange::AddRule {
            app: rule.0.clone(),
            condition: rule.1.clone(),
            effect: rule.2.clone(),
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
    )
    .expect("the rule is saved");
    apply_change(
        &mut fx.session,
        PreferencesChange::ApplyRuleToOpenWindows {
            app: rule.0,
            condition: rule.1,
            effect: rule.2,
        },
    )
    .expect("the rule reaches the open windows");
    fx.handle(Input::Tick).unwrap();
    if monitor {
        let sent = fx.shared.take();
        assert!(
            sent.iter().any(|line| line == "geometry:4:1000,0,300x300"),
            "{sent:?}"
        );
        assert!(!sent.iter().any(|line| line == "workspace:4:2"), "{sent:?}");

        let mut landed = fx.shared.inventory.lock().unwrap();
        let matching = landed
            .as_mut()
            .unwrap()
            .windows
            .iter_mut()
            .find(|window| window.window == WindowId::new(4))
            .unwrap();
        *matching = common::window(4, common::SCREEN_B, common::rect(1000, 0, 300, 300));
        drop(landed);
        fx.handle(Input::Tick).unwrap();
    }

    let moves = fx.shared.take();
    assert!(
        moves.iter().any(|line| line == "workspace:4:2"),
        "the matching open window is sent to the workspace: {moves:?}"
    );
    assert!(
        !moves.iter().any(|line| line.starts_with("workspace:5:")),
        "the window the rule does not match stays: {moves:?}"
    );
}

#[test]
fn set_bindings_exchanges_two_commands_in_one_write() {
    let (mut session, path, _dir) = create_test_session().unwrap();
    let before = tessera_app::wiring::preferences_model(&session)
        .bindings
        .unwrap();
    let mut swap = before.clone();
    let mut commands = before
        .commands
        .iter()
        .filter(|(_, v)| matches!(v, tessera_settings::shortcuts::CommandBinding::Key(_)));
    let (a, x) = commands.next().unwrap();
    let (b, y) = commands.next().unwrap();
    swap.commands.insert(a.clone(), y.clone());
    swap.commands.insert(b.clone(), x.clone());
    for table in [swap, before] {
        apply_change(
            &mut session,
            PreferencesChange::SetBindings(Box::new(table.clone())),
        )
        .unwrap();
        let (loaded, _) = tessera_config::load_config(&path).unwrap();
        assert_eq!(loaded.bindings().unwrap().commands, table.commands);
    }
}

#[test]
fn a_refused_minimum_answers_the_page_without_a_second_notification() {
    let fx = common::fixture_with(
        "layouts: [tall]\nfloat-small-windows: false\n",
        Some(one_output_with_windows(
            common::rect(0, 0, 1000, 800),
            &[common::rect(10, 10, 600, 600); 3],
        )),
    );
    let session = Rc::new(RefCell::new(common::reopen(&fx.config, &fx.shared)));
    let recorder = Rc::new(common::Recorder::default());
    let notifier =
        Notifier::with_strategies(NotificationStyle::Hud, recorder.clone(), recorder.clone());
    let on_change = preferences_on_change(
        Rc::clone(&session),
        Rc::default(),
        Rc::new(RefCell::new(notifier)),
        Rc::new(Cell::new("en")),
        tessera_i18n::LocaleEnv::new(Some("en"), &[]),
    );
    let before = std::fs::read(&fx.config).unwrap();
    let failure = on_change(PreferencesChange::SetWindowMinimumWidth(600)).unwrap_err();
    let ChangeFailure::Rejected(text) = failure else {
        panic!("the page must reject the edit");
    };
    assert!(
        text.contains("minimum window size in the preferences"),
        "{text}"
    );
    assert!(recorder.0.borrow().is_empty());
    assert_eq!(session.borrow().config().window_minimum_width, 0);
    assert_eq!(std::fs::read(&fx.config).unwrap(), before);
}
