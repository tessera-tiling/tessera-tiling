// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for temporary focus zoom, floating scratchpad drawer, and extended window rules.

use tessera_core::geometry::RationalScale;
use tessera_core::layout::WindowId;
use tessera_core::observed::{Output, Window};
use tessera_core::rules::{FloatPlacement, WindowRule};
use tessera_core::{Command, Effect, OutputId, OutputKey, Session, WorkspaceId, apply_command};

#[path = "support/rects.rs"]
mod rects;
use rects::rect;

fn setup_two_windows() -> (Session, OutputId, WindowId, WindowId) {
    let mut session = Session::default();
    let output = OutputId::new(1);
    let work_area = rect(0, 0, 1920, 1080);
    session.outputs.push(Output {
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::NotProvided,
        ),
        id: output,
        key: OutputKey::new("DP-1"),
        name: "DP-1".to_string(),
        connector: None,
        frame: Some(work_area),
        reported_work_area: Some(work_area),
        work_area_provenance: Some(tessera_core::OutputProvenance::Fresh),
        scale: Some(RationalScale::default()),
        rotation: None,
        primary: true,
        builtin: false,
    });

    let w1 = WindowId::new(10);
    let w2 = WindowId::new(20);
    apply_command(
        &mut session,
        Command::AddWindow(Box::new(Window::new(w1, output, WorkspaceId::new(0)))),
    )
    .unwrap();
    apply_command(
        &mut session,
        Command::AddWindow(Box::new(Window::new(w2, output, WorkspaceId::new(0)))),
    )
    .unwrap();
    session.record_focus(Some(w1)).unwrap();
    (session, output, w1, w2)
}

#[test]
fn toggle_zoom_focused_expands_and_restores_without_changing_layout() {
    let (mut session, output, w1, w2) = setup_two_windows();
    let initial_layout = session.focused_layout().layout;
    let work_area = session.output_work_area(output).unwrap();

    let effects = apply_command(&mut session, Command::ToggleZoomFocused).unwrap();
    assert_eq!(session.zoomed_window, Some(w1));
    assert_eq!(session.focused_layout().layout, initial_layout);
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::ApplyFrames { placements, .. }
            if placements.len() == 1 && placements[0].window == w1 && placements[0].frame == work_area
    )));

    // Focusing another window clears zoom and restores multi-window placements.
    let focus_effects = apply_command(&mut session, Command::SetActiveWindow(Some(w2))).unwrap();
    session.record_focus(Some(w2)).unwrap();
    assert_eq!(session.zoomed_window, None);
    assert!(focus_effects.iter().any(|e| matches!(
        e,
        Effect::ApplyFrames { placements, .. } if placements.len() == 2
    )));

    // Toggle twice on w2: zoom then unzoom.
    apply_command(&mut session, Command::ToggleZoomFocused).unwrap();
    assert_eq!(session.zoomed_window, Some(w2));
    let unzoom = apply_command(&mut session, Command::ToggleZoomFocused).unwrap();
    assert_eq!(session.zoomed_window, None);
    assert!(unzoom.iter().any(|e| matches!(
        e,
        Effect::ApplyFrames { placements, .. } if placements.len() == 2
    )));
}

#[test]
fn assign_and_toggle_scratchpad_hides_and_centers_window() {
    let (mut session, _, w1, _) = setup_two_windows();

    apply_command(&mut session, Command::AssignScratchpad).unwrap();
    assert_eq!(session.scratchpad_window, Some(w1));
    assert!(session.scratchpad_visible);
    assert!(session.window(w1).unwrap().is_floating());

    let hide = apply_command(&mut session, Command::ToggleScratchpad).unwrap();
    assert!(!session.scratchpad_visible);
    assert_eq!(hide, vec![Effect::MinimizeWindow { window: w1 }]);

    let show = apply_command(&mut session, Command::ToggleScratchpad).unwrap();
    assert!(session.scratchpad_visible);
    assert!(
        show.iter()
            .any(|e| matches!(e, Effect::SetWindowWorkspace { window, .. } if *window == w1))
    );
    assert!(
        show.iter()
            .any(|e| matches!(e, Effect::ApplyFrames { placements, .. } if placements.len() == 1))
    );
    assert!(
        show.iter()
            .any(|e| matches!(e, Effect::FocusWindow { window } if *window == w1))
    );
}

