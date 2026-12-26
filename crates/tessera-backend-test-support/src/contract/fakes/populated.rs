// SPDX-License-Identifier: GPL-3.0-or-later
//! The conformance population over the stub session, and the faults its platform performs.

use tessera_backend::events::SessionInvalidation;
use tessera_backend::facets::{FrameExtents, OutputId, WindowInfo};
use tessera_backend::registry::BackendEvent;
use tessera_backend::{OutputInfo, Snapshot, WindowId};
use tessera_core::WorkspaceId;
use tessera_core::handle::SessionEpoch;
use tessera_core::observed::{Observed, WindowMembership};

use super::{FacetDriver, STUB_OUTPUT, STUB_WINDOW, STUB_WORKSPACE, rect, snapshot};
use crate::contract::conformance::{Fault, Population, Role};

const SECOND_OUTPUT: OutputId = OutputId::new(8);
const SECOND_WORKSPACE: WorkspaceId = WorkspaceId::new(1);

/// The stub session grown to the conformance population: a second output to the right of the
/// first, a second workspace, and one window of each [`Role`] besides the stub window. Every
/// state fact is read.
pub fn populated() -> (Snapshot, Population) {
    let mut snapshot = snapshot();
    snapshot.screen = rect(0, 0, 3840, 1080);
    snapshot.workspaces.push(SECOND_WORKSPACE);
    snapshot.workspace_names.push("Workspace 2".to_owned());
    snapshot.outputs.push(OutputInfo {
        identity: None,
        output: SECOND_OUTPUT,
        name: "DP-1".to_owned(),
        connector: Some("DP-1".to_owned()),
        frame: Some(rect(1920, 0, 1920, 1080)),
        primary: false,
        ..snapshot.outputs[0].clone()
    });
    let mut windows = Vec::new();
    for (index, role) in (1..).zip(Role::ALL.iter().copied()) {
        let window = WindowId::new(STUB_WINDOW.raw() + index);
        let mut state = crate::ordinary();
        let mut membership = WindowMembership::One(STUB_WORKSPACE);
        let (frame, output) = match role {
            Role::Maximized => (rect(1920, 0, 1920, 1080), SECOND_OUTPUT),
            Role::Fullscreen => (rect(0, 0, 1920, 1080), STUB_OUTPUT),
            _ => (rect(100, 100, 640, 480), STUB_OUTPUT),
        };
        match role {
            Role::Ordinary => {}
            Role::Minimized => state.iconic = Observed::Known(true),
            Role::Fullscreen => state.fullscreen = Observed::Known(true),
            Role::Maximized => state.maximized = Observed::Known(true),
            Role::OtherWorkspace => {
                state.off_space = Observed::Known(true);
                membership = WindowMembership::One(SECOND_WORKSPACE);
            }
            Role::Sticky => {
                state.sticky = Observed::Known(true);
                membership = WindowMembership::All;
            }
            Role::Transient => state.modal = Observed::Known(true),
        }
        snapshot.windows.push(WindowInfo {
            window,
            frame,
            client: frame,
            extents: Some(FrameExtents::default()),
            state,
            membership,
            output: Some(output),
        });
        windows.push((role, window));
    }
    let population = Population {
        outputs: vec![STUB_OUTPUT, SECOND_OUTPUT],
        workspaces: vec![STUB_WORKSPACE, SECOND_WORKSPACE],
        windows,
    };
    (snapshot, population)
}

/// The events a faithful platform reports for `fault` on `snapshot`, which holds `population`.
pub fn fault_events(
    fault: Fault,
    snapshot: &Snapshot,
    population: &Population,
) -> Vec<BackendEvent> {
    let invalidated = |reason| {
        vec![BackendEvent::SessionInvalidated {
            epoch: SessionEpoch::initial(),
            reason,
        }]
    };
    match fault {
        Fault::EventFlood => (0..3)
            .flat_map(|_| {
                snapshot
                    .windows
                    .iter()
                    .map(|info| BackendEvent::WindowStateChanged {
                        window: info.window,
                        state: info.state,
                    })
            })
            .collect(),
        Fault::PeerDrop => invalidated(SessionInvalidation::IntegrationLost),
        Fault::WindowVanishesMidRequest => population
            .window(Role::Ordinary)
            .map(BackendEvent::WindowDisappeared)
            .into_iter()
            .collect(),
        Fault::PermissionRevoked => invalidated(SessionInvalidation::PermissionRevoked),
        Fault::RestartedSession => invalidated(SessionInvalidation::SessionRestarted),
    }
}

impl FacetDriver {
    /// Performs `fault` on `population`: the next [`events`] drain carries what
    /// [`fault_events`] reports for it.
    ///
    /// [`events`]: tessera_backend::registry::SessionDriver::events
    pub fn perform(&self, fault: Fault, population: &Population) {
        for event in fault_events(fault, &self.snapshot, population) {
            self.pipeline.push(event);
        }
    }
}
