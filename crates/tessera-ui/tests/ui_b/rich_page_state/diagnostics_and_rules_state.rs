// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn diagnostics_state_reports_the_session_facts_and_its_warnings() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let title = localizer.text("ui-preferences-title");
    let mut model = PreferencesModel::new(&localizer);

    // Before the session reports a snapshot.
    let diag = DiagnosticsState::new(model.clone(), Rc::clone(&localizer));
    let report = diag.report();
    assert!(report.starts_with(&format!("# {title}\n")), "{report}");
    assert!(report.contains("- locale: en"), "{report}");
    assert!(
        report.contains(&localizer.text("ui-debug-no-snapshot")),
        "the report says no snapshot was provided: {report}"
    );
    assert!(!report.contains("write_failure"), "{report}");
    let missing = localizer.text("ui-debug-no-snapshot");
    assert_ne!(missing, "ui-debug-no-snapshot", "the catalog words it");
    assert_eq!(diag.windows_count_text(), None);
    assert_eq!(diag.warning_texts(), None, "nothing to warn about yet");
    let snapshot_missing = diag.snapshot_state_text();

    // With a snapshot, a collision and a failed write.
    let divergence_row = DivergenceRow {
        divergence: Divergence {
            window: WindowId::new(7),
            kind: DivergenceKind::Missing,
            attempts: 0,
            exhausted: false,
        },
        app: None,
    };
    model.debug.diagnostic_summary = Some(DiagnosticSummary {
        layout: model.selected_layout,
        scope: model.scope.clone(),
        arrangement: model.arrangement,
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        outputs: Vec::new(),
        window_count: 7,
        managed_window_count: 7,
        tiling_enabled: true,
        divergences: vec![divergence_row.clone()],
        geometry_outcomes: Vec::new(),
        missing_operations: vec![DiagnosticRow {
            message_id: tessera_i18n::ids::UI_DEBUG_OPERATION_ABSENT,
            args: vec![("operation", "move".to_owned())],
        }],
        observation_failures: vec![DiagnosticRow {
            message_id: tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_SNAPSHOT,
            args: vec![("detail", "gone".to_owned())],
        }],
        workspace_layout_warnings: vec![DiagnosticRow {
            message_id: tessera_i18n::ids::UI_DEBUG_WORKSPACE_INDEX_OUT_OF_RANGE,
            args: vec![("index", "9".to_owned())],
        }],
        workspace_assignment_diagnostics: vec![DiagnosticRow {
            message_id: tessera_i18n::ids::UI_DEBUG_WORKSPACE_ASSIGNMENT_OUT_OF_RANGE,
            args: vec![
                ("window", "0x0000002a".to_owned()),
                ("index", "8".to_owned()),
            ],
        }],
        config_warnings: vec![DiagnosticRow {
            message_id: tessera_i18n::ids::UI_ABOUT_WARNING_SAVE_FAILED,
            args: vec![("detail", "bad selector".to_owned())],
        }],
    });
    model.shortcuts.collisions.push(ShortcutCollisionRow {
        command: ShortcutAction::CycleLayoutForward.action_id().into(),
        accelerator: "<Super>space".to_owned(),
        owner: "org.example.Owner".to_owned(),
    });
    model.debug.last_write_failure =
        Some("disk full writing /home/someone/tessera.toml".to_owned());
    let diag = DiagnosticsState::new(model, Rc::clone(&localizer));

    assert_ne!(diag.snapshot_state_text(), snapshot_missing);
    let windows = diag
        .windows_count_text()
        .expect("a snapshot counts windows");
    assert!(windows.contains('7'), "{windows}");
    let warnings = diag.warning_texts().expect("there are warnings");
    let row = |id: &'static str, pairs: &[(&'static str, &str)]| {
        localizer.text_with_pairs(
            id,
            &pairs
                .iter()
                .map(|(k, v)| (*k, (*v).to_owned()))
                .collect::<Vec<_>>(),
        )
    };
    let divergence = divergence_text(&divergence_row, &localizer);
    assert_eq!(
        warnings,
        [
            divergence,
            row("ui-debug-operation-absent", &[("operation", "move")]),
            row("ui-debug-observation-stage-snapshot", &[("detail", "gone")]),
            row("ui-debug-workspace-index-out-of-range", &[("index", "9")]),
            row(
                "ui-debug-workspace-assignment-out-of-range",
                &[("window", "0x0000002a"), ("index", "8")]
            ),
            row(
                "ui-about-warning-save-failed",
                &[("detail", "bad selector")]
            ),
            row(
                "ui-about-warning-shortcut",
                &[
                    (
                        "action",
                        &ShortcutActionExt::message_id(&ShortcutAction::CycleLayoutForward)
                            .text(&localizer)
                    ),
                    ("owner", "org.example.Owner")
                ]
            ),
            row(
                "ui-about-warning-save-failed",
                &[("detail", "disk full writing /home/someone/tessera.toml")]
            ),
        ],
        "divergences, missing operations, observation failures, workspace warnings, \
     assignment diagnostics, config warnings, shortcut conflicts, then the last write failure"
    );

    let report = diag.report();
    assert!(
        !report.contains("/home/someone"),
        "the report redacts absolute paths: {report}"
    );
}

