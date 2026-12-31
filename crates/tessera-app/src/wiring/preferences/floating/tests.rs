// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::wiring::session_helpers::{MACOS_SLUG, NamedFactory, Script, scripted_session};
use tessera_backend::{FrameExtents, WindowInfo};
use tessera_core::WorkspaceId;
use tessera_ui::preferences::{RuleCondition, RuleEffect, RuleSource};

#[test]
fn rule_refusals_are_localized_and_leave_configuration_unchanged() {
    let (dir, mut session) = crate::wiring::session_helpers::session_with_config(
        "floating-is-blacklist: false\nfloating: [Gimp]\n",
    );
    let path = dir.path().join("tessera.yml");
    let original = std::fs::read_to_string(&path).unwrap();
    let previous = session.config().clone();
    for (change, id) in [
        (
            PreferencesChange::AddRule {
                app: "Gimp".into(),
                condition: RuleCondition::App,
                effect: RuleEffect::Float,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            },
            "error-app-rule-floating-whitelist",
        ),
        (
            PreferencesChange::ReplaceRule {
                source: RuleSource::Floating { index: 0 },
                title_position: 0,
                app: "Gimp".into(),
                condition: RuleCondition::App,
                effect: RuleEffect::Float,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            },
            "error-app-rule-floating-whitelist",
        ),
        (
            PreferencesChange::ApplyRuleToOpenWindows {
                app: "Gimp".into(),
                condition: RuleCondition::App,
                effect: RuleEffect::Both(tessera_core::rules::RuleDestination::named(
                    tessera_core::model::WorkspaceId::new(0),
                )),
            },
            "error-app-rule-unsupported",
        ),
        (
            PreferencesChange::AddRule {
                app: String::new(),
                condition: RuleCondition::App,
                effect: RuleEffect::Float,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            },
            "error-app-rule-unsupported",
        ),
    ] {
        let error = apply_change(&mut session, change).unwrap_err();
        assert_eq!(error.message_id().as_str(), id);
        assert_eq!(error.detail(), None);
        let english = error.render(&tessera_i18n::Localizer::with_locale("en"));
        for locale in tessera_i18n::shipped_locales() {
            let text = error.render(&tessera_i18n::Localizer::with_locale(locale));
            assert_ne!(text, id, "{locale}");
            assert_ne!(text, "rules", "{locale}");
            if locale != "en" {
                assert_ne!(text, english, "{locale}");
            }
        }
        assert_eq!(session.config(), &previous);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    }
}

#[test]
fn saving_a_float_rule_only_changes_open_windows_when_applied_now() {
    static SCRIPT: Script = Script::new();
    static FACTORY: NamedFactory = NamedFactory(MACOS_SLUG, &SCRIPT);
    let frame = Rect::new(0, 0, 600, 600).unwrap();
    let window = |id| WindowInfo {
        window: WindowId::new(id),
        frame,
        client: frame,
        extents: Some(FrameExtents::default()),
        state: tessera_backend_test_support::ordinary(),
        membership: WorkspaceId::new(0).into(),
        output: None,
    };
    for apply_now in [false, true] {
        *SCRIPT.class.lock().unwrap() = "com.apple.TextEdit".into();
        *SCRIPT.windows.lock().unwrap() = vec![window(1)];
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(&path, "layouts: [tall]\nfloat-small-windows: false\n").unwrap();
        let mut session = scripted_session(path.clone(), &FACTORY);
        session.observe_backend().unwrap();
        assert!(
            !session
                .state
                .window(WindowId::new(1))
                .unwrap()
                .is_floating()
        );

        apply_change(
            &mut session,
            PreferencesChange::AddRule {
                app: "com.apple.TextEdit".into(),
                condition: RuleCondition::App,
                effect: RuleEffect::Float,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            },
        )
        .unwrap();
        if apply_now {
            apply_change(
                &mut session,
                PreferencesChange::ApplyRuleToOpenWindows {
                    app: "com.apple.TextEdit".into(),
                    condition: RuleCondition::App,
                    effect: RuleEffect::Float,
                },
            )
            .unwrap();
        }
        for _ in 0..2 {
            session.observe_backend().unwrap();
            assert_eq!(
                session
                    .state
                    .window(WindowId::new(1))
                    .unwrap()
                    .is_floating(),
                apply_now,
                "existing window; apply_now={apply_now}"
            );
        }
        SCRIPT.windows.lock().unwrap().push(window(2));
        session.observe_backend().unwrap();
        assert!(
            session
                .state
                .window(WindowId::new(2))
                .unwrap()
                .is_floating()
        );
        assert_eq!(
            session
                .state
                .window(WindowId::new(1))
                .unwrap()
                .is_floating(),
            apply_now
        );
        assert!(
            tessera_config::load_config(&path)
                .unwrap()
                .0
                .floating
                .iter()
                .any(|rule| rule.bundle_id == "com.apple.TextEdit")
        );
        if !apply_now {
            for threshold in [Some(700), None] {
                apply_change(
                    &mut session,
                    PreferencesChange::SetRules(RuleFields {
                        float_rules: "com.apple.TextEdit".into(),
                        include_rules: String::new(),
                        exclude_rules: String::new(),
                        small_window_threshold: threshold,
                    }),
                )
                .unwrap();
                session.observe_backend().unwrap();
                assert_eq!(
                    session
                        .state
                        .window(WindowId::new(1))
                        .unwrap()
                        .is_floating(),
                    threshold == Some(700),
                    "size policy stays live without applying the saved rule"
                );
            }
        }
    }
}

