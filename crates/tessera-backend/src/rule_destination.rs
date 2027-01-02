// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use tessera_core::rules::{DestinationMonitor, DestinationWorkspace, RuleDestination};
use tessera_core::{OutputId, WorkspaceId};

use crate::{BackendOperation, CapabilityReport, OutputStorageKey};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuleMonitorResolution {
    Any,
    Disconnected,
    Ambiguous,
    Connected(OutputId),
}

impl RuleMonitorResolution {
    pub const fn output(self) -> Option<OutputId> {
        match self {
            Self::Connected(output) => Some(output),
            _ => None,
        }
    }
}

pub fn resolve_rule_monitor(
    monitor: &DestinationMonitor,
    outputs: &BTreeMap<OutputId, OutputStorageKey>,
) -> RuleMonitorResolution {
    use RuleMonitorResolution::{Ambiguous, Any, Connected, Disconnected};
    let DestinationMonitor::Stable(monitor) = monitor else {
        return Any;
    };
    let key = monitor.key();
    let mut exact = outputs.iter().filter(|(_, identity)| identity.key == key);
    if let Some((&output, _)) = exact.next() {
        return if exact.next().is_some() {
            Ambiguous
        } else {
            Connected(output)
        };
    }
    let mut aliases = outputs
        .iter()
        .filter(|(_, identity)| identity.names.iter().any(|name| name == key));
    match (aliases.next(), aliases.next()) {
        (Some(_), Some(_)) => Ambiguous,
        (Some((&output, _)), None) => Connected(output),
        _ => Disconnected,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuleDestinationUnavailable {
    MonitorMove,
    MonitorAmbiguous,
    WorkspaceMove,
    WorkspaceOnOutput,
    WorkspaceMissing(WorkspaceId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuleWorkspaceReach {
    Available,
    OnEveryWorkspace,
    Missing,
}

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

    pub fn supports_any(self, destination: &RuleDestination) -> bool {
        self.monitor && matches!(destination.monitor, DestinationMonitor::Stable(_))
            || self.workspace && matches!(destination.workspace, DestinationWorkspace::Named(_))
    }

    /// Whether an edit may turn the saved destination `held` into `edited`. Leaving a part out
    /// asks the system for nothing new, so what stays may be a part only another system obeys.
    pub fn accepts_edit(self, held: Option<&RuleDestination>, edited: &RuleDestination) -> bool {
        self.supports_any(edited)
            || held.is_some_and(|held| {
                edited.has_effect()
                    && (edited.monitor == held.monitor || edited.monitor == DestinationMonitor::Any)
                    && (edited.workspace == held.workspace
                        || edited.workspace == DestinationWorkspace::Current)
            })
    }

    pub fn plan(
        self,
        destination: &RuleDestination,
        monitor: RuleMonitorResolution,
        workspace_reach: RuleWorkspaceReach,
    ) -> RuleDestinationPlan {
        use RuleDestinationUnavailable as Why;
        let (monitor, monitor_issue) = match monitor {
            RuleMonitorResolution::Connected(output) if self.monitor => (Some(output), None),
            RuleMonitorResolution::Connected(_) => (None, Some(Why::MonitorMove)),
            RuleMonitorResolution::Ambiguous => (None, Some(Why::MonitorAmbiguous)),
            _ => (None, None),
        };
        let (workspace, workspace_issue) = match destination.workspace {
            DestinationWorkspace::Current => (None, None),
            DestinationWorkspace::Named(_) if !self.workspace => (None, Some(Why::WorkspaceMove)),
            DestinationWorkspace::Named(workspace) => match workspace_reach {
                RuleWorkspaceReach::Available => (Some(workspace), None),
                RuleWorkspaceReach::OnEveryWorkspace => (None, Some(Why::WorkspaceOnOutput)),
                RuleWorkspaceReach::Missing => (None, Some(Why::WorkspaceMissing(workspace))),
            },
        };
        RuleDestinationPlan {
            monitor,
            workspace,
            monitor_issue,
            workspace_issue,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RuleDestinationPlan {
    monitor: Option<OutputId>,
    workspace: Option<WorkspaceId>,
    monitor_issue: Option<RuleDestinationUnavailable>,
    workspace_issue: Option<RuleDestinationUnavailable>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuleDestinationStep {
    MoveToMonitor(OutputId),
    MoveToWorkspace(WorkspaceId),
    Place,
}

impl RuleDestinationPlan {
    pub const fn output(self) -> Option<OutputId> {
        self.monitor
    }

    pub fn unavailable(self) -> impl Iterator<Item = RuleDestinationUnavailable> {
        self.monitor_issue.into_iter().chain(self.workspace_issue)
    }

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
