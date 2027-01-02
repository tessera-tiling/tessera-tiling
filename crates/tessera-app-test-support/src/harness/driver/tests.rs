// SPDX-License-Identifier: GPL-3.0-or-later
//! The answer of the fake backend agrees with the desktop it shows.

use std::time::Duration;

use super::*;
use crate::assert_eq;
use crate::harness::{ManualClock, rect};

const WINDOW: WindowId = WindowId::new(1);

fn asked(driver: &Driver, target: Rect) -> OperationResult<GeometryOutcome> {
    GeometryRequest::request(driver, WINDOW, target).unwrap()
}

fn shown(driver: &Driver) -> Rect {
    driver.snapshot().unwrap().window(WINDOW).unwrap().frame
}

fn driver() -> Driver {
    Driver(Arc::new(Shared::default()))
}

#[test]
fn an_applied_frame_is_in_the_inventory() {
    let driver = driver();
    let target = rect(25, 30, 400, 500);
    assert!(matches!(
        asked(&driver, target),
        OperationResult::Applied { observed, .. } if observed.effective == target
    ));
    assert_eq!(shown(&driver), target);
}

#[test]
fn a_refused_frame_leaves_the_window_and_is_not_applied() {
    let driver = driver();
    let before = shown(&driver);
    driver
        .0
        .geometry_answers
        .lock()
        .unwrap()
        .insert(WINDOW, GeometryStatus::Rejected);
    assert!(matches!(
        asked(&driver, rect(25, 30, 400, 500)),
        OperationResult::Partial { observed: Some(outcome), .. }
            if outcome.effective == before && outcome.status == GeometryStatus::Rejected
    ));
    assert_eq!(shown(&driver), before);
}

#[test]
fn a_late_frame_is_not_applied_before_it_lands() {
    let driver = driver();
    let clock = ManualClock::new();
    *driver.0.clock.lock().unwrap() = Some(clock.clone());
    let late = Duration::from_secs(1);
    driver.0.apply_delay.lock().unwrap().insert(WINDOW, late);
    let before = shown(&driver);
    let target = rect(25, 30, 400, 500);
    assert!(matches!(
        asked(&driver, target),
        OperationResult::Partial { observed: Some(outcome), .. } if outcome.effective == before
    ));
    assert_eq!(shown(&driver), before);
    clock.advance(late);
    assert_eq!(shown(&driver), target);
}

#[test]
fn a_window_that_goes_back_was_seen_at_the_frame_first() {
    let driver = driver();
    *driver.0.windows_go_back.lock().unwrap() = true;
    let before = shown(&driver);
    let target = rect(25, 30, 400, 500);
    assert!(matches!(
        asked(&driver, target),
        OperationResult::Applied { observed, .. } if observed.effective == target
    ));
    assert_eq!(shown(&driver), before);
}
