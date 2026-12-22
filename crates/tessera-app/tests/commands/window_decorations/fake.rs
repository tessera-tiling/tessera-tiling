// SPDX-License-Identifier: GPL-3.0-or-later
//! The fake window manager of the `window-decorations` tests: the inventory it
//! starts from, what it does with the decorations facet, and the factory that
//! opens it.
//!
//! It keeps, per window, whether its decorations are hidden (the memento a
//! real adapter keeps on the window) and publishes the frame extents that
//! follow: zero while hidden. It records every call to the decorations facet,
//! so the tests also prove how often the session asks.

use crate::window_decorations::common::{self, ManualClock, SCREEN_A, Shared, rect};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tessera_app::wiring::Clock;
use tessera_backend::{
    BackendError, BackendFactory, BackendOperation, DecorationFacet, DecorationOutcome,
    DecorationRefusal, Decorations, FrameExtents, GeometryOutcome, GeometryRequest, GeometryStatus,
    OperationResult, Probe, SessionDriver, Snapshot, WindowId, WindowInfo,
};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;

/// The decorations xfwm4 draws around a client: `[left, right, top, bottom]`.
pub(crate) const EXTENTS: FrameExtents = FrameExtents::new(2, 2, 30, 2);

pub(crate) fn id(raw: u64) -> WindowId {
    WindowId::new(raw)
}

/// The outer frame of a client with `extents` around it.
pub(crate) fn framed(client: Rect, extents: FrameExtents) -> Rect {
    extents.expand(client).expect("a framed client fits")
}

/// The client area inside an outer frame with `extents` around it.
pub(crate) fn inside(frame: Rect, extents: FrameExtents) -> Rect {
    rect(
        frame.x() + extents.left as i32,
        frame.y() + extents.top as i32,
        frame.width() - extents.horizontal(),
        frame.height() - extents.vertical(),
    )
}

fn decorated_window(raw: u64, frame: Rect) -> WindowInfo {
    WindowInfo {
        window: id(raw),
        frame,
        client: inside(frame, EXTENTS),
        extents: Some(EXTENTS),
        state: tessera_backend_test_support::ordinary(),
        membership: WorkspaceId::new(0).into(),
        output: Some(SCREEN_A),
    }
}

/// One output with three decorated windows; window 3 floats by rule.
pub(crate) fn inventory() -> Snapshot {
    common::single_output_snapshot(
        rect(0, 0, 1000, 800),
        vec![
            decorated_window(1, rect(10, 10, 600, 500)),
            decorated_window(2, rect(40, 40, 600, 500)),
            decorated_window(3, rect(70, 70, 600, 500)),
        ],
        1,
    )
}

/// What the fake window manager does with decorations.
#[derive(Default)]
pub(crate) struct Decor {
    /// Every facet call, in order: `hide:<id>` or `restore:<id>,<id>…` (one
    /// entry per call, so a batch is one entry).
    pub(crate) calls: Mutex<Vec<String>>,
    /// Windows whose decorations are hidden; the fake's memento.
    pub(crate) hidden: Mutex<HashSet<WindowId>>,
    /// Windows a hide request refuses, and why.
    pub(crate) refuse: Mutex<HashMap<WindowId, DecorationRefusal>>,
    /// Windows whose next requests fail with a protocol error.
    pub(crate) fail: Mutex<HashSet<WindowId>>,
    /// Windows whose next restores, and only those, fail.
    pub(crate) fail_restore: Mutex<HashSet<WindowId>>,
    /// The peer lost events: it refuses every restore until this many snapshots are read.
    pub(crate) stale: Mutex<usize>,
    /// How long the fake window manager takes to apply a hide: the frame
    /// keeps its decorations until then, as xfwm4's does while it has not
    /// read the new hints yet. Zero applies it at once.
    pub(crate) lazy: Mutex<Duration>,
    /// The hides sent and not applied yet, with the moment each applies.
    pending: Mutex<HashMap<WindowId, Instant>>,
    /// The clock the session runs on, so a lazy hide applies when the test
    /// moves it.
    pub(crate) clock: Mutex<Option<ManualClock>>,
    /// Windows that still exist but the inventory no longer lists (a client
    /// that became fixed-size or a dialog).
    pub(crate) unlisted: Mutex<HashSet<WindowId>>,
    /// Armed: the first restore that executes makes the snapshot read after
    /// it fail, once.
    pub(crate) lose_snapshot_after_restore: Mutex<bool>,
    /// The next snapshot read fails.
    snapshot_due_lost: Mutex<bool>,
    /// How long the fake window manager takes to show the frame after a
    /// restore wrote `MWM_DECOR_ALL`. Zero shows it at once.
    pub(crate) frame_lag: Mutex<Duration>,
    /// The restores written whose frame has not been taken as shown yet,
    /// with the moment each frame appears.
    showing: Mutex<HashMap<WindowId, Instant>>,
}

