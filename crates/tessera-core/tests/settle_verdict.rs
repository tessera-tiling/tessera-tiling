// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests moved out of `src/conciliation/verdict.rs`; they use the public API of `tessera_core::conciliation`.

use tessera_core::conciliation::{CeilingWitness, SettleOutcome, SettleStatus, Verdict};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::overflow::{LearnedMaximum, LearnedMinimum};

fn outcome(requested: Rect, effective: Rect, status: SettleStatus) -> SettleOutcome {
    SettleOutcome {
        window: WindowId::new(1),
        requested,
        effective,
        status,
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).unwrap()
}

#[test]
fn a_clamp_teaches_the_refused_width() {
    let verdict = Verdict::of(outcome(
        rect(0, 0, 400, 800),
        rect(0, 0, 638, 800),
        SettleStatus::Clamped,
    ));
    assert_eq!(
        verdict.floor(),
        Some(LearnedMinimum {
            width: 638,
            height: 0
        })
    );
    assert!(matches!(verdict, Verdict::Refused { .. }));
}

#[test]
fn a_rejection_at_the_requested_origin_teaches_the_kept_width() {
    // Only the size could change, and the window kept it.
    let verdict = Verdict::of(outcome(
        rect(500, 0, 400, 800),
        rect(500, 0, 638, 800),
        SettleStatus::Rejected,
    ));
    assert_eq!(verdict.floor().map(|minimum| minimum.width), Some(638));
}

#[test]
fn a_rejection_that_never_moved_the_window_teaches_nothing_but_is_still_a_refusal() {
    // The request also moved the window and the manager applied none of
    // it (a drag in progress, a slow client): the old width is no minimum.
    let verdict = Verdict::of(outcome(
        rect(0, 0, 400, 800),
        rect(500, 0, 1000, 800),
        SettleStatus::Rejected,
    ));
    assert_eq!(verdict.floor(), None);
    assert_eq!(verdict.ceiling(), None);
    assert!(matches!(
        verdict,
        Verdict::Refused {
            floor: None,
            ceiling: None
        }
    ));
}

#[test]
fn a_clamp_to_less_is_a_documented_slack_and_says_nothing() {
    let verdict = Verdict::of(outcome(
        rect(0, 0, 941, 800),
        rect(0, 0, 937, 800),
        SettleStatus::Clamped,
    ));
    assert_eq!(verdict, Verdict::Nothing);
    assert_eq!(verdict.ceiling(), None);
}

#[test]
fn an_applied_frame_caps_the_floor_at_its_size() {
    let verdict = Verdict::of(outcome(
        rect(0, 0, 400, 800),
        rect(0, 0, 400, 800),
        SettleStatus::Applied,
    ));
    assert_eq!(
        verdict,
        Verdict::Fits(LearnedMinimum {
            width: 400,
            height: 800
        })
    );
    assert_eq!(verdict.floor(), None);
    assert_eq!(verdict.ceiling(), None);
}

#[test]
fn a_suppressed_request_says_nothing() {
    let verdict = Verdict::of(outcome(
        rect(0, 0, 400, 800),
        rect(0, 0, 638, 800),
        SettleStatus::Suppressed,
    ));
    assert_eq!(verdict, Verdict::Nothing);
}

#[test]
fn a_rejection_that_refused_to_grow_teaches_a_ceiling() {
    // The window sits at a fixed width and the manager left it there.
    let verdict = Verdict::of(outcome(
        rect(0, 0, 1400, 800),
        rect(0, 0, 800, 800),
        SettleStatus::Rejected,
    ));
    assert_eq!(
        verdict.ceiling(),
        Some(LearnedMaximum {
            width: 800,
            height: 0
        })
    );
    assert_eq!(verdict.floor(), None);
    assert!(matches!(verdict, Verdict::Refused { .. }));
}

#[test]
fn a_rejection_that_refused_to_grow_on_both_axes_teaches_both_ceilings() {
    let verdict = Verdict::of(outcome(
        rect(10, 20, 1400, 900),
        rect(10, 20, 800, 600),
        SettleStatus::Rejected,
    ));
    assert_eq!(
        verdict.ceiling(),
        Some(LearnedMaximum {
            width: 800,
            height: 600
        })
    );
}

#[test]
fn a_rejection_that_only_refused_to_shrink_teaches_no_ceiling() {
    // Effective larger than requested: a floor, not a ceiling.
    let verdict = Verdict::of(outcome(
        rect(0, 0, 400, 800),
        rect(0, 0, 638, 800),
        SettleStatus::Rejected,
    ));
    assert_eq!(verdict.ceiling(), None);
    assert_eq!(verdict.floor().map(|minimum| minimum.width), Some(638));
}

#[test]
fn a_rejection_that_moved_the_origin_teaches_no_ceiling() {
    // Same rule as the floor: a rejection that also displaced the window
    // says the manager never processed the request.
    let verdict = Verdict::of(outcome(
        rect(0, 0, 1400, 800),
        rect(50, 0, 800, 800),
        SettleStatus::Rejected,
    ));
    assert_eq!(verdict.ceiling(), None);
    assert_eq!(verdict.floor(), None);
}

fn clamped(requested_width: u32, effective_width: u32) -> SettleOutcome {
    outcome(
        rect(640, 0, requested_width, 800),
        rect(640, 0, effective_width, 800),
        SettleStatus::Clamped,
    )
}

#[test]
fn one_clamp_teaches_no_ceiling_but_asks_for_a_confirming_request() {
    let mut witness = CeilingWitness::default();
    assert!(witness.observe(clamped(640, 525)).is_unknown());
    assert_eq!(witness.probe().width, 525 + (640 - 525) / 2);
}

#[test]
fn the_same_size_for_two_requested_sizes_teaches_the_ceiling() {
    let mut witness = CeilingWitness::default();
    witness.observe(clamped(640, 525));
    let taught = witness.observe(clamped(582, 525));
    assert_eq!(
        taught,
        LearnedMaximum {
            width: 525,
            height: 0
        }
    );
    assert!(witness.probe().is_unknown());
}

#[test]
fn a_step_snap_below_the_threshold_neither_probes_nor_teaches() {
    let mut witness = CeilingWitness::default();
    assert!(witness.observe(clamped(941, 937)).is_unknown());
    assert!(witness.probe().is_unknown());
}

#[test]
fn a_different_second_size_teaches_nothing() {
    let mut witness = CeilingWitness::default();
    witness.observe(clamped(640, 525));
    assert!(witness.observe(clamped(582, 540)).is_unknown());
}

#[test]
fn an_accepted_confirming_request_refutes_the_ceiling_and_is_not_asked_again() {
    let mut witness = CeilingWitness::default();
    witness.observe(clamped(640, 525));
    let probe = witness.probe().width;
    let applied = outcome(
        rect(640, 0, probe, 800),
        rect(640, 0, probe, 800),
        SettleStatus::Applied,
    );
    assert!(witness.observe(applied).is_unknown());
    witness.observe(clamped(640, 525));
    assert!(witness.probe().is_unknown());
}