/// A key the session cannot register is no conflict (nobody holds it) and never reads with a
/// reason as its owner; a key another owner holds reads with that owner's name.
#[test]
fn about_warns_only_of_chords_another_owner_holds() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    let row = |action: ShortcutAction, owner: &str| ShortcutCollisionRow {
        command: action.action_id().into(),
        accelerator: "<Super>space".to_owned(),
        owner: owner.to_owned(),
    };
    let refusal = "The system does not recognise this key, so the shortcut does not work.";
    model
        .shortcuts
        .collisions
        .push(row(ShortcutAction::CycleLayoutForward, refusal));
    model
        .shortcuts
        .collision_holders
        .insert(ShortcutAction::CycleLayoutForward.action_id().into(), None);
    let diag = DiagnosticsState::new(model.clone(), Rc::clone(&localizer));
    assert_eq!(diag.conflicts_title(), None, "a refusal is no conflict");
    assert_eq!(diag.shortcuts_link(), None);
    assert!(
        diag.warning_texts()
            .unwrap_or_default()
            .iter()
            .all(|text| !text.contains("recognise")),
        "no reason sentence among the warnings"
    );

    model.shortcuts.collisions.push(row(
        ShortcutAction::CycleLayoutBackward,
        "Already used by firefox.",
    ));
    model.shortcuts.collision_holders.insert(
        ShortcutAction::CycleLayoutBackward.action_id().into(),
        Some("firefox".to_owned()),
    );
    let diag = DiagnosticsState::new(model, Rc::clone(&localizer));
    let action =
        ShortcutActionExt::message_id(&ShortcutAction::CycleLayoutBackward).text(&localizer);
    let expected = localizer.text_with_pairs(
        "ui-about-warning-shortcut",
        &[("action", action), ("owner", "firefox".to_owned())],
    );
    assert_eq!(
        diag.warning_texts().expect("a conflict is a warning"),
        [expected]
    );
    assert!(diag.conflicts_title().is_some());
}