impl Decor {
    pub(crate) fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    pub(crate) fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.calls.lock().unwrap())
    }

    pub(crate) fn is_hidden(&self, window: WindowId) -> bool {
        self.hidden.lock().unwrap().contains(&window)
    }
}
/// The decorations facet and a geometry that keeps the client inside the
/// frame extents, as xfwm4 does, for a [`common::Decorated`] driver.
struct DecoratingFacets {
    pub(crate) shared: Arc<Shared>,
    pub(crate) decor: Arc<Decor>,
}

impl DecoratingFacets {
    /// Rewrites one window of the fake inventory.
    fn edit(&self, window: WindowId, change: impl FnOnce(&mut WindowInfo)) {
        let mut inventory = self.shared.inventory.lock().unwrap();
        if let Some(info) = inventory
            .get_or_insert_with(self::inventory)
            .windows
            .iter_mut()
            .find(|info| info.window == window)
        {
            change(info);
        }
    }

    fn known(&self, window: WindowId) -> bool {
        if self.decor.unlisted.lock().unwrap().contains(&window) {
            return true;
        }
        self.shared
            .inventory
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|inventory| inventory.window(window).is_some())
    }

    fn partial() -> OperationResult<DecorationOutcome> {
        OperationResult::Partial {
            observed: None,
            detail: tessera_backend::DiagnosticCode::IncompleteObservation,
        }
    }

    /// Shows the frames whose lag has passed: xfwm4 grows the frame around
    /// the client and publishes the extents, while the memento stays.
    fn apply_due_frames(&self) {
        let Some(now) = self.decor.clock.lock().unwrap().as_ref().map(Clock::now) else {
            return;
        };
        let due: Vec<WindowId> = self
            .decor
            .showing
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, at)| **at <= now)
            .map(|(window, _)| *window)
            .collect();
        for window in due {
            self.edit(window, |info| {
                info.extents = Some(EXTENTS);
                info.frame = framed(info.client, EXTENTS);
            });
        }
    }

    /// Applies the lazy hides whose time has come: the frame shrinks to the
    /// client and the extents go to zero.
    fn apply_due_hides(&self) {
        let Some(now) = self.decor.clock.lock().unwrap().as_ref().map(Clock::now) else {
            return;
        };
        let due: Vec<WindowId> = {
            let mut pending = self.decor.pending.lock().unwrap();
            let due: Vec<WindowId> = pending
                .iter()
                .filter(|(_, at)| **at <= now)
                .map(|(window, _)| *window)
                .collect();
            for window in &due {
                pending.remove(window);
            }
            due
        };
        for window in due {
            self.edit(window, |info| {
                info.extents = Some(FrameExtents::default());
                info.frame = info.client;
            });
        }
    }

    fn is_fullscreen(&self, window: WindowId) -> bool {
        self.shared
            .inventory
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|inventory| inventory.window(window))
            .is_some_and(|info| info.state.fullscreen.is_known_true())
    }

    fn restore(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<DecorationOutcome>, BackendError> {
        if !self.known(window) {
            return Err(BackendError::WindowGone { window });
        }
        if *self.decor.stale.lock().unwrap() > 0 {
            return Err(BackendError::fault(
                BackendOperation::WindowObserve,
                tessera_backend::FaultKind::StaleState,
                "mock resnapshot required",
            ));
        }
        if self.decor.fail.lock().unwrap().contains(&window)
            || self.decor.fail_restore.lock().unwrap().contains(&window)
        {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::DecorationSet,
                "mock restore lost",
            ));
        }
        self.apply_due_hides();
        if self.decor.pending.lock().unwrap().contains_key(&window) {
            // The restore reached xfwm4 before the hide it follows: it reads
            // the old extents, and the frame is dropped.
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::DecorationSet,
                "mock restore reached the window before its hide was applied",
            ));
        }
        let lag = *self.decor.frame_lag.lock().unwrap();
        if !lag.is_zero() && self.decor.hidden.lock().unwrap().contains(&window) {
            let showing = self.decor.showing.lock().unwrap().get(&window).copied();
            let now = self.decor.clock.lock().unwrap().as_ref().map(Clock::now);
            match (showing, now) {
                // The frame is back: the cleanup finishes below.
                (Some(at), Some(now)) if at <= now => {
                    self.decor.showing.lock().unwrap().remove(&window);
                }
                (Some(_), _) => return Ok(Self::partial()),
                (None, Some(now)) => {
                    self.decor.showing.lock().unwrap().insert(window, now + lag);
                    return Ok(Self::partial());
                }
                (None, None) => {}
            }
        }
        if self.decor.hidden.lock().unwrap().contains(&window) && self.is_fullscreen(window) {
            // xfwm4 publishes no extents for a fullscreen window: the adapter
            // reads no frame and keeps the memento.
            return Ok(Self::partial());
        }
        let executed = self.decor.hidden.lock().unwrap().remove(&window);
        if executed && std::mem::take(&mut *self.decor.lose_snapshot_after_restore.lock().unwrap())
        {
            *self.decor.snapshot_due_lost.lock().unwrap() = true;
        }
        if executed {
            // xfwm4 keeps the client where it is and grows the frame around it.
            self.edit(window, |info| {
                info.extents = Some(EXTENTS);
                info.frame = framed(info.client, EXTENTS);
            });
        }
        let outcome = if executed {
            DecorationOutcome::Executed {
                window,
                decorations: Decorations::Restored,
            }
        } else {
            DecorationOutcome::NoOp {
                window,
                decorations: Decorations::Restored,
            }
        };
        Ok(OperationResult::Applied {
            observed: outcome,
            at: Instant::now(),
        })
    }
}

