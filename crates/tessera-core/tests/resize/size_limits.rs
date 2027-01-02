// SPDX-License-Identifier: GPL-3.0-or-later
//! A pointer drag beside a window with a fixed width: the free edge moves, the
//! fixed window keeps its width, and a drag that runs into a limit is named.

use crate::resize::rects::rect;
use crate::resize::windows::window_on;

use tessera_core::commands::{Command, apply_command};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::overflow::{LearnedMaximum, LearnedMinimum};

const OUTPUT: OutputId = OutputId::new(0);
const FIXED: u32 = 525;

/// `count` windows on a 2000 px area; window 0 cannot change width.
fn state(layout: LayoutId, count: u64) -> Session {
    let mut state = Session::default();
    state.set_work_area(OUTPUT, rect(0, 0, 2000, 1000));
    state.set_output_layout(OUTPUT, layout);
    for id in 0..count {
        let mut window = window_on(id, OUTPUT, WorkspaceId::new(0));
        window.observed.client = Rect::new(0, 0, 100, 100);
        apply_command(&mut state, Command::AddWindow(Box::new(window))).unwrap();
    }
    state.set_declared_minimum(
        WindowId::new(0),
        LearnedMinimum {
            width: FIXED,
            height: 0,
        },
    );
    state.set_declared_maximum(
        WindowId::new(0),
        LearnedMaximum {
            width: FIXED,
            height: 0,
        },
    );
    state
}

fn frame_of(state: &Session, id: u64) -> Rect {
    state
        .placements_for_output(OUTPUT)
        .unwrap()
        .iter()
        .find(|placement| placement.window == WindowId::new(id))
        .unwrap()
        .frame
}

#[test]
fn dragging_the_free_edge_beside_a_fixed_window_moves_it_and_keeps_the_fixed_width() {
    let mut state = state(LayoutId::Column, 3);
    assert_eq!(frame_of(&state, 0).width(), FIXED);
    let before = frame_of(&state, 1);
    let target = rect(
        before.x(),
        before.y(),
        before.width() + 200,
        before.height(),
    );
    assert!(state.resize_line_weights(WindowId::new(1), target));
    assert_eq!(frame_of(&state, 0).width(), FIXED);
    assert!(frame_of(&state, 1).width().abs_diff(target.width()) <= 2);
    assert_eq!(state.resize_clamp(WindowId::new(1), target), None);
}

#[test]
fn dragging_a_tall_main_pane_into_a_fixed_neighbour_clamps_at_its_width_and_names_it() {
    let mut state = state(LayoutId::Tall, 2);
    // The fixed window is the main pane here: ask for much more than it can take.
    let target = rect(0, 0, 1700, 1000);
    if let Some(ratio) = state.recommend_main_pane_ratio(WindowId::new(0), target) {
        apply_command(&mut state, Command::SetMainPaneRatio(ratio)).unwrap();
    }
    assert_eq!(frame_of(&state, 0).width(), FIXED);
    assert_eq!(
        state.resize_clamp(WindowId::new(0), target),
        Some(WindowId::new(0))
    );
}

#[test]
fn a_drag_the_layout_reproduces_names_no_limit() {
    let state = state(LayoutId::Column, 3);
    let frame = frame_of(&state, 1);
    assert_eq!(state.resize_clamp(WindowId::new(1), frame), None);
}

#[test]
fn tall_maximum_only_keeps_configured_placements_with_and_without_gaps() {
    for count in [1, 3] {
        for gaps in [false, true] {
            let mut session = state(LayoutId::Tall, count);
            session.set_declared_minimum(WindowId::new(0), LearnedMinimum::default());
            session.set_declared_maximum(
                WindowId::new(0),
                LearnedMaximum {
                    width: 400,
                    height: 300,
                },
            );
            session.update_policy(|policy| {
                policy.window_frame_margins = tessera_core::layout::WindowFrameMargins {
                    enabled: gaps,
                    smart: false,
                    size: 5,
                }
            });
            let placements = session.placements_for_output(OUTPUT).unwrap();
            let tiles: Vec<_> = placements
                .iter()
                .map(|placement| tessera_core::layout::WindowTile {
                    window: placement.window,
                })
                .collect();
            let options = session.effective(Some(OUTPUT)).options;
            let widths: Vec<_> = tiles
                .iter()
                .map(|tile| {
                    if tile.window == WindowId::new(0) {
                        400
                    } else {
                        0
                    }
                })
                .collect();
            let heights: Vec<_> = tiles
                .iter()
                .map(|tile| {
                    if tile.window == WindowId::new(0) {
                        300
                    } else {
                        0
                    }
                })
                .collect();
            let mut request = tessera_core::layout::LayoutRequest::new(
                LayoutId::Tall,
                rect(0, 0, 2000, 1000),
                &tiles,
                &options,
            );
            request.frame_margins = session.policy.window_frame_margins;
            request.minimum_size = session.policy.window_minimum_size;
            request.smart_gaps = session.policy.smart_gaps;
            request.width_limits = session.policy.width_limits;
            request.global_visible_window_count = count as usize;
            request.ceiling_widths = &widths;
            request.ceiling_heights = &heights;
            let expected =
                tessera_core::layout::compute_layout_with_floors(request, &[], &[]).unwrap();
            assert_eq!(placements, expected, "count={count} gaps={gaps}");
        }
    }
}

#[test]
fn a_vertical_drag_does_not_name_a_neighbours_fixed_width() {
    let state = state(LayoutId::Column, 2);
    let before = frame_of(&state, 1);
    let target = rect(
        before.x(),
        before.y(),
        before.width(),
        before.height() - 200,
    );
    assert_eq!(state.resize_clamp(WindowId::new(1), target), None);
}
