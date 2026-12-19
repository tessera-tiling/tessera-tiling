// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::events::drag::*;
use tessera_backend::facets::WindowState;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::observed::{Observed, ParentRelation, Unobserved};
use tessera_core::ops::{MOVE_MIN_DELTA, RESIZE_MIN_DELTA};

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rect {
    Rect::new(x, y, w, h).unwrap()
}

#[test]
fn any_width_or_height_difference_is_a_size_difference() {
    let a = rect(0, 0, 800, 600);
    assert!(!size_differs(a, rect(50, 70, 800, 600)));
    assert!(size_differs(a, rect(0, 0, 801, 600)));
    assert!(size_differs(a, rect(0, 0, 800, 599)));
}

#[test]
fn a_size_change_below_the_delta_is_jitter_not_a_resize() {
    let start = rect(0, 0, 800, 600);
    assert!(!resized_from(
        start,
        rect(0, 0, 800 + RESIZE_MIN_DELTA - 1, 600)
    ));
    assert!(resized_from(start, rect(0, 0, 800 + RESIZE_MIN_DELTA, 600)));
    assert!(resized_from(start, rect(0, 0, 800, 600 - RESIZE_MIN_DELTA)));
    assert!(
        !resized_from(start, rect(500, 500, 800, 600)),
        "a move is not a resize"
    );
}

#[test]
fn a_position_change_below_the_delta_is_not_a_move() {
    let before = rect(100, 100, 400, 300);
    assert!(!moved_between(before, rect(100 + 7, 100 - 7, 400, 300)));
    assert!(moved_between(
        before,
        rect(100 + MOVE_MIN_DELTA as i32, 100, 400, 300)
    ));
    assert!(moved_between(
        before,
        rect(100, 100 - MOVE_MIN_DELTA as i32, 400, 300)
    ));
}

#[test]
fn a_modal_blocks_hover_only_while_it_is_on_screen() {
    let modal = WindowState {
        modal: Observed::Known(true),
        ..tessera_backend_test_support::ordinary()
    };
    assert!(modal_blocks_hover(modal));
    assert!(!modal_blocks_hover(WindowState {
        iconic: Observed::Known(true),
        ..modal
    }));
    assert!(!modal_blocks_hover(tessera_backend_test_support::ordinary()));
}

#[test]
fn a_modal_whose_minimized_state_is_unknown_still_blocks_hover() {
    let unread = Observed::Unknown(Unobserved::Unread);
    assert!(modal_blocks_hover(WindowState {
        modal: Observed::Known(true),
        iconic: unread,
        ..tessera_backend_test_support::ordinary()
    }));
    assert!(!modal_blocks_hover(WindowState {
        modal: unread,
        ..tessera_backend_test_support::ordinary()
    }));
}

#[test]
fn hover_is_considered_only_for_an_observed_window_with_no_modal_and_no_button() {
    assert!(hover_may_be_considered(false, false, true));
    assert!(!hover_may_be_considered(true, false, true), "modal");
    assert!(!hover_may_be_considered(false, true, true), "drag");
    assert!(!hover_may_be_considered(false, false, false), "unobserved");
}

#[test]
fn a_transient_window_never_takes_focus_by_hover() {
    assert!(hover_may_focus(ParentRelation::KnownNone));
    assert!(!hover_may_focus(ParentRelation::Parent(WindowId::new(1))));
    assert!(!hover_may_focus(ParentRelation::TransientWithoutIdentity));
}

#[test]
fn an_unobserved_parent_does_not_block_hover_focus() {
    assert!(hover_may_focus(ParentRelation::Unknown));
}
