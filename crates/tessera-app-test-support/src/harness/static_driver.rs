// SPDX-License-Identifier: GPL-3.0-or-later
//! A fake backend whose inventory is a closure.

use std::sync::Mutex;
use std::time::Instant;

use tessera_backend::{
    BackendError, BackendEvent, FocusOutcome, GeometryRequest, GeometryStatus,
    GlobalHotkeyRegister, GlobalHotkeyUnregister, HotkeyRegisterOutcome, HotkeyUnregisterOutcome,
    KeyBinding, OperationResult, OperationSet, OutputEnumeration, OutputGeometry, OutputId,
    OutputInfo, ScreenSpace, SessionDriver, Snapshot, WindowFocusRead, WindowFocusRequest,
    WindowId, WindowSticky, WindowStickyOutcome, WindowWorkspaceMove, WindowWorkspaceMoveOutcome,
    WorkAreaSource, WorkspaceActivation, WorkspaceActivationOutcome, WorkspaceEnumeration,
};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;

use super::READ_ONLY_OPERATIONS;

/// The focus and workspace facets of a session with one workspace, for a
/// fake that tests something else but must declare them to be selected.
///
/// Pattern: none; a test double. It refuses what one workspace cannot do (an
/// unknown window, another workspace) instead of accepting it silently.
pub struct OneWorkspace {
    windows: Vec<WindowId>,
    focused: Mutex<Option<WindowId>>,
}

impl OneWorkspace {
    pub fn new(windows: impl IntoIterator<Item = WindowId>, focused: Option<WindowId>) -> Self {
        Self {
            windows: windows.into_iter().collect(),
            focused: Mutex::new(focused),
        }
    }

    fn known(&self, window: WindowId) -> Result<(), BackendError> {
        if self.windows.contains(&window) {
            Ok(())
        } else {
            Err(BackendError::WindowGone { window })
        }
    }

    fn only(workspace: WorkspaceId) -> Result<(), BackendError> {
        if workspace == WorkspaceId::new(0) {
            Ok(())
        } else {
            Err(BackendError::malformed("workspace", "unknown desktop"))
        }
    }
}

impl WindowFocusRead for OneWorkspace {
    fn focused(&self) -> Result<Option<WindowId>, BackendError> {
        Ok(*self.focused.lock().unwrap())
    }
}

impl WindowFocusRequest for OneWorkspace {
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
        self.known(window)?;
        *self.focused.lock().unwrap() = Some(window);
        Ok(OperationResult::Applied {
            observed: FocusOutcome::Executed { window },
            at: Instant::now(),
        })
    }
}

impl WorkspaceEnumeration for OneWorkspace {
    fn workspaces(&self) -> Result<Vec<WorkspaceId>, BackendError> {
        Ok(vec![WorkspaceId::new(0)])
    }

    fn active(&self) -> Result<WorkspaceId, BackendError> {
        Ok(WorkspaceId::new(0))
    }
}

impl WorkspaceActivation for OneWorkspace {
    fn activate(
        &self,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WorkspaceActivationOutcome>, BackendError> {
        Self::only(workspace)?;
        Ok(OperationResult::Applied {
            observed: WorkspaceActivationOutcome::Executed { workspace },
            at: Instant::now(),
        })
    }
}

impl WindowWorkspaceMove for OneWorkspace {
    fn move_window_to(
        &self,
        window: WindowId,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WindowWorkspaceMoveOutcome>, BackendError> {
        self.known(window)?;
        Self::only(workspace)?;
        Ok(OperationResult::Applied {
            observed: WindowWorkspaceMoveOutcome::Executed { window, workspace },
            at: Instant::now(),
        })
    }
}

impl WindowSticky for OneWorkspace {
    fn set_window_sticky(
        &self,
        window: WindowId,
        sticky: bool,
    ) -> Result<OperationResult<WindowStickyOutcome>, BackendError> {
        self.known(window)?;
        Ok(OperationResult::Applied {
            observed: WindowStickyOutcome::Executed { window, sticky },
            at: Instant::now(),
        })
    }
}

type SnapshotFn = Box<dyn Fn() -> Snapshot + Send + Sync>;
type GeometryFn = Box<
    dyn Fn(
            WindowId,
            Rect,
        ) -> Result<OperationResult<tessera_backend::GeometryOutcome>, BackendError>
        + Send
        + Sync,
>;

/// The geometry answer of a window manager that does what it is told.
pub fn apply_geometry(
    window: WindowId,
    target: Rect,
) -> Result<OperationResult<tessera_backend::GeometryOutcome>, BackendError> {
    Ok(OperationResult::Applied {
        observed: tessera_backend::GeometryOutcome::new(
            window,
            target,
            target,
            GeometryStatus::Applied,
        ),
        at: Instant::now(),
    })
}

/// A fake backend whose inventory is a closure: one workspace, the outputs of
/// that inventory, and a geometry answer the test chooses.
///
/// Pattern: Builder; a test double. Without `geometry`, a request fails with
/// `WindowGone`. The optional facets (`hotkeys`, `sticky`)
/// are exposed only when asked for, so a factory declares exactly them.
pub struct StaticDriver {
    snapshot: SnapshotFn,
    workspace: OneWorkspace,
    geometry: GeometryFn,
    hotkeys: bool,
    sticky: bool,
    lists_workspaces: bool,
}

impl StaticDriver {
    pub fn new(
        snapshot: impl Fn() -> Snapshot + Send + Sync + 'static,
        workspace: OneWorkspace,
    ) -> Self {
        Self {
            snapshot: Box::new(snapshot),
            workspace,
            geometry: Box::new(|window, _| Err(BackendError::WindowGone { window })),
            hotkeys: false,
            sticky: false,
            lists_workspaces: true,
        }
    }