#[test]
fn rules_state_offers_the_open_windows_it_was_given_in_order_and_explains_when_it_has_none() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let model = PreferencesModel::new(&localizer);
    let listed = Rc::new(|| OpenWindows::Listed(vec![terminal(), firefox()]));
    let (rules, _, _) = recording_rules_over(model.clone(), Rc::clone(&localizer), listed, None);
    assert_eq!(rules.open_window_choices(), [terminal(), firefox()]);
    assert_eq!(rules.windows_note(&rules.open_windows()), None);

    let (rules, _, _) = recording_rules_over(model, Rc::clone(&localizer), no_windows(), None);
    assert!(rules.open_window_choices().is_empty());

    let text = |id: &str| {
        let text = localizer.text(id);
        assert_ne!(text, id, "the catalog words {id}");
        text
    };
    assert_eq!(
        rules.windows_note(&OpenWindows::Listed(Vec::new())),
        Some(text("ui-window-picker-empty"))
    );
    assert_eq!(
        rules.windows_note(&OpenWindows::Unsupported),
        Some(text("ui-window-picker-unsupported"))
    );
    let failed = rules
        .windows_note(&OpenWindows::Failed("xcb exploded".to_owned()))
        .expect("a failed listing is explained");
    assert!(failed.contains("xcb exploded"), "{failed}");
    assert!(!failed.contains("ui-window-picker-failed"), "{failed}");

    // How step one names a window: the application and its title, without the
    // instance and without the area.
    let label = rules.window_label(&firefox());
    for part in ["org.mozilla.firefox", "Mozilla Firefox"] {
        assert!(label.contains(part), "{part} in {label}");
    }
    assert!(!label.contains("navigator"), "{label}");
    let bare = rules.window_label(&terminal());
    assert!(bare.contains("org.gnome.Terminal"), "{bare}");
    assert!(
        bare.contains(&text("ui-window-picker-no-title")),
        "a window without a title says so: {bare}"
    );
    let with_instance = rules.window_label(&OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        instance: "tty-instance".to_owned(),
        ..terminal()
    });
    assert!(!with_instance.contains("tty-instance"), "{with_instance}");
    let area = PreferencesModel::new(&localizer).workspace_name(&localizer, 1);
    let placed = rules.window_label(&OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        workspace: Some(1),
        ..firefox()
    });
    assert!(
        placed.contains("Mozilla Firefox") && !placed.contains(&area),
        "the name of a window says nothing about the area: {placed}"
    );
    assert!(!label.contains(&area), "{label}");
    let named = rules.window_label(&OpenWindowRow {
        identity: Default::default(),
        app_name: Some("Firefox".to_owned()),
        size: None,
        instance: String::new(),
        ..firefox()
    });
    assert!(
        named.contains("Firefox") && !named.contains("org.mozilla.firefox"),
        "the window is named as the user knows the application: {named}"
    );
}

/// The picker names a window "App — title", the shape, in every locale.
#[test]
fn a_window_is_named_by_its_application_and_its_title_with_a_dash() {
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Rc::new(Localizer::with_locale(locale));
        let model = PreferencesModel::new(&localizer);
        let listed = Rc::new(|| OpenWindows::Listed(Vec::new()));
        let (rules, _, _) = recording_rules_over(model, Rc::clone(&localizer), listed, None);
        let label = rules.window_label(&OpenWindowRow {
            identity: Default::default(),
            app_name: Some("Firefox".to_owned()),
            title: Some("Inbox".to_owned()),
            ..firefox()
        });
        assert_eq!(
            label,
            localizer.text_with_pairs(
                "ui-window-picker-candidate",
                &[("app", "Firefox".to_owned()), ("title", "Inbox".to_owned())],
            ),
            "{locale}"
        );
    }
}

#[test]
fn a_blank_system_name_is_no_name_for_the_picker_and_for_the_rule_row() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let model = PreferencesModel::new(&localizer);
    let blank = OpenWindowRow {
        identity: Default::default(),
        app_name: Some("  ".to_owned()),
        ..firefox()
    };
    let listed = Rc::new({
        let blank = blank.clone();
        move || OpenWindows::Listed(vec![blank.clone()])
    });
    let (rules, _, _) = recording_rules_over(model, localizer, listed, None);

    assert_eq!(
        rules.app_display_name("org.mozilla.firefox"),
        "org.mozilla.firefox",
        "the rule row falls back to the id, as the picker does"
    );
    let label = rules.window_label(&blank);
    assert!(
        label.contains("org.mozilla.firefox") && !label.contains("  "),
        "the picker names the window by the id, not by the blank name: {label:?}"
    );
}

