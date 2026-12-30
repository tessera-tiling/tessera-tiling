// SPDX-License-Identifier: GPL-3.0-or-later
//! The pointer-drag state machine and the permission-trust edge, shared by every adapter that
//! reads the pointer: what a pointer drag holds, and when it reports a drop, a resize or a live
//! frame.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use tessera_backend::events::{BackendEvent, DropTarget};
use tessera_backend::{DragStep, DragTracker, HeldDrags, SessionInvalidation, TrustWatch};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::ops::{GRAB_MARGIN, LATE_MOVE_GRACE, RESIZE_CORNER};

fn window(n: u64) -> WindowId {
    WindowId::new(n)
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("a non-empty rect")
}

fn frames(entries: &[(u64, Rect)]) -> HashMap<WindowId, Rect> {
    entries
        .iter()
        .map(|&(n, frame)| (window(n), frame))
        .collect()
}

/// The pointer at `point`, or unreadable.
fn pointer(point: Option<(i32, i32)>) -> impl Fn() -> Option<(i32, i32)> {
    move || point
}

#[test]
fn release_prefers_the_observed_frame_over_the_notified_frame() {
    use tessera_backend::events::drag::resize_end_frame;

    let notified = rect(0, 0, 300, 200);
    let observed = rect(0, 0, 320, 240);
    assert_eq!(resize_end_frame(notified, Some(observed)), observed);
    assert_eq!(resize_end_frame(notified, None), notified);
}

#[test]
fn a_press_can_only_hold_a_window_under_the_pointer_grown_by_the_grab_margin() {
    let frame = rect(100, 100, 200, 100);
    let on = frames(&[(1, frame)]);
    let now = Instant::now();
    // (point, whether the window can be dragged)
    let table = [
        ((100 - GRAB_MARGIN, 100), true),
        ((100 - GRAB_MARGIN - 1, 100), false),
        ((100, 100 - GRAB_MARGIN), true),
        ((100, 100 - GRAB_MARGIN - 1), false),
        ((300 + GRAB_MARGIN - 1, 199), true),
        ((300 + GRAB_MARGIN, 199), false),
        ((299, 200 + GRAB_MARGIN - 1), true),
        ((299, 200 + GRAB_MARGIN), false),
    ];
    for (point, draggable) in table {
        let mut tracker = DragTracker::default();
        tracker.press(Some(point), &on);
        tracker.external_change(window(1), Some(frame), rect(120, 100, 200, 100));
        tracker.poll(true, pointer(None), &on, now);
        assert_eq!(
            tracker.held_window(),
            draggable.then_some(window(1)),
            "pointer at {point:?}"
        );
    }
}

#[test]
fn a_press_whose_pointer_was_unreadable_excludes_no_window() {
    let frame = rect(100, 100, 200, 100);
    let mut tracker = DragTracker::default();
    tracker.press(None, &frames(&[(1, frame)]));
    tracker.external_change(window(1), Some(frame), rect(120, 100, 200, 100));
    tracker.poll(true, pointer(None), &HashMap::new(), Instant::now());
    assert_eq!(tracker.held_window(), Some(window(1)));
}

#[test]
fn without_a_mouse_down_the_polled_pointer_is_the_press() {
    let frame = rect(100, 100, 200, 100);
    let mut last = frames(&[(1, frame), (2, rect(1000, 100, 200, 100))]);
    let mut tracker = DragTracker::default();
    let now = Instant::now();

    // The button is seen down with no press: the pointer is over window 1 only.
    tracker.poll(true, pointer(Some((150, 150))), &last, now);
    tracker.external_change(window(2), Some(last[&window(2)]), rect(1010, 100, 200, 100));
    tracker.poll(true, pointer(Some((150, 150))), &last, now);
    assert_eq!(
        tracker.held_window(),
        None,
        "window 2 was not under the pointer"
    );

    let moved = rect(120, 100, 200, 100);
    tracker.external_change(window(1), Some(frame), moved);
    last.insert(window(1), moved);
    assert_eq!(
        tracker.poll(true, pointer(Some((170, 150))), &last, now),
        Some(DragStep::Moving {
            window: window(1),
            frame: moved
        })
    );
}

