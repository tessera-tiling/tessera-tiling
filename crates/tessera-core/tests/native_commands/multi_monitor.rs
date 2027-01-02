// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract unit tests for multi-monitor workspace distribution and geometry management.
//!
//! Asserts protocol-neutral behaviors:
//! (1) Independent tiling calculations across displays with different resolutions (4K + 1080p).
//! (2) Layout recalculation on both origin and destination displays when moving windows across boundaries.
//! (3) Preservation of reserved areas (panels, docks, struts) on primary monitor work area.
//! (4) Safe redistribution of active windows to remaining connected displays on monitor disconnect.
use crate::native_commands::seams::*;

use tessera_core::commands::{Command, CoreError, Effect, apply_command};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, Placement, WindowId};
use tessera_core::model::{ArrangementMode, OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;

const PRIMARY_OUTPUT: OutputId = OutputId::new(0);
const SECONDARY_OUTPUT: OutputId = OutputId::new(1);

const AREA_4K_PRIMARY: (i32, i32, u32, u32) = (0, 0, 3840, 2160);
const AREA_1080P_SECONDARY: (i32, i32, u32, u32) = (3840, 0, 1920, 1080);

use crate::native_commands::rects::rect;

fn sample_window(id: u64, output: OutputId, workspace: WorkspaceId) -> Window {
    let mut w = Window::new(WindowId::new(id), output, workspace);
    w.observed.frame = Some(rect(0, 0, 400, 300));
    w.observed.identity.instance = "test-app".into();
    w.observed.identity.class = "TestApp".into();
    w.observed.client = Rect::new(0, 0, 400, 300);
    w
}

fn assert_contained(area: Rect, placement: &Placement) {
    let frame = placement.frame;
    assert!(
        frame.x() >= area.x(),
        "frame x ({}) must be >= area x ({})",
        frame.x(),
        area.x()
    );
    assert!(
        frame.y() >= area.y(),
        "frame y ({}) must be >= area y ({})",
        frame.y(),
        area.y()
    );
    assert!(
        i64::from(frame.x()) + i64::from(frame.width())
            <= i64::from(area.x()) + i64::from(area.width()),
        "frame right ({}) must be <= area right ({})",
        i64::from(frame.x()) + i64::from(frame.width()),
        i64::from(area.x()) + i64::from(area.width())
    );
    assert!(
        i64::from(frame.y()) + i64::from(frame.height())
            <= i64::from(area.y()) + i64::from(area.height()),
        "frame bottom ({}) must be <= area bottom ({})",
        i64::from(frame.y()) + i64::from(frame.height()),
        i64::from(area.y()) + i64::from(area.height())
    );
}

fn assert_non_overlapping(placements: &[Placement]) {
    for i in 0..placements.len() {
        for j in (i + 1)..placements.len() {
            let intersection = placements[i].frame.intersection(placements[j].frame);
            assert_eq!(
                intersection,
                None,
                "placements {} and {} overlap at {:?}",
                placements[i].window.raw(),
                placements[j].window.raw(),
                intersection
            );
        }
    }
}

fn setup_dual_monitor_4k_and_1080p() -> Session {
    let mut state = Session::default();
    state.set_work_area(
        PRIMARY_OUTPUT,
        rect(
            AREA_4K_PRIMARY.0,
            AREA_4K_PRIMARY.1,
            AREA_4K_PRIMARY.2,
            AREA_4K_PRIMARY.3,
        ),
    );
    state.set_work_area(
        SECONDARY_OUTPUT,
        rect(
            AREA_1080P_SECONDARY.0,
            AREA_1080P_SECONDARY.1,
            AREA_1080P_SECONDARY.2,
            AREA_1080P_SECONDARY.3,
        ),
    );
    state
}

// ============================================================================
// (1) Different resolutions (4K primary + 1080p secondary) calculate tiling independently
// ============================================================================

#[test]
fn displays_with_different_resolutions_calculate_tiling_independently() {
    let mut state = setup_dual_monitor_4k_and_1080p();
    let ws = WorkspaceId::new(0);

    // 2 windows on 4K primary, 2 windows on 1080p secondary.
    state.windows = [
        sample_window(1, PRIMARY_OUTPUT, ws),
        sample_window(2, PRIMARY_OUTPUT, ws),
        sample_window(3, SECONDARY_OUTPUT, ws),
        sample_window(4, SECONDARY_OUTPUT, ws),
    ]
    .into_iter()
    .map(|w| (w.id(), w))
    .collect();

    let p_area = rect(
        AREA_4K_PRIMARY.0,
        AREA_4K_PRIMARY.1,
        AREA_4K_PRIMARY.2,
        AREA_4K_PRIMARY.3,
    );
    let s_area = rect(
        AREA_1080P_SECONDARY.0,
        AREA_1080P_SECONDARY.1,
        AREA_1080P_SECONDARY.2,
        AREA_1080P_SECONDARY.3,
    );

    // Compute placements for both displays.
    let p_placements = state
        .placements_for_output(PRIMARY_OUTPUT)
        .expect("primary placements");
    let s_placements = state
        .placements_for_output(SECONDARY_OUTPUT)
        .expect("secondary placements");

    assert_eq!(p_placements.len(), 2);
    assert_eq!(s_placements.len(), 2);

    // Verify containment and non-overlap.
    for p in &p_placements {
        assert_contained(p_area, p);
    }
    assert_non_overlapping(&p_placements);

    for s in &s_placements {
        assert_contained(s_area, s);
    }
    assert_non_overlapping(&s_placements);

    // Exact geometry in default Tall layout (50/50 split):
    // 4K Primary: width 3840 -> main 1920, stack 1920, full height 2160.
    assert_eq!(p_placements[0].window, WindowId::new(1));
    assert_eq!(p_placements[0].frame, rect(0, 0, 1920, 2160));
    assert_eq!(p_placements[1].window, WindowId::new(2));
    assert_eq!(p_placements[1].frame, rect(1920, 0, 1920, 2160));

    // 1080p Secondary: origin x=3840, width 1920 -> main 960, stack 960, full height 1080.
    assert_eq!(s_placements[0].window, WindowId::new(3));
    assert_eq!(s_placements[0].frame, rect(3840, 0, 960, 1080));
    assert_eq!(s_placements[1].window, WindowId::new(4));
    assert_eq!(s_placements[1].frame, rect(4800, 0, 960, 1080));

    // Assert independence with IndependentPerOutput arrangement:
    // Primary keeps Tall, Secondary switches to Wide (horizontal split).
    state.update_policy(|policy| policy.arrangement = ArrangementMode::IndependentPerOutput);
    state.set_output_layout(PRIMARY_OUTPUT, LayoutId::Tall);
    state.set_output_layout(SECONDARY_OUTPUT, LayoutId::Wide);

    let p_placements_ind = state
        .placements_for_output(PRIMARY_OUTPUT)
        .expect("independent primary");
    let s_placements_ind = state
        .placements_for_output(SECONDARY_OUTPUT)
        .expect("independent secondary");

    // Primary remains split vertically at x=1920 (Tall).
    assert_eq!(p_placements_ind[0].frame, rect(0, 0, 1920, 2160));
    assert_eq!(p_placements_ind[1].frame, rect(1920, 0, 1920, 2160));

    // Secondary is now split horizontally at y=540 (Wide).
    assert_eq!(s_placements_ind[0].frame, rect(3840, 0, 1920, 540));
    assert_eq!(s_placements_ind[1].frame, rect(3840, 540, 1920, 540));
}

// ============================================================================
// (2) Moving a window across monitor boundaries recalculates layout on both origin and destination
// ============================================================================

#[test]
fn moving_window_across_monitor_boundaries_recalculates_both_displays() {
    let mut state = setup_dual_monitor_4k_and_1080p();
    let ws = WorkspaceId::new(0);

    // Initial distribution: 2 windows on Primary, 1 window on Secondary.
    state.windows = [
        sample_window(1, PRIMARY_OUTPUT, ws),
        sample_window(2, PRIMARY_OUTPUT, ws),
        sample_window(3, SECONDARY_OUTPUT, ws),
    ]
    .into_iter()
    .map(|w| (w.id(), w))
    .collect();
    state
        .record_focus(Some(WindowId::new(2)))
        .expect("focus a known window");

    let initial_p = state.placements_for_output(PRIMARY_OUTPUT).unwrap();
    let initial_s = state.placements_for_output(SECONDARY_OUTPUT).unwrap();

    assert_eq!(initial_p.len(), 2);
    assert_eq!(initial_s.len(), 1);
    // On secondary, single window takes full 1080p work area.
    assert_eq!(initial_s[0].frame, rect(3840, 0, 1920, 1080));

    // Action 1: Move window 2 across boundary to Secondary.
    state
        .move_window_to_output(
            WindowId::new(2),
            SECONDARY_OUTPUT,
            tessera_core::observed::MoveOrigin::User,
        )
        .expect("move window to secondary output");

    let updated_p = state.placements_for_output(PRIMARY_OUTPUT).unwrap();
    let updated_s = state.placements_for_output(SECONDARY_OUTPUT).unwrap();

    // Origin (Primary) recalculates: Window 1 now expands to occupy full 4K work area.
    assert_eq!(updated_p.len(), 1);
    assert_eq!(updated_p[0].window, WindowId::new(1));
    assert_eq!(updated_p[0].frame, rect(0, 0, 3840, 2160));

    // Destination (Secondary) recalculates: Window 3 (main) and Window 2 (secondary) share 1080p area.
    assert_eq!(updated_s.len(), 2);
    assert_eq!(updated_s[0].window, WindowId::new(3));
    assert_eq!(updated_s[0].frame, rect(3840, 0, 960, 1080));
    assert_eq!(updated_s[1].window, WindowId::new(2));
    assert_eq!(updated_s[1].frame, rect(4800, 0, 960, 1080));

    // Action 2: Move window 2 back to Primary via MoveWindowToScreen command.
    state
        .record_focus(Some(WindowId::new(2)))
        .expect("focus a known window");
    let effects = apply_command(
        &mut state,
        Command::MoveWindowToOutput {
            window: WindowId::new(2),
            output: PRIMARY_OUTPUT,
        },
    )
    .expect("command move window back")
    .effects;

    // Both outputs receive independently recomputed placements.
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::ApplyFrames {
            output: PRIMARY_OUTPUT,
            ..
        }
    )));
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::ApplyFrames {
            output: SECONDARY_OUTPUT,
            ..
        }
    )));

    let final_p = state.placements_for_output(PRIMARY_OUTPUT).unwrap();
    let final_s = state.placements_for_output(SECONDARY_OUTPUT).unwrap();

    // Primary re-splits into 2 windows.
    assert_eq!(final_p.len(), 2);
    assert_eq!(final_p[0].window, WindowId::new(1));
    assert_eq!(final_p[1].window, WindowId::new(2));

    // Secondary re-expands to full screen with single remaining window.
    assert_eq!(final_s.len(), 1);
    assert_eq!(final_s[0].window, WindowId::new(3));
    assert_eq!(final_s[0].frame, rect(3840, 0, 1920, 1080));
}

