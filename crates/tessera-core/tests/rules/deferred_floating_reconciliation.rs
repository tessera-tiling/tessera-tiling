// SPDX-License-Identifier: GPL-3.0-or-later
//! Stale deferred floating rules are cleared and reconciled on config reload
//! and when a rule changes from floating to area-assigned.

use std::sync::Arc;

use crate::rules::windows::window_on;

use tessera_core::geometry::Rect;
use tessera_core::handle::SessionEpoch;
use tessera_core::layout::WindowId;
use tessera_core::model::{IdentityField, OutputId, Session, WorkspaceId};
use tessera_core::observed::{ObservedChange, ObservedSnapshot, Window};
use tessera_core::rules::{WindowRule, WindowRuleSet, WorkspaceRule};

fn snapshot(
    screen: Option<Rect>,
    outputs: Vec<tessera_core::observed::Output>,
    active_workspace: WorkspaceId,
    windows: Vec<Window>,
) -> ObservedSnapshot {
    ObservedSnapshot {
        epoch: SessionEpoch::initial(),
        screen,
        screen_space: None,
        work_area_source: tessera_core::observed::WorkAreaSource::TesseraComputedFromReservations,
        class_field: IdentityField::WmClass,
        outputs,
        workspaces: Vec::new(),
        count_known: false,
        active_workspace,
        outputs_on_every_workspace: Vec::new(),
        windows,
        active_window: None,
    }
}

fn window_with_class(id: u64, output: OutputId, workspace: WorkspaceId, class: &str) -> Window {
    let frame = Rect::new(0, 0, 800, 600).unwrap();
    let mut window = window_on(id, output, workspace);
    window.observed.frame = Some(frame);
    window.observed.client = Some(frame);
    window.observed.identity.class = class.into();
    window.observed.identity.instance = class.into();
    window
}

fn session_with_windows(output: OutputId, workspace: WorkspaceId, windows: Vec<Window>) -> Session {
    let work_area = Rect::new(0, 0, 1920, 1080).unwrap();
    let mut session = Session::default();
    session.set_work_area(output, work_area);
    session.observe(ObservedChange::Rebuild(snapshot(
        Some(work_area),
        session.outputs.clone(),
        workspace,
        windows,
    )));
    session
}

#[test]
fn config_reload_clears_stale_deferred_floating_rules_and_tiles_window() {
    let output = OutputId::new(0);
    let workspace = WorkspaceId::new(0);
    let stale_deferred: Arc<WindowRuleSet> = WindowRuleSet {
        floating_rules: vec![WindowRule::new("editor")],
        float_small_windows: false,
        ..WindowRuleSet::default()
    }
    .normalize();

    let mut editor = window_with_class(1, output, workspace, "editor");
    editor
        .model
        .set_rule_float(tessera_core::rules::FloatReason::ConfiguredFloating);
    editor.model.deferred_rules = Some(Arc::clone(&stale_deferred));

    let mut user_floated = window_with_class(2, output, workspace, "editor");
    user_floated
        .model
        .set_rule_float(tessera_core::rules::FloatReason::ConfiguredFloating);
    user_floated.model.set_user_float(true);
    user_floated.model.deferred_rules = Some(Arc::clone(&stale_deferred));

    let mut session = session_with_windows(output, workspace, vec![editor, user_floated]);
    assert!(session.window(WindowId::new(1)).unwrap().is_floating());
    assert!(session.tiled_window_ids(output).is_empty());

    // Reloaded configuration no longer floats "editor".
    let reloaded = WindowRuleSet {
        floating_rules: Vec::new(),
        float_small_windows: false,
        ..WindowRuleSet::default()
    }
    .normalize();

    session.reconcile_rules(&reloaded);

    let win1 = session.window(WindowId::new(1)).unwrap();
    assert!(
        win1.model.deferred_rules.is_none(),
        "config reload must clear stale deferred floating rules"
    );
    assert!(
        !win1.is_floating(),
        "reconciled window must stop floating when removed from reloaded rules"
    );
    assert!(
        session.tiled_window_ids(output).contains(&WindowId::new(1)),
        "reconciled window must participate in tiling"
    );
    let placements = session.placements_for_output(output).unwrap();
    assert!(
        placements.iter().any(|p| p.window == WindowId::new(1)),
        "reconciled window must receive a tiled placement"
    );

    // Explicit user float override survives reload, while its deferred snapshot is cleared.
    let win2 = session.window(WindowId::new(2)).unwrap();
    assert!(win2.model.deferred_rules.is_none());
    assert!(
        win2.is_floating(),
        "explicit user float override must survive config reload"
    );

    // A subsequent Rebuild observation must not resurrect stale deferred rules.
    let rebuilt_editor = window_with_class(1, output, workspace, "editor");
    session.observe(ObservedChange::Rebuild(snapshot(
        session.screen,
        session.outputs.clone(),
        workspace,
        vec![rebuilt_editor],
    )));
    assert!(
        session
            .window(WindowId::new(1))
            .unwrap()
            .model
            .deferred_rules
            .is_none()
    );
}

