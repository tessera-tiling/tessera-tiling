// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract tests for the layout conciliator.
//!
//! Each test states a contract the conciliator or the overflow handling
//! documents and reproduces a past defect: without the fix the
//! windows end overlapping, outside their output, or frozen while the
//! reconciliation reports nothing.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use tessera_backend::WindowId;
use tessera_core::conciliation::RetryPolicy;
use tessera_core::geometry::Rect;

/// The frames the fake window manager reports now.
fn observed_frames(fx: &Fixture) -> Vec<(u64, Rect)> {
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .clone()
        .unwrap_or_else(snapshot)
        .windows
        .iter()
        .map(|window| (window.window.raw(), window.frame))
        .collect()
}

/// Every pair of the given windows whose observed frames overlap, with the
/// shared rectangle.
fn overlaps(fx: &Fixture, windows: &[u64]) -> Vec<(u64, u64, Rect)> {
    let frames: Vec<(u64, Rect)> = observed_frames(fx)
        .into_iter()
        .filter(|(id, _)| windows.contains(id))
        .collect();
    let mut found = Vec::new();
    for (index, (a, frame_a)) in frames.iter().enumerate() {
        for (b, frame_b) in &frames[index + 1..] {
            if let Some(shared) = frame_a.intersection(*frame_b) {
                found.push((*a, *b, shared));
            }
        }
    }
    found
}

fn set_observed(fx: &Fixture, window: u64, frame: Rect) {
    let mut inventory = fx.shared.inventory.lock().unwrap();
    let inventory = inventory.get_or_insert_with(snapshot);
    let info = inventory
        .windows
        .iter_mut()
        .find(|info| info.window.raw() == window)
        .expect("the window is in the inventory");
    info.frame = frame;
    info.client = frame;
}

/// `overflow/handling.rs` promises that "a clamp teaches the
/// window's real minimum size, which the layout then uses as the floor of
/// the column it occupies, so the window never overlaps its neighbour". A
/// backend that answers the frame request synchronously (KWin, GNOME,
/// Windows; the fake here) hands its `Clamped` answer to
/// `record_geometry_feedback`, which only feeds the conciliator: the
/// overflow handling never runs, nothing is learned, and the conciliator
/// calls the 20 px overlap explained.
#[test]
fn a_synchronous_clamp_teaches_the_floor_like_an_asynchronous_one() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    fx.shared
        .min_widths
        .lock()
        .unwrap()
        .insert(WindowId::new(4), 540);
    *fx.shared.apply_frames.lock().unwrap() = true;
    window_four_appears(&mut fx, rect(20, 20, 600, 600));
    fx.tick();
    for _ in 0..4 {
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        fx.tick();
    }

    let floor = observed_frames(&fx)
        .into_iter()
        .find(|(id, _)| *id == 4)
        .map(|(_, frame)| frame.width())
        .expect("window four is in the inventory");
    let learned = fx.session.state().learned_minimum(WindowId::new(4));
    assert_eq!(
        learned.map(|minimum| minimum.width),
        Some(floor),
        "the window manager settled window four at {floor}px wide; learned {learned:?}, \
         overflow retiles {}, explained {:?}, observed {:?}, overlaps {:?}",
        fx.session.overflow_retiles(),
        fx.session.last_reconciliation().explained,
        observed_frames(&fx),
        overlaps(&fx, &[1, 2, 3, 4]),
    );
}

/// `overflow.rs` documents that "overlap is never an
/// option: a window that cannot be tiled keeps its own size, and the layout
/// gives the space to its neighbours instead". A client that re-grows to its
/// own minimum after every applied request (the window manager answered
/// `Applied`, the next read shows it wider) exhausts the frame order: the
/// conciliator gives up, learns nothing, never re-tiles, and the window stays
/// 30 px past its output, over the neighbour there, forever.
#[test]
fn a_window_that_keeps_a_wider_frame_than_applied_gets_room() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    *fx.shared.apply_frames.lock().unwrap() = true;
    window_four_appears(&mut fx, rect(20, 20, 600, 600));
    fx.tick();
    let first = requested_frame(&fx, 4);
    let minimum = first.width() + 30;
    for _ in 0..8 {
        // The client grows back to its own minimum after any applied frame.
        let current = observed_frames(&fx)
            .into_iter()
            .find_map(|(id, frame)| (id == 4).then_some(frame))
            .unwrap();
        if current.width() < minimum {
            set_observed(
                &fx,
                4,
                rect(current.x(), current.y(), minimum, current.height()),
            );
        }
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        fx.tick();
    }
    assert!(
        fx.session
            .state()
            .minimum_floor(WindowId::new(4))
            .is_unknown()
    );
    fx.confirm_width_floor(WindowId::new(4), minimum);

    let output_a = rect(0, 0, 1000, 800);
    let placed = observed_frames(&fx)
        .into_iter()
        .find_map(|(id, frame)| (id == 4).then_some(frame))
        .unwrap();
    let overlapping = overlaps(&fx, &[1, 2, 3, 4]);
    assert!(
        overlapping.is_empty() && output_a.intersection(placed) == Some(placed),
        "window 4 insists on {minimum}px (first tile {first:?}) and sits at {placed:?} \
         (output A {output_a:?}); overlaps {overlapping:?}, divergence {:?}, learned {:?}, \
         observed {:?}",
        divergence_of(&fx, 4),
        fx.session.state().learned_minimum(WindowId::new(4)),
        observed_frames(&fx),
    );
}