// ============================================================================
// (3) Primary monitor designation preserves panel and dock reserved areas
// ============================================================================

#[test]
fn primary_monitor_designation_preserves_panel_and_dock_reserved_areas() {
    let mut state = Session::default();
    let ws = WorkspaceId::new(0);

    // Primary display (4K: 3840x2160):
    // System bar on top: height 36.
    // Dock on left: width 72.
    // Dock on bottom: height 48.
    // Effective work area: x = 72, y = 36, width = 3840 - 72 = 3768, height = 2160 - 36 - 48 = 2076.
    let primary_work_area = rect(72, 36, 3768, 2076);
    state.set_work_area(PRIMARY_OUTPUT, primary_work_area);

    // Secondary display (1080p: 1920x1080 at x=3840):
    // Clean secondary monitor without system panels or dock.
    let secondary_work_area = rect(3840, 0, 1920, 1080);
    state.set_work_area(SECONDARY_OUTPUT, secondary_work_area);

    state.windows = [
        sample_window(1, PRIMARY_OUTPUT, ws),
        sample_window(2, PRIMARY_OUTPUT, ws),
        sample_window(3, PRIMARY_OUTPUT, ws),
        sample_window(4, SECONDARY_OUTPUT, ws),
        sample_window(5, SECONDARY_OUTPUT, ws),
    ]
    .into_iter()
    .map(|w| (w.id(), w))
    .collect();

    let p_placements = state
        .placements_for_output(PRIMARY_OUTPUT)
        .expect("primary placements");
    let s_placements = state
        .placements_for_output(SECONDARY_OUTPUT)
        .expect("secondary placements");

    assert_eq!(p_placements.len(), 3);
    assert_eq!(s_placements.len(), 2);

    // Strict validation: every window on Primary preserves panel and dock reserved areas.
    for p in &p_placements {
        assert_contained(primary_work_area, p);
        assert!(
            p.frame.x() >= 72,
            "window frame x ({}) encroaches on left dock (0..72)",
            p.frame.x()
        );
        assert!(
            p.frame.y() >= 36,
            "window frame y ({}) encroaches on top system bar (0..36)",
            p.frame.y()
        );
        assert!(
            p.frame.x() + p.frame.width() as i32 <= 3840,
            "window frame extends beyond right screen edge"
        );
        assert!(
            p.frame.y() + p.frame.height() as i32 <= 2160 - 48,
            "window frame encroaches on bottom dock (2112..2160)"
        );
    }
    assert_non_overlapping(&p_placements);

    // Secondary display windows are unconstrained by primary's reserved areas.
    for s in &s_placements {
        assert_contained(secondary_work_area, s);
    }
    assert_non_overlapping(&s_placements);
}

