// SPDX-License-Identifier: GPL-3.0-or-later
//! Decoration cases: hide, restore and refusal, observed through the inventory.

use super::{ContractFixture, ContractSubject};
use tessera_backend::facets::{DecorationFacet, Decorations, FrameExtents};
use tessera_backend::operation::{OperationResult, SystemClock};
use tessera_backend::registry::{BackendError, SessionDriver};
use tessera_backend::{DecorationOutcome, WindowId};
use tessera_core::ops::POLL_STEP;

use super::fakes::FacetDriver;
use super::session::{ProbeError, SETTLE, Timeline, poll};

pub(super) fn decorations_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    match subject.decorations {
        Some(facet) => decoration_violations_on(subject.timeline(), facet, subject.driver, fixture),
        None => vec!["decorations.operation-missing".to_owned()],
    }
}

/// The decoration extents the inventory reports for `window`, once they
/// satisfy `wanted` (or the last ones read when they never do).
fn settled_extents(
    timeline: &dyn Timeline,
    driver: &dyn SessionDriver,
    window: WindowId,
    wanted: impl Fn(Option<FrameExtents>) -> bool,
) -> Result<Option<FrameExtents>, ProbeError> {
    let read = || {
        let _ = driver.events();
        driver
            .snapshot()
            .map_err(ProbeError::from)
            .map(|snapshot| snapshot.window(window).and_then(|info| info.extents))
    };
    // Changing the decorations produces events; draining them is what a
    // caller does between two inventories.
    poll(timeline, SETTLE, POLL_STEP, read, |extents| {
        wanted(*extents)
    })
}

/// Restores `window`, asking again while the adapter reports the frame not
/// shown yet ([`OperationResult::Partial`]): the call that follows the
/// frame finishes the restore, as the application's next inventory does.
fn restore_until_applied(
    timeline: &dyn Timeline,
    facet: &dyn DecorationFacet,
    window: WindowId,
) -> Result<(), BackendError> {
    let deadline = timeline.now() + SETTLE;
    loop {
        match facet.set_decorations(window, Decorations::Restored)? {
            OperationResult::Partial { .. } if timeline.now() < deadline => {
                timeline.pass(POLL_STEP);
            }
            _ => return Ok(()),
        }
    }
}

/// Hiding and restoring must answer, a vanished window must fail without
/// claiming the facet is missing, a refused window is refused with its
/// reason and left unchanged, and `restore_all` answers once per window.
///
/// With the session at hand the effect is observed through the inventory:
/// hiding removes the decorations, and restoring brings back exactly the
/// extents the window had before (the saved original, not a default), also
/// after a second hide.
pub fn decoration_violations(
    facet: &dyn DecorationFacet,
    driver: Option<&dyn SessionDriver>,
    fixture: &ContractFixture,
) -> Vec<String> {
    decoration_violations_on(&SystemClock, facet, driver, fixture)
}

fn decoration_violations_on(
    timeline: &dyn Timeline,
    facet: &dyn DecorationFacet,
    driver: Option<&dyn SessionDriver>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let mut found = Vec::new();
    let window = fixture.window;
    let before = match driver.map(|driver| settled_extents(timeline, driver, window, |_| true)) {
        Some(Ok(extents)) => extents,
        Some(Err(error)) => return vec![format!("decorations.inventory-failed: {error}")],
        None => None,
    };
    // Without the inventory there is nothing to observe the effect in: a delivered
    // request is not an applied change. One entry per case, never one per round.
    if driver.is_none() {
        found.push("decorations.not-observed: no session to read back".to_owned());
    } else if before.is_none() {
        found.push("decorations.not-observed: the inventory reports no extents".to_owned());
    }
    // Restoring a window Tessera never hid leaves it as it is.
    if let Err(error) = facet.set_decorations(window, Decorations::Restored) {
        found.push(format!("decorations.restore-failed: {error}"));
    }
    for round in 1..=2 {
        if let Err(error) = facet.set_decorations(window, Decorations::Hidden) {
            found.push(format!("decorations.hide-failed: {error}"));
            continue;
        }
        if round == 2 {
            // Hiding twice keeps the first original.
            if let Err(error) = facet.set_decorations(window, Decorations::Hidden) {
                found.push(format!("decorations.hide-failed: {error}"));
            }
        }
        if let Some(driver) = driver {
            let bare = |extents: Option<FrameExtents>| {
                extents.is_some_and(|extents| extents == FrameExtents::default())
            };
            match settled_extents(timeline, driver, window, bare) {
                Ok(extents) if bare(extents) || before.is_none() => {}
                Ok(extents) => found.push(format!("decorations.hide-not-observed: {extents:?}")),
                Err(error) => found.push(format!("decorations.inventory-failed: {error}")),
            }
        }
        if let Err(error) = restore_until_applied(timeline, facet, window) {
            found.push(format!("decorations.restore-failed: {error}"));
        }
        if let Some(driver) = driver {
            match settled_extents(timeline, driver, window, |extents| extents == before) {
                Ok(extents) if extents == before => {}
                Ok(extents) => found.push(format!(
                    "decorations.original-not-restored: {extents:?}, was {before:?}"
                )),
                Err(error) => found.push(format!("decorations.inventory-failed: {error}")),
            }
        }
    }
    match facet.set_decorations(fixture.gone_window, Decorations::Hidden) {
        Ok(OperationResult::Applied { .. }) => {
            found.push("decorations.gone-window-accepted".to_owned())
        }
        Ok(OperationResult::Unsupported { .. })
        | Err(BackendError::UnsupportedOperation { .. }) => {
            found.push("decorations.failure-reported-as-unsupported".to_owned());
        }
        Ok(_) | Err(_) => {}
    }
    if let Some(refused) = fixture.refused_window {
        let before = driver.map(|driver| settled_extents(timeline, driver, refused, |_| true));
        match facet.set_decorations(refused, Decorations::Hidden) {
            Err(BackendError::DecorationsRefused { window, .. }) if window == refused => {}
            other => found.push(format!("decorations.refusal-unreported: {other:?}")),
        }
        if let (Some(driver), Some(Ok(before))) = (driver, before) {
            match settled_extents(timeline, driver, refused, |_| true) {
                Ok(after) if after == before => {}
                Ok(after) => found.push(format!(
                    "decorations.refused-window-changed: {after:?}, was {before:?}"
                )),
                Err(error) => found.push(format!("decorations.inventory-failed: {error}")),
            }
        }
    }
    let restored = facet.restore_all(&[window, fixture.gone_window]);
    if restored.len() != 2 {
        found.push(format!(
            "decorations.restore-all-length: {}",
            restored.len()
        ));
    }
    found
}

impl DecorationFacet for FacetDriver {
    fn set_decorations(
        &self,
        window: WindowId,
        decorations: Decorations,
    ) -> Result<OperationResult<DecorationOutcome>, BackendError> {
        self.decoration_requests
            .lock()
            .expect("decoration requests")
            .push((window, decorations));
        Ok(OperationResult::Applied {
            observed: DecorationOutcome::Executed {
                window,
                decorations,
            },
            at: self.now(),
        })
    }
}