#[test]
fn editing_a_rule_into_float_only_changes_open_windows_when_applied_now() {
    static SCRIPT: Script = Script::new();
    static FACTORY: NamedFactory = NamedFactory(MACOS_SLUG, &SCRIPT);
    let frame = Rect::new(0, 0, 600, 600).unwrap();
    let window = |id| WindowInfo {
        window: WindowId::new(id),
        frame,
        client: frame,
        extents: Some(FrameExtents::default()),
        state: tessera_backend_test_support::ordinary(),
        membership: WorkspaceId::new(0).into(),
        output: None,
    };
    for apply_now in [false, true] {
        *SCRIPT.class.lock().unwrap() = "com.apple.TextEdit".into();
        *SCRIPT.windows.lock().unwrap() = vec![window(1)];
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        // The saved rule belongs to another app; the edit retargets it.
        std::fs::write(
            &path,
            "layouts: [tall]\nfloat-small-windows: false\nfloating: [com.apple.Notes]\n",
        )
        .unwrap();
        let mut session = scripted_session(path.clone(), &FACTORY);
        session.observe_backend().unwrap();
        assert!(
            !session
                .state
                .window(WindowId::new(1))
                .unwrap()
                .is_floating()
        );

        apply_change(
            &mut session,
            PreferencesChange::ReplaceRule {
                source: RuleSource::Floating { index: 0 },
                title_position: 0,
                app: "com.apple.TextEdit".into(),
                condition: RuleCondition::App,
                effect: RuleEffect::Float,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            },
        )
        .unwrap();
        if apply_now {
            apply_change(
                &mut session,
                PreferencesChange::ApplyRuleToOpenWindows {
                    app: "com.apple.TextEdit".into(),
                    condition: RuleCondition::App,
                    effect: RuleEffect::Float,
                },
            )
            .unwrap();
        }
        for _ in 0..2 {
            session.observe_backend().unwrap();
            assert_eq!(
                session
                    .state
                    .window(WindowId::new(1))
                    .unwrap()
                    .is_floating(),
                apply_now,
                "existing window; apply_now={apply_now}"
            );
        }
        SCRIPT.windows.lock().unwrap().push(window(2));
        session.observe_backend().unwrap();
        assert!(
            session
                .state
                .window(WindowId::new(2))
                .unwrap()
                .is_floating()
        );
        assert_eq!(
            session
                .state
                .window(WindowId::new(1))
                .unwrap()
                .is_floating(),
            apply_now
        );
    }
}

#[test]
fn an_unsupported_saved_destination_can_be_edited_but_not_changed() {
    use crate::wiring::session_helpers::NO_WORKSPACE_MOVE_FACTORY;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "workspace-assignments:\n  - id: editor\n    workspace: 2\n",
    )
    .unwrap();
    let mut app = scripted_session(path, &NO_WORKSPACE_MOVE_FACTORY);
    for (workspace, accepted) in [(2, true), (1, false)] {
        let result = replace_rule(
            &mut app,
            RuleSource::Assignment { index: 0 },
            0,
            "renamed".into(),
            RuleCondition::TitleContains("Draft".into()),
            RuleEffect::Workspace(tessera_core::RuleDestination::named(WorkspaceId::new(
                workspace,
            ))),
            Default::default(),
        );
        assert_eq!(result.is_ok(), accepted, "{result:?}");
    }
    let rules = app.config().window_workspaces();
    assert_eq!(rules[0].id, "renamed");
    assert_eq!(rules[0].named_workspace(), Some(WorkspaceId::new(2)));
}

