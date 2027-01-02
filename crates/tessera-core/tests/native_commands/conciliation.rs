// SPDX-License-Identifier: GPL-3.0-or-later
//! Native state conciliation unit tests for protocol-neutral layout convergence.
//!
//! Asserts the core conciliation contract:
//! (1) conciliation detects missing windows and removes them from active layout;
//! (2) conciliation calculates minimum necessary mutation diffs without unnecessary repositioning;
//! (3) idempotency: reconciliating an already-conciliated state emits zero mutations;
//! (4) concurrent window property updates reconcile deterministically.
use crate::native_commands::seams::*;

use std::collections::HashSet;
use std::time::{Duration, Instant};

use tessera_core::conciliation::{
    Correction, Divergence, DivergenceKind, LayoutConciliator, ObservedWindow, Order, RetryPolicy,
    SettleOutcome, SettleStatus, StateOrder,
};
use tessera_core::geometry::Rect;
use tessera_core::layout::{Placement, WindowId};
use tessera_core::model::WorkspaceId;

use crate::native_commands::rects::rect;

fn wid(id: u64) -> WindowId {
    WindowId::new(id)
}

fn ws(id: u32) -> WorkspaceId {
    WorkspaceId::new(id)
}

fn place(window: WindowId, frame: Rect) -> Placement {
    Placement { window, frame }
}

fn observed(window: WindowId, frame: Rect, workspace: WorkspaceId, mapped: bool) -> ObservedWindow {
    ObservedWindow {
        window,
        frame,
        workspace,
        mapped,
        fullscreen: false,
    }
}

fn none_held() -> HashSet<WindowId> {
    HashSet::new()
}

