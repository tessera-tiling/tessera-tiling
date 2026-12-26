// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests verifying:
//! 1. Multi-output WorkArea isolation across heterogeneous monitors (distinct origins,
//!    dimensions, scale factors, and panel/dock insets) producing non-overlapping
//!    frames strictly inside each output's usable rect.
//! 2. Per-(OutputId, WorkspaceId) layout independence (mutating layout kind, master ratio,
//!    gap/margins, or window order on (Output 1, Workspace A) leaves (Output 2, Workspace A)
//!    and (Output 1, Workspace B) untouched).
//! 3. Overflow policy is owned by `tessera-app` and tested there.

use crate::layout::windows::window_on;

use crate::layout::seams::*;

use crate::layout::commands_support::apply_and_confirm as apply_command;
use tessera_core::commands::Command;
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, LayoutRequest, Placement, WindowFrameMargins, WindowId,
    WindowMinimumSize, WindowTile, compute_layout_with_floors,
};
use tessera_core::model::{ArrangementMode, OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;

use crate::layout::rects::rect;

fn app_window(id: u64, output: OutputId, workspace: WorkspaceId) -> Window {
    let mut w = window_on(id, output, workspace);
    w.observed.identity.instance = format!("app-{id}").into();
    w.observed.identity.class = format!("AppClass{id}").into();
    w.observed.client = Rect::new(0, 0, 400, 300);
    w
}

fn window_tile(id: u64) -> WindowTile {
    WindowTile {
        window: WindowId::new(id),
    }
}

fn assert_contained_and_non_overlapping(usable_area: Rect, placements: &[Placement]) {
    for (i, p) in placements.iter().enumerate() {
        assert!(
            usable_area.contains_rect(p.frame),
            "frame {:?} must be strictly inside usable area {:?}",
            p.frame,
            usable_area
        );

        for other in &placements[i + 1..] {
            assert!(
                p.frame.intersection(other.frame).is_none(),
                "frames {:?} and {:?} must not overlap",
                p.frame,
                other.frame
            );
        }
    }
}

// ============================================================================
// 1. Multi-output WorkArea isolation across heterogeneous monitors
// ============================================================================

#[test]
fn multi_output_work_area_isolation_heterogeneous_monitors() {
    let mut state = Session::default();

    // Monitor 1: Primary 4K HiDPI display at origin (0, 0)
    // Full: 3840x2160. Dock at top (height 64), panel on left (width 80).
    // Usable area: (80, 64, 3760, 2096).
    let out1 = OutputId::new(1);
    let full1 = rect(0, 0, 3840, 2160);
    let dock_inset1 = Insets {
        top: 64,
        right: 0,
        bottom: 0,
        left: 80,
    };
    let usable1 = full1.inset(dock_inset1).expect("valid usable area 1");
    state.set_work_area(out1, usable1);

    // Monitor 2: Secondary QHD landscape to the right of Monitor 1 at (3840, 0)
    // Full: 2560x1440. Taskbar at bottom (height 48).
    // Usable area: (3840, 0, 2560, 1392).
    let out2 = OutputId::new(2);
    let full2 = rect(3840, 0, 2560, 1440);
    let dock_inset2 = Insets {
        top: 0,
        right: 0,
        bottom: 48,
        left: 0,
    };
    let usable2 = full2.inset(dock_inset2).expect("valid usable area 2");
    state.set_work_area(out2, usable2);

    // Monitor 3: Portrait FHD monitor positioned to the left (negative X coordinates)
    // Full: (-1080, 0, 1080, 1920). Top bar (height 32), bottom dock (height 40).
    // Usable area: (-1080, 32, 1080, 1848).
    let out3 = OutputId::new(3);
    let full3 = rect(-1080, 0, 1080, 1920);
    let dock_inset3 = Insets {
        top: 32,
        right: 0,
        bottom: 40,
        left: 0,
    };
    let usable3 = full3.inset(dock_inset3).expect("valid usable area 3");
    state.set_work_area(out3, usable3);

    // Seed multiple windows across the 3 heterogeneous outputs on workspace 0
    let ws0 = WorkspaceId::new(0);
    state.windows = [
        // Output 1: 3 windows
        app_window(101, out1, ws0),
        app_window(102, out1, ws0),
        app_window(103, out1, ws0),
        // Output 2: 2 windows
        app_window(201, out2, ws0),
        app_window(202, out2, ws0),
        // Output 3: 4 windows
        app_window(301, out3, ws0),
        app_window(302, out3, ws0),
        app_window(303, out3, ws0),
        app_window(304, out3, ws0),
    ]
    .into_iter()
    .map(|w| (w.id(), w))
    .collect();

    let p1 = state
        .placements_for_output(out1)
        .expect("placements for out1");
    let p2 = state
        .placements_for_output(out2)
        .expect("placements for out2");
    let p3 = state
        .placements_for_output(out3)
        .expect("placements for out3");

    assert_eq!(p1.len(), 3);
    assert_eq!(p2.len(), 2);
    assert_eq!(p3.len(), 4);

    // Verify each output's placements strictly lie inside its usable rect
    assert_contained_and_non_overlapping(usable1, &p1);
    assert_contained_and_non_overlapping(usable2, &p2);
    assert_contained_and_non_overlapping(usable3, &p3);

    // Inset exclusion verification: verify no placement touches the panel/dock inset regions
    let top_dock_out1 = rect(0, 0, 3840, 64);
    let left_panel_out1 = rect(0, 0, 80, 2160);
    for p in &p1 {
        assert!(
            p.frame.intersection(top_dock_out1).is_none(),
            "out1 window {:?} overlaps top dock",
            p.window
        );
        assert!(
            p.frame.intersection(left_panel_out1).is_none(),
            "out1 window {:?} overlaps left panel",
            p.window
        );
    }

    let bottom_dock_out2 = rect(3840, 1392, 2560, 48);
    for p in &p2 {
        assert!(
            p.frame.intersection(bottom_dock_out2).is_none(),
            "out2 window {:?} overlaps bottom taskbar",
            p.window
        );
    }

    let top_bar_out3 = rect(-1080, 0, 1080, 32);
    let bottom_dock_out3 = rect(-1080, 1880, 1080, 40);
    for p in &p3 {
        assert!(
            p.frame.intersection(top_bar_out3).is_none(),
            "out3 window {:?} overlaps top bar",
            p.window
        );
        assert!(
            p.frame.intersection(bottom_dock_out3).is_none(),
            "out3 window {:?} overlaps bottom dock",
            p.window
        );
    }

    // Cross-output non-overlap invariant: placements on different outputs never intersect
    let all_placements = [p1, p2, p3].concat();
    for i in 0..all_placements.len() {
        for j in (i + 1)..all_placements.len() {
            assert!(
                all_placements[i]
                    .frame
                    .intersection(all_placements[j].frame)
                    .is_none(),
                "cross-output frames {:?} and {:?} must never intersect",
                all_placements[i].frame,
                all_placements[j].frame
            );
        }
    }
}

// ============================================================================
// 2. Per-(OutputId, WorkspaceId) layout independence
// ============================================================================

#[test]
fn per_output_workspace_layout_independence() {
    let mut state = Session::default();
    let out1 = OutputId::new(1);
    let out2 = OutputId::new(2);
    let ws_a = WorkspaceId::new(0);
    let ws_b = WorkspaceId::new(1);

    state.workspaces = (0..2)
        .map(|i| tessera_core::observed::Workspace {
            id: WorkspaceId::new(i),
            name: format!("{}", i + 1),
        })
        .collect();
    state.count_known = true;
    let area1 = rect(0, 0, 1920, 1080);
    let area2 = rect(1920, 0, 1920, 1080);
    state.set_work_area(out1, area1);
    state.set_work_area(out2, area2);

    // Independent layouts per output enabled
    state.update_policy(|policy| policy.arrangement = ArrangementMode::IndependentPerOutput);

    // Populate windows:
    // (out1, ws_a): windows 11, 12, 13
    // (out2, ws_a): windows 21, 22
    // (out1, ws_b): windows 31, 32
    // (out2, ws_b): window 41
    state.windows = [
        app_window(11, out1, ws_a),
        app_window(12, out1, ws_a),
        app_window(13, out1, ws_a),
        app_window(21, out2, ws_a),
        app_window(22, out2, ws_a),
        app_window(31, out1, ws_b),
        app_window(32, out1, ws_b),
        app_window(41, out2, ws_b),
    ]
    .into_iter()
    .map(|w| (w.id(), w))
    .collect();
    state
        .record_focus(Some(WindowId::new(11)))
        .expect("focus a known window");

    // Baseline configuration:
    // (out1, ws_a) starts at Tall, ratio 0.5, margins 0
    state.set_output_layout(out1, LayoutId::Tall);
    state.set_output_options(
        out1,
        LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 0.5,
            margins: Insets::default(),
        },
    );

    // (out2, ws_a) starts at Column, ratio 0.5, margins 10
    state.set_output_layout(out2, LayoutId::Column);
    let initial_out2_opts = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets {
            top: 10,
            right: 10,
            bottom: 10,
            left: 10,
        },
    };
    state.set_output_options(out2, initial_out2_opts);

    // Capture baseline placements on (out2, ws_a)
    let baseline_p_out2_wsa = state
        .placements_for_output(out2)
        .expect("placements out2 ws_a");
    assert_eq!(baseline_p_out2_wsa.len(), 2);

    // Switch to Workspace B and set its layouts
    apply_command(&mut state, Command::SelectWorkspace(ws_b)).expect("select ws_b");
    state.set_output_layout(out1, LayoutId::Grid);
    let initial_out1_wsb_opts = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets {
            top: 20,
            right: 20,
            bottom: 20,
            left: 20,
        },
    };
    state.set_output_options(out1, initial_out1_wsb_opts);

    // Capture baseline placements on (out1, ws_b)
    let baseline_p_out1_wsb = state
        .placements_for_output(out1)
        .expect("placements out1 ws_b");
    assert_eq!(baseline_p_out1_wsb.len(), 2);

    // Switch back to Workspace A
    apply_command(&mut state, Command::SelectWorkspace(ws_a)).expect("select ws_a");
    state
        .record_focus(Some(WindowId::new(11)))
        .expect("focus a known window");

    // Mutate (out1, ws_a):
    // 1. Change layout kind to TwoPane
    state.set_output_layout(out1, LayoutId::TwoPane);
    // 2. Change master ratio to 0.70
    // 3. Change gap/margins to 15
    state.set_output_options(
        out1,
        LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 0.70,
            margins: Insets {
                top: 15,
                right: 15,
                bottom: 15,
                left: 15,
            },
        },
    );
    // 4. Mutate window order on (out1, ws_a): swap window 11 and window 12
    apply_command(
        &mut state,
        Command::SwapWindows {
            left: WindowId::new(11),
            right: WindowId::new(12),
        },
    )
    .expect("swap window order on out1 ws_a");

    // Verify (out1, ws_a) reflected the mutations:
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(out1))].layout(),
        LayoutId::TwoPane
    );
    assert!(
        (state.layouts()[&state.layout_slot(Some(out1))]
            .options
            .main_pane_ratio
            - 0.70)
            .abs()
            < 1e-6
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(out1))]
            .options
            .margins
            .top,
        15
    );
    let p_out1_wsa = state
        .placements_for_output(out1)
        .expect("placements out1 ws_a after mutation");
    assert_eq!(p_out1_wsa[0].window, WindowId::new(12));
    assert_eq!(p_out1_wsa[1].window, WindowId::new(11));

    // ASSERTION 1: (out2, ws_a) remained completely untouched
    let current_out2_layout = state.layouts()[&state.layout_slot(Some(out2))].clone();
    assert_eq!(current_out2_layout.layout(), LayoutId::Column);
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(out2))].options,
        initial_out2_opts
    );
    let current_p_out2_wsa = state
        .placements_for_output(out2)
        .expect("placements out2 ws_a after out1 mutation");
    assert_eq!(
        current_p_out2_wsa, baseline_p_out2_wsa,
        "(out2, ws_a) placements must remain byte-for-byte identical"
    );

    // Switch to Workspace B
    apply_command(&mut state, Command::SelectWorkspace(ws_b)).expect("select ws_b");

    // ASSERTION 2: (out1, ws_b) remained completely untouched
    let current_out1_wsb_layout = state.layouts()[&state.layout_slot(Some(out1))].clone();
    assert_eq!(current_out1_wsb_layout.layout(), LayoutId::Grid);
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(out1))].options,
        initial_out1_wsb_opts
    );
    let current_p_out1_wsb = state
        .placements_for_output(out1)
        .expect("placements out1 ws_b after out1 ws_a mutation");
    assert_eq!(
        current_p_out1_wsb, baseline_p_out1_wsb,
        "(out1, ws_b) placements must remain byte-for-byte identical"
    );
}