impl DecorationFacet for DecoratingFacets {
    fn set_decorations(
        &self,
        window: WindowId,
        decorations: Decorations,
    ) -> Result<OperationResult<DecorationOutcome>, BackendError> {
        match decorations {
            Decorations::Restored => {
                self.decor
                    .calls
                    .lock()
                    .unwrap()
                    .push(format!("restore:{}", window.raw()));
                self.restore(window)
            }
            Decorations::Hidden => {
                self.decor
                    .calls
                    .lock()
                    .unwrap()
                    .push(format!("hide:{}", window.raw()));
                if !self.known(window) {
                    return Err(BackendError::WindowGone { window });
                }
                if let Some(reason) = self.decor.refuse.lock().unwrap().get(&window) {
                    return Err(BackendError::DecorationsRefused {
                        window,
                        reason: *reason,
                    });
                }
                if self.decor.fail.lock().unwrap().contains(&window) {
                    return Err(BackendError::protocol(
                        tessera_backend::BackendOperation::DecorationSet,
                        "mock hide lost",
                    ));
                }
                let executed = self.decor.hidden.lock().unwrap().insert(window);
                if executed {
                    let lazy = *self.decor.lazy.lock().unwrap();
                    if lazy.is_zero() {
                        // xfwm4 keeps the client where it is; the frame
                        // shrinks to it and the extents go to zero.
                        self.edit(window, |info| {
                            info.extents = Some(FrameExtents::default());
                            info.frame = info.client;
                        });
                    } else if let Some(clock) = self.decor.clock.lock().unwrap().as_ref() {
                        self.decor
                            .pending
                            .lock()
                            .unwrap()
                            .insert(window, clock.now() + lazy);
                    }
                }
                let outcome = if executed {
                    DecorationOutcome::Executed {
                        window,
                        decorations: Decorations::Hidden,
                    }
                } else {
                    DecorationOutcome::NoOp {
                        window,
                        decorations: Decorations::Hidden,
                    }
                };
                Ok(OperationResult::Applied {
                    observed: outcome,
                    at: Instant::now(),
                })
            }
        }
    }

