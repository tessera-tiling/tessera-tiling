// SPDX-License-Identifier: GPL-3.0-or-later
//! Workspace rules: the workspace an application opens on.

use super::float::snapshot_names;
use super::pattern::rule_decides;
use super::{WindowRule, WindowRuleSet};
use crate::model::{ApplicationIdentity, WorkspaceId};
use crate::observed::Window;
use crate::rules::{DestinationMonitor, DestinationWorkspace, RuleDestination, StableMonitor};
use crate::workspace::{WorkspaceRef, WorkspaceScope};

/// A rule that assigns matching windows to a workspace and optional monitor.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct WorkspaceRule {
    pub id: String,
    pub window_titles: Vec<String>,
    pub destination: RuleDestination,
    pub scope: Option<WorkspaceScope>,
    /// Whether the rule assigns newly observed windows; a disabled rule is
    /// kept but never matches.
    pub enabled: bool,
}

impl WorkspaceRule {
    /// Creates a global named-workspace rule for an application.
    pub fn new(id: impl Into<String>, workspace: u32) -> Self {
        Self::with_destination(id, RuleDestination::named(WorkspaceId::new(workspace)))
    }

    /// Creates a rule with an explicit workspace and monitor destination.
    pub fn with_destination(id: impl Into<String>, destination: RuleDestination) -> Self {
        Self {
            id: id.into(),
            window_titles: Vec::new(),
            destination,
            scope: None,
            enabled: true,
        }
    }

    /// Creates a scoped named-workspace rule for an application.
    pub fn scoped(id: impl Into<String>, workspace: u32, scope: WorkspaceScope) -> Self {
        Self {
            scope: Some(scope),
            ..Self::new(id, workspace)
        }
    }

    /// Resolved scope of this rule, defaulting to [`WorkspaceScope::Global`].
    pub fn scope(&self) -> WorkspaceScope {
        self.scope.unwrap_or(WorkspaceScope::Global)
    }

    /// Replaces the workspace while preserving the selected monitor.
    pub fn set_workspace(&mut self, workspace: u32) {
        self.destination.workspace = DestinationWorkspace::Named(WorkspaceId::new(workspace));
    }

    /// Returns the explicitly named workspace, if this rule selects one.
    pub fn named_workspace(&self) -> Option<WorkspaceId> {
        match self.destination.workspace {
            DestinationWorkspace::Current => None,
            DestinationWorkspace::Named(workspace) => Some(workspace),
        }
    }

    /// Creates the [`WorkspaceRef`] assigned by this rule, when it names a workspace.
    pub fn workspace_ref(&self) -> Option<WorkspaceRef> {
        match self.destination.workspace {
            DestinationWorkspace::Current => None,
            DestinationWorkspace::Named(workspace) => {
                Some(WorkspaceRef::new(workspace, self.scope()))
            }
        }
    }

    /// The output destination of this rule, when it names a monitor.
    pub fn monitor(&self) -> Option<&StableMonitor> {
        match &self.destination.monitor {
            DestinationMonitor::Any => None,
            DestinationMonitor::Stable(monitor) => Some(monitor),
        }
    }
}

/// Finds the first effective workspace rule matching this window.
///
/// Respects the rule's source scope (e.g. [`WorkspaceScope::PerOutput`],
/// [`WorkspaceScope::PerDisplay`], or [`WorkspaceScope::Global`]). A sticky
/// window never receives a workspace or monitor assignment.
pub fn workspace_rule_for<'a>(
    window: &Window,
    rules: &'a WindowRuleSet,
    title: Option<&str>,
) -> Option<&'a WorkspaceRule> {
    if window.is_sticky() {
        return None;
    }
    rules.workspace_rules.iter().find(|rule| {
        if !rule.enabled || rule.id.is_empty() || !rule.destination.has_effect() {
            return false;
        }

        if let Some(WorkspaceScope::PerOutput(output)) = rule.scope
            && window.output() != output
        {
            return false;
        }

        let as_window_rule = WindowRule {
            id: rule.id.clone(),
            window_titles: rule.window_titles.clone(),
            selector: None,
            role: None,
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        };
        rule_decides(
            &as_window_rule,
            &ApplicationIdentity::new(),
            &snapshot_names(window),
            window.window_role(),
            title,
        )
    })
}

/// Finds the first effective destination matching this window.
pub fn workspace_destination_for(
    window: &Window,
    rules: &WindowRuleSet,
    title: Option<&str>,
) -> Option<RuleDestination> {
    workspace_rule_for(window, rules, title).map(|rule| rule.destination.clone())
}

/// Finds the named workspace reference assigned by the first matching rule.
/// Current-workspace destinations have no explicit workspace reference.
pub fn workspace_ref_for(
    window: &Window,
    rules: &WindowRuleSet,
    title: Option<&str>,
) -> Option<WorkspaceRef> {
    workspace_rule_for(window, rules, title).and_then(WorkspaceRule::workspace_ref)
}
