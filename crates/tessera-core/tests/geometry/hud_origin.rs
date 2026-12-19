// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{HudOutput, Point, Rect, hud_origin};
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, WorkspaceId};
use tessera_core::observed::{Observed, Unobserved, Window};
use tessera_core::rules::WindowPlacementClass;

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("non-empty rectangle")
}

fn output(id: u32, frame: Rect, work_area: Rect, focused: bool, primary: bool) -> HudOutput {
    HudOutput {
        id: Some(OutputId::new(id)),
        frame,
        work_area,
        focused,
        primary,
    }
}

fn observed_window(id: u64, output_id: u32) -> Window {
    Window::new(
        WindowId::new(id),
        OutputId::new(output_id),
        WorkspaceId::new(0),
    )
}

fn classed(window: &Window) -> (OutputId, WindowPlacementClass) {
    (window.output(), window.placement_class())
}

#[test]
fn picks_active_center_then_pointer_then_focused_then_primary_then_first() {
    let work_a = rect(0, 24, 1000, 776);
    let work_b = rect(1000, 0, 1000, 800);
    let out_a = output(0, rect(0, 0, 1000, 800), work_a, false, false);
    let out_b = output(1, rect(1000, 0, 1000, 800), work_b, false, true);

    assert_eq!(
        hud_origin(
            &[out_a, out_b],
            [],
            Some(rect(100, 100, 200, 200)),
            Some(Point::new(1500, 400)),
            None,
        ),
        Some(work_a)
    );
    assert_eq!(
        hud_origin(&[out_a, out_b], [], None, Some(Point::new(1500, 400)), None,),
        Some(work_b)
    );
    let out_a_focused = output(0, rect(0, 0, 1000, 800), work_a, true, false);
    assert_eq!(
        hud_origin(&[out_a_focused, out_b], [], None, None, None),
        Some(work_a)
    );
    assert_eq!(
        hud_origin(&[out_a, out_b], [], None, None, None),
        Some(work_b)
    );
    let out_b_non_primary = output(1, rect(1000, 0, 1000, 800), work_b, false, false);
    assert_eq!(
        hud_origin(&[out_a, out_b_non_primary], [], None, None, None),
        Some(work_a)
    );
}

#[test]
fn skips_outputs_too_small_for_the_card() {
    let small = output(0, rect(0, 0, 300, 800), rect(0, 0, 300, 800), true, false);
    let big_work = rect(1000, 0, 1000, 800);
    let big = output(1, rect(1000, 0, 1000, 800), big_work, false, true);

    assert_eq!(
        hud_origin(
            &[small, big],
            [],
            Some(rect(10, 10, 100, 100)),
            None,
            Some((400, 100))
        ),
        Some(big_work)
    );
    assert_eq!(hud_origin(&[small], [], None, None, Some((400, 100))), None);
}

#[test]
fn fullscreen_focused_window_on_a_single_output_returns_no_area() {
    let out = output(0, rect(0, 0, 1000, 800), rect(0, 0, 1000, 800), true, true);
    let mut win = observed_window(1, 0);
    win.observed.frame = Some(rect(0, 0, 1000, 800));
    win.observed.fullscreen = Observed::Known(true);

    assert_eq!(
        hud_origin(
            &[out],
            [classed(&win)],
            win.observed.frame,
            Some(Point::new(500, 400)),
            Some((400, 100))
        ),
        None
    );
}

#[test]
fn fullscreen_focused_window_skips_to_free_second_output() {
    let out_a = output(0, rect(0, 0, 1000, 800), rect(0, 0, 1000, 800), true, true);
    let work_b = rect(1000, 0, 1000, 800);
    let out_b = output(1, rect(1000, 0, 1000, 800), work_b, false, false);
    let mut win = observed_window(1, 0);
    win.observed.frame = Some(rect(0, 0, 1000, 800));
    win.observed.fullscreen = Observed::Known(true);

    assert_eq!(
        hud_origin(
            &[out_a, out_b],
            [classed(&win)],
            win.observed.frame,
            None,
            Some((400, 100))
        ),
        Some(work_b)
    );
}

#[test]
fn unfocused_fullscreen_window_on_primary_fallback_is_skipped() {
    let out_primary = output(0, rect(0, 0, 1000, 800), rect(0, 0, 1000, 800), false, true);
    let work_secondary = rect(1000, 0, 1000, 800);
    let out_secondary = output(1, rect(1000, 0, 1000, 800), work_secondary, false, false);
    let mut win = observed_window(1, 0);
    win.observed.fullscreen = Observed::Known(true);

    assert_eq!(
        hud_origin(
            &[out_primary, out_secondary],
            [classed(&win)],
            None,
            None,
            Some((400, 100)),
        ),
        Some(work_secondary)
    );
}

#[test]
fn pointer_on_output_with_fullscreen_window_is_skipped() {
    let out_a = output(
        0,
        rect(0, 0, 1000, 800),
        rect(0, 0, 1000, 800),
        false,
        false,
    );
    let work_b = rect(1000, 0, 1000, 800);
    let out_b = output(1, rect(1000, 0, 1000, 800), work_b, false, true);
    let mut win = observed_window(1, 0);
    win.observed.fullscreen = Observed::Known(true);

    assert_eq!(
        hud_origin(
            &[out_a, out_b],
            [classed(&win)],
            None,
            Some(Point::new(500, 400)),
            Some((400, 100)),
        ),
        Some(work_b)
    );
}

#[test]
fn minimized_and_off_space_fullscreen_windows_do_not_skip_their_output() {
    let work_a = rect(0, 0, 1000, 800);
    let out_a = output(0, work_a, work_a, true, true);
    let out_b = output(
        1,
        rect(1000, 0, 1000, 800),
        rect(1000, 0, 1000, 800),
        false,
        false,
    );

    let mut minimized = observed_window(1, 0);
    minimized.observed.fullscreen = Observed::Known(true);
    minimized.observed.minimized = Observed::Known(true);
    assert_eq!(
        hud_origin(
            &[out_a, out_b],
            [classed(&minimized)],
            Some(work_a),
            None,
            Some((400, 100))
        ),
        Some(work_a)
    );

    let mut off_space = observed_window(2, 0);
    off_space.observed.fullscreen = Observed::Known(true);
    off_space.observed.off_space = Observed::Known(true);
    assert_eq!(
        hud_origin(
            &[out_a, out_b],
            [classed(&off_space)],
            Some(work_a),
            None,
            Some((400, 100))
        ),
        Some(work_a)
    );
}

#[test]
fn an_unread_fullscreen_window_does_not_block_its_output() {
    let out = output(0, rect(0, 0, 1000, 800), rect(0, 0, 1000, 800), true, true);
    let mut win = observed_window(1, 0);
    win.observed.frame = Some(rect(0, 0, 1000, 800));
    win.observed.fullscreen = Observed::Unknown(Unobserved::Unread);

    assert_eq!(
        hud_origin(
            &[out],
            [classed(&win)],
            win.observed.frame,
            None,
            Some((400, 100))
        ),
        Some(rect(0, 0, 1000, 800))
    );
}
