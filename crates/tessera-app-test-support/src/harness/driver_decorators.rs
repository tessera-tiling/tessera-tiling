// SPDX-License-Identifier: GPL-3.0-or-later
//! A decorator over the shared fake backend that turns chosen observation reads into errors, or
//! takes whole capabilities away, so a test can watch how the session reports a backend that
//! fails.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tessera_backend::{
    BackendError, BackendFactory, BackendOperation, GeometryRequest, GeometrySubmit, OperationSet,
    OutputEnumeration, OutputGeometry, OutputId, OutputInfo, Probe, SessionDriver, WindowId,
    WorkAreaSource,
};
use tessera_core::geometry::Rect;

use super::{FULL_X11_OPERATIONS, Factory, Shared};

/// The error a failing read answers.
pub fn connection_lost() -> BackendError {
    BackendError::protocol(
        tessera_backend::BackendOperation::WindowObserve,
        "mock connection lost",
    )
}

type ErrorFn = fn() -> BackendError;

/// What goes wrong; nothing, until a test asks for it.
#[derive(Clone, Default)]
struct Faults {
    work_area: Option<ErrorFn>,
    metadata: Option<ErrorFn>,
    work_area_while: Option<Arc<AtomicBool>>,
    unread_scale: Option<OutputId>,
    window_move_resize_absent: bool,
    outputs_absent: bool,
    fullscreen_absent: bool,
}

impl Faults {
    /// The operations left once the output reads and the window move/resize a test removes are
    /// gone.
    fn restrict(&self, mut operations: OperationSet) -> OperationSet {
        if self.outputs_absent {
            operations = operations
                .without(BackendOperation::OutputEnumerate)
                .without(BackendOperation::OutputGeometryRead)
                .without(BackendOperation::OutputObserve);
        }
        if self.fullscreen_absent {
            operations = operations.without(BackendOperation::WindowFullscreen);
        }
        if self.window_move_resize_absent {
            operations = operations
                .without(BackendOperation::WindowMove)
                .without(BackendOperation::WindowResize);
        }
        operations
    }
}

/// Delegates to the shared fake and fails what its [`Faults`] say.
pub struct FailingDriver {
    inner: Box<dyn SessionDriver>,
    faults: Faults,
}

/// Opens a [`FailingDriver`] over the shared fake; every `with` method adds one fault.
pub struct FailingFactory {
    shared: Arc<Shared>,
    faults: Faults,
}

impl FailingFactory {
    pub fn new(shared: Arc<Shared>) -> Self {
        Self {
            shared,
            faults: Faults::default(),
        }
    }

    /// Every work-area read answers `error`.
    pub fn failing_work_area(mut self, error: ErrorFn) -> Self {
        self.faults.work_area = Some(error);
        self
    }

    /// Every window-metadata read answers `error`.
    pub fn failing_metadata(mut self, error: ErrorFn) -> Self {
        self.faults.metadata = Some(error);
        self
    }

    /// Work-area reads succeed until `switch` is set, then fail.
    pub fn failing_work_area_while(mut self, switch: Arc<AtomicBool>) -> Self {
        self.faults.work_area_while = Some(switch);
        self
    }

    /// The scale of `output` cannot be read.
    pub fn unread_scale(mut self, output: OutputId) -> Self {
        self.faults.unread_scale = Some(output);
        self
    }

    /// The backend lists no outputs, reads no work area and watches no output.
    pub fn without_outputs(mut self) -> Self {
        self.faults.outputs_absent = true;
        self
    }

    /// The backend reports no real-fullscreen capability.
    pub fn without_fullscreen(mut self) -> Self {
        self.faults.fullscreen_absent = true;
        self
    }

    /// The backend cannot move or resize a window.
    pub fn without_window_move_resize(mut self) -> Self {
        self.faults.window_move_resize_absent = true;
        self
    }
}

impl BackendFactory for FailingFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> Probe {
        Probe::available(self.faults.restrict(FULL_X11_OPERATIONS))
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(FailingDriver {
            inner: Factory(Arc::clone(&self.shared)).open(probe)?,
            faults: self.faults.clone(),
        }))
    }
}

impl SessionDriver for FailingDriver {
    fn session_operations(&self) -> OperationSet {
        self.faults.restrict(self.inner.session_operations())
    }

    crate::forward_session!(inner; snapshot, tick, observation);

    fn window_metadata(
        &self,
        window: WindowId,
        own_pid: Option<u32>,
    ) -> Result<Option<tessera_backend::WindowMetadata>, BackendError> {
        match self.faults.metadata {
            Some(error) => Err(error()),
            None => self.inner.window_metadata(window, own_pid),
        }
    }

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        if self.faults.window_move_resize_absent {
            None
        } else {
            self.inner.geometry_request()
        }
    }

    fn geometry_submit(&self) -> Option<&dyn GeometrySubmit> {
        if self.faults.window_move_resize_absent {
            None
        } else {
            self.inner.geometry_submit()
        }
    }

    fn output_enumeration(&self) -> Option<&dyn OutputEnumeration> {
        (!self.faults.outputs_absent).then_some(self as &dyn OutputEnumeration)
    }

    fn output_geometry(&self) -> Option<&dyn OutputGeometry> {
        (!self.faults.outputs_absent).then_some(self as &dyn OutputGeometry)
    }

    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        Some(self.inner.as_ref())
    }
}

impl OutputEnumeration for FailingDriver {
    fn outputs(&self) -> Result<Vec<OutputInfo>, BackendError> {
        self.inner
            .output_enumeration()
            .expect("fake outputs")
            .outputs()
    }
}

impl OutputGeometry for FailingDriver {
    fn work_area_source(&self) -> WorkAreaSource {
        self.inner
            .output_geometry()
            .expect("fake outputs")
            .work_area_source()
    }
    fn work_area(&self, output: OutputId) -> Result<Rect, BackendError> {
        if let Some(error) = self.faults.work_area {
            return Err(error());
        }
        if self
            .faults
            .work_area_while
            .as_ref()
            .is_some_and(|switch| switch.load(Ordering::SeqCst))
        {
            return Err(connection_lost());
        }
        self.inner
            .output_geometry()
            .expect("fake outputs")
            .work_area(output)
    }
    fn scale(
        &self,
        output: OutputId,
    ) -> Result<tessera_core::geometry::RationalScale, BackendError> {
        if self.faults.unread_scale == Some(output) {
            return Err(connection_lost());
        }
        self.inner
            .output_geometry()
            .expect("fake outputs")
            .scale(output)
    }
    fn rotation(&self, output: OutputId) -> Result<tessera_core::geometry::Rotation, BackendError> {
        self.inner
            .output_geometry()
            .expect("fake outputs")
            .rotation(output)
    }
}