#[test]
fn a_move_is_previewed_live_once_per_frame_and_dropped_at_the_pointer_on_release() {
    let start = rect(100, 100, 200, 100);
    let mut last = frames(&[(1, start)]);
    let mut tracker = DragTracker::default();
    let now = Instant::now();
    tracker.press(Some((150, 150)), &last);

    let first = rect(130, 100, 200, 100);
    last.insert(window(1), first);
    tracker.external_change(window(1), Some(start), first);
    assert_eq!(
        tracker.poll(true, pointer(Some((180, 150))), &last, now),
        Some(DragStep::Moving {
            window: window(1),
            frame: first
        })
    );
    assert_eq!(
        tracker.poll(true, pointer(Some((180, 150))), &last, now),
        None,
        "the same frame is reported once"
    );

    let second = rect(160, 100, 200, 100);
    last.insert(window(1), second);
    tracker.external_change(window(1), Some(first), second);
    assert_eq!(
        tracker.poll(true, pointer(Some((210, 150))), &last, now),
        Some(DragStep::Moving {
            window: window(1),
            frame: second
        })
    );

    tracker.release();
    assert_eq!(
        tracker.poll(false, pointer(Some((210, 150))), &last, now),
        Some(DragStep::Dropped {
            window: window(1),
            at: Some((210, 150))
        })
    );
    assert_eq!(tracker.held_window(), None, "the release frees the window");
}

#[test]
fn a_drop_with_an_unreadable_pointer_has_no_position() {
    let start = rect(100, 100, 200, 100);
    let last = frames(&[(1, start)]);
    let mut tracker = DragTracker::default();
    let now = Instant::now();
    tracker.press(Some((150, 150)), &last);
    tracker.external_change(window(1), Some(start), rect(130, 100, 200, 100));
    tracker.poll(true, pointer(None), &last, now);
    tracker.release();
    assert_eq!(
        tracker.poll(false, pointer(None), &last, now),
        Some(DragStep::Dropped {
            window: window(1),
            at: None
        })
    );
}

#[test]
fn a_resize_is_followed_live_and_ends_with_the_last_notified_frame() {
    let start = rect(100, 100, 200, 100);
    let mut last = frames(&[(1, start)]);
    let mut tracker = DragTracker::default();
    let now = Instant::now();
    tracker.press(Some((299, 150)), &last);

    let grown = rect(100, 100, 240, 100);
    last.insert(window(1), grown);
    tracker.external_change(window(1), Some(start), grown);
    assert_eq!(
        tracker.poll(true, pointer(None), &last, now),
        Some(DragStep::Resizing {
            window: window(1),
            frame: grown
        })
    );
    tracker.release();
    assert_eq!(
        tracker.poll(false, pointer(None), &last, now),
        Some(DragStep::ResizeEnded {
            window: window(1),
            notified: grown
        }),
        "always sent at the release, even when the live report carried this frame"
    );
}

/// A press heard from the mouse-down notification ends only at the mouse-up notification: a
/// button state read as up meanwhile does not end the drag.
#[test]
fn a_notified_resize_stays_held_until_the_mouse_up_whatever_the_polled_button() {
    let start = rect(100, 100, 200, 100);
    let mut last = frames(&[(1, start)]);
    let mut tracker = DragTracker::default();
    let now = Instant::now();
    tracker.press(Some((299, 150)), &last);

    let mut previous = start;
    for width in [220, 240, 260, 280] {
        let frame = rect(100, 100, width, 100);
        tracker.external_change(window(1), Some(previous), frame);
        last.insert(window(1), frame);
        previous = frame;
        let step = tracker.poll(false, pointer(None), &last, now + LATE_MOVE_GRACE * 2);
        assert!(
            !matches!(step, Some(DragStep::ResizeEnded { .. })),
            "no end before the mouse-up, got {step:?}"
        );
        assert_eq!(tracker.held_window(), Some(window(1)));
    }

    tracker.release();
    assert_eq!(
        tracker.poll(false, pointer(None), &last, now + LATE_MOVE_GRACE * 2),
        Some(DragStep::ResizeEnded {
            window: window(1),
            notified: previous
        })
    );
    assert_eq!(tracker.held_window(), None);
    assert_eq!(
        tracker.poll(false, pointer(None), &last, now + LATE_MOVE_GRACE * 2),
        None,
        "the end is reported once"
    );
}

