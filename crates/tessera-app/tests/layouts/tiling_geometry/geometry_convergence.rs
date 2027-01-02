// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use std::time::Duration;
use tessera_core::conciliation::RetryPolicy;

use tessera_app::wiring::{Clock, preferences_model};
use tessera_backend::timing::DEFAULT_CONFIRMATION_TIMEOUT;
use tessera_backend::{BackendEvent, DropTarget, GeometryStatus, WindowId};
use tessera_core::WorkspaceId;
use tessera_core::WorkspaceId as BackendWorkspaceId;
use tessera_core::commands::Command;
use tessera_core::conciliation::{
    Correction, Divergence, DivergenceKind, SettleOutcome, SettleStatus,
};
use tessera_core::geometry::Rect;

/// Snapshot shows every desired frame; the tick carries no frame
/// confirmation, only a relayout trigger.
fn retile_with_inventory_matching_plan(match_plan: bool) -> Vec<String> {
    let mut inventory = snapshot();
    inventory.windows.truncate(1);
    let mut fx = fixture_with("layouts:\n  - tall\n  - wide\n", Some(inventory.clone()));
    let output = *fx.session.state().work_areas().keys().next().unwrap();
    let placements = fx.session.state().placements_for_output(output).unwrap();
    for placement in placements {
        if let Some(window) = inventory
            .windows
            .iter_mut()
            .find(|window| window.window == placement.window)
        {
            let frame = if match_plan {
                placement.frame
            } else {
                off_plan_frame()
            };
            window.frame = frame;
            window.client = frame;
        }
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared.take();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take()
}

/// Whether the session floats `window`, as the last observation judged it.
fn floating(fx: &Fixture, window: u64) -> bool {
    fx.session
        .state()
        .window(WindowId::new(window))
        .expect("the session knows the window")
        .is_floating()
}

/// The last frame the fake was asked for `window` in `log`, from its
/// `geometry:<window>:<x>,<y>,<w>x<h>` lines.
fn last_requested(log: &[String], window: u64) -> Rect {
    log.iter()
        .filter_map(|line| line.strip_prefix(&format!("geometry:{window}:")))
        .next_back()
        .and_then(|geometry| {
            let (x, rest) = geometry.split_once(',')?;
            let (y, size) = rest.split_once(',')?;
            let (width, height) = size.split_once('x')?;
            Some(rect(
                x.parse().ok()?,
                y.parse().ok()?,
                width.parse().ok()?,
                height.parse().ok()?,
            ))
        })
        .expect("the fake was asked for a frame for the window")
}

/// Window 4 appears off its tile and the fake answers every request for it
/// with `status`. The first tick asks for `first_tick_requests` frames: the
/// planned one, and, for a clamp, once more after the clamp taught the
/// floor and the output was re-tiled with it (a different frame, not a
/// retry). From then on the answer explains the frame the window manager
/// left the window at: nothing is requested again.
fn answered_once(status: GeometryStatus, first_tick_requests: usize) {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    fx.shared
        .geometry_answers
        .lock()
        .unwrap()
        .insert(WindowId::new(4), status);
    let before = rect(20, 20, 600, 600);
    window_four_appears(&mut fx, before);

    let first = fx.tick();
    assert_eq!(
        count(&first, "geometry:4:"),
        first_tick_requests,
        "{first:?}"
    );
    let requested = last_requested(&first, 4);
    // The window manager leaves the window at the frame it answered.
    let effective = answered_frame(status, requested, Some(before));
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let info = inventory
            .get_or_insert_with(snapshot)
            .windows
            .iter_mut()
            .find(|info| info.window == WindowId::new(4))
            .expect("window 4 is in the inventory");
        info.frame = effective;
        info.client = effective;
    }

    for tick in 0..6 {
        let log = fx.tick();
        assert_eq!(count(&log, "geometry:4:"), 0, "tick {tick}: {log:?}");
        let reconciliation = fx.session.last_reconciliation();
        assert_eq!(
            reconciliation
                .explained
                .iter()
                .filter(|outcome| outcome.window.raw() == 4)
                .copied()
                .collect::<Vec<_>>(),
            vec![SettleOutcome {
                window: WindowId::new(4),
                requested,
                effective,
                status: match status {
                    GeometryStatus::Clamped => SettleStatus::Clamped,
                    GeometryStatus::Rejected => SettleStatus::Rejected,
                    other => panic!("not an explaining answer: {other:?}"),
                },
            }],
            "tick {tick}"
        );
        assert_eq!(divergence_of(&fx, 4), None, "tick {tick}");
        assert!(!reconciliation.pending.contains(&WindowId::new(4)));
        clock.advance(RetryPolicy::default().settle_timeout * 2);
    }
}

// ---------------------------------------------------------------------------
// A frame request the backend answers `PendingConfirmation` is not a refusal:
// the reconciler waits `settle_timeout`, asks again up to `max_attempts`, and
// then gives up with the `WindowNotPlaced` warning.
// ---------------------------------------------------------------------------

