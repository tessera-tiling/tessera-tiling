// SPDX-License-Identifier: GPL-3.0-or-later
//! Scripted and capability-varied fake backend factories shared by application wiring tests.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use tessera_backend::{
    BackendError, BackendEvent, BackendFactory, BackendOperation as Op, BackendSlug,
    BindingCollision, Facet, FocusOutcome, GeometryOutcome, GeometryRequest, GlobalHotkeyRegister,
    GlobalHotkeyUnregister, HotkeyRegisterOutcome, HotkeyUnregisterOutcome, OperationId,
    OperationResult, OperationSet, OutputEnumeration, OutputGeometry, OutputId, OutputInfo,
    ScreenSpace, SessionDriver, Snapshot, WindowFocusRead, WindowFocusRequest, WindowId,
    WindowInfo, WindowMetadata, WindowWorkspaceMove, WindowWorkspaceMoveOutcome,
    WorkspaceActivation, WorkspaceActivationOutcome, WorkspaceEnumeration,
    facets::ConflictDetection, facets::WorkAreaSource, registry::Probe,
    timing::DEFAULT_CONFIRMATION_TIMEOUT,
};
use tessera_core::geometry::Rect;
use tessera_core::{IdentityField, WorkspaceId as BackendWorkspaceId};
pub const XFWM4_SLUG: BackendSlug = BackendSlug::new("xfwm4");
pub const KWIN_WAYLAND_SLUG: BackendSlug = BackendSlug::new("kwin_wayland");
pub const MACOS_SLUG: BackendSlug = BackendSlug::new("macos");

/// Primary window identity field associated with a backend slug.
#[must_use]
pub fn identity_field_for_slug(slug: BackendSlug) -> IdentityField {
    match slug.as_str() {
        "macos" => IdentityField::BundleId,
        "gnome_wayland" | "kwin_wayland" => IdentityField::AppId,
        _ => IdentityField::WmClass,
    }
}

/// What a fake backend delivers on its next tick: the events (drained) and
/// the windows the snapshot lists. `events_fail` makes the next ticks fail.
pub struct Script {
    pub events: Mutex<Vec<BackendEvent>>,
    pub windows: Mutex<Vec<WindowInfo>>,
    /// Calls to the inventory, event and geometry ports.
    pub calls: AtomicUsize,
    /// Frame requests, including refused ones.
    pub frames: AtomicUsize,
    pub events_fail: AtomicBool,
    /// The `class` `window_metadata` reports for every listed window; empty means no metadata.
    pub class: Mutex<String>,
    /// When set, `register` answers `PendingConfirmation` and the next poll
    /// confirms it with these collisions.
    pub shortcut_pending: Mutex<Option<Vec<BindingCollision>>>,
}

impl Default for Script {
    fn default() -> Self {
        Self::new()
    }
}

impl Script {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            events: Mutex::new(Vec::new()),
            windows: Mutex::new(Vec::new()),
            calls: AtomicUsize::new(0),
            frames: AtomicUsize::new(0),
            events_fail: AtomicBool::new(false),
            class: Mutex::new(String::new()),
            shortcut_pending: Mutex::new(None),
        }
    }
}

pub struct IsolatedFactory(pub Option<&'static Script>);
/// The isolated fake, serving only the facets whose operations the opening probe declared.
struct IsolatedDriver(Option<&'static Script>, OperationSet);

impl IsolatedDriver {
    fn serves(&self, facet: Facet) -> Option<&Self> {
        facet
            .operations()
            .iter()
            .all(|op| self.1.contains(*op))
            .then_some(self)
    }
}

impl BackendFactory for IsolatedFactory {
    fn id(&self) -> BackendSlug {
        XFWM4_SLUG
    }

    fn probe(&self) -> Probe {
        Probe::available(
            OperationSet::tiling_required()
                .with(Op::WindowFocusRequest)
                .with(Op::WorkspaceEnumerate)
                .with(Op::WorkspaceObserve)
                .with(Op::WorkspaceActivate)
                .with(Op::WindowWorkspaceMove)
                .with(Op::GlobalHotkeyRegister)
                .with(Op::GlobalHotkeyUnregister),
        )
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(IsolatedDriver(self.0, probe.operations())))
    }
}

/// The isolated fake, reporting itself as the macOS backend (identity field `bundle_id`).
pub struct MacOsLikeFactory;

impl BackendFactory for MacOsLikeFactory {
    fn id(&self) -> BackendSlug {
        MACOS_SLUG
    }

    fn primary_identity_field(&self) -> IdentityField {
        IdentityField::BundleId
    }

    fn probe(&self) -> Probe {
        ISOLATED_FACTORY.probe()
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        ISOLATED_FACTORY.open(probe)
    }
}

pub static MACOS_LIKE_FACTORY: MacOsLikeFactory = MacOsLikeFactory;

/// The isolated fake without the workspace move, as macOS has no public Spaces API.
pub struct NoWorkspaceMoveFactory;

impl BackendFactory for NoWorkspaceMoveFactory {
    fn id(&self) -> BackendSlug {
        MACOS_SLUG
    }

    fn primary_identity_field(&self) -> IdentityField {
        IdentityField::BundleId
    }

    fn probe(&self) -> Probe {
        Probe::available(
            OperationSet::tiling_required()
                .with(Op::WindowFocusRequest)
                .with(Op::WorkspaceEnumerate)
                .with(Op::WorkspaceObserve)
                .with(Op::WorkspaceActivate)
                .with(Op::GlobalHotkeyRegister)
                .with(Op::GlobalHotkeyUnregister),
        )
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(IsolatedDriver(None, probe.operations())))
    }
}

