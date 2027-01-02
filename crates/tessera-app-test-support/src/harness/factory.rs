// SPDX-License-Identifier: GPL-3.0-or-later
//! The factories that open the fake backend, and what they declare.

use std::sync::{Arc, Mutex};

use tessera_backend::{
    BackendError, BackendFactory, BackendOperation, BackendSlug, OperationSet, Probe, SessionDriver,
};

use super::{Decorated, Driver, DriverCalls, Shared};

/// What a session may read; no mutation, no hotkeys.
pub const READ_ONLY_OPERATIONS: OperationSet = OperationSet::from_slice(&[
    BackendOperation::WindowEnumerate,
    BackendOperation::WindowObserve,
    BackendOperation::WindowGeometryRead,
    BackendOperation::OutputObserve,
]);

/// Window, workspace and output reads and moves, without hotkeys.
pub const INTERACTIVE_WINDOW_OPERATIONS: OperationSet = OperationSet::from_slice(&[
    BackendOperation::WindowEnumerate,
    BackendOperation::WindowObserve,
    BackendOperation::WindowGeometryRead,
    BackendOperation::WindowMove,
    BackendOperation::WindowResize,
    BackendOperation::WindowFocusRead,
    BackendOperation::WindowFocusRequest,
    BackendOperation::WorkspaceEnumerate,
    BackendOperation::WorkspaceObserve,
    BackendOperation::WorkspaceActivate,
    BackendOperation::WindowWorkspaceMove,
    BackendOperation::OutputEnumerate,
    BackendOperation::OutputGeometryRead,
    BackendOperation::OutputObserve,
]);

/// What the xfwm4 backend declares (it declares every operation), less the
/// operations this fake serves no facet for. New operations reach the fake
/// from the backend's own set.
pub const FULL_X11_OPERATIONS: OperationSet = OperationSet::all()
    .without(BackendOperation::DecorationRead)
    .without(BackendOperation::DecorationSet)
    .without(BackendOperation::WindowPick)
    .without(BackendOperation::WindowInspect)
    .without(BackendOperation::WindowAbove)
    .without(BackendOperation::WindowBackground)
    .without(BackendOperation::PointerRead)
    .without(BackendOperation::WindowSizeLimitsRead);

pub struct Factory(pub Arc<Shared>);

impl Factory {
    /// A desktop with the monitors of [`snapshot`](super::snapshot) and no open window.
    pub fn without_windows() -> &'static Self {
        let mut inventory = super::snapshot();
        inventory.windows.clear();
        inventory.active_window = None;
        let shared = Shared::default();
        *shared.inventory.lock().unwrap() = Some(inventory);
        Box::leak(Box::new(Self(Arc::new(shared))))
    }
}

impl BackendFactory for Factory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> Probe {
        Probe::available(FULL_X11_OPERATIONS)
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        *self.0.declared.lock().unwrap() = Some(probe.operations());
        Ok(Box::new(Driver(Arc::clone(&self.0))))
    }
}

/// The fake backend, probed without window moves, as macOS reports it before
/// the Accessibility grant.
pub struct NoPlacement(pub Factory);

impl BackendFactory for NoPlacement {
    fn id(&self) -> BackendSlug {
        self.0.id()
    }

    fn probe(&self) -> Probe {
        Probe::available(FULL_X11_OPERATIONS.without(BackendOperation::WindowMove))
            .with_unavailable_reasons([(
                BackendOperation::WindowMove,
                tessera_backend::UnsupportedReason::PermissionRequired,
            )])
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        self.0.open(probe)
    }
}

/// The fake backend without workspaces, as macOS reports it.
pub struct NoWorkspaces(pub Factory);

impl BackendFactory for NoWorkspaces {
    fn id(&self) -> BackendSlug {
        self.0.id()
    }

    fn probe(&self) -> Probe {
        Probe::available(
            FULL_X11_OPERATIONS
                .without(BackendOperation::WorkspaceEnumerate)
                .without(BackendOperation::WorkspaceObserve)
                .without(BackendOperation::WorkspaceActivate)
                .without(BackendOperation::WindowWorkspaceMove),
        )
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        self.0.open(probe)
    }
}

/// Opens the fake [`Driver`] inside [`Decorated::counting`].
///
/// Test factory using the `BackendFactory::open` method the
/// registry already uses; only the returned driver differs.
pub struct CountingFactory {
    shared: Arc<Shared>,
    calls: Arc<Mutex<DriverCalls>>,
}

impl CountingFactory {
    pub fn new(shared: Arc<Shared>, calls: Arc<Mutex<DriverCalls>>) -> Self {
        Self { shared, calls }
    }
}

impl BackendFactory for CountingFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> Probe {
        Factory(Arc::clone(&self.shared)).probe()
    }

    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(Decorated::counting(
            Box::new(Driver(Arc::clone(&self.shared))),
            Arc::clone(&self.calls),
        )))
    }
}

/// Fails unless `factory` declares exactly the facets its driver exposes.
///
/// A fake that claims a facet and hands out none makes the session refuse an
/// operation its report calls supported; one that hands out an undeclared
/// facet serves what the report calls unsupported.
pub fn assert_exposes_what_it_declares(name: &str, factory: &dyn BackendFactory) {
    assert_eq!(
        tessera_backend_test_support::contract::factory_declaration_mismatches(factory)
            .expect("the fake opens"),
        Vec::<String>::new(),
        "{name}"
    );
}
