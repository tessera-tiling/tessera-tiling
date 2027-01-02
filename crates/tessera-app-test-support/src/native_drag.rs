// SPDX-License-Identifier: GPL-3.0-or-later
//! A fake backend whose system tiler places a window right after its drop.
//!
//! [`Rig`] is the isolated fake plus the drag-tiling setting, the windows the backend holds,
//! how often the inventory was read (and whether the read fails) and the windows geometry
//! was requested for. Its ticks carry no inventory (a heartbeat not due) unless a test asks
//! for it, so only a read the session asks for itself is counted. [`native_drag_rig!`] gives one test a backend of its
//! own: the statics belong to that test.

use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use tessera_backend::{
    BackendError, BackendEvent, BackendFactory, BackendTick, FrameExtents, GeometryOutcome,
    GeometryRequest, GeometryStatus, OperationResult, ScreenSpace, SessionDriver, Snapshot,
    WindowInfo,
};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

use crate::{IsolatedFactory, Script, XFWM4_SLUG};

/// What the fake backend of one test says.
pub struct Rig {
    pub script: Script,
    /// Whether the system tiles a dragged window itself.
    pub native: AtomicBool,
    /// The windows the backend reports as held (it cannot read them right now).
    pub held: Mutex<Vec<WindowId>>,
    /// How often the inventory was read.
    pub snapshots: AtomicUsize,
    /// Makes the next inventory reads fail.
    pub fail_snapshot: AtomicBool,
    /// Makes each tick carry the inventory.
    pub inventory_in_ticks: AtomicBool,
    /// Makes each requested frame the window's frame; without it no window ever moves.
    pub moves_windows: AtomicBool,
    /// The windows geometry was requested for, in order.
    pub requests: Mutex<Vec<WindowId>>,
}

impl Rig {
    #[must_use]
    pub const fn new(native: bool) -> Self {
        Self {
            script: Script::new(),
            native: AtomicBool::new(native),
            held: Mutex::new(Vec::new()),
            snapshots: AtomicUsize::new(0),
            fail_snapshot: AtomicBool::new(false),
            inventory_in_ticks: AtomicBool::new(false),
            moves_windows: AtomicBool::new(false),
            requests: Mutex::new(Vec::new()),
        }
    }

    /// How often the inventory was read.
    #[must_use]
    pub fn reads(&self) -> usize {
        self.snapshots.load(Ordering::SeqCst)
    }
}

/// Opens the [`Rig`]'s driver on the isolated fake.
pub struct RigFactory(pub &'static Rig);

impl BackendFactory for RigFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        XFWM4_SLUG
    }

    fn probe(&self) -> tessera_backend::registry::Probe {
        IsolatedFactory(None).probe()
    }

    fn open(
        &self,
        probe: &tessera_backend::registry::Probe,
    ) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(RigDriver {
            inner: IsolatedFactory(Some(&self.0.script)).open(probe)?,
            rig: self.0,
        }))
    }
}

struct RigDriver {
    inner: Box<dyn SessionDriver>,
    rig: &'static Rig,
}

impl SessionDriver for RigDriver {
    fn session_operations(&self) -> tessera_backend::OperationSet {
        self.inner.session_operations()
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        self.rig.snapshots.fetch_add(1, Ordering::SeqCst);
        if self.rig.fail_snapshot.load(Ordering::SeqCst) {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowEnumerate,
                "scripted failure",
            ));
        }
        self.inner.snapshot()
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.inner.events()
    }

    fn tick(&self) -> Result<BackendTick, BackendError> {
        Ok(BackendTick {
            events: self.inner.events()?,
            snapshot: self
                .rig
                .inventory_in_ticks
                .load(Ordering::SeqCst)
                .then(|| self.inner.snapshot())
                .transpose()?,
            no_inventory: false,
            failures: Vec::new(),
        })
    }

    fn tick_fresh(&self) -> Result<BackendTick, BackendError> {
        self.tick()
    }

    fn screen_space(&self) -> ScreenSpace {
        self.inner.screen_space()
    }

    fn held_windows(&self) -> HashSet<WindowId> {
        self.rig.held.lock().unwrap().iter().copied().collect()
    }

    fn native_drag_tiling(&self) -> bool {
        self.rig.native.load(Ordering::SeqCst)
    }

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        Some(self)
    }

    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        Some(&*self.inner)
    }
}

impl GeometryRequest for RigDriver {
    fn request(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        self.rig.requests.lock().unwrap().push(window);
        if self.rig.moves_windows.load(Ordering::SeqCst) {
            let mut windows = self.rig.script.windows.lock().unwrap();
            for info in windows.iter_mut().filter(|info| info.window == window) {
                (info.frame, info.client) = (target, target);
            }
            return Ok(OperationResult::Applied {
                observed: GeometryOutcome::new(window, target, target, GeometryStatus::Applied),
                at: Instant::now(),
            });
        }
        self.inner
            .geometry_request()
            .expect("the isolated fake moves windows")
            .request(window, target)
    }
}

/// A window listed by the backend, tiled on workspace 0 with `frame` as its frame.
#[must_use]
pub fn window_info(window: WindowId, frame: Rect) -> WindowInfo {
    WindowInfo {
        window,
        frame,
        client: frame,
        extents: Some(FrameExtents::default()),
        state: tessera_backend_test_support::ordinary(),
        membership: WorkspaceId::new(0).into(),
        output: None,
    }
}

/// A [`Rig`] and its factory on statics of their own: `(&Rig, &RigFactory)` for one test.
#[macro_export]
macro_rules! native_drag_rig {
    ($native:expr) => {{
        static RIG: $crate::native_drag::Rig = $crate::native_drag::Rig::new($native);
        static FACTORY: $crate::native_drag::RigFactory = $crate::native_drag::RigFactory(&RIG);
        (&RIG, &FACTORY)
    }};
}
