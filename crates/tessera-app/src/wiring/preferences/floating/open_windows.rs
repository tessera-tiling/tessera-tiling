// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::*;
use crate::wiring::frame_conciliation::trace::RelayoutCause;
use crate::wiring::workspace::assignments::queue_destination;
use tessera_core::rules::{DestinationWorkspace, workspace_rule_for};
use tessera_ui::preferences::{RuleCondition, RuleEffect};

/// Applies one rule to already-open windows, keeping workspace assignment on
/// the same assignment path as newly observed windows.
pub(super) fn apply_rule_to_open_windows(
    session: &mut App,
    app: String,
    condition: RuleCondition,
    effect: RuleEffect,
) -> Result<Option<Announcement>, AppError> {
    let app = app.trim().to_owned();
    if app.is_empty() {
        return Err(AppError::new(tessera_i18n::ids::ERROR_APP_RULE_UNSUPPORTED));
    }
    match effect {
        RuleEffect::Float => {
            session.observe_backend()?;
            let rules = tessera_core::rules::WindowRuleSet {
                floating_rules: vec![tessera_core::rules::WindowRule::with_titles(
                    app,
                    condition.titles(),
                )],
                workspace_rules: Vec::new(),
                floating_is_blacklist: true,
                float_small_windows: false,
                small_window_size: 0,
                window_minimum_width: 0,
                window_minimum_height: 0,
            }
            .normalize();
            let mut matched = Vec::new();
            for window in session.state.windows.values() {
                let title = session
                    .backend
                    .window_metadata(window.id())
                    .map_err(AppError::backend_operation)?
                    .map(|metadata| metadata.title)
                    .unwrap_or_default();
                if should_float_with_title_and_size(
                    window,
                    &rules,
                    Some(&title),
                    window
                        .observed
                        .frame
                        .map_or((0, 0), |rect| (rect.width(), rect.height())),
                ) == tessera_core::rules::FloatReason::ConfiguredFloating
                    || super::super::super::observe::instance_identity_floats(
                        window, &rules, &title,
                    )
                {
                    matched.push(window.id());
                }
            }
            for window in matched {
                if let Some(w) = session.state.window_mut(window) {
                    w.model.deferred_rules = None;
                }
            }
            session.observe_backend()?;
            session.retile_all(RelayoutCause::Preferences)?;
        }
        RuleEffect::Workspace(workspace) => {
            if matches!(workspace.workspace, DestinationWorkspace::Named(_))
                && !session.workspace_assignments_supported()
            {
                return Err(AppError::new(tessera_i18n::ids::ERROR_APP_RULE_UNSUPPORTED));
            }
            let rules = tessera_core::rules::WindowRuleSet {
                workspace_rules: vec![tessera_core::rules::WorkspaceRule {
                    id: app,
                    window_titles: condition.titles(),
                    destination: workspace,
                    scope: None,
                    enabled: true,
                }],
                ..tessera_core::rules::WindowRuleSet::default()
            }
            .normalize();
            let workspace_count = session.state.workspace_count().unwrap_or(0) as usize;
            let mut batch = crate::wiring::workspace::assignments::AssignmentBatch::default();
            let windows: Vec<_> = session.state.windows.values().cloned().collect();
            let outputs = session.state.outputs.clone();
            let workspaces: Vec<_> = session
                .state
                .workspaces
                .iter()
                .map(|workspace| workspace.id)
                .collect();
            for window in windows {
                let title = session
                    .backend
                    .window_metadata(window.id())
                    .ok()
                    .flatten()
                    .map(|metadata| metadata.title)
                    .unwrap_or_default();
                let Some(rule) = workspace_rule_for(&window, &rules, Some(&title)) else {
                    continue;
                };
                if let Some(w) = session.state.window_mut(window.id()) {
                    w.model.deferred_rules = None;
                }
                match queue_destination(session, &window, &rule.destination, &outputs, &workspaces)
                {
                    Ok(Some(_)) => continue,
                    Ok(None) => {}
                    Err(_) => {
                        return Err(AppError::new(tessera_i18n::ids::ERROR_APP_RULE_UNSUPPORTED));
                    }
                }
                if session.state.spans_workspaces(window.output()) {
                    batch.consider_without_workspaces(&window, &rules, &title);
                } else {
                    batch.consider(&window, &rules, &title, workspace_count);
                }
            }
            for (window, intent) in batch.intents(session.state.observed_seq) {
                if let Some(w) = session.state.window_mut(window) {
                    w.intent.workspace = Some(intent);
                }
            }
            let warnings = batch.commit(&mut session.frames.conciliator);
            session.diagnostics.add_assignment_warnings(warnings);
            session.observe_backend()?;
            session.retile_all(RelayoutCause::Preferences)?;
        }
        RuleEffect::Both(_) => {
            return Err(AppError::new(tessera_i18n::ids::ERROR_APP_RULE_UNSUPPORTED));
        }
    }
    Ok(None)
}

pub(super) fn release_all_deferred(session: &mut App) {
    session.state.reconcile_rules(&session.store.rule_set());
}

/// Captures one shared rule snapshot; later saves keep each window's first
/// snapshot until explicit application or a live rule-list operation.
pub(super) fn defer_open_windows(session: &mut App, rules: &tessera_core::rules::WindowRuleSet) {
    let current = session.store.rule_set();
    if rules.floating_rules == current.floating_rules
        || session
            .state
            .windows
            .values()
            .all(|window| window.model.deferred_rules.is_some())
    {
        return;
    }
    let mut rules = rules.clone();
    // Size and intrinsic window flags remain live, independent of editor saves.
    rules.float_small_windows = false;
    rules.workspace_rules.clear();
    let rules = Arc::new(rules);
    for window in session.state.windows.values_mut() {
        window
            .model
            .deferred_rules
            .get_or_insert_with(|| Arc::clone(&rules));
    }
}