pub static NO_WORKSPACE_MOVE_FACTORY: NoWorkspaceMoveFactory = NoWorkspaceMoveFactory;

/// The isolated fake without the window move (nor the workspace move): an adapter that
/// cannot reposition a window.
pub struct NoWindowMoveFactory;

impl BackendFactory for NoWindowMoveFactory {
    fn id(&self) -> BackendSlug {
        MACOS_SLUG
    }

    fn primary_identity_field(&self) -> IdentityField {
        IdentityField::BundleId
    }

    fn probe(&self) -> Probe {
        Probe::available(
            OperationSet::tiling_required()
                .without(Op::WindowMove)
                .with(Op::WindowFocusRequest),
        )
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(IsolatedDriver(None, probe.operations())))
    }
}

pub static NO_WINDOW_MOVE_FACTORY: NoWindowMoveFactory = NoWindowMoveFactory;

/// The isolated fake, reporting itself as `.0`, so the identity field follows that backend.
pub struct NamedFactory(pub BackendSlug, pub &'static Script);

impl BackendFactory for NamedFactory {
    fn id(&self) -> BackendSlug {
        self.0
    }

    fn primary_identity_field(&self) -> IdentityField {
        identity_field_for_slug(self.0)
    }

    fn probe(&self) -> Probe {
        ISOLATED_FACTORY.probe()
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        IsolatedFactory(Some(self.1)).open(probe)
    }
}

pub static ISOLATED_FACTORY: IsolatedFactory = IsolatedFactory(None);

impl SessionDriver for IsolatedDriver {
    fn session_operations(&self) -> OperationSet {
        let contract = OperationSet::serving(&[]);
        if self.1.contains(Op::OutputObserve) {
            contract.with(Op::OutputObserve)
        } else {
            contract
        }
    }
    fn window_metadata(
        &self,
        _window: WindowId,
        _own_pid: Option<u32>,
    ) -> Result<Option<WindowMetadata>, BackendError> {
        let class = self
            .0
            .map(|script| script.class.lock().unwrap().clone())
            .unwrap_or_default();
        Ok((!class.is_empty()).then(|| WindowMetadata {
            instance: class.clone(),
            class,
            parent: tessera_core::observed::ParentRelation::KnownNone,
            ..Default::default()
        }))
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        if let Some(script) = self.0 {
            script.calls.fetch_add(1, Ordering::SeqCst);
        }
        Ok(Snapshot {
            screen: Rect::new(0, 0, 1024, 768).expect("fake screen"),
            active_window: None,
            windows: self
                .0
                .map(|script| script.windows.lock().unwrap().clone())
                .unwrap_or_default(),
            workspace: BackendWorkspaceId::new(0),
            workspaces: vec![BackendWorkspaceId::new(0)],
            elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
            workspace_names: vec!["1".into()],
            workspace_keys: Vec::new(),
            outputs: Vec::new(),
        })
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        if let Some(script) = self.0 {
            script.calls.fetch_add(1, Ordering::SeqCst);
        }
        if self
            .0
            .is_some_and(|script| script.events_fail.load(Ordering::SeqCst))
        {
            return Err(BackendError::malformed("events", "scripted failure"));
        }
        Ok(self.0.map_or_else(Vec::new, |script| {
            std::mem::take(&mut *script.events.lock().unwrap())
        }))
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        self.serves(Facet::GeometryRequest).map(|d| d as _)
    }
    fn window_focus_read(&self) -> Option<&dyn WindowFocusRead> {
        self.serves(Facet::WindowFocusRead).map(|d| d as _)
    }
    fn window_focus_request(&self) -> Option<&dyn WindowFocusRequest> {
        self.serves(Facet::WindowFocusRequest).map(|d| d as _)
    }
    fn workspace_enumeration(&self) -> Option<&dyn WorkspaceEnumeration> {
        self.serves(Facet::WorkspaceEnumeration).map(|d| d as _)
    }
    fn workspace_activation(&self) -> Option<&dyn WorkspaceActivation> {
        self.serves(Facet::WorkspaceActivation).map(|d| d as _)
    }
    fn window_workspace_move(&self) -> Option<&dyn WindowWorkspaceMove> {
        self.serves(Facet::WindowWorkspaceMove).map(|d| d as _)
    }
    fn output_enumeration(&self) -> Option<&dyn OutputEnumeration> {
        self.serves(Facet::OutputEnumeration).map(|d| d as _)
    }
    fn output_geometry(&self) -> Option<&dyn OutputGeometry> {
        self.serves(Facet::OutputGeometry).map(|d| d as _)
    }
    fn hotkey_register(&self) -> Option<&dyn GlobalHotkeyRegister> {
        self.serves(Facet::HotkeyRegister).map(|d| d as _)
    }
    fn hotkey_unregister(&self) -> Option<&dyn GlobalHotkeyUnregister> {
        self.serves(Facet::HotkeyUnregister).map(|d| d as _)
    }

    fn screen_space(&self) -> ScreenSpace {
        ScreenSpace::Root
    }
}

impl GeometryRequest for IsolatedDriver {
    fn request(
        &self,
        window: WindowId,
        _target: Rect,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        if let Some(script) = self.0 {
            script.calls.fetch_add(1, Ordering::SeqCst);
            script.frames.fetch_add(1, Ordering::SeqCst);
        }
        Err(BackendError::WindowGone { window })
    }
}

impl WindowFocusRead for IsolatedDriver {
    fn focused(&self) -> Result<Option<WindowId>, BackendError> {
        Ok(None)
    }
}

impl WindowFocusRequest for IsolatedDriver {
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
        Err(BackendError::WindowGone { window })
    }
}