fn at(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

/// (1) Windows absent from the observation are reported as `Missing` divergences
/// (no corrections) until the plan drops them or they are forgotten.
#[test]
fn missing_windows_are_reported_as_missing_until_replanned_or_forgotten() {
    let t0 = Instant::now();
    let mut c = LayoutConciliator::new(RetryPolicy::default());

    let frame1 = rect(0, 0, 800, 600);
    let frame2 = rect(800, 0, 800, 600);

    // Initial planned layout with two tiled windows and a state order on window 3
    c.plan_frames(&[place(wid(1), frame1), place(wid(2), frame2)]);
    c.order(wid(3), StateOrder::Workspace(ws(2)));

    assert!(c.generation(wid(1), &Order::Frame(frame1)).is_some());
    assert!(c.generation(wid(2), &Order::Frame(frame2)).is_some());
    assert!(c.generation(wid(3), &Order::Workspace(ws(2))).is_some());

    // Observation contains only window 1; windows 2 and 3 are missing/destroyed
    let obs_only_1 = [observed(wid(1), frame1, ws(0), true)];
    let r1 = c.reconcile(&obs_only_1, &none_held(), t0);

    // Missing windows are detected as divergences without emitting invalid corrections
    assert_eq!(r1.corrections, vec![]);
    assert_eq!(
        r1.divergences,
        vec![
            Divergence {
                window: wid(2),
                kind: DivergenceKind::Missing,
                attempts: 0,
                exhausted: false,
            },
            Divergence {
                window: wid(3),
                kind: DivergenceKind::Missing,
                attempts: 0,
                exhausted: false,
            },
        ]
    );

    // Layout plan updates to remove missing window 2 from active layout,
    // and forget drops window 3
    let frame1_expanded = rect(0, 0, 1600, 600);
    c.plan_frames(&[place(wid(1), frame1_expanded)]);
    c.forget(wid(3));

    // Window 2 is completely removed from frame ledger; window 3 is forgotten
    assert_eq!(c.generation(wid(2), &Order::Frame(frame2)), None);
    assert_eq!(c.generation(wid(3), &Order::Workspace(ws(2))), None);

    // Subsequent reconciliation reports no missing divergences for window 2 or 3
    let obs_after_removal = [observed(wid(1), frame1_expanded, ws(0), true)];
    let r2 = c.reconcile(&obs_after_removal, &none_held(), at(t0, 10));

    assert_eq!(r2.corrections, vec![]);
    assert_eq!(r2.divergences, vec![]);
    assert_eq!(r2.pending, vec![]);
    assert!(r2.converged());
}

/// (2) Conciliation calculates minimum necessary mutation diffs without unnecessary repositioning.
#[test]
fn calculates_minimum_necessary_mutation_diffs_without_unnecessary_repositioning() {
    let t0 = Instant::now();
    let mut c = LayoutConciliator::new(RetryPolicy::default());

    let f1 = rect(0, 0, 400, 1000);
    let f2 = rect(400, 0, 400, 1000);
    let f3 = rect(800, 0, 400, 1000);

    c.plan_frames(&[place(wid(1), f1), place(wid(2), f2), place(wid(3), f3)]);
    c.order(wid(4), StateOrder::Iconify);
    c.order(wid(5), StateOrder::Workspace(ws(3)));

    // Observation:
    // - Window 1: exactly matching planned frame f1 (no repositioning needed)
    // - Window 2: displaced to rect(400, 50, 400, 950) (repositioning needed)
    // - Window 3: exactly matching planned frame f3 (no repositioning needed)
    // - Window 4: already unmapped/minimized (no iconify needed)
    // - Window 5: still on workspace 0 instead of workspace 3 (workspace move needed)
    let obs = [
        observed(wid(1), f1, ws(0), true),
        observed(wid(2), rect(400, 50, 400, 950), ws(0), true),
        observed(wid(3), f3, ws(0), true),
        observed(wid(4), rect(0, 0, 100, 100), ws(0), false),
        observed(wid(5), rect(0, 0, 500, 500), ws(0), true),
    ];

    let r = c.reconcile(&obs, &none_held(), t0);

    // Only window 2 and window 5 require mutations; windows 1, 3, and 4 are not touched
    assert_eq!(
        r.corrections,
        vec![
            Correction::RequestFrame {
                window: wid(2),
                frame: f2,
                movement: None,
            },
            Correction::MoveToWorkspace {
                window: wid(5),
                workspace: ws(3),
                movement: None,
            },
        ]
    );
}

/// (3) Idempotency: reconciliating an already-conciliated state emits zero mutations.
#[test]
fn idempotency_reconciliating_already_conciliated_state_emits_zero_mutations() {
    let t0 = Instant::now();
    let mut c = LayoutConciliator::new(RetryPolicy::default());

    let f1 = rect(0, 0, 600, 800);
    let f2 = rect(600, 0, 600, 800);

    c.plan_frames(&[place(wid(1), f1), place(wid(2), f2)]);
    c.order(wid(3), StateOrder::Iconify);
    c.order(wid(4), StateOrder::Workspace(ws(2)));

    // Observation fully satisfying all active orders
    let fully_conciliated = [
        observed(wid(1), f1, ws(0), true),
        observed(wid(2), f2, ws(0), true),
        observed(wid(3), rect(0, 0, 100, 100), ws(0), false),
        observed(wid(4), rect(0, 0, 500, 500), ws(2), true),
    ];

    // Tick 0: state already conciliated -> 0 mutations
    let r0 = c.reconcile(&fully_conciliated, &none_held(), t0);
    assert_eq!(r0.corrections, vec![]);
    assert_eq!(r0.divergences, vec![]);
    assert_eq!(r0.pending, vec![]);
    assert!(r0.converged());

    // Subsequent ticks: idempotency preserves zero mutations across multiple time steps
    for millis in [50, 100, 250, 500, 1000, 5000] {
        let r = c.reconcile(&fully_conciliated, &none_held(), at(t0, millis));
        assert_eq!(r.corrections, vec![], "non-zero corrections at {millis} ms");
        assert_eq!(r.divergences, vec![], "non-zero divergences at {millis} ms");
        assert_eq!(r.pending, vec![], "pending requests at {millis} ms");
        assert!(r.converged(), "not converged at {millis} ms");
    }

    // Also test convergence after settle outcome: clamped frame remains idempotent
    let mut c2 = LayoutConciliator::new(RetryPolicy::default());
    let requested = rect(0, 0, 1000, 500);
    let clamped = rect(0, 0, 900, 500);
    c2.plan_frames(&[place(wid(10), requested)]);

    let _first = c2.reconcile(&[observed(wid(10), clamped, ws(0), true)], &none_held(), t0);
    c2.settle(SettleOutcome {
        window: wid(10),
        requested,
        effective: clamped,
        status: SettleStatus::Clamped,
    });

    // Explained outcome renders state conciliated and idempotent
    for millis in [10, 200, 800, 2000] {
        let r = c2.reconcile(
            &[observed(wid(10), clamped, ws(0), true)],
            &none_held(),
            at(t0, millis),
        );
        assert_eq!(r.corrections, vec![]);
        assert_eq!(r.divergences, vec![]);
        assert!(r.converged());
    }
}

/// (4) Concurrent window property updates reconcile deterministically.
#[test]
fn concurrent_window_property_updates_reconcile_deterministically() {
    let t0 = Instant::now();

    let f1 = rect(0, 0, 300, 600);
    let f2 = rect(300, 0, 300, 600);
    let f3 = rect(600, 0, 300, 600);

    // Setup sequence A: frames planned first, then workspace moves, then iconify
    let mut ca = LayoutConciliator::new(RetryPolicy::default());
    ca.plan_frames(&[place(wid(1), f1), place(wid(2), f2), place(wid(3), f3)]);
    ca.order(wid(1), StateOrder::Workspace(ws(1)));
    ca.order(wid(2), StateOrder::Workspace(ws(2)));
    ca.order(wid(3), StateOrder::Iconify);

    // Setup sequence B: interleaved and reverse window order
    let mut cb = LayoutConciliator::new(RetryPolicy::default());
    cb.order(wid(3), StateOrder::Iconify);
    cb.order(wid(2), StateOrder::Workspace(ws(2)));
    cb.order(wid(1), StateOrder::Workspace(ws(1)));
    cb.plan_frames(&[place(wid(3), f3), place(wid(1), f1), place(wid(2), f2)]);

    // Setup sequence C: state orders first, shuffled plan
    let mut cc = LayoutConciliator::new(RetryPolicy::default());
    cc.order(wid(2), StateOrder::Workspace(ws(2)));
    cc.plan_frames(&[place(wid(2), f2), place(wid(3), f3), place(wid(1), f1)]);
    cc.order(wid(1), StateOrder::Workspace(ws(1)));
    cc.order(wid(3), StateOrder::Iconify);

    // Common observation where all properties differ and require corrections
    let obs = [
        observed(wid(1), rect(0, 0, 200, 500), ws(0), true),
        observed(wid(2), rect(300, 0, 200, 500), ws(0), true),
        observed(wid(3), rect(600, 0, 200, 500), ws(0), true),
    ];

    let ra = ca.reconcile(&obs, &none_held(), t0);
    let rb = cb.reconcile(&obs, &none_held(), t0);
    let rc = cc.reconcile(&obs, &none_held(), t0);

    // All sequences yield strictly identical corrections and divergences
    assert_eq!(ra.corrections, rb.corrections);
    assert_eq!(rb.corrections, rc.corrections);

    assert_eq!(ra.divergences, rb.divergences);
    assert_eq!(rb.divergences, rc.divergences);

    // Verify deterministic ordering: ordered by WindowId, then Slot (Frame, Iconify, Workspace)
    let expected_corrections = vec![
        Correction::RequestFrame {
            window: wid(1),
            frame: f1,
            movement: None,
        },
        Correction::MoveToWorkspace {
            window: wid(1),
            workspace: ws(1),
            movement: None,
        },
        Correction::RequestFrame {
            window: wid(2),
            frame: f2,
            movement: None,
        },
        Correction::MoveToWorkspace {
            window: wid(2),
            workspace: ws(2),
            movement: None,
        },
        Correction::RequestFrame {
            window: wid(3),
            frame: f3,
            movement: None,
        },
        Correction::Iconify { window: wid(3) },
    ];

    assert_eq!(ra.corrections, expected_corrections);
}
