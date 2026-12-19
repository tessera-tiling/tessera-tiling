// SPDX-License-Identifier: GPL-3.0-or-later
//! Workspace rules: the workspace an application opens on.

use super::float::snapshot_names;
use super::pattern::rule_decides;
use super::{WindowRule, WindowRuleSet};
use crate::model::ApplicationIdentity;
use crate::observed::Window;
use crate::workspace::{WorkspaceRef, WorkspaceScope};

/// A rule that assigns matching windows to a workspace, optionally scoped.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct WorkspaceRule {
    pub id: String,
    pub window_titles: Vec<String>,
    pub workspace: u32,
    pub scope: Option<WorkspaceScope>,
    /// Whether the rule assigns newly observed windows; a disabled rule is
    /// kept but never matches.
    pub enabled: bool,
}

impl WorkspaceRule {
    /// Creates a global workspace assignment rule for an application.
    pub fn new(id: impl Into<String>, workspace: u32) -> Self {
        Self {
            id: id.into(),
            window_titles: Vec::new(),
            workspace,
            scope: None,
            enabled: true,
        }
    }

    /// Creates a scoped workspace assignment rule for an application.
    pub fn scoped(id: impl Into<String>, workspace: u32, scope: WorkspaceScope) -> Self {
        Self {
            id: id.into(),
            window_titles: Vec::new(),
            workspace,
            scope: Some(scope),
            enabled: true,
        }
    }

    /// Resolved scope of this rule, defaulting to [`WorkspaceScope::Global`].
    pub fn scope(&self) -> WorkspaceScope {
        self.scope.unwrap_or(WorkspaceScope::Global)
    }

    /// Creates the [`WorkspaceRef`] assigned by this rule.
    pub fn workspace_ref(&self) -> WorkspaceRef {
        WorkspaceRef::new(crate::model::WorkspaceId::new(self.workspace), self.scope())
    }
}

/// Finds the first workspace reference assignment matching this window.
///
/// Respects the rule's scope (e.g. [`WorkspaceScope::PerOutput`],
/// [`WorkspaceScope::PerDisplay`], or [`WorkspaceScope::Global`]).
/// When a rule specifies `WorkspaceScope::PerOutput(output)`, it only
/// matches windows belonging to that output.
/// A window flagged as sticky never receives a workspace assignment.
pub fn workspace_ref_for(
    window: &Window,
    rules: &WindowRuleSet,
    title: Option<&str>,
) -> Option<WorkspaceRef> {
    if window.is_sticky() {
        return None;
    }
    rules.workspace_rules.iter().find_map(|rule| {
        if !rule.enabled {
            return None;
        }
        if rule.id.is_empty() {
            return None;
        }

        if let Some(scope) = rule.scope {
            match scope {
                WorkspaceScope::PerOutput(output) => {
                    if window.output() != output {
                        return None;
                    }
                }
                WorkspaceScope::PerDisplay(_) => {
                    // Display scope is preserved on the resulting reference.
                }
                WorkspaceScope::Global
                | WorkspaceScope::VisibleOnly
                | WorkspaceScope::IntegrationManaged
                | WorkspaceScope::Unavailable => {
                    // Not narrowed by output: these scopes match on every output.
                }
            }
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
        // No selector, so the identity is never read.
        rule_decides(
            &as_window_rule,
            &ApplicationIdentity::new(),
            &snapshot_names(window),
            window.window_role(),
            title,
        )
        .then(|| rule.workspace_ref())
    })
}