/// The window of a [`PendingBackend`]: where it sits, and when a frame
/// request lands (measured from the first request), if ever.
struct PendingWindow {
    origin: Rect,
    lands_after: Option<Duration>,
    present: bool,
    requests: Vec<(std::time::Instant, Rect)>,
}

struct PendingFactory {
    window: std::sync::Arc<std::sync::Mutex<PendingWindow>>,
    clock: ManualClock,
}

impl tessera_backend::BackendFactory for PendingFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> tessera_backend::Probe {
        tessera_backend::Probe::available(INTERACTIVE_WINDOW_OPERATIONS)
    }

    fn open(
        &self,
        _probe: &tessera_backend::Probe,
    ) -> Result<Box<dyn tessera_backend::SessionDriver>, tessera_backend::BackendError> {
        let (shown, asked) = (self.window.clone(), self.window.clone());
        let (read_clock, ask_clock) = (self.clock.clone(), self.clock.clone());
        Ok(Box::new(
            StaticDriver::new(
                move || {
                    let window_state = shown.lock().unwrap();
                    let landed = window_state.lands_after.zip(window_state.requests.first());
                    let frame = match landed {
                        Some((lag, (sent, target))) if read_clock.now() >= *sent + lag => *target,
                        _ => window_state.origin,
                    };
                    let mut inventory = snapshot();
                    inventory.windows = if window_state.present {
                        vec![window(1, SCREEN_A, frame)]
                    } else {
                        Vec::new()
                    };
                    inventory.active_window = window_state.present.then(|| WindowId::new(1));
                    inventory
                },
                OneWorkspace::new([WindowId::new(1)], Some(WindowId::new(1))),
            )
            .geometry(move |_, target| {
                let now = ask_clock.now();
                asked.lock().unwrap().requests.push((now, target));
                Ok(tessera_backend::OperationResult::PendingConfirmation {
                    operation_id: tessera_backend::OperationId::FIRST,
                    deadline: now + DEFAULT_CONFIRMATION_TIMEOUT,
                })
            }),
        ))
    }
}

struct PendingRun {
    session: tessera_app::wiring::App,
    clock: ManualClock,
    window: std::sync::Arc<std::sync::Mutex<PendingWindow>>,
    warnings: usize,
    _dir: tempfile::TempDir,
}

impl PendingRun {
    /// A session over a backend that answers every frame request
    /// `PendingConfirmation`; the request lands `lands_after` later, or never.
    /// Window 1 appears off its tile on the first [`Self::tick`].
    fn new(lands_after: Option<Duration>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("tessera.yml");
        std::fs::write(&config, CONFIG).unwrap();
        let clock = ManualClock::new();
        let window = std::sync::Arc::new(std::sync::Mutex::new(PendingWindow {
            origin: off_plan_frame(),
            lands_after,
            present: false,
            requests: Vec::new(),
        }));
        let factory: &'static PendingFactory = Box::leak(Box::new(PendingFactory {
            window: window.clone(),
            clock: clock.clone(),
        }));
        let registry = tessera_backend::BackendRegistry::new().register(factory);
        let (mut session, _) =
            tessera_app::wiring::App::load_with_registry(config, "en", &registry).unwrap();
        session.set_clock(Box::new(clock.clone()));
        Self {
            session,
            clock,
            window,
            warnings: 0,
            _dir: dir,
        }
    }

    fn tick(&mut self) {
        let handled = self.session.handle(Input::Tick);
        handled.result.unwrap();
        let not_placed = tessera_ui::hud::hud_text(
            tessera_ui::hud::HudMessage::WindowNotPlaced { app: "" },
            &tessera_i18n::Localizer::with_locale("en"),
        );
        self.warnings += handled
            .feedback
            .iter()
            .filter(|notice| notice.text.starts_with(&not_placed))
            .count();
    }

    /// Window 1 appears; the first tick requests its frame. Returns when.
    fn appear(&mut self) -> std::time::Instant {
        self.window.lock().unwrap().present = true;
        self.tick();
        let window = self.window.lock().unwrap();
        assert_eq!(window.requests.len(), 1, "{:?}", window.requests);
        window.requests[0].0
    }

    fn requests(&self) -> usize {
        self.window.lock().unwrap().requests.len()
    }

    /// Ticks every 100 ms for `total` of manual time.
    fn run_for(&mut self, total: Duration) {
        for _ in 0..(total.as_millis() / 100) {
            self.clock.advance(Duration::from_millis(100));
            self.tick();
        }
    }
}

#[path = "geometry_convergence/convergence.rs"]
mod convergence;
#[path = "geometry_convergence/inventory.rs"]
mod inventory;
#[path = "geometry_convergence/pending_confirmation.rs"]
mod pending_confirmation;
#[path = "geometry_convergence/planning.rs"]
mod planning;
#[path = "geometry_convergence/pointer_and_restore.rs"]
mod pointer_and_restore;