#[test]
fn float_placement_and_extended_window_rule_builders() {
    let valid = FloatPlacement {
        x_percent: 25,
        y_percent: 20,
        width_percent: 50,
        height_percent: 60,
    };
    assert!(valid.is_valid());
    let resolved = valid.resolve_in(rect(0, 0, 1000, 1000)).unwrap();
    assert_eq!(resolved, rect(250, 200, 500, 600));

    let invalid = FloatPlacement {
        x_percent: 0,
        y_percent: 0,
        width_percent: 5,
        height_percent: 50,
    };
    assert!(!invalid.is_valid());
    assert!(invalid.resolve_in(rect(0, 0, 1000, 1000)).is_none());

    let rule = WindowRule::new("org.example.Notes")
        .with_open_in_main(true)
        .with_sticky(true)
        .with_float_placement(Some(valid));
    assert!(rule.open_in_main);
    assert!(rule.sticky);
    assert_eq!(rule.float_placement, Some(valid));
}

#[test]
fn cardinal_focus_and_swap_with_cross_monitor_jump() {
    let mut session = Session::default();
    let left_out = OutputId::new(1);
    let right_out = OutputId::new(2);
    session.outputs.push(Output {
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::NotProvided,
        ),
        id: left_out,
        key: OutputKey::new("DP-1"),
        name: "DP-1".to_string(),
        connector: None,
        frame: Some(rect(0, 0, 1000, 1000)),
        reported_work_area: Some(rect(0, 0, 1000, 1000)),
        work_area_provenance: Some(tessera_core::OutputProvenance::Fresh),
        scale: Some(RationalScale::default()),
        rotation: None,
        primary: true,
        builtin: false,
    });
    session.outputs.push(Output {
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::NotProvided,
        ),
        id: right_out,
        key: OutputKey::new("DP-2"),
        name: "DP-2".to_string(),
        connector: None,
        frame: Some(rect(1000, 0, 1000, 1000)),
        reported_work_area: Some(rect(1000, 0, 1000, 1000)),
        work_area_provenance: Some(tessera_core::OutputProvenance::Fresh),
        scale: Some(RationalScale::default()),
        rotation: None,
        primary: false,
        builtin: false,
    });

    let w1 = WindowId::new(1);
    let w2 = WindowId::new(2);
    let w3 = WindowId::new(3);
    apply_command(
        &mut session,
        Command::AddWindow(Box::new(Window::new(w1, left_out, WorkspaceId::new(0)))),
    )
    .unwrap();
    apply_command(
        &mut session,
        Command::AddWindow(Box::new(Window::new(w2, left_out, WorkspaceId::new(0)))),
    )
    .unwrap();
    apply_command(
        &mut session,
        Command::AddWindow(Box::new(Window::new(w3, right_out, WorkspaceId::new(0)))),
    )
    .unwrap();
    session.record_focus(Some(w1)).unwrap();

    // Tall layout: w1 is on the left, w2 is on the right of left_out.
    let effects = apply_command(
        &mut session,
        Command::FocusCardinal(tessera_core::CardinalDirection::Right),
    )
    .unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: w2 }]);
    session.record_focus(Some(w2)).unwrap();

    // At the right edge of left_out, FocusCardinal(Right) jumps to right_out (w3).
    let cross = apply_command(
        &mut session,
        Command::FocusCardinal(tessera_core::CardinalDirection::Right),
    )
    .unwrap();
    assert_eq!(cross, vec![Effect::FocusWindow { window: w3 }]);
    session.record_focus(Some(w3)).unwrap();

    // Jump back left to left_out.
    let back = apply_command(
        &mut session,
        Command::FocusCardinal(tessera_core::CardinalDirection::Left),
    )
    .unwrap();
    assert_eq!(back, vec![Effect::FocusWindow { window: w2 }]);
    session.record_focus(Some(w2)).unwrap();

    // SwapCardinal(Left) swaps w2 with w1 on left_out.
    let swapped = apply_command(
        &mut session,
        Command::SwapCardinal(tessera_core::CardinalDirection::Left),
    )
    .unwrap();
    assert!(
        swapped
            .iter()
            .any(|e| matches!(e, Effect::ApplyFrames { output, .. } if *output == left_out))
    );
}