#[test]
fn a_resize_followed_by_a_same_size_move_is_still_a_resize() {
    let start = rect(100, 100, 200, 100);
    let mut last = frames(&[(1, start)]);
    let mut tracker = DragTracker::default();
    let now = Instant::now();
    tracker.press(Some((299, 150)), &last);

    let grown = rect(100, 100, 240, 100);
    let moved = rect(110, 100, 240, 100);
    tracker.external_change(window(1), Some(start), grown);
    tracker.external_change(window(1), Some(grown), moved);
    last.insert(window(1), moved);
    assert_eq!(
        tracker.poll(true, pointer(None), &last, now),
        Some(DragStep::Resizing {
            window: window(1),
            frame: moved
        })
    );
}

/// Steps of a press at `point` on a window at `start` that goes through `changes`, and of its
/// release.
fn steps_of(point: (i32, i32), start: Rect, changes: &[Rect]) -> Vec<DragStep> {
    let mut last = frames(&[(1, start)]);
    let mut tracker = DragTracker::default();
    let now = Instant::now();
    tracker.press(Some(point), &last);
    let mut steps = Vec::new();
    for &frame in changes {
        let previous = last.insert(window(1), frame);
        tracker.external_change(window(1), previous, frame);
        steps.extend(tracker.poll(true, pointer(Some(point)), &last, now));
    }
    tracker.release();
    for now in [now, now + LATE_MOVE_GRACE] {
        steps.extend(tracker.poll(false, pointer(Some(point)), &last, now));
    }
    steps
}

/// A double click on the title bar zooms the window while the button is down: nobody dragged
/// an edge.
#[test]
fn a_size_change_after_a_press_inside_the_window_is_no_resize() {
    let start = rect(100, 100, 400, 300);
    let zoomed = rect(0, 0, 1920, 1055);
    assert_eq!(steps_of((300, 114), start, &[zoomed]), []);
}

/// The system may resize a window that a move brought to a screen edge.
#[test]
fn a_move_that_ends_with_a_size_change_is_still_a_drop() {
    let start = rect(100, 100, 400, 300);
    let moved = rect(0, 100, 400, 300);
    let snapped = rect(0, 0, 960, 1055);
    let point = (300, 114);
    assert_eq!(
        steps_of(point, start, &[moved, snapped]).last(),
        Some(&DragStep::Dropped {
            window: window(1),
            at: Some(point)
        })
    );
}

#[test]
fn a_press_on_the_resize_band_is_a_resize() {
    let start = rect(100, 100, 400, 300);
    let grown = rect(100, 100, 480, 340);
    // (point, whether a size change is the user's resize)
    let table = [
        // The four edges, up to the margin on each side.
        ((100 - GRAB_MARGIN, 250), true),
        ((100 + GRAB_MARGIN - 1, 250), true),
        ((100 + GRAB_MARGIN, 250), false),
        ((500 - GRAB_MARGIN, 250), true),
        ((500 - GRAB_MARGIN - 1, 250), false),
        ((300, 100 + GRAB_MARGIN - 1), true),
        ((300, 100 + GRAB_MARGIN), false),
        ((300, 400 - GRAB_MARGIN), true),
        ((300, 400 - GRAB_MARGIN - 1), false),
        // A corner reaches further in than an edge.
        ((500 - RESIZE_CORNER, 400 - RESIZE_CORNER), true),
        ((500 - RESIZE_CORNER - 1, 400 - RESIZE_CORNER), false),
        ((500 - RESIZE_CORNER, 400 - RESIZE_CORNER - 1), false),
    ];
    for (point, resizes) in table {
        let ended = steps_of(point, start, &[grown]).contains(&DragStep::ResizeEnded {
            window: window(1),
            notified: grown,
        });
        assert_eq!(ended, resizes, "pressed at {point:?}");
    }
}

