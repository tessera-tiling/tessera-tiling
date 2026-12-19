// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutId, LayoutOptions, Placement, WindowId, WindowTile, compute_layout,
};
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;

#[derive(Clone, Debug, PartialEq)]
struct State {
    layout: LayoutId,
    area: Rect,
    windows: Vec<WindowTile>,
    options: LayoutOptions,
}

use super::layout_fixtures::tiles_of;
use crate::native_layout::rects::rect;

fn calculate(state: &State) -> Vec<Placement> {
    compute_layout(state.layout, state.area, &state.windows, &state.options)
        .expect("layout computation should succeed")
}

fn window_snapshot(id: u64, output: OutputId) -> Window {
    let mut w = Window::new(WindowId::new(id), output, WorkspaceId::new(0));
    w.observed.client = Rect::new(0, 0, 400, 300);
    w
}

fn assert_placements_bit_identical(p1: &[Placement], p2: &[Placement]) {
    assert_eq!(p1.len(), p2.len(), "vector lengths must match exactly");
    for (i, (a, b)) in p1.iter().zip(p2.iter()).enumerate() {
        assert_eq!(a.window, b.window, "window IDs must match at index {i}");
        assert_eq!(
            a.window.raw(),
            b.window.raw(),
            "window ID raw u64 must match bit-for-bit at index {i}"
        );
        assert_eq!(a.frame, b.frame, "frame must match at index {i}");
        assert_eq!(
            a.frame.x(),
            b.frame.x(),
            "frame x must match bit-for-bit at index {i}"
        );
        assert_eq!(
            a.frame.y(),
            b.frame.y(),
            "frame y must match bit-for-bit at index {i}"
        );
        assert_eq!(
            a.frame.width(),
            b.frame.width(),
            "frame width must match bit-for-bit at index {i}"
        );
        assert_eq!(
            a.frame.height(),
            b.frame.height(),
            "frame height must match bit-for-bit at index {i}"
        );
    }
}

#[test]
fn sequential_evaluation_yields_p1_equals_p2_across_all_supported_layouts() {
    let window_counts = [0, 1, 2, 5, 8];
    let area = rect(0, 0, 1920, 1080);
    let options = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.55,
        margins: Insets::default(),
    };

    for layout in LayoutId::ALL {
        for &count in &window_counts {
            let ids: Vec<u64> = (1..=count as u64).collect();
            let state = State {
                layout,
                area,
                windows: tiles_of(&ids),
                options,
            };

            let p1 = calculate(&state);
            let p2 = calculate(&state);

            assert_eq!(
                p1, p2,
                "sequential calculate(state) must yield P1 == P2 for layout {layout:?} with {count} windows"
            );
            assert_placements_bit_identical(&p1, &p2);
        }
    }
}

#[test]
fn cloned_state_evaluation_yields_p1_equals_p3_across_all_supported_layouts() {
    let window_counts = [0, 1, 2, 5, 8];
    let area = rect(-1280, 40, 1280, 800);
    let options = LayoutOptions {
        main_pane_count: 2,
        main_pane_ratio: 0.6,
        margins: Insets {
            top: 10,
            right: 10,
            bottom: 10,
            left: 10,
        },
    };

    for layout in LayoutId::ALL {
        for &count in &window_counts {
            let ids: Vec<u64> = (100..100 + count as u64).collect();
            let state = State {
                layout,
                area,
                windows: tiles_of(&ids),
                options,
            };

            let p1 = calculate(&state);
            let cloned_state = state.clone();
            let p3 = calculate(&cloned_state);

            assert_eq!(
                p1, p3,
                "calculate on cloned state must yield P1 == P3 for layout {layout:?} with {count} windows"
            );
            assert_placements_bit_identical(&p1, &p3);
        }
    }
}

