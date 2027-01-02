// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixtures shared by the conciliation test modules.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use tessera_core::conciliation::*;
use tessera_core::geometry::Rect;
use tessera_core::layout::{Placement, WindowId};
use tessera_core::model::WorkspaceId;

use crate::conciliation::rects::rect;

pub fn wid(n: u64) -> WindowId {
    WindowId::new(n)
}
pub fn ws(n: u32) -> WorkspaceId {
    WorkspaceId::new(n)
}
pub fn place(window: WindowId, frame: Rect) -> Placement {
    Placement { window, frame }
}
pub fn seen(window: WindowId, frame: Rect) -> ObservedWindow {
    ObservedWindow {
        window,
        frame,
        workspace: ws(0),
        mapped: true,
        fullscreen: false,
    }
}
pub fn on(window: WindowId, workspace: WorkspaceId) -> ObservedWindow {
    ObservedWindow {
        workspace,
        ..seen(window, rect(0, 0, 100, 100))
    }
}
pub fn iconified(window: WindowId) -> ObservedWindow {
    ObservedWindow {
        mapped: false,
        ..seen(window, rect(0, 0, 100, 100))
    }
}
pub fn fullscreen(window: WindowId, frame: Rect) -> ObservedWindow {
    ObservedWindow {
        fullscreen: true,
        ..seen(window, frame)
    }
}
pub fn conciliator() -> LayoutConciliator {
    LayoutConciliator::new(RetryPolicy::default())
}
pub fn none() -> HashSet<WindowId> {
    HashSet::new()
}
pub fn held(window: WindowId) -> HashSet<WindowId> {
    HashSet::from([window])
}
pub fn at(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}
pub fn request(window: WindowId, frame: Rect) -> Correction {
    Correction::RequestFrame {
        window,
        frame,
        movement: None,
    }
}
pub fn mismatch(window: WindowId, requested: Rect, observed: Rect, attempts: u8) -> Divergence {
    Divergence {
        window,
        kind: DivergenceKind::FrameMismatch {
            requested,
            observed,
        },
        attempts,
        exhausted: false,
    }
}
pub fn exhausted(divergence: Divergence) -> Divergence {
    Divergence {
        exhausted: true,
        ..divergence
    }
}
pub fn outcome(
    window: WindowId,
    requested: Rect,
    effective: Rect,
    status: SettleStatus,
) -> SettleOutcome {
    SettleOutcome {
        window,
        requested,
        effective,
        status,
    }
}
pub fn assert_silent(reconciliation: &Reconciliation) {
    assert_eq!(reconciliation.corrections, vec![]);
    assert_eq!(reconciliation.divergences, vec![]);
    assert_eq!(reconciliation.pending, vec![]);
}

pub fn wrong_workspace(expected: u32, observed: u32, attempts: u8) -> Divergence {
    Divergence {
        window: wid(1),
        kind: DivergenceKind::WrongWorkspace {
            expected: ws(expected),
            observed: ws(observed),
        },
        attempts,
        exhausted: false,
    }
}
