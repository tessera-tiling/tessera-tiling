// SPDX-License-Identifier: GPL-3.0-or-later
//! Picker cases: one event per pick, refusals and the pick deadline.

use super::{ContractFixture, ContractSubject, Readiness};
use std::time::Duration;
use tessera_backend::facets::PickerFacet;
use tessera_backend::operation::SystemClock;
use tessera_backend::registry::{BackendError, BackendEvent, SessionDriver};
use tessera_core::ops::POLL_STEP;

use super::fakes::FacetDriver;
use super::session::{ProbeError, SETTLE, Timeline, wakes_for_pending_work};

pub(super) fn picker_case(subject: &ContractSubject<'_>, fixture: &ContractFixture) -> Vec<String> {
    match (subject.picker, subject.driver) {
        (Some(facet), Some(driver)) => picker_violations_on(
            subject.timeline(),
            facet,
            driver,
            subject.readiness,
            fixture,
        ),
        (Some(_), None) => vec!["picker.no-event-stream".to_owned()],
        (None, _) => vec!["picker.operation-missing".to_owned()],
    }
}

/// Pick outcomes drained until `until` holds or the settle time passes, plus
/// one more drain, so a duplicate shows.
fn drain_picks(
    timeline: &dyn Timeline,
    driver: &dyn SessionDriver,
    patience: Duration,
    until: impl Fn(&[BackendEvent]) -> bool,
) -> Result<Vec<BackendEvent>, ProbeError> {
    let mut picks = Vec::new();
    let deadline = timeline.now() + patience;
    loop {
        let drained = driver.events()?;
        picks.extend(drained.into_iter().filter(|event| {
            matches!(
                event,
                BackendEvent::PickCancelled | BackendEvent::WindowPicked { .. }
            )
        }));
        if until(&picks) || timeline.now() >= deadline {
            break;
        }
        timeline.pass(POLL_STEP);
    }
    let drained = driver.events()?;
    picks.extend(drained.into_iter().filter(|event| {
        matches!(
            event,
            BackendEvent::PickCancelled | BackendEvent::WindowPicked { .. }
        )
    }));
    Ok(picks)
}

/// A pick ends with exactly one event.
///
/// A pick the window system refuses to start is an explicit error, not the
/// facet reported missing, and no event follows it. A second `begin_pick`
/// changes nothing; `cancel_pick` ends the pick with one `PickCancelled`,
/// announced to a readiness-driven caller before it is drained; a cancel
/// with no pick running reports nothing. With a deadline in the fixture, a
/// pick nobody answers ends by itself with one `PickCancelled`.
pub fn picker_violations(
    facet: &dyn PickerFacet,
    driver: &dyn SessionDriver,
    readiness: Option<Readiness>,
    fixture: &ContractFixture,
) -> Vec<String> {
    picker_violations_on(&SystemClock, facet, driver, readiness, fixture)
}

fn picker_violations_on(
    timeline: &dyn Timeline,
    facet: &dyn PickerFacet,
    driver: &dyn SessionDriver,
    readiness: Option<Readiness>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let mut found = Vec::new();
    let one_cancel = |picks: &[BackendEvent]| !picks.is_empty();
    if let Err(error) = drain_picks(timeline, driver, Duration::ZERO, |_| true) {
        return vec![format!("picker.drain-failed: {error}")];
    }
    match facet.begin_pick() {
        Ok(()) => {}
        Err(BackendError::UnsupportedOperation { .. }) => {
            return vec!["picker.refusal-reported-as-unsupported".to_owned()];
        }
        Err(_) => {
            return match drain_picks(timeline, driver, SETTLE, |_| false) {
                Ok(picks) if picks.is_empty() => Vec::new(),
                Ok(picks) => vec![format!("picker.event-after-refusal: {picks:?}")],
                Err(error) => vec![format!("picker.drain-failed: {error}")],
            };
        }
    }
    if let Err(error) = facet.begin_pick() {
        found.push(format!("picker.second-begin-failed: {error}"));
    }
    if let Err(error) = facet.cancel_pick() {
        found.push(format!("picker.cancel-failed: {error}"));
    }
    if !wakes_for_pending_work(timeline, driver, readiness) {
        found.push("picker.cancel-without-wakeup".to_owned());
    }
    match drain_picks(timeline, driver, SETTLE, one_cancel) {
        Ok(picks) if picks == [BackendEvent::PickCancelled] => {}
        Ok(picks) => found.push(format!("picker.cancel-not-reported-once: {picks:?}")),
        Err(error) => found.push(format!("picker.drain-failed: {error}")),
    }
    if let Err(error) = facet.cancel_pick() {
        found.push(format!("picker.idle-cancel-failed: {error}"));
    }
    match drain_picks(timeline, driver, Duration::ZERO, |_| true) {
        Ok(picks) if picks.is_empty() => {}
        Ok(picks) => found.push(format!("picker.idle-cancel-reported: {picks:?}")),
        Err(error) => found.push(format!("picker.drain-failed: {error}")),
    }
    if let Some(timeout) = fixture.pick_timeout {
        match facet.begin_pick() {
            Ok(()) => match drain_picks(timeline, driver, timeout + SETTLE, one_cancel) {
                Ok(picks) if picks == [BackendEvent::PickCancelled] => {}
                Ok(picks) => found.push(format!("picker.timeout-not-reported-once: {picks:?}")),
                Err(error) => found.push(format!("picker.drain-failed: {error}")),
            },
            Err(error) => found.push(format!("picker.begin-failed: {error}")),
        }
    }
    found
}

impl PickerFacet for FacetDriver {
    fn begin_pick(&self) -> Result<(), BackendError> {
        Ok(())
    }

    fn cancel_pick(&self) -> Result<(), BackendError> {
        Ok(())
    }
}