#[test]
fn focus_previous_window_and_workspace_back_and_forth() {
    let (mut session, _, w1, w2) = setup_two_windows();
    session.record_focus(Some(w2)).unwrap();

    let effects = apply_command(&mut session, Command::FocusPreviousWindow).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: w1 }]);

    session.update_policy(|p| p.workspace_auto_back_and_forth = true);
    apply_command(&mut session, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
    assert_eq!(session.previous_workspace, Some(WorkspaceId::new(0)));

    // Simulate observation of workspace 1.
    session.workspace = WorkspaceId::new(1);
    session.intent.workspace = None;

    // Selecting workspace 1 again with auto back-and-forth switches to 0.
    let back = apply_command(&mut session, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
    assert_eq!(
        back,
        vec![Effect::ActivateWorkspace {
            workspace: WorkspaceId::new(0)
        }]
    );

    // Explicit SelectPreviousWorkspace also switches back to previous_workspace.
    session.previous_workspace = Some(WorkspaceId::new(2));
    let prev = apply_command(&mut session, Command::SelectPreviousWorkspace).unwrap();
    assert_eq!(
        prev,
        vec![Effect::ActivateWorkspace {
            workspace: WorkspaceId::new(2)
        }]
    );
}

#[test]
fn smart_gaps_and_presentation_mode_collapse_outer_gaps_and_silence_hud() {
    let mut session = Session::default();
    let output = OutputId::new(1);
    let work_area = rect(0, 0, 1000, 1000);
    session.outputs.push(Output {
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::NotProvided,
        ),
        id: output,
        key: OutputKey::new("DP-1"),
        name: "DP-1".to_string(),
        connector: None,
        frame: Some(work_area),
        reported_work_area: Some(work_area),
        work_area_provenance: Some(tessera_core::OutputProvenance::Fresh),
        scale: Some(RationalScale::default()),
        rotation: None,
        primary: true,
        builtin: false,
    });
    let slot = session.layout_slot(None);
    {
        let mut options = session
            .layouts()
            .get(&slot)
            .cloned()
            .unwrap_or_default()
            .options;
        options.margins = tessera_core::geometry::Insets {
            top: 20,
            right: 20,
            bottom: 20,
            left: 20,
        };
        tessera_core::commands::apply_command(
            &mut session,
            tessera_core::commands::Command::RestoreSlotOptions { slot, options },
        )
        .unwrap();
    }

    let w1 = WindowId::new(10);
    apply_command(
        &mut session,
        Command::AddWindow(Box::new(Window::new(w1, output, WorkspaceId::new(0)))),
    )
    .unwrap();
    session.record_focus(Some(w1)).unwrap();

    // Off: outer gaps apply.
    let placements_off = session.placements_for_output(output).unwrap();
    assert_eq!(placements_off[0].frame, rect(20, 20, 960, 960));

    // SingleTiled: single tiled window collapses outer gaps without mutating options.margins.
    session.update_policy(|p| p.smart_gaps = tessera_core::SmartGapsMode::SingleTiled);
    let placements_smart = session.placements_for_output(output).unwrap();
    assert_eq!(placements_smart[0].frame, work_area);
    assert_eq!(session.layouts()[&slot].options.margins.top, 20);

    // Presentation mode: silences HUD, hides scratchpad, applies SmartGaps.
    session.update_policy(|p| p.smart_gaps = tessera_core::SmartGapsMode::Off);
    apply_command(&mut session, Command::AssignScratchpad).unwrap();
    assert!(session.scratchpad_visible);

    let pres_effects = apply_command(&mut session, Command::TogglePresentationMode).unwrap();
    assert!(session.presentation_mode);
    assert!(!session.scratchpad_visible);
    assert!(
        pres_effects
            .iter()
            .any(|e| matches!(e, Effect::MinimizeWindow { window } if *window == w1))
    );

    let hud_effects = apply_command(&mut session, Command::DisplayLayoutHud).unwrap();
    assert_eq!(hud_effects, vec![Effect::Noop]);
}

