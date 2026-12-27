// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use tessera_core::rules::{DestinationMonitor, DestinationWorkspace, RuleDestination};
use tessera_core::{OutputId, WorkspaceId};

use crate::{BackendOperation, CapabilityReport, OutputStorageKey};

/// Resolve a saved storage key against the currently connected outputs.
pub fn resolve_rule_monitor(
    monitor: &DestinationMonitor,
    outputs: &BTreeMap<OutputId, OutputStorageKey>,
) -> Option<OutputId> {
    let DestinationMonitor::Stable(monitor) = monitor else {
        return None;
    };
    let key = monitor.key();
    if let Some((&output, _)) = outputs.iter().find(|(_, identity)| identity.key == key) {
        return Some(output);
    }
    let mut matches = outputs.iter().filter_map(|(&output, identity)| {
        identity
            .names
            .iter()
            .any(|name| name == key)
            .then_some(output)
    });
    matches.next().filter(|_| matches.next().is_none())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuleDestinationUnavailable {
    MonitorMove,
    WorkspaceMove,
    WorkspaceOnOutput,
}

/// The operations the selected backend can attempt for a rule destination.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RuleDestinationCapability {
    pub monitor: bool,
    pub workspace: bool,
}

impl RuleDestinationCapability {
    pub fn from_report(report: &CapabilityReport) -> Self {
        use BackendOperation::{OutputGeometryRead, WindowMove, WindowWorkspaceMove};
        Self {
            monitor: report.is_available(WindowMove) && report.is_available(OutputGeometryRead),
            workspace: report.is_available(WindowWorkspaceMove),
        }
    }

    pub fn plan(
        self,
        destination: &RuleDestination,
        monitor: Option<OutputId>,
        workspace_on_output: bool,
    ) -> Result<RuleDestinationPlan, RuleDestinationUnavailable> {
        if monitor.is_some() && !self.monitor {
            return Err(RuleDestinationUnavailable::MonitorMove);
        }
        let workspace = match destination.workspace {
            DestinationWorkspace::Current => None,
            DestinationWorkspace::Named(_) if !self.workspace => {
                return Err(RuleDestinationUnavailable::WorkspaceMove);
            }
            DestinationWorkspace::Named(_) if !workspace_on_output => {
                return Err(RuleDestinationUnavailable::WorkspaceOnOutput);
            }
            DestinationWorkspace::Named(workspace) => Some(workspace),
        };
        Ok(RuleDestinationPlan { monitor, workspace })
    }
}

/// An ordered placement, reevaluated only against observed window state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RuleDestinationPlan {
    monitor: Option<OutputId>,
    workspace: Option<WorkspaceId>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuleDestinationStep {
    MoveToMonitor(OutputId),
    MoveToWorkspace(WorkspaceId),
    Place,
}

impl RuleDestinationPlan {
    #[must_use]
    pub const fn without_monitor(self) -> Self {
        Self {
            monitor: None,
            ..self
        }
    }

    pub fn next(
        self,
        observed_output: OutputId,
        observed_workspace: Option<WorkspaceId>,
    ) -> RuleDestinationStep {
        if let Some(output) = self.monitor.filter(|output| *output != observed_output) {
            return RuleDestinationStep::MoveToMonitor(output);
        }
        if let Some(workspace) = self
            .workspace
            .filter(|workspace| Some(*workspace) != observed_workspace)
        {
            return RuleDestinationStep::MoveToWorkspace(workspace);
        }
        RuleDestinationStep::Place
    }
}
