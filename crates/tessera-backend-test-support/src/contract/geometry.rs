// SPDX-License-Identifier: GPL-3.0-or-later
//! Geometry cases: placement, un-maximize, minimize and maximize.

use super::{ContractFixture, ContractSubject};
use std::fmt::Debug;
use tessera_backend::WindowId;
use tessera_backend::capabilities::BackendOperation;
use tessera_backend::facets::{GeometryOutcome, GeometryRequest, GeometryStatus, WindowInfo};
use tessera_backend::operation::{DiagnosticCode, OperationResult, SystemClock};
use tessera_backend::registry::{BackendError, BackendEvent, SessionDriver};
use tessera_core::geometry::Rect;
use tessera_core::ops::POLL_STEP;

use super::fakes::FacetDriver;
use super::session::{SETTLE, Timeline, poll, settled_window};

/// A window-state change the adapter declares must be answered `Applied` (or
/// `Partial`): `Unsupported`, `Denied`, a pending answer and an error all mean
/// the change was not made.
fn state_change_violation<T: Debug>(
    change: &str,
    answer: &Result<OperationResult<T>, BackendError>,
) -> Option<String> {
    match answer {
        Ok(OperationResult::Applied { .. } | OperationResult::Partial { .. }) => None,
        other => Some(format!("geometry.{change}-error: {other:?}")),
    }
}

/// Un-maximizing is answered, the next inventory shows the window not maximized, and a vanished
/// window is never un-maximized.
pub(super) fn unmaximize_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let Some(maximize) = subject.window_maximize else {
        return vec!["geometry.operation-missing".to_owned()];
    };
    let mut found: Vec<String> =
        state_change_violation("unmaximize", &maximize.unmaximize(fixture.window))
            .into_iter()
            .collect();
    if found.is_empty() {
        found.extend(state_read_back(subject, fixture, "unmaximize", |info| {
            info.state.maximized.is_known_false()
        }));
    }
    if found.is_empty()
        && matches!(
            maximize.unmaximize(fixture.gone_window),
            Ok(OperationResult::Applied { .. })
        )
    {
        found.push("geometry.unmaximize-gone-window-succeeded".to_owned());
    }
    found
}

/// A state change counts only when the next inventory shows it: an answer alone is a delivered
/// request, not an applied change.
fn state_read_back(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
    change: &str,
    shown: impl Fn(&WindowInfo) -> bool,
) -> Option<String> {
    let Some(driver) = subject.driver else {
        return Some(format!(
            "geometry.{change}-not-observed: no session to read back"
        ));
    };
    match settled_window(
        subject.timeline(),
        driver,
        fixture.window,
        "geometry",
        &shown,
    ) {
        Ok(Some(info)) if shown(&info) => None,
        Ok(seen) => Some(format!(
            "geometry.{change}-not-observed: {:?}",
            seen.map(|info| info.state)
        )),
        Err(error) => Some(error.to_string()),
    }
}

/// Frames are reported honestly, and with the session at hand an `Applied` one
/// is the frame the inventory shows.
pub(super) fn geometry_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let Some(request) = subject.geometry_request else {
        return vec!["geometry.operation-missing".to_owned()];
    };
    let mut found = geometry_violations_on(subject.timeline(), request, subject.driver, fixture);
    // Asynchronous submission is either available or explicitly unsupported.
    if let Some(submit) = subject.geometry_submit {
        let submitted = submit.submit(fixture.window, rect(0, 0, 100, 100));
        if !optional_submit(submitted.clone()) {
            found.push(format!("geometry.submit-error: {submitted:?}"));
        }
    }
    found
}