    pub fn geometry(
        mut self,
        answer: impl Fn(
            WindowId,
            Rect,
        )
            -> Result<OperationResult<tessera_backend::GeometryOutcome>, BackendError>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.geometry = Box::new(answer);
        self
    }

    pub fn hotkeys(mut self) -> Self {
        self.hotkeys = true;
        self
    }

    pub fn sticky(mut self) -> Self {
        self.sticky = true;
        self
    }

    /// Lists no workspace, like macOS and Windows.
    pub fn without_workspaces(mut self) -> Self {
        self.lists_workspaces = false;
        self
    }
}

impl SessionDriver for StaticDriver {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Ok((self.snapshot)())
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn session_operations(&self) -> OperationSet {
        READ_ONLY_OPERATIONS
    }

    fn screen_space(&self) -> ScreenSpace {
        ScreenSpace::Root
    }

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        Some(self)
    }
    fn window_focus_read(&self) -> Option<&dyn WindowFocusRead> {
        Some(&self.workspace)
    }
    fn window_focus_request(&self) -> Option<&dyn WindowFocusRequest> {
        Some(&self.workspace)
    }
    fn workspace_enumeration(&self) -> Option<&dyn WorkspaceEnumeration> {
        self.lists_workspaces
            .then_some(&self.workspace as &dyn WorkspaceEnumeration)
    }
    fn workspace_activation(&self) -> Option<&dyn WorkspaceActivation> {
        Some(&self.workspace)
    }
    fn window_workspace_move(&self) -> Option<&dyn WindowWorkspaceMove> {
        Some(&self.workspace)
    }
    fn window_sticky(&self) -> Option<&dyn WindowSticky> {
        self.sticky.then_some(&self.workspace as &dyn WindowSticky)
    }
    fn output_enumeration(&self) -> Option<&dyn OutputEnumeration> {
        Some(self)
    }
    fn output_geometry(&self) -> Option<&dyn OutputGeometry> {
        Some(self)
    }
    fn hotkey_register(&self) -> Option<&dyn GlobalHotkeyRegister> {
        self.hotkeys.then_some(self as &dyn GlobalHotkeyRegister)
    }
    fn hotkey_unregister(&self) -> Option<&dyn GlobalHotkeyUnregister> {
        self.hotkeys.then_some(self as &dyn GlobalHotkeyUnregister)
    }
}

impl GeometryRequest for StaticDriver {
    fn request(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<OperationResult<tessera_backend::GeometryOutcome>, BackendError> {
        (self.geometry)(window, target)
    }
}

impl OutputEnumeration for StaticDriver {
    fn outputs(&self) -> Result<Vec<OutputInfo>, BackendError> {
        Ok((self.snapshot)().outputs)
    }
}

impl OutputGeometry for StaticDriver {
    fn scale(
        &self,
        _output: tessera_backend::OutputId,
    ) -> Result<tessera_core::geometry::RationalScale, tessera_backend::BackendError> {
        Err(tessera_backend::unsupported_operation(
            tessera_backend::BackendOperation::OutputGeometryRead,
            tessera_backend::UnsupportedReason::NotImplemented,
        ))
    }
    fn rotation(
        &self,
        _output: tessera_backend::OutputId,
    ) -> Result<tessera_core::geometry::Rotation, tessera_backend::BackendError> {
        Err(tessera_backend::unsupported_operation(
            tessera_backend::BackendOperation::OutputGeometryRead,
            tessera_backend::UnsupportedReason::NotImplemented,
        ))
    }
    fn work_area_source(&self) -> WorkAreaSource {
        WorkAreaSource::TesseraComputedFromReservations
    }
    fn work_area(&self, output: OutputId) -> Result<Rect, BackendError> {
        (self.snapshot)()
            .outputs
            .iter()
            .find(|info| info.output == output)
            .and_then(|info| info.frame)
            .ok_or_else(|| tessera_backend::unknown_output(output))
    }
}

impl GlobalHotkeyRegister for StaticDriver {
    fn poll_reregister_keymap(
        &self,
    ) -> Result<
        Option<tessera_backend::OperationResult<tessera_backend::HotkeyRegisterOutcome>>,
        tessera_backend::BackendError,
    > {
        Ok(None)
    }
    fn conflict_detection(&self) -> tessera_backend::facets::ConflictDetection {
        tessera_backend::facets::ConflictDetection::RegistrationOnly
    }

    fn register(
        &self,
        _bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        Ok(OperationResult::Applied {
            observed: HotkeyRegisterOutcome::Executed {
                collisions: Vec::new(),
            },
            at: Instant::now(),
        })
    }
}

impl GlobalHotkeyUnregister for StaticDriver {
    fn unregister(&self) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        Ok(OperationResult::Applied {
            observed: HotkeyUnregisterOutcome::Executed,
            at: Instant::now(),
        })
    }
}