impl WorkspaceEnumeration for IsolatedDriver {
    fn workspaces(&self) -> Result<Vec<BackendWorkspaceId>, BackendError> {
        Ok(vec![BackendWorkspaceId::new(0)])
    }

    fn active(&self) -> Result<BackendWorkspaceId, BackendError> {
        Ok(BackendWorkspaceId::new(0))
    }
}

impl WorkspaceActivation for IsolatedDriver {
    fn activate(
        &self,
        workspace: BackendWorkspaceId,
    ) -> Result<OperationResult<WorkspaceActivationOutcome>, BackendError> {
        Ok(OperationResult::Applied {
            observed: WorkspaceActivationOutcome::Executed { workspace },
            at: Instant::now(),
        })
    }
}

impl WindowWorkspaceMove for IsolatedDriver {
    fn move_window_to(
        &self,
        window: WindowId,
        _workspace: BackendWorkspaceId,
    ) -> Result<OperationResult<WindowWorkspaceMoveOutcome>, BackendError> {
        Err(BackendError::WindowGone { window })
    }
}

impl OutputEnumeration for IsolatedDriver {
    fn outputs(&self) -> Result<Vec<OutputInfo>, BackendError> {
        Ok(Vec::new())
    }
}

impl OutputGeometry for IsolatedDriver {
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
    fn work_area(&self, _output: OutputId) -> Result<Rect, BackendError> {
        Ok(Rect::new(0, 0, 1024, 768).expect("fake screen"))
    }
}

/// Grabs nothing, so a reload can register the configured shortcuts.
impl GlobalHotkeyRegister for IsolatedDriver {
    fn conflict_detection(&self) -> ConflictDetection {
        ConflictDetection::RegistrationOnly
    }

    fn register(
        &self,
        _bindings: &[tessera_backend::KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        if let Some(script) = self.0
            && script.shortcut_pending.lock().unwrap().is_some()
        {
            return Ok(OperationResult::PendingConfirmation {
                operation_id: OperationId(1),
                deadline: Instant::now() + DEFAULT_CONFIRMATION_TIMEOUT,
            });
        }
        Ok(OperationResult::Applied {
            observed: HotkeyRegisterOutcome::Executed {
                collisions: Vec::new(),
            },
            at: Instant::now(),
        })
    }

    fn poll_reregister_keymap(
        &self,
    ) -> Result<Option<OperationResult<HotkeyRegisterOutcome>>, BackendError> {
        let Some(script) = self.0 else {
            return Ok(None);
        };
        let Some(collisions) = script.shortcut_pending.lock().unwrap().take() else {
            return Ok(None);
        };
        Ok(Some(OperationResult::Applied {
            observed: HotkeyRegisterOutcome::Executed { collisions },
            at: Instant::now(),
        }))
    }
}

impl GlobalHotkeyUnregister for IsolatedDriver {
    fn unregister(&self) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        if let Some(script) = self.0 {
            script.calls.fetch_add(1, Ordering::SeqCst);
        }
        Ok(OperationResult::Applied {
            observed: HotkeyUnregisterOutcome::Executed,
            at: Instant::now(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_isolated_fake_exposes_exactly_what_it_declares() {
        assert_eq!(
            crate::contract::factory_declaration_mismatches(&ISOLATED_FACTORY)
                .expect("the fake opens"),
            Vec::<String>::new()
        );
    }
}