/// Two placements asked back to back are each confirmed by their own outcome:
/// `requested` is the frame of that request, no request is answered twice or
/// not at all, and the last `effective` frame is the one the next read shows.
pub(super) fn confirmation_correlates_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let Some(request) = subject.geometry_request else {
        return vec!["geometry.operation-missing".to_owned()];
    };
    let asked = [rect(0, 0, 400, 300), rect(50, 60, 500, 350)];
    let mut outcomes = Vec::new();
    let mut pending = 0;
    for frame in asked {
        match request.request(fixture.window, frame) {
            Ok(OperationResult::Applied { observed, .. })
            | Ok(OperationResult::Partial {
                observed: Some(observed),
                ..
            }) => outcomes.push(observed),
            Ok(OperationResult::PendingConfirmation { .. }) => pending += 1,
            // `geometry_case` reports a refused or failed placement.
            _ => return Vec::new(),
        }
    }
    if let (true, Some(driver)) = (pending > 0, subject.driver) {
        let timeline = subject.timeline();
        let reconciled = poll(
            timeline,
            SETTLE,
            POLL_STEP,
            || {
                outcomes.extend(driver.events().unwrap_or_default().into_iter().filter_map(
                    |event| match event {
                        BackendEvent::GeometryReconciled(outcome)
                            if outcome.window == fixture.window =>
                        {
                            Some(outcome)
                        }
                        _ => None,
                    },
                ));
                Ok::<_, std::convert::Infallible>(outcomes.len())
            },
            |seen| *seen >= asked.len(),
        );
        debug_assert!(reconciled.is_ok());
    }
    let mut found = Vec::new();
    let echoed: Vec<Rect> = outcomes.iter().map(|outcome| outcome.requested).collect();
    if echoed != asked {
        found.push(format!(
            "geometry.confirmation-correlates: asked {asked:?}, confirmed {echoed:?}"
        ));
    }
    if let (Some(last), Some(driver)) = (outcomes.last(), subject.driver)
        && matches!(
            last.status,
            GeometryStatus::Applied | GeometryStatus::Clamped
        )
    {
        let shown = |info: &WindowInfo| info.frame == last.effective;
        match settled_window(
            subject.timeline(),
            driver,
            fixture.window,
            "geometry",
            shown,
        ) {
            Ok(Some(info)) if shown(&info) => {}
            Ok(seen) => found.push(format!(
                "geometry.confirmation-correlates: effective {:?} not the next read {:?}",
                last.effective,
                seen.map(|info| info.frame)
            )),
            Err(error) => found.push(error.to_string()),
        }
    }
    found
}

/// Iconifying a window is answered and the next inventory shows it minimized.
pub(super) fn minimize_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let Some(minimize) = subject.window_minimize else {
        return vec!["geometry.operation-missing".to_owned()];
    };
    state_change_violation("minimize", &minimize.minimize_window(fixture.window))
        .or_else(|| {
            state_read_back(subject, fixture, "minimize", |info| {
                info.state.iconic.is_known_true()
            })
        })
        .into_iter()
        .collect()
}

/// Maximizing a window is answered and the next inventory shows it maximized. It runs after the
/// placements: a maximized window ignores the frame it is given.
pub(super) fn maximize_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let Some(maximize) = subject.window_maximize else {
        return vec!["geometry.operation-missing".to_owned()];
    };
    state_change_violation("maximize", &maximize.maximize_window(fixture.window))
        .or_else(|| {
            state_read_back(subject, fixture, "maximize", |info| {
                info.state.maximized.is_known_true()
            })
        })
        .into_iter()
        .collect()
}

/// One frame the geometry rule drives.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GeometryTarget {
    pub name: &'static str,
    pub frame: Rect,
    /// Whether the adapter may refuse the frame with an explicit error.
    ///
    /// A frame can be physically impossible — smaller than the adapter's own
    /// decorations, for instance. An explicit typed error is then honest; a
    /// success claim is not. Ordinary frames must still be applied.
    pub may_be_refused: bool,
}

/// Targets every geometry facet must report honestly: ordinary, negative
/// (left-hand monitor), minimal, and larger than the screen (clamped).
pub fn geometry_targets() -> Vec<GeometryTarget> {
    vec![
        GeometryTarget {
            name: "left half",
            frame: rect(0, 0, 960, 1080),
            may_be_refused: false,
        },
        GeometryTarget {
            name: "monitor left of the origin",
            frame: rect(-1920, 0, 1280, 1024),
            may_be_refused: false,
        },
        GeometryTarget {
            name: "minimal frame",
            frame: rect(5, 5, 1, 1),
            may_be_refused: true,
        },
        GeometryTarget {
            name: "wider than the screen",
            frame: rect(0, 0, 4000, 1080),
            may_be_refused: false,
        },
    ]
}

/// Builds a non-empty rectangle; fixture rectangles are never degenerate.
pub fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("contract fixture rectangles are non-empty")
}

/// The `GeometryReconciled` outcome the session delivers for `window` within
/// the settle patience, the answer to a request that was pending.
fn reconciled_geometry(
    timeline: &dyn Timeline,
    driver: &dyn SessionDriver,
    window: WindowId,
) -> Option<GeometryOutcome> {
    poll(
        timeline,
        SETTLE,
        POLL_STEP,
        || {
            let events = driver.events().unwrap_or_default();
            Ok::<_, std::convert::Infallible>(events.into_iter().find_map(|event| match event {
                BackendEvent::GeometryReconciled(outcome) if outcome.window == window => {
                    Some(outcome)
                }
                _ => None,
            }))
        },
        Option::is_some,
    )
    .ok()
    .flatten()
}