/// A polled press says where the pointer is now, not where it went down, and it can be any
/// button (Xfwm4 resizes from the middle of a window with Alt and the right button).
#[test]
fn a_polled_press_inside_the_window_can_still_be_a_resize() {
    let start = rect(100, 100, 400, 300);
    let grown = rect(100, 100, 480, 340);
    let mut last = frames(&[(1, start)]);
    let mut tracker = DragTracker::default();
    let now = Instant::now();
    tracker.poll(true, pointer(Some((300, 250))), &last, now);
    last.insert(window(1), grown);
    tracker.external_change(window(1), Some(start), grown);
    assert_eq!(
        tracker.poll(false, pointer(None), &last, now),
        Some(DragStep::ResizeEnded {
            window: window(1),
            notified: grown
        })
    );
}

#[test]
fn the_first_window_held_stays_held() {
    let (a, b) = (rect(100, 100, 200, 100), rect(120, 120, 200, 100));
    let last = frames(&[(1, a), (2, b)]);
    let mut tracker = DragTracker::default();
    tracker.press(Some((150, 150)), &last);
    tracker.external_change(window(1), Some(a), rect(110, 100, 200, 100));
    tracker.poll(true, pointer(None), &last, Instant::now());
    tracker.external_change(window(2), Some(b), rect(130, 120, 200, 100));
    tracker.poll(true, pointer(None), &last, Instant::now());
    assert_eq!(tracker.held_window(), Some(window(1)));
}

#[test]
fn a_move_that_trails_the_release_inside_the_grace_is_still_the_drop() {
    let start = rect(100, 100, 200, 100);
    let mut last = frames(&[(1, start)]);
    let mut tracker = DragTracker::default();
    let released = Instant::now();
    tracker.press(Some((150, 150)), &last);
    tracker.release();

    assert_eq!(
        tracker.poll(false, pointer(Some((180, 150))), &last, released),
        None,
        "nothing held yet: the release waits for the late move"
    );
    let moved = rect(130, 100, 200, 100);
    last.insert(window(1), moved);
    tracker.external_change(window(1), Some(start), moved);
    assert_eq!(
        tracker.poll(
            false,
            pointer(Some((180, 150))),
            &last,
            released + LATE_MOVE_GRACE / 2
        ),
        Some(DragStep::Dropped {
            window: window(1),
            at: Some((180, 150))
        })
    );
}

#[test]
fn a_release_with_nothing_held_forgets_the_press_after_the_grace() {
    let start = rect(100, 100, 200, 100);
    let last = frames(&[(1, start)]);
    let mut tracker = DragTracker::default();
    let released = Instant::now();
    tracker.press(Some((150, 150)), &last);
    tracker.release();
    assert_eq!(tracker.poll(false, pointer(None), &last, released), None);
    assert_eq!(
        tracker.poll(false, pointer(None), &last, released + LATE_MOVE_GRACE),
        None
    );

    // The press is forgotten: a later change is nobody's drag.
    tracker.external_change(window(1), Some(start), rect(130, 100, 200, 100));
    tracker.poll(false, pointer(None), &last, released + LATE_MOVE_GRACE);
    assert_eq!(tracker.held_window(), None);
}

#[test]
fn a_change_with_no_press_holds_nothing() {
    let start = rect(100, 100, 200, 100);
    let mut tracker = DragTracker::default();
    tracker.external_change(window(1), Some(start), rect(130, 100, 200, 100));
    tracker.poll(false, pointer(None), &frames(&[(1, start)]), Instant::now());
    assert_eq!(tracker.held_window(), None);
}

#[test]
fn a_resized_window_with_no_last_frame_reports_nothing_at_the_release() {
    let start = rect(100, 100, 200, 100);
    let mut tracker = DragTracker::default();
    let now = Instant::now();
    tracker.press(None, &HashMap::new());
    tracker.external_change(window(1), None, start);
    tracker.external_change(window(1), Some(start), rect(100, 100, 240, 100));
    tracker.poll(true, pointer(None), &HashMap::new(), now);
    assert_eq!(tracker.held_window(), Some(window(1)));
    tracker.release();
    assert_eq!(
        tracker.poll(false, pointer(None), &HashMap::new(), now),
        None
    );
    assert_eq!(tracker.held_window(), None);
}

