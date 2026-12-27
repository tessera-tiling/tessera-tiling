// SPDX-License-Identifier: GPL-3.0-or-later
//! Workspace rules and workspace tags.

mod native_workspace_rules {
    use crate::model::seams::*;
    use crate::model::windows::window;
    use tessera_core::commands::{Command, Effect, apply_command};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::WindowId;
    use tessera_core::model::{OutputId, Session, WorkspaceId};
    use tessera_core::observed::{Window, WindowMembership};
    use tessera_core::rules::{RuleDestination, WindowRuleSet, WorkspaceRule};

    fn with_identity(id: u64, instance: &str, class: &str) -> Window {
        let mut w = window(id);
        w.observed.identity.instance = instance.into();
        w.observed.identity.class = class.into();
        w
    }

    fn make_rule(id: &str, titles: &[&str], workspace: u32) -> WorkspaceRule {
        WorkspaceRule {
            enabled: true,
            id: id.to_string(),
            window_titles: titles.iter().map(|s| (*s).to_string()).collect(),
            destination: RuleDestination::named(WorkspaceId::new(workspace)),
            scope: None,
        }
    }

    #[test]
    fn exact_window_class_matching_assigns_to_target_workspace() {
        let rules = WindowRuleSet {
            workspace_rules: vec![
                make_rule("Slack", &[], 1),
                make_rule("org.gnome.Terminal", &[], 2),
                make_rule("Code", &["^Workspace:.*"], 3),
            ],
            ..WindowRuleSet::default()
        };

        // Match exact class
        let slack_window = with_identity(1, "slack", "Slack");
        assert_eq!(
            workspace_for(&slack_window, &rules, None),
            Some(WorkspaceId::new(1))
        );

        // Match exact instance when class differs or is generic
        let term_window = with_identity(2, "org.gnome.Terminal", "Gnome-terminal");
        assert_eq!(
            workspace_for(&term_window, &rules, None),
            Some(WorkspaceId::new(2))
        );

        // Case-insensitive exact match
        let slack_lower = with_identity(3, "slack", "slack");
        assert_eq!(
            workspace_for(&slack_lower, &rules, None),
            Some(WorkspaceId::new(1))
        );

        // Title refinement matching
        let code_window = with_identity(4, "code", "Code");
        assert_eq!(
            workspace_for(&code_window, &rules, Some("Workspace: Project A")),
            Some(WorkspaceId::new(3))
        );
        assert_eq!(workspace_for(&code_window, &rules, Some("Welcome")), None);
    }

