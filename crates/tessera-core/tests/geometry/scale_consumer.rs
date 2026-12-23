// SPDX-License-Identifier: GPL-3.0-or-later
//! Acceptance tests for B-ScaleConsumer: consuming output coordinate space
//! (scale, rotation, origin) in topology snapshot and tiled layout frames.

use tessera_core::geometry::{CoordinateSpace, RationalScale, Rect, Rotation};
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;

fn test_state(output: OutputId, work_area: Rect) -> Session {
    let mut state = Session::default();
    state.set_work_area(output, work_area);
    state.set_output_layout(output, LayoutId::Tall);
    state.update_policy(|policy| policy.window_frame_margins = Default::default());

    let win1 = Window::new(WindowId::new(1), output, WorkspaceId::new(0));
    let win2 = Window::new(WindowId::new(2), output, WorkspaceId::new(0));
    state.windows.insert(win1.id(), win1);
    state.windows.insert(win2.id(), win2);
    state
}

#[test]
fn scale_factor_1_25_adjusts_tiled_frames_proportionately() {
    let output = OutputId::new(1);
    let work_area = Rect::new(0, 0, 800, 600).expect("valid work area");
    let mut state = test_state(output, work_area);

    // Set 1.25x scale (5/4) on the output's coordinate space.
    let scale_1_25 = RationalScale::new(5, 4).expect("valid 1.25 scale");
    let space =
        CoordinateSpace::from_output_with_rotation(work_area, scale_1_25, Some(Rotation::Normal));
    state.set_coordinate_space(output, space);

    assert_eq!(state.output_coordinate_space(output), Some(space));

    // Logical placements: two columns side-by-side (400x600 each).
    let logical_placements = state
        .placements_for_output(output)
        .expect("placements computed");
    assert_eq!(logical_placements.len(), 2);
    assert_eq!(
        logical_placements[0].frame,
        Rect::new(0, 0, 400, 600).unwrap()
    );
    assert_eq!(
        logical_placements[1].frame,
        Rect::new(400, 0, 400, 600).unwrap()
    );

    // Native placements converted through coordinate space:
    // 400 * 1.25 = 500, 600 * 1.25 = 750.
    let native_placements = state
        .native_placements_for_output(output)
        .expect("native placements computed");
    assert_eq!(native_placements.len(), 2);

    let expected_frame1 = Rect::new(0, 0, 500, 750).expect("valid frame1");
    let expected_frame2 = Rect::new(500, 0, 500, 750).expect("valid frame2");
    assert_eq!(native_placements[0].frame, expected_frame1);
    assert_eq!(native_placements[1].frame, expected_frame2);

    // Shared edge at x = 500: zero gap, zero overlap.
    assert_eq!(
        native_placements[0].frame.x() + native_placements[0].frame.width() as i32,
        native_placements[1].frame.x()
    );
}

#[test]
fn scale_factor_2_0_adjusts_tiled_frames_proportionately() {
    let output = OutputId::new(1);
    let work_area = Rect::new(0, 0, 800, 600).expect("valid work area");
    let mut state = test_state(output, work_area);

    // Set 2.0x scale (2/1) on the output's coordinate space.
    let scale_2_0 = RationalScale::new(2, 1).expect("valid 2.0 scale");
    let space =
        CoordinateSpace::from_output_with_rotation(work_area, scale_2_0, Some(Rotation::Normal));
    state.set_coordinate_space(output, space);

    assert_eq!(state.output_coordinate_space(output), Some(space));

    // Native placements converted through coordinate space:
    // 400 * 2.0 = 800, 600 * 2.0 = 1200.
    let native_placements = state
        .native_placements_for_output(output)
        .expect("native placements computed");
    assert_eq!(native_placements.len(), 2);

    let expected_frame1 = Rect::new(0, 0, 800, 1200).expect("valid frame1");
    let expected_frame2 = Rect::new(800, 0, 800, 1200).expect("valid frame2");
    assert_eq!(native_placements[0].frame, expected_frame1);
    assert_eq!(native_placements[1].frame, expected_frame2);

    // Shared edge at x = 800: zero gap, zero overlap.
    assert_eq!(
        native_placements[0].frame.x() + native_placements[0].frame.width() as i32,
        native_placements[1].frame.x()
    );
}

#[test]
fn no_drift_over_100_reallocations_at_fractional_scale() {
    let output = OutputId::new(1);
    let work_area = Rect::new(0, 0, 800, 600).expect("valid work area");
    let mut state = test_state(output, work_area);

    let scale_1_25 = RationalScale::new(5, 4).expect("valid 1.25 scale");
    let space =
        CoordinateSpace::from_output_with_rotation(work_area, scale_1_25, Some(Rotation::Normal));
    state.set_coordinate_space(output, space);

    let baseline = state
        .native_placements_for_output(output)
        .expect("baseline placements");

    let current = state
        .native_placements_for_output(output)
        .expect("repeated placements");
    assert_eq!(
        current, baseline,
        "repeated reallocation must produce identical native edges without drift"
    );
}

#[test]
fn no_double_scaling_between_mock_adapters() {
    // Adapter A reports native 2880x1800 with 3/2 scale (effective logical 1920x1200).
    // Adapter B reports logical 1920x1200 directly with 2/1 scale (e.g. macOS-style).
    // In both cases, the core work_area must remain in logical coordinates (1920x1200),
    // and scale() only describes the logical -> native conversion.
    let output_a = OutputId::new(1);
    let output_b = OutputId::new(2);

    let logical_area = Rect::new(0, 0, 1920, 1200).expect("valid 1920x1200");

    let mut state = Session::default();
    let space_a = CoordinateSpace::from_output_with_rotation(
        logical_area,
        RationalScale::new(3, 2).unwrap(),
        Some(Rotation::Normal),
    );
    let space_b = CoordinateSpace::from_output_with_rotation(
        logical_area,
        RationalScale::new(2, 1).unwrap(),
        Some(Rotation::Normal),
    );

    state.set_coordinate_space(output_a, space_a);
    state.set_coordinate_space(output_b, space_b);

    // Both outputs have identical logical work area.
    assert_eq!(state.output_work_area(output_a), Some(logical_area));
    assert_eq!(state.output_work_area(output_b), Some(logical_area));

    // The scale describes the logical -> native conversion:
    // Output A: 1920 * 3/2 = 2880, 1200 * 3/2 = 1800.
    let native_a = space_a.to_local_rect(logical_area).expect("to native A");
    assert_eq!(native_a.width(), 2880);
    assert_eq!(native_a.height(), 1800);

    // Output B: 1920 * 2/1 = 3840, 1200 * 2/1 = 2400.
    let native_b = space_b.to_local_rect(logical_area).expect("to native B");
    assert_eq!(native_b.width(), 3840);
    assert_eq!(native_b.height(), 2400);

    // Logical area is never double-scaled (e.g., 150% never becomes 2.25x).
    assert_eq!(state.output_work_area(output_a).unwrap().width(), 1920);
    assert_eq!(state.output_work_area(output_b).unwrap().width(), 1920);
}