/// The window manager kept the requested size but
/// moved the frame 20 px down (xfwm4 constrains a window against a panel
/// strut the layout area ignored): its bottom leaves the output. `explains`
/// accepts any `Clamped` effective frame, `learned_minimum` learns nothing
/// from a displacement, and the overflow retile reproduces the same plan, so
/// the conciliator reports the window converged while it sits outside its
/// output. Either the divergence is reported or the window is asked into a
/// frame that keeps it inside the output.
#[test]
fn a_window_pushed_off_its_output_is_not_reported_converged() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    // Window 1 leaves its tile, so the session asks for its frame again.
    set_observed(&fx, 1, off_plan_frame());
    fx.tick();
    let requested = requested_frame(&fx, 1);
    let displaced = rect(
        requested.x(),
        requested.y() + 20,
        requested.width(),
        requested.height(),
    );
    set_observed(&fx, 1, displaced);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(clamped(1, requested, displaced));
    let output_bottom = 800;
    let mut requested_inside = false;
    for _ in 0..4 {
        let log = fx.tick();
        requested_inside |= log.iter().any(|line| {
            line.strip_prefix("geometry:1:")
                .and_then(|geometry| geometry.split_once(','))
                .and_then(|(_, rest)| rest.split_once(','))
                .and_then(|(y, size)| Some((y.parse::<i32>().ok()?, size.split_once('x')?)))
                .and_then(|(y, (_, height))| Some(y + height.parse::<i32>().ok()?))
                .is_some_and(|bottom| bottom <= output_bottom)
        });
        clock.advance(RetryPolicy::default().settle_timeout * 2);
    }

    assert!(
        divergence_of(&fx, 1).is_some() || requested_inside,
        "window 1 requested {requested:?} sits at {displaced:?}, bottom {} past the output \
         bottom {output_bottom}; explained {:?}, divergences {:?}, overflow retiles {}",
        displaced.y() + displaced.height() as i32,
        fx.session.last_reconciliation().explained,
        fx.session.last_reconciliation().divergences,
        fx.session.overflow_retiles(),
    );
}

/// `output_placements` answers a layout that fails
/// with `FloorsExceedArea` by applying the overflow policy; when the policy
/// already handled the window in this drain (a second clamp of the same
/// window arrived before its retile ran, teaching a floor wider than the
/// output) there is nothing left to do, and the output "keeps the frames it
/// has". It must keep its orders too: an empty plan drops every frame order
/// of the output, so the conciliator corrects and reports nothing while the
/// clamped window sits over its neighbour.
#[test]
fn an_output_whose_layout_fails_is_not_reported_converged() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    *fx.shared.apply_frames.lock().unwrap() = true;
    let tile = rect(0, 0, 500, 800);
    let fits = rect(0, 0, 600, 800);
    let too_wide = rect(0, 0, 1100, 800);
    set_observed(&fx, 1, too_wide);
    fx.shared
        .events
        .lock()
        .unwrap()
        .extend([clamped(1, tile, fits), clamped(1, tile, too_wide)]);
    fx.tick();

    let reconciliation = fx.session.last_reconciliation().clone();
    let reported = reconciliation
        .divergences
        .iter()
        .any(|divergence| [1, 2].contains(&divergence.window.raw()));
    let overlapping = overlaps(&fx, &[1, 2]);
    assert!(
        overlapping.is_empty() || reported,
        "windows 1 and 2 overlap by {overlapping:?} (tile {tile:?}, clamped to {too_wide:?}, \
         learned {:?}); reconciliation {reconciliation:?}",
        fx.session.state().learned_minimum(WindowId::new(1)),
    );
    for _ in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        fx.tick();
    }
    let overlapping = overlaps(&fx, &[1, 2]);
    assert!(
        overlapping.is_empty(),
        "windows 1 and 2 still overlap by {overlapping:?}; reconciliation {:?}",
        fx.session.last_reconciliation()
    );
}