#[test]
fn changing_rule_from_floating_to_area_clears_deferred_entry_and_tiles_window() {
    let output = OutputId::new(0);
    let workspace = WorkspaceId::new(0);
    let stale_deferred: Arc<WindowRuleSet> = WindowRuleSet {
        floating_rules: vec![WindowRule::new("editor"), WindowRule::new("other")],
        float_small_windows: false,
        ..WindowRuleSet::default()
    }
    .normalize();

    let mut editor = window_with_class(1, output, workspace, "editor");
    editor
        .model
        .set_rule_float(tessera_core::rules::FloatReason::ConfiguredFloating);
    editor.model.deferred_rules = Some(Arc::clone(&stale_deferred));

    let mut other = window_with_class(2, output, workspace, "other");
    other
        .model
        .set_rule_float(tessera_core::rules::FloatReason::ConfiguredFloating);
    other.model.deferred_rules = Some(Arc::clone(&stale_deferred));

    let mut user_floated = window_with_class(3, output, workspace, "editor");
    user_floated
        .model
        .set_rule_float(tessera_core::rules::FloatReason::ConfiguredFloating);
    user_floated.model.set_user_float(true);
    user_floated.model.deferred_rules = Some(Arc::clone(&stale_deferred));

    let mut session = session_with_windows(output, workspace, vec![editor, other, user_floated]);
    assert!(session.window(WindowId::new(1)).unwrap().is_floating());
    assert!(session.window(WindowId::new(2)).unwrap().is_floating());

    // The "editor" rule changed from floating to area-assigned (workspace 0).
    let updated = WindowRuleSet {
        floating_rules: vec![WindowRule::new("other")],
        workspace_rules: vec![WorkspaceRule::new("editor", 0)],
        float_small_windows: false,
        ..WindowRuleSet::default()
    }
    .normalize();

    session.reconcile_workspace_rules(&updated);

    let win1 = session.window(WindowId::new(1)).unwrap();
    assert!(
        win1.model.deferred_rules.is_none(),
        "matching window must have its stale deferred floating rule cleared"
    );
    assert!(
        !win1.is_floating(),
        "window moved from floating to area rule must no longer float"
    );
    assert!(
        session.tiled_window_ids(output).contains(&WindowId::new(1)),
        "window moved from floating to area rule must participate in tiling"
    );
    let placements = session.placements_for_output(output).unwrap();
    assert!(
        placements.iter().any(|p| p.window == WindowId::new(1)),
        "window moved from floating to area rule must receive a tiled placement"
    );

    // Unrelated window keeps its deferred floating snapshot and stays floating.
    let win2 = session.window(WindowId::new(2)).unwrap();
    assert!(
        win2.model.deferred_rules.is_some(),
        "unrelated window must keep its deferred rules"
    );
    assert!(win2.is_floating());

    // User-floated matching window clears stale deferred rules but stays user-floated.
    let win3 = session.window(WindowId::new(3)).unwrap();
    assert!(win3.model.deferred_rules.is_none());
    assert!(win3.is_floating());
}

#[test]
fn title_scoped_area_rule_reconciles_only_matching_title() {
    let output = OutputId::new(0);
    let workspace = WorkspaceId::new(0);
    let stale_deferred: Arc<WindowRuleSet> = WindowRuleSet {
        floating_rules: vec![WindowRule::new("browser")],
        float_small_windows: false,
        ..WindowRuleSet::default()
    }
    .normalize();

    let mut docs = window_with_class(1, output, workspace, "browser");
    docs.model
        .set_rule_float(tessera_core::rules::FloatReason::ConfiguredFloating);
    docs.model.deferred_rules = Some(Arc::clone(&stale_deferred));

    let mut music = window_with_class(2, output, workspace, "browser");
    music
        .model
        .set_rule_float(tessera_core::rules::FloatReason::ConfiguredFloating);
    music.model.deferred_rules = Some(Arc::clone(&stale_deferred));

    let mut session = session_with_windows(output, workspace, vec![docs, music]);

    let updated = WindowRuleSet {
        floating_rules: Vec::new(),
        workspace_rules: vec![WorkspaceRule {
            id: "browser".into(),
            window_titles: vec!["Docs".into()],
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(0),
            ),
            scope: None,
            enabled: true,
        }],
        float_small_windows: false,
        ..WindowRuleSet::default()
    }
    .normalize();

    session.reconcile_workspace_rules_with_titles(&updated, |id| match id.raw() {
        1 => Some("Project Docs".into()),
        2 => Some("Music Player".into()),
        _ => None,
    });

    let win1 = session.window(WindowId::new(1)).unwrap();
    assert!(win1.model.deferred_rules.is_none());
    assert!(!win1.is_floating());
    assert!(session.tiled_window_ids(output).contains(&WindowId::new(1)));

    let win2 = session.window(WindowId::new(2)).unwrap();
    assert!(win2.model.deferred_rules.is_some());
    assert!(win2.is_floating());
}