// ============================================================================
// (4) Monitor disconnect redistributes active windows to remaining displays safely
// ============================================================================

#[test]
fn monitor_disconnect_redistributes_active_windows_safely() {
    let mut state = setup_dual_monitor_4k_and_1080p();
    let ws = WorkspaceId::new(0);

    // Distribution: Window 1 on Primary, Windows 2 and 3 on Secondary.
    state.windows = [
        sample_window(1, PRIMARY_OUTPUT, ws),
        sample_window(2, SECONDARY_OUTPUT, ws),
        sample_window(3, SECONDARY_OUTPUT, ws),
    ]
    .into_iter()
    .map(|w| (w.id(), w))
    .collect();
    state
        .record_focus(Some(WindowId::new(2)))
        .expect("focus a known window");

    // Both outputs initially valid.
    assert_eq!(
        state.ordered_outputs(),
        vec![PRIMARY_OUTPUT, SECONDARY_OUTPUT]
    );
    assert_eq!(
        state.placements_for_output(PRIMARY_OUTPUT).unwrap().len(),
        1
    );
    assert_eq!(
        state.placements_for_output(SECONDARY_OUTPUT).unwrap().len(),
        2
    );

    // Simulate monitor disconnect: Secondary monitor is unplugged.
    state.remove_output_geometry(SECONDARY_OUTPUT);

    // Inquiring placements for disconnected monitor safely returns UnknownOutput.
    let disconnected_query = state.placements_for_output(SECONDARY_OUTPUT);
    assert_eq!(
        disconnected_query.unwrap_err(),
        CoreError::UnknownOutput(SECONDARY_OUTPUT)
    );

    // The disconnected output is rejected by the real command and model APIs.
    assert_eq!(
        apply_command(
            &mut state,
            Command::SelectScope(tessera_core::model::TilingScope::Output(SECONDARY_OUTPUT))
        )
        .unwrap_err(),
        CoreError::UnknownOutput(SECONDARY_OUTPUT)
    );
    assert_eq!(
        state
            .move_window_to_output(
                WindowId::new(1),
                SECONDARY_OUTPUT,
                tessera_core::observed::MoveOrigin::User
            )
            .unwrap_err(),
        CoreError::UnknownOutput(SECONDARY_OUTPUT)
    );

    let remaining = state.ordered_outputs();
    assert_eq!(remaining, vec![PRIMARY_OUTPUT]);
    let fallback = remaining[0];

    // Redistribute the stranded windows through the model API.
    for id in [2, 3] {
        state
            .move_window_to_output(
                WindowId::new(id),
                fallback,
                tessera_core::observed::MoveOrigin::User,
            )
            .expect("move stranded window to remaining output");
    }

    // Placements on the remaining display.
    let consolidated = state
        .placements_for_output(PRIMARY_OUTPUT)
        .expect("consolidated placements on primary");

    // All 3 windows now live on the primary display.
    assert_eq!(consolidated.len(), 3);
    assert_eq!(consolidated[0].window, WindowId::new(1));
    assert_eq!(consolidated[1].window, WindowId::new(2));
    assert_eq!(consolidated[2].window, WindowId::new(3));

    let p_area = rect(
        AREA_4K_PRIMARY.0,
        AREA_4K_PRIMARY.1,
        AREA_4K_PRIMARY.2,
        AREA_4K_PRIMARY.3,
    );
    for p in &consolidated {
        assert_contained(p_area, p);
    }
    assert_non_overlapping(&consolidated);

    // try_tile_outputs covers only the remaining output.
    let all_outputs = state.try_tile_outputs().expect("try_tile_outputs succeeds");
    assert_eq!(all_outputs.len(), 1);
    assert_eq!(all_outputs[0].0, PRIMARY_OUTPUT);
    assert_eq!(all_outputs[0].1.len(), 3);
}