#[test]
fn the_click_picker_hands_each_outcome_to_the_page_and_the_page_explains_the_ones_without_a_window()
{
    let localizer = Rc::new(Localizer::with_locale("en"));
    let model = PreferencesModel::new(&localizer);

    let outcomes = [
        ClickPickOutcome::Picked(Box::new(firefox())),
        ClickPickOutcome::Cancelled,
        ClickPickOutcome::Failed("grab refused".to_owned()),
    ];
    for outcome in outcomes {
        let picker = MockPicker::answering(outcome.clone());
        let (rules, _, _) = recording_rules_over(
            model.clone(),
            Rc::clone(&localizer),
            no_windows(),
            Some(picker as Rc<dyn WindowPicker>),
        );
        assert!(rules.has_click_picker());

        let got = Rc::new(RefCell::new(None));
        let sink = Rc::clone(&got);
        let started = rules.start_click_picker(Box::new(move |o| *sink.borrow_mut() = Some(o)));

        assert_eq!(started, Ok(()));
        let got = got.borrow_mut().take().expect("the page hears the outcome");
        assert_eq!(got, outcome, "the outcome reaches the page unchanged");
        match &outcome {
            ClickPickOutcome::Picked(_) => assert_eq!(rules.pick_note(&got), None),
            ClickPickOutcome::Cancelled => assert_eq!(
                rules.pick_note(&got),
                Some(localizer.text("ui-click-pick-cancelled"))
            ),
            ClickPickOutcome::Failed(_) => {
                let note = rules.pick_note(&got).expect("a failed pick is explained");
                assert!(note.contains("grab refused"), "{note}");
            }
        }
    }
    let waiting = localizer.text("ui-click-pick-waiting");
    assert_ne!(waiting, "ui-click-pick-waiting");
    let (rules, _, _) = recording_rules_over(model, Rc::clone(&localizer), no_windows(), None);
    assert_eq!(rules.pick_waiting_text(), waiting);
}

#[test]
fn cancelling_reaches_the_picker_and_a_page_without_one_cannot_start_a_pick() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let model = PreferencesModel::new(&localizer);
    let picker = MockPicker::answering(ClickPickOutcome::Cancelled);
    let (rules, _, _) = recording_rules_over(
        model.clone(),
        Rc::clone(&localizer),
        no_windows(),
        Some(Rc::clone(&picker) as Rc<dyn WindowPicker>),
    );
    rules.cancel_click_picker();
    assert_eq!(picker.cancels.get(), 1, "the picker is told to stop");

    let (rules, _, _) = recording_rules_over(model, Rc::clone(&localizer), no_windows(), None);
    assert!(!rules.has_click_picker());
    rules.cancel_click_picker();
    assert_eq!(
        rules.start_click_picker(Box::new(|_| panic!("no picker, no outcome"))),
        Err(tessera_ui::PickStartError::Unsupported)
    );
    assert_eq!(
        rules.windows_note(&OpenWindows::Unsupported),
        Some(localizer.text("ui-window-picker-unsupported"))
    );
}

#[test]
fn rules_state_counts_the_open_windows_a_rule_would_reach() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let model = PreferencesModel::new(&localizer);
    let windows = Rc::new(|| OpenWindows::Listed(vec![terminal(), firefox(), firefox()]));
    let (rules, _, _) = recording_rules_over(model, localizer, windows, None);

    assert_eq!(
        rules.matching_windows_count("org.mozilla.firefox", &RuleCondition::App),
        2
    );
    assert_eq!(
        rules.matching_windows_count(
            "org.mozilla.firefox",
            &RuleCondition::TitleContains("Mozilla".to_owned())
        ),
        2
    );
    assert_eq!(
        rules.matching_windows_count(
            "org.mozilla.firefox",
            &RuleCondition::TitleContains("Nothing".to_owned())
        ),
        0
    );
    assert_eq!(
        rules.matching_windows_count("org.gnome.Terminal", &RuleCondition::App),
        1
    );
    assert_eq!(rules.matching_windows_count("  ", &RuleCondition::App), 0);
    assert_eq!(
        rules.matching_windows_count("org.unknown", &RuleCondition::App),
        0
    );
}
