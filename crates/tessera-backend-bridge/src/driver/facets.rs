// SPDX-License-Identifier: GPL-3.0-or-later
//! The facet implementations of the shared bridge driver.

#[cfg(target_os = "linux")]
use tessera_backend::facets::ApplicationName;
use tessera_backend::facets::{
    ConflictDetection, DecorationFacet, DecorationOutcome, DecorationRefusal, Decorations,
    FocusOutcome, GeometryOutcome, GeometryRequest, GeometryStatus, GlobalHotkeyRegister,
    GlobalHotkeyUnregister, HotkeyRegisterOutcome, HotkeyUnregisterOutcome, KeyBinding,
    OutputEnumeration, OutputGeometry, OutputId, OutputInfo, WindowFocusRead, WindowFocusRequest,
    WindowFullscreen, WindowMaximize, WindowMinimize, WindowStateOutcome, WindowSticky,
    WindowStickyOutcome, WindowWorkspaceMove, WindowWorkspaceMoveOutcome, WorkAreaSource,
    WorkspaceActivation, WorkspaceActivationOutcome, WorkspaceEnumeration,
};
use tessera_backend::operation::{DiagnosticCode, OperationResult};
use tessera_backend::registry::{BackendError, SessionDriver};
use tessera_backend::{InspectionFacet, PointerPosition, WindowSizeLimits, WindowSizeLimitsRead};
use tessera_core::WorkspaceId;
use tessera_core::geometry::{Point, RationalScale, Rect, Rotation};
use tessera_core::layout::WindowId;

use crate::preapply::preapply;

use super::{BridgeSessionDriver, CompositorPlatform};
use crate::transport::{
    submit_activate_workspace, submit_decoration, submit_focus, submit_fullscreen, submit_maximize,
    submit_minimize, submit_move_to_workspace, submit_sticky,
};

#[cfg(target_os = "linux")]
impl<P: CompositorPlatform> ApplicationName for BridgeSessionDriver<P> {
    fn application_name(&self, _pid: Option<u32>, app_id: &str) -> Option<String> {
        tessera_backend::app_display_name(app_id)
    }

    fn executable_name(&self, pid: u32) -> Option<String> {
        let path = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
        tessera_backend::facets::executable_name(&path.to_string_lossy())
    }
}

impl<P: CompositorPlatform> InspectionFacet for BridgeSessionDriver<P> {
    fn windows(
        &self,
        request: tessera_backend::InspectionRequest,
        rules: &tessera_core::WindowRuleSet,
    ) -> Result<Vec<tessera_backend::WindowDebugInfo>, BackendError> {
        self.core.windows(request, rules)
    }

    fn apps(
        &self,
        scope: tessera_backend::InspectionScope,
        rules: &tessera_core::WindowRuleSet,
    ) -> Result<Vec<tessera_backend::AppDebugInfo>, BackendError> {
        self.core.apps(scope, rules)
    }

    fn environment(&self) -> Result<tessera_backend::EnvironmentDebugInfo, BackendError> {
        self.core.environment()
    }
}

/// The focused window is the one a snapshot reports (the same read `ActiveWindowChanged` follows).
impl<P: CompositorPlatform> WindowFocusRead for BridgeSessionDriver<P> {
    fn focused(&self) -> Result<Option<WindowId>, BackendError> {
        Ok(SessionDriver::snapshot(self)?.active_window)
    }
}

impl<P: CompositorPlatform> WindowFocusRequest for BridgeSessionDriver<P> {
    fn warp_pointer(
        &self,
        _window: tessera_core::layout::WindowId,
    ) -> Result<
        tessera_backend::OperationResult<tessera_backend::WarpOutcome>,
        tessera_backend::BackendError,
    > {
        Ok(tessera_backend::OperationResult::Unsupported {
            reason: tessera_backend::DiagnosticCode::OperationAbsent,
        })
    }
    fn focus(&self, window: WindowId) -> Result<OperationResult<FocusOutcome>, BackendError> {
        self.mutate(|client, epoch, op| submit_focus(client, epoch, op, window))
    }
}

impl<P: CompositorPlatform> WorkspaceActivation for BridgeSessionDriver<P> {
    fn activate(
        &self,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WorkspaceActivationOutcome>, BackendError> {
        self.mutate(|client, epoch, op| submit_activate_workspace(client, epoch, op, workspace))
    }
}

impl<P: CompositorPlatform> WindowWorkspaceMove for BridgeSessionDriver<P> {
    fn move_window_to(
        &self,
        window: WindowId,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WindowWorkspaceMoveOutcome>, BackendError> {
        self.mutate(|client, epoch, op| {
            submit_move_to_workspace(client, epoch, op, window, workspace)
        })
    }
}

impl<P: CompositorPlatform> WindowSticky for BridgeSessionDriver<P> {
    fn set_window_sticky(
        &self,
        window: WindowId,
        sticky: bool,
    ) -> Result<OperationResult<WindowStickyOutcome>, BackendError> {
        self.mutate(|client, epoch, op| submit_sticky(client, epoch, op, window, sticky))
    }
}

impl<P: CompositorPlatform> WindowMaximize for BridgeSessionDriver<P> {
    fn unmaximize(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        self.mutate(|client, epoch, op| submit_maximize(client, epoch, op, window, false))
    }

    fn maximize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        self.mutate(|client, epoch, op| submit_maximize(client, epoch, op, window, true))
    }
}

impl<P: CompositorPlatform> WindowMinimize for BridgeSessionDriver<P> {
    fn minimize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        self.mutate(|client, epoch, op| submit_minimize(client, epoch, op, window))
    }
}