    #[test]
    fn wildcard_pattern_matching_evaluates_deterministically() {
        let rules = WindowRuleSet {
            workspace_rules: vec![
                make_rule("dev-*-suite", &[], 1),
                make_rule("term?", &[], 2),
                make_rule("[a-z]app", &[], 3),
                make_rule("{discord,element}", &[], 4),
                make_rule("*a*a*a*b", &[], 5),
            ],
            ..WindowRuleSet::default()
        };

        // Prefix/infix/suffix glob matching
        let dev_window = with_identity(10, "dev-rust-suite", "DevSuite");
        assert_eq!(
            workspace_for(&dev_window, &rules, None),
            Some(WorkspaceId::new(1))
        );

        // Single character wildcard
        let term_window = with_identity(11, "term1", "Terminal");
        assert_eq!(
            workspace_for(&term_window, &rules, None),
            Some(WorkspaceId::new(2))
        );

        // Character range wildcard
        let app_window = with_identity(12, "xapp", "XApp");
        assert_eq!(
            workspace_for(&app_window, &rules, None),
            Some(WorkspaceId::new(3))
        );

        // Brace expansion alternation
        let discord_window = with_identity(13, "discord", "Discord");
        assert_eq!(
            workspace_for(&discord_window, &rules, None),
            Some(WorkspaceId::new(4))
        );
        let element_window = with_identity(14, "element", "Element");
        assert_eq!(
            workspace_for(&element_window, &rules, None),
            Some(WorkspaceId::new(4))
        );

        // Pathological pattern check: glob-match executes linearly without backtracking blowup
        let pathological_window =
            with_identity(15, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "Pathological");
        assert_eq!(workspace_for(&pathological_window, &rules, None), None);

        let matching_pathological =
            with_identity(16, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaab", "Pathological");
        assert_eq!(
            workspace_for(&matching_pathological, &rules, None),
            Some(WorkspaceId::new(5))
        );
    }

    #[test]
    fn rule_precedence_order_first_matching_rule_wins() {
        let rules = WindowRuleSet {
            workspace_rules: vec![
                make_rule("editor-special", &[], 1),
                make_rule("editor-*", &[], 2),
                make_rule("*", &[], 9),
            ],
            ..WindowRuleSet::default()
        };

        // Most specific matches rule 1 first
        let special = with_identity(20, "editor-special", "EditorSpecial");
        assert_eq!(
            workspace_for(&special, &rules, None),
            Some(WorkspaceId::new(1))
        );

        // Matches wildcard rule 2 before catch-all rule 3
        let generic_editor = with_identity(21, "editor-nano", "EditorNano");
        assert_eq!(
            workspace_for(&generic_editor, &rules, None),
            Some(WorkspaceId::new(2))
        );

        // Unmatched by editor rules, falls through to catch-all rule 3
        let browser = with_identity(22, "browser", "Browser");
        assert_eq!(
            workspace_for(&browser, &rules, None),
            Some(WorkspaceId::new(9))
        );

        // Verification of list order: catch-all placed first shadows later rules
        let shadowed_rules = WindowRuleSet {
            workspace_rules: vec![make_rule("*", &[], 9), make_rule("editor-special", &[], 1)],
            ..WindowRuleSet::default()
        };
        assert_eq!(
            workspace_for(&special, &shadowed_rules, None),
            Some(WorkspaceId::new(9))
        );
    }

    #[test]
    fn add_window_keeps_the_snapshot_workspace_and_does_not_apply_rules() {
        let rules = WindowRuleSet {
            workspace_rules: vec![make_rule("specific-app", &[], 1)],
            ..WindowRuleSet::default()
        };
        let mut state = Session::default();
        state.set_work_area(OutputId::new(0), Rect::new(0, 0, 1200, 900).unwrap());
        state.workspace = WorkspaceId::new(3);

        // No rule matches; the snapshot stays on the observed workspace (0, not the active 3).
        let unmatched = with_identity(30, "unmatched-tool", "UnmatchedTool");
        assert_eq!(workspace_for(&unmatched, &rules, None), None);
        let effects = apply_command(&mut state, Command::AddWindow(Box::new(unmatched)))
            .unwrap()
            .effects;
        assert_eq!(effects, Vec::<Effect>::new());
        let stored = state.window(WindowId::new(30)).expect("window registered");
        assert_eq!(
            stored.observed.membership,
            WindowMembership::One(WorkspaceId::new(0))
        );

        // A rule matches, but the core does not apply it: the window is stored as observed.
        let matched = with_identity(31, "specific-app", "specific-app");
        assert_eq!(
            workspace_for(&matched, &rules, None),
            Some(WorkspaceId::new(1))
        );
        let effects = apply_command(&mut state, Command::AddWindow(Box::new(matched)))
            .unwrap()
            .effects;
        assert_eq!(effects, Vec::<Effect>::new());
        let stored = state.window(WindowId::new(31)).expect("window registered");
        assert_eq!(
            stored.observed.membership,
            WindowMembership::One(WorkspaceId::new(0))
        );
    }
}

mod native_workspace_tags {
    use crate::model::commands_support::apply_and_confirm as apply_command;
    use tessera_core::commands::Command;
    use tessera_core::error::CoreError;
    use tessera_core::model::{Session, WorkspaceId};

    fn state_with_workspaces(count: u32) -> Session {
        let mut state = Session::default();
        crate::model::commands_support::set_workspaces(&mut state, count);
        state
    }

    #[test]
    fn switching_workspace_updates_active_workspace_deterministically() {
        let mut state = state_with_workspaces(4);

        for index in [2, 0, 3, 1] {
            apply_command(
                &mut state,
                Command::SelectWorkspace(WorkspaceId::new(index)),
            )
            .unwrap();
            assert_eq!(state.workspace, WorkspaceId::new(index));
        }
    }

    #[test]
    fn selecting_workspace_outside_known_index_boundary_returns_error() {
        let mut state = state_with_workspaces(3);

        let result = apply_command(
            &mut state,
            Command::SetWorkspaceLayout {
                workspace: WorkspaceId::new(3),
                layout: tessera_core::layout::LayoutId::Tall,
            },
        );

        assert_eq!(result, Err(CoreError::InvalidWorkspace(3)));
    }
}