#[test]
fn bit_for_bit_vector_lengths_window_ids_and_frame_dimensions_match() {
    let test_ids = [42, 17, 99, 1, 888];
    let test_areas = [
        rect(0, 0, 1920, 1080),
        rect(-1920, 0, 1920, 1080),
        rect(50, 50, 800, 600),
    ];

    let options = LayoutOptions::default();

    for layout in LayoutId::ALL {
        for &area in &test_areas {
            let state = State {
                layout,
                area,
                windows: tiles_of(&test_ids),
                options,
            };

            let p1 = calculate(&state);
            let p2 = calculate(&state);
            let p3 = calculate(&state.clone());

            assert_eq!(p1.len(), p2.len(), "P1 and P2 vector lengths must match");
            assert_eq!(p1.len(), p3.len(), "P1 and P3 vector lengths must match");

            if layout == LayoutId::Floating {
                assert_eq!(p1.len(), 0, "Floating layout produces 0 placements");
            } else {
                assert_eq!(
                    p1.len(),
                    test_ids.len(),
                    "Non-floating layout {layout:?} must place all windows"
                );

                for (idx, placement) in p1.iter().enumerate() {
                    assert_eq!(
                        placement.window.raw(),
                        test_ids[idx],
                        "Window ID order must be preserved exactly for {layout:?}"
                    );
                    assert_eq!(placement.window.raw(), p2[idx].window.raw());
                    assert_eq!(placement.window.raw(), p3[idx].window.raw());

                    assert_eq!(placement.frame.x(), p2[idx].frame.x());
                    assert_eq!(placement.frame.y(), p2[idx].frame.y());
                    assert_eq!(placement.frame.width(), p2[idx].frame.width());
                    assert_eq!(placement.frame.height(), p2[idx].frame.height());

                    assert_eq!(placement.frame.x(), p3[idx].frame.x());
                    assert_eq!(placement.frame.y(), p3[idx].frame.y());
                    assert_eq!(placement.frame.width(), p3[idx].frame.width());
                    assert_eq!(placement.frame.height(), p3[idx].frame.height());
                }
            }

            assert_placements_bit_identical(&p1, &p2);
            assert_placements_bit_identical(&p1, &p3);
        }
    }
}

#[test]
fn app_state_calculate_identity_across_all_supported_layouts() {
    let output = OutputId::new(1);
    let area = rect(0, 0, 2560, 1440);

    for layout in LayoutId::ALL {
        let mut state = Session::default();
        state.update_policy(|policy| policy.tiling_enabled = true);
        state.set_work_area(output, area);
        state.set_output_layout(output, layout);
        state.windows = [
            window_snapshot(10, output),
            window_snapshot(20, output),
            window_snapshot(30, output),
        ]
        .into_iter()
        .map(|w| (w.id(), w))
        .collect();

        let p1 = state
            .placements_for_output(output)
            .expect("first placements evaluation succeeds");
        let p2 = state
            .placements_for_output(output)
            .expect("second placements evaluation succeeds");
        let cloned_state = state.clone();
        let p3 = cloned_state
            .placements_for_output(output)
            .expect("cloned state placements evaluation succeeds");

        assert_eq!(
            p1, p2,
            "Session sequential evaluation must yield P1 == P2 for {layout:?}"
        );
        assert_eq!(
            p1, p3,
            "Session cloned evaluation must yield P1 == P3 for {layout:?}"
        );
        assert_placements_bit_identical(&p1, &p2);
        assert_placements_bit_identical(&p1, &p3);
    }
}

#[test]
fn all_supported_layouts_exhaustively_covered() {
    for layout in LayoutId::ALL {
        match layout {
            LayoutId::Tall
            | LayoutId::TallRight
            | LayoutId::Wide
            | LayoutId::TwoPane
            | LayoutId::TwoPaneRight
            | LayoutId::ThreeColumnLeft
            | LayoutId::MiddleWide
            | LayoutId::ThreeColumnRight
            | LayoutId::FourColumnLeft
            | LayoutId::FourColumnRight
            | LayoutId::Maximized
            | LayoutId::Column
            | LayoutId::Row
            | LayoutId::Floating
            | LayoutId::WidescreenTall
            | LayoutId::WidescreenTallRight
            | LayoutId::Bsp
            | LayoutId::Grid
            | LayoutId::Centered
            | LayoutId::AdaptiveColumns => {}
        }
    }
}