impl<P: CompositorPlatform> WindowFullscreen for BridgeSessionDriver<P> {
    fn set_fullscreen(
        &self,
        window: WindowId,
        fullscreen: bool,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        self.mutate(|client, epoch, op| submit_fullscreen(client, epoch, op, window, fullscreen))
    }
}

impl<P: CompositorPlatform> GeometryRequest for BridgeSessionDriver<P> {
    fn request(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        let known = self.core.window_with_epoch(window);
        let sent = match preapply(
            target,
            known.as_ref().map(|(_, info)| info),
            self.size_limits(window)?,
        ) {
            Ok(sent) => sent,
            Err(reason) => return Ok(OperationResult::Denied { reason }),
        };
        let result = self.mutate(|client, epoch, op| {
            // A reconnect must not rebind a known window to a different peer.
            let window_epoch = known.map_or(epoch, |(snapshot_epoch, _)| snapshot_epoch);
            crate::transport::submit_geometry(client, window_epoch, op, window, sent)
        })?;
        Ok(against_request(result, target))
    }
}

/// Judges a frame sent clamped against the frame the caller asked for: reaching the clamped
/// frame is a clamp, never the requested change.
fn against_request(
    result: OperationResult<GeometryOutcome>,
    requested: Rect,
) -> OperationResult<GeometryOutcome> {
    match result {
        OperationResult::Applied { observed, .. } if observed.requested != requested => {
            OperationResult::Partial {
                observed: Some(GeometryOutcome {
                    requested,
                    status: GeometryStatus::Clamped,
                    ..observed
                }),
                detail: DiagnosticCode::IncompleteObservation,
            }
        }
        OperationResult::Partial {
            observed: Some(observed),
            detail,
        } => OperationResult::Partial {
            observed: Some(GeometryOutcome {
                requested,
                ..observed
            }),
            detail,
        },
        other => other,
    }
}

impl<P: CompositorPlatform> DecorationFacet for BridgeSessionDriver<P> {
    /// The border is a server-side-decoration switch the peer writes and reads back: a client
    /// that draws its own title bar keeps its border, which reads back as a refusal.
    fn set_decorations(
        &self,
        window: WindowId,
        decorations: Decorations,
    ) -> Result<OperationResult<DecorationOutcome>, BackendError> {
        let result = self.mutate(|client, epoch, op| {
            submit_decoration(client, epoch, op, window, decorations)
        })?;
        let refused = |reason| Err(BackendError::DecorationsRefused { window, reason });
        match (result, decorations) {
            (
                OperationResult::Denied {
                    reason: DiagnosticCode::ClientSideDecoratedRefused,
                },
                _,
            ) => refused(DecorationRefusal::ClientSide),
            (
                OperationResult::Denied {
                    reason: DiagnosticCode::WindowFullscreen,
                },
                Decorations::Hidden,
            ) => refused(DecorationRefusal::Fullscreen),
            // A full-screen window keeps its border: the border Tessera removed is still there,
            // so the restore is asked again once it leaves full screen.
            (
                OperationResult::Denied {
                    reason: DiagnosticCode::WindowFullscreen,
                },
                Decorations::Restored,
            ) => Ok(OperationResult::unconfirmed()),
            (other, _) => Ok(other),
        }
    }
}

impl<P: CompositorPlatform> OutputEnumeration for BridgeSessionDriver<P> {
    fn outputs(&self) -> Result<Vec<OutputInfo>, BackendError> {
        self.platform.outputs(&self.core)
    }
}

impl<P: CompositorPlatform> OutputGeometry for BridgeSessionDriver<P> {
    fn work_area(&self, output: OutputId) -> Result<Rect, BackendError> {
        self.platform.work_area(output)
    }

    fn work_area_source(&self) -> WorkAreaSource {
        self.platform.work_area_source()
    }

    fn scale(&self, output: OutputId) -> Result<RationalScale, BackendError> {
        self.platform.scale(output)
    }

    fn spans_workspaces(&self, output: OutputId) -> bool {
        self.platform.spans_workspaces(output)
    }

    fn rotation(&self, output: OutputId) -> Result<Rotation, BackendError> {
        self.platform.rotation(output)
    }
}

impl<P: CompositorPlatform> WorkspaceEnumeration for BridgeSessionDriver<P> {
    fn workspaces(&self) -> Result<Vec<WorkspaceId>, BackendError> {
        self.platform.workspaces()
    }

    fn active(&self) -> Result<WorkspaceId, BackendError> {
        self.platform.active_workspace()
    }
}

impl<P: CompositorPlatform> PointerPosition for BridgeSessionDriver<P> {
    fn pointer(&self) -> Result<Point, BackendError> {
        self.platform.pointer()
    }
}

impl<P: CompositorPlatform> WindowSizeLimitsRead for BridgeSessionDriver<P> {
    /// The limits the last snapshot page carried for `window`.
    fn size_limits(&self, window: WindowId) -> Result<WindowSizeLimits, BackendError> {
        let metadata = self.platform.window_metadata(window).unwrap_or_default();
        Ok(WindowSizeLimits {
            minimum: metadata.minimum_size,
            maximum: metadata.maximum_size,
        })
    }
}

impl<P: CompositorPlatform> GlobalHotkeyRegister for BridgeSessionDriver<P> {
    fn conflict_detection(&self) -> ConflictDetection {
        self.platform.conflict_detection()
    }

    fn register(
        &self,
        bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        self.platform.register_hotkeys(&self.core, bindings)
    }

    fn poll_reregister_keymap(
        &self,
    ) -> Result<Option<OperationResult<HotkeyRegisterOutcome>>, BackendError> {
        Ok(None)
    }
}

impl<P: CompositorPlatform> GlobalHotkeyUnregister for BridgeSessionDriver<P> {
    fn unregister(&self) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        self.platform.unregister_hotkeys(&self.core)
    }
}