#[test]
fn smart_gaps_single_or_zoomed_scopes_zoom_per_output_and_respects_margins() {
    let mut session = Session::default();
    let out1 = OutputId::new(1);
    let out2 = OutputId::new(2);
    let area1 = rect(0, 0, 1000, 1000);
    let area2 = rect(1000, 0, 1000, 1000);
    session.outputs.push(Output {
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::NotProvided,
        ),
        id: out1,
        key: OutputKey::new("DP-1"),
        name: "DP-1".to_string(),
        connector: None,
        frame: Some(area1),
        reported_work_area: Some(area1),
        work_area_provenance: Some(tessera_core::OutputProvenance::Fresh),
        scale: Some(RationalScale::default()),
        rotation: None,
        primary: true,
        builtin: false,
    });
    session.outputs.push(Output {
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::NotProvided,
        ),
        id: out2,
        key: OutputKey::new("DP-2"),
        name: "DP-2".to_string(),
        connector: None,
        frame: Some(area2),
        reported_work_area: Some(area2),
        work_area_provenance: Some(tessera_core::OutputProvenance::Fresh),
        scale: Some(RationalScale::default()),
        rotation: None,
        primary: false,
        builtin: false,
    });
    let slot = session.layout_slot(None);
    {
        let mut options = session
            .layouts()
            .get(&slot)
            .cloned()
            .unwrap_or_default()
            .options;
        options.margins = tessera_core::geometry::Insets {
            top: 20,
            right: 20,
            bottom: 20,
            left: 20,
        };
        tessera_core::commands::apply_command(
            &mut session,
            tessera_core::commands::Command::RestoreSlotOptions { slot, options },
        )
        .unwrap();
    }

    let w1 = WindowId::new(1);
    let w2 = WindowId::new(2);
    let w3 = WindowId::new(3);
    let w4 = WindowId::new(4);
    for (w, out) in [(w1, out1), (w2, out1), (w3, out2), (w4, out2)] {
        apply_command(
            &mut session,
            Command::AddWindow(Box::new(Window::new(w, out, WorkspaceId::new(0)))),
        )
        .unwrap();
    }
    session.record_focus(Some(w1)).unwrap();

    // Zoom w1 on out1 with SmartGapsMode::Off: zoomed frame keeps 20px margins.
    session.update_policy(|p| p.smart_gaps = tessera_core::SmartGapsMode::Off);
    apply_command(&mut session, Command::ToggleZoomFocused).unwrap();
    let out1_off = session.placements_for_output(out1).unwrap();
    assert_eq!(out1_off[0].frame, rect(20, 20, 960, 960));

    // With SmartGapsMode::SingleOrZoomed: out1 collapses outer gaps, out2 (2 windows, unzoomed) keeps margins.
    session.update_policy(|p| p.smart_gaps = tessera_core::SmartGapsMode::SingleOrZoomed);
    let out1_zoom = session.placements_for_output(out1).unwrap();
    assert_eq!(out1_zoom[0].frame, area1);
    let out2_unzoomed = session.placements_for_output(out2).unwrap();
    assert_eq!(out2_unzoomed[0].frame.x(), 1020);
    assert_eq!(out2_unzoomed[0].frame.y(), 20);
}