#[test]
fn a_trust_flip_reports_its_invalidation_once_per_edge() {
    let trust = TrustWatch::new(false);
    assert_eq!(trust.changed(false), None);
    assert_eq!(
        trust.changed(true),
        Some(SessionInvalidation::PermissionGranted)
    );
    assert!(trust.trusted());
    assert_eq!(trust.changed(true), None);
    assert_eq!(
        trust.changed(false),
        Some(SessionInvalidation::PermissionRevoked)
    );
    assert!(!trust.trusted());
}

#[test]
fn a_held_drag_reports_live_frames_and_one_drop() {
    let mut drags = HeldDrags::default();
    let frame = rect(10, 20, 300, 200);
    assert_eq!(
        drags.began(window(1), Some(frame)),
        Some(BackendEvent::WindowDragged {
            window: window(1),
            frame
        })
    );
    assert_eq!(
        drags.moved(window(1), frame),
        BackendEvent::WindowDragged {
            window: window(1),
            frame
        }
    );
    assert_eq!(
        drags.moved(window(2), frame),
        BackendEvent::WindowFrameChanged {
            window: window(2),
            frame
        }
    );
    assert_eq!(drags.windows(), HashSet::from([window(1)]));
    assert_eq!(
        drags.ended(window(1), Some((5, 6))),
        Some(BackendEvent::WindowDropped {
            window: window(1),
            target: DropTarget::Position { x: 5, y: 6 }
        })
    );
    assert_eq!(drags.ended(window(1), Some((5, 6))), None, "dropped once");
}

#[test]
fn a_drag_without_a_frame_is_held_silently_and_an_unread_cursor_drops_on_an_unknown_target() {
    let mut drags = HeldDrags::default();
    assert_eq!(drags.began(window(3), None), None);
    assert_eq!(
        drags.ended(window(3), None),
        Some(BackendEvent::WindowDropped {
            window: window(3),
            target: DropTarget::Unknown
        })
    );
}

#[test]
fn a_forgotten_or_cleared_drag_reports_no_drop() {
    let mut drags = HeldDrags::default();
    drags.began(window(1), None);
    drags.began(window(2), None);
    drags.forget(window(1));
    assert_eq!(drags.ended(window(1), None), None);
    drags.clear();
    assert_eq!(drags.ended(window(2), None), None);
    assert!(drags.windows().is_empty());
}

#[test]
fn only_a_matching_release_ends_a_resize_and_a_lost_session_forgets_it() {
    let mut drags = HeldDrags::default();
    let id = window(1);
    let frame = rect(20, 20, 400, 200);
    assert_eq!(drags.resize_began(id, None), None);
    assert_eq!(drags.ended(id, None), None);
    assert_eq!(
        drags.moved(id, frame),
        BackendEvent::WindowResizedByMouse { window: id, frame }
    );
    assert_eq!(drags.resize_ended(id, None), None);
    assert!(drags.windows().is_empty());
    drags.resize_began(id, Some(frame));
    drags.clear();
    assert_eq!(drags.resize_ended(id, Some(frame)), None);
    assert_eq!(
        drags.moved(id, frame),
        BackendEvent::WindowFrameChanged { window: id, frame }
    );
}

#[test]
fn active_drag_suppresses_inventory_frame_change_events() {
    use tessera_backend::events::drag::emit_frame_change;

    assert!(emit_frame_change(false));
    assert!(!emit_frame_change(true));
}

#[test]
fn reports_when_a_change_can_start_drag_tracking() {
    let id = window(1);
    let outside = window(2);
    let before = rect(100, 100, 200, 200);
    let outside_before = rect(400, 400, 200, 200);
    let moved = rect(120, 100, 200, 200);
    let mut tracker = DragTracker::default();
    tracker.press(
        Some((150, 150)),
        &frames(&[(1, before), (2, outside_before)]),
    );
    assert!(tracker.external_change(id, Some(before), moved));
    assert!(!tracker.external_change(outside, Some(before), moved));
}