/// Nothing about a reported frame may be invented: the requested frame is
/// echoed, the status matches the effective frame, a vanished window is an
/// explicit failure, and with the session at hand a frame reported `Applied`
/// is the one the inventory shows.
pub fn geometry_violations(
    request: &dyn GeometryRequest,
    driver: Option<&dyn SessionDriver>,
    fixture: &ContractFixture,
) -> Vec<String> {
    geometry_violations_on(&SystemClock, request, driver, fixture)
}

fn geometry_violations_on(
    timeline: &dyn Timeline,
    request: &dyn GeometryRequest,
    driver: Option<&dyn SessionDriver>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let mut found = Vec::new();
    for target in geometry_targets() {
        let name = target.name;
        let (outcome, applied_variant) = match request.request(fixture.window, target.frame) {
            Ok(OperationResult::Applied { observed, .. }) => (observed, true),
            Ok(OperationResult::Partial {
                observed: Some(observed),
                detail: DiagnosticCode::IncompleteObservation,
            }) => (observed, false),
            // An adapter that does not wait for the window manager answers
            // pending; its answer is the reconciliation the drain delivers.
            Ok(OperationResult::PendingConfirmation { .. }) => {
                match driver
                    .and_then(|driver| reconciled_geometry(timeline, driver, fixture.window))
                {
                    Some(outcome) => {
                        let applied = outcome.status == GeometryStatus::Applied;
                        (outcome, applied)
                    }
                    None => {
                        found.push(format!(
                            "geometry.request-failed: {name}: pending, never reconciled"
                        ));
                        continue;
                    }
                }
            }
            Ok(_) => {
                found.push(format!(
                    "geometry.request-failed: {name}: no usable observation"
                ));
                continue;
            }
            Err(_) if target.may_be_refused => continue,
            Err(error) => {
                found.push(format!("geometry.request-failed: {name}: {error}"));
                continue;
            }
        };
        if applied_variant != (outcome.status == GeometryStatus::Applied) {
            found.push(format!("geometry.result-status-mismatch: {name}"));
        }
        if outcome.window != fixture.window {
            found.push(format!("geometry.wrong-window: {name}"));
        }
        if outcome.requested != target.frame {
            found.push(format!("geometry.requested-not-echoed: {name}"));
        }
        let exact = outcome.effective == outcome.requested;
        match outcome.status {
            GeometryStatus::Applied if !exact => {
                found.push(format!("geometry.applied-without-exact-frame: {name}"));
            }
            GeometryStatus::Clamped | GeometryStatus::Rejected | GeometryStatus::Suppressed
                if exact =>
            {
                found.push(format!("geometry.mismatch-status-with-exact-frame: {name}"));
            }
            _ => {}
        }
        let applied = outcome.status == GeometryStatus::Applied;
        if outcome.is_success() != applied || outcome.is_terminal_mismatch() == applied {
            found.push(format!("geometry.outcome-predicates: {name}"));
        }
        if let (true, Some(driver)) = (applied_variant, driver) {
            let shown = |info: &WindowInfo| info.frame == outcome.effective;
            match settled_window(timeline, driver, fixture.window, "geometry", shown) {
                Ok(Some(info)) if shown(&info) => {}
                Ok(seen) => found.push(format!(
                    "geometry.applied-not-observed: {name}: {:?}",
                    seen.map(|info| info.frame)
                )),
                Err(error) => found.push(error.to_string()),
            }
        }
    }
    // A vanished window is an explicit error or a non-success, never success.
    if let Ok(OperationResult::Applied { .. }) =
        request.request(fixture.gone_window, rect(0, 0, 100, 100))
    {
        found.push("geometry.gone-window-succeeded".to_owned());
    }
    found
}

/// What `submit` may answer for an asynchronous placement the adapter leaves
/// optional: success, or its own explicitly unsupported placement error.
fn optional_submit(answer: Result<(), BackendError>) -> bool {
    match answer {
        Ok(()) => true,
        Err(BackendError::UnsupportedOperation { operation, .. }) => matches!(
            operation,
            BackendOperation::WindowMove | BackendOperation::WindowResize
        ),
        Err(_) => false,
    }
}

impl GeometryRequest for FacetDriver {
    fn request(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        Ok(OperationResult::Applied {
            observed: GeometryOutcome::new(window, target, target, GeometryStatus::Applied),
            at: self.now(),
        })
    }
}