/// The file may hold a rule for a workspace alone, so the monitor can go where no window is sent to
/// a workspace.
#[test]
fn the_monitor_of_a_rule_with_an_unsupported_workspace_can_be_removed() {
    use crate::wiring::session_helpers::NO_WORKSPACE_MOVE_FACTORY;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "workspace-assignments:\n  - id: editor\n    workspace: 2\n    monitor:\n      key: panel\n      name: Studio\n",
    )
    .unwrap();
    let mut app = scripted_session(path, &NO_WORKSPACE_MOVE_FACTORY);
    let workspace = tessera_core::RuleDestination::named(WorkspaceId::new(2));

    let result = replace_rule(
        &mut app,
        RuleSource::Assignment { index: 0 },
        0,
        "editor".into(),
        RuleCondition::App,
        RuleEffect::Workspace(workspace.clone()),
        Default::default(),
    );

    assert!(result.is_ok(), "{result:?}");
    assert_eq!(app.config().window_workspaces()[0].destination, workspace);
}

#[test]
fn reload_replaces_deferred_floating_rules_and_polarity() {
    static SCRIPT: Script = Script::new();
    static FACTORY: NamedFactory = NamedFactory(MACOS_SLUG, &SCRIPT);
    let frame = Rect::new(0, 0, 600, 600).unwrap();
    *SCRIPT.class.lock().unwrap() = "com.apple.TextEdit".into();
    *SCRIPT.windows.lock().unwrap() = (1..=3)
        .map(|id| WindowInfo {
            window: WindowId::new(id),
            frame,
            client: frame,
            extents: Some(FrameExtents::default()),
            state: tessera_backend_test_support::ordinary(),
            membership: WorkspaceId::new(0).into(),
            output: None,
        })
        .collect();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts: [tall]\nfloat-small-windows: false\n").unwrap();
    let mut session = scripted_session(path.clone(), &FACTORY);
    add_rule(
        &mut session,
        "com.apple.TextEdit".into(),
        RuleCondition::App,
        RuleEffect::Float,
        Default::default(),
    )
    .unwrap();
    session
        .state
        .window_mut(WindowId::new(2))
        .unwrap()
        .model
        .set_user_float(false);
    session
        .state
        .window_mut(WindowId::new(3))
        .unwrap()
        .model
        .set_user_float(true);
    assert!(
        !session
            .state
            .window(WindowId::new(1))
            .unwrap()
            .is_floating()
    );

    for (rules, blacklist, expected) in [
        ("com.apple.TextEdit", true, true),
        ("com.apple.Terminal", true, false),
        ("com.apple.Terminal", false, true),
        ("com.apple.TextEdit", false, false),
    ] {
        std::fs::write(
            &path,
            format!(
                "layouts: [tall]\nfloat-small-windows: false\nfloating: [{rules}]\nfloating-is-blacklist: {blacklist}\n"
            ),
        )
        .unwrap();
        session.reload_config().unwrap();
        session.observe_backend().unwrap();
        assert_eq!(
            session
                .state
                .window(WindowId::new(1))
                .unwrap()
                .is_floating(),
            expected,
            "reloaded {rules}, blacklist={blacklist}"
        );
        assert!(
            !session
                .state
                .window(WindowId::new(2))
                .unwrap()
                .is_floating()
        );
        assert!(
            session
                .state
                .window(WindowId::new(3))
                .unwrap()
                .is_floating()
        );
    }
}

mod workspace_rule;

#[test]
fn add_and_replace_rule_persist_extended_behavior_fields() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: true\n").unwrap();
    let mut session = crate::wiring::session_helpers::isolated_session(path);
    let placement = tessera_core::rules::FloatPlacement {
        x_percent: 20,
        y_percent: 20,
        width_percent: 50,
        height_percent: 50,
    };

    apply_change(
        &mut session,
        PreferencesChange::AddRule {
            app: "org.example.Notes".into(),
            condition: RuleCondition::App,
            effect: RuleEffect::Float,
            open_in_main: true,
            sticky: true,
            open_fullscreen: true,
            float_placement: Some(placement),
        },
    )
    .unwrap();
    let added = &session.config().floating[0];
    assert!(added.open_in_main);
    assert!(added.sticky);
    assert_eq!(added.float_placement, Some(placement));
    assert!(added.open_fullscreen);

    apply_change(
        &mut session,
        PreferencesChange::ReplaceRule {
            source: RuleSource::Floating { index: 0 },
            title_position: 0,
            app: "org.example.Notes".into(),
            condition: RuleCondition::App,
            effect: RuleEffect::Float,
            open_in_main: false,
            sticky: true,
            open_fullscreen: false,
            float_placement: None,
        },
    )
    .unwrap();
    let replaced = &session.config().floating[0];
    assert!(!replaced.open_in_main);
    assert!(replaced.sticky);
    assert_eq!(replaced.float_placement, None);
    assert!(!replaced.open_fullscreen);
}