// Direct layout engine test for extreme window counts under minimum tile constraints
#[test]
fn layout_engine_overflow_bounds_and_error_handling() {
    let area = rect(0, 0, 800, 600);
    let min_size = WindowMinimumSize {
        width: 100,
        height: 100,
    };

    // Sweep window counts 1..=100
    for count in 1..=100usize {
        let tiles: Vec<WindowTile> = (1..=count as u64).map(window_tile).collect();
        let options = LayoutOptions::default();

        let req = LayoutRequest {
            width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
            width_limits: tessera_core::layout::WidthLimits::DEFAULT,
            layout: LayoutId::Tall,
            area,
            windows: &tiles,
            options: &options,
            frame_margins: WindowFrameMargins::default(),
            global_visible_window_count: count,
            minimum_size: min_size,
            smart_gaps: Default::default(),
            zoomed: false,
            ceiling_widths: &[],
            ceiling_heights: &[],
        };

        let result = compute_layout_with_floors(req, &[], &[]);
        match result {
            Ok(placements) => {
                for p in &placements {
                    assert!(
                        area.contains_rect(p.frame),
                        "frame {:?} must remain strictly inside area {:?}",
                        p.frame,
                        area
                    );
                }
            }
            Err(e) => {
                // Must return a typed error, never panic or return degenerate values
                assert!(
                    matches!(
                        e,
                        LayoutError::DegenerateGeometry | LayoutError::FloorsExceedArea
                    ),
                    "unexpected error variant: {e:?}"
                );
            }
        }
    }
}