    fn restore_all(
        &self,
        windows: &[WindowId],
    ) -> Vec<Result<OperationResult<DecorationOutcome>, BackendError>> {
        let ids: Vec<String> = windows.iter().map(|w| w.raw().to_string()).collect();
        self.decor
            .calls
            .lock()
            .unwrap()
            .push(format!("restore:{}", ids.join(",")));
        windows.iter().map(|window| self.restore(*window)).collect()
    }
}

impl GeometryRequest for DecoratingFacets {
    fn request(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        self.shared.record(format!(
            "geometry:{}:{},{},{}x{}",
            window.raw(),
            target.x(),
            target.y(),
            target.width(),
            target.height()
        ));
        self.edit(window, |info| {
            info.frame = target;
            info.client = inside(target, info.extents.unwrap_or_default());
        });
        Ok(OperationResult::Applied {
            observed: GeometryOutcome::new(window, target, target, GeometryStatus::Applied),
            at: std::time::Instant::now(),
        })
    }
}

impl DecoratingFacets {
    /// What the fake window manager does before it reads the inventory: it
    /// can lose the read, and it lands the hides and frames that are due.
    fn before_snapshot(&self) -> Result<(), BackendError> {
        if std::mem::take(&mut *self.decor.snapshot_due_lost.lock().unwrap()) {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowEnumerate,
                "mock inventory lost",
            ));
        }
        self.apply_due_hides();
        self.apply_due_frames();
        Ok(())
    }
}

/// Opens a [`common::Decorated`] driver around the common fake driver, with
/// the [`DecoratingFacets`].
pub(crate) struct DecoratingFactory {
    pub(crate) shared: Arc<Shared>,
    pub(crate) decor: Arc<Decor>,
}

impl BackendFactory for DecoratingFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> Probe {
        // The fake serves no fullscreen facet, so it does not declare the operation either.
        Probe::available(
            // The common driver serves no fullscreen facet, so none is declared.
            common::FULL_X11_OPERATIONS
                .without(BackendOperation::WindowFullscreen)
                .with(BackendOperation::DecorationRead)
                .with(BackendOperation::DecorationSet),
        )
    }
    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        let facets = Arc::new(DecoratingFacets {
            shared: Arc::clone(&self.shared),
            decor: Arc::clone(&self.decor),
        });
        let before_snapshot = Arc::clone(&facets);
        Ok(Box::new(
            common::Decorated::new(common::Factory(Arc::clone(&self.shared)).open(probe)?)
                .on_snapshot(move |inner| {
                    before_snapshot.before_snapshot()?;
                    let snapshot = inner.snapshot()?;
                    let mut stale = before_snapshot.decor.stale.lock().unwrap();
                    *stale = stale.saturating_sub(1);
                    Ok(snapshot)
                })
                .with_geometry_request(facets.clone())
                .with_decorations(facets),
        ))
    }
}

#[test]
fn the_decorating_fake_exposes_exactly_what_it_declares() {
    common::assert_exposes_what_it_declares(
        "DecoratingFactory",
        &DecoratingFactory {
            shared: Arc::new(Shared::default()),
            decor: Arc::new(Decor::default()),
        },
    );
}
