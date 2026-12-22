// SPDX-License-Identifier: GPL-3.0-or-later
//! Comprehensive layout cycle, rearrangement, and multi-output stress tests.
//!
//! Validates:
//! - Cycling through every layout forward and backward with wrapping.
//! - Switching between Shared and IndependentPerOutput arrangements across 4+ simulated outputs.
//! - Stress testing window movements between outputs and workspaces.
//! - Invariants: no panics, placements stay strictly within bounds, order matches expectation.

use crate::layout::seams::*;

use crate::layout::commands_support::apply_and_confirm as apply_command;
use tessera_core::commands::{Command, CoreError, Direction, Effect};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, Placement, WindowId};
use tessera_core::model::{ArrangementMode, OutputId, Session, TilingScope, WorkspaceId};
use tessera_core::observed::Window;

/// Every layout, in cycle order.
const LAYOUTS: [LayoutId; LayoutId::ALL.len()] = LayoutId::ALL;

const OUTPUT_0: OutputId = OutputId::new(0);
const OUTPUT_1: OutputId = OutputId::new(1);
const OUTPUT_2: OutputId = OutputId::new(2);
const OUTPUT_3: OutputId = OutputId::new(3);
const OUTPUT_4: OutputId = OutputId::new(4);

const AREA_0: (i32, i32, u32, u32) = (0, 0, 1920, 1080);
const AREA_1: (i32, i32, u32, u32) = (1920, 0, 1920, 1080);
const AREA_2: (i32, i32, u32, u32) = (0, 1080, 2560, 1440);
const AREA_3: (i32, i32, u32, u32) = (2560, 1080, 1920, 1200);
const AREA_4: (i32, i32, u32, u32) = (4480, 1080, 1680, 1050);

const OUTPUT_AREAS: [(OutputId, (i32, i32, u32, u32)); 5] = [
    (OUTPUT_0, AREA_0),
    (OUTPUT_1, AREA_1),
    (OUTPUT_2, AREA_2),
    (OUTPUT_3, AREA_3),
    (OUTPUT_4, AREA_4),
];

use crate::layout::rects::rect;

fn sample_window(id: u64, output: OutputId, workspace: WorkspaceId, area: Rect) -> Window {
    let frame_w = 400.min(area.width());
    let frame_h = 300.min(area.height());
    let mut w = Window::new(WindowId::new(id), output, workspace);
    w.observed.frame = Some(rect(area.x() + 20, area.y() + 20, frame_w, frame_h));
    w.observed.identity.instance = format!("test-window-{id}").into();
    w.observed.identity.class = format!("TestWindow{id}").into();
    w.observed.client = Rect::new(0, 0, frame_w, frame_h);
    w
}

fn setup_state(num_outputs: usize) -> Session {
    let mut state = Session::default();
    for (output, spec) in OUTPUT_AREAS.iter().take(num_outputs) {
        state.set_work_area(*output, rect(spec.0, spec.1, spec.2, spec.3));
    }
    state
}

fn assert_output_invariants(state: &Session, output: OutputId, placements: &[Placement]) {
    let area = state
        .output_work_area(output)
        .expect("output must have registered work area");
    let layout = state.layouts()[&state.layout_slot(Some(output))].layout();

    let expected_windows: Vec<WindowId> = state
        .area_members(state.workspace, output)
        .into_iter()
        .filter(|id| state.window(*id).is_some_and(|w| w.placement().is_tiled()))
        .collect();

    // Floating places nothing; the order and frame checks only apply to tiled layouts.
    if layout == LayoutId::Floating {
        assert!(placements.is_empty(), "floating must place nothing");
        return;
    }
    let actual_windows: Vec<WindowId> = placements.iter().map(|p| p.window).collect();
    assert_eq!(
        actual_windows, expected_windows,
        "placement window order for {output:?} must match eligible window order in state"
    );

    for p in placements {
        assert!(
            p.frame.x() >= area.x(),
            "frame x {} must be >= work area x {}",
            p.frame.x(),
            area.x()
        );
        assert!(
            p.frame.y() >= area.y(),
            "frame y {} must be >= work area y {}",
            p.frame.y(),
            area.y()
        );
        assert!(
            p.frame.x() + p.frame.width() as i32 <= area.x() + area.width() as i32,
            "frame right {} must be <= work area right {}",
            p.frame.x() + p.frame.width() as i32,
            area.x() + area.width() as i32
        );
        assert!(
            p.frame.y() + p.frame.height() as i32 <= area.y() + area.height() as i32,
            "frame bottom {} must be <= work area bottom {}",
            p.frame.y() + p.frame.height() as i32,
            area.y() + area.height() as i32
        );
        assert_eq!(
            area.intersection(p.frame),
            Some(p.frame),
            "placement frame {:?} must stay strictly within output area {:?} for layout {:?}",
            p.frame,
            area,
            layout
        );
    }
}

fn assert_all_invariants(state: &Session) {
    let tiled = state
        .try_tile_outputs()
        .expect("try_tile_outputs must succeed for valid state");
    for (output, placements) in tiled {
        assert_output_invariants(state, output, &placements);
    }
}

struct SimpleRng(u64);

impl SimpleRng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 32) as u32
    }

    fn gen_range(&mut self, min: u32, max: u32) -> u32 {
        if min >= max {
            return min;
        }
        min + (self.next_u32() % (max - min))
    }

    fn gen_bool(&mut self) -> bool {
        (self.next_u32() & 1) == 1
    }
}

#[test]
fn cycle_every_layout_forward_and_backward_with_wrapping() {
    let mut state = setup_state(4);
    state
        .set_configured_layouts(LAYOUTS.to_vec())
        .expect("configured layouts should be accepted");

    for output_idx in 0..4 {
        let output = OutputId::new(output_idx);
        let out_area = state.output_work_area(output).unwrap();
        for win_idx in 0..(output_idx as u64 + 2) {
            let win_id = output_idx as u64 * 100 + win_idx + 1;
            let window = sample_window(win_id, output, WorkspaceId::new(0), out_area);
            apply_command(&mut state, Command::AddWindow(Box::new(window))).expect("add window");
        }
    }

    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(1))))
        .expect("set active window");
    apply_command(&mut state, Command::SelectLayout(LAYOUTS[0])).expect("select initial layout");
    assert_eq!(state.effective(None).layout(), LAYOUTS[0]);
    assert_all_invariants(&state);

    // Forward cycling across three full cycles of every layout.
    let count = LAYOUTS.len();
    for step in 0..(count * 3) {
        let expected_layout = LAYOUTS[(step + 1) % count];
        let effects = apply_command(&mut state, Command::CycleLayout { forward: true })
            .expect("cycle forward should succeed");

        assert!(
            effects.iter().any(|e| matches!(e, Effect::ShowLayoutHud)),
            "CycleLayout forward must emit ShowLayoutHud at step {step}"
        );
        assert_eq!(
            state.effective(None).layout(),
            expected_layout,
            "layout after forward step {step} must match expected"
        );
        assert_all_invariants(&state);
    }

    // After three full cycles forward, we are back at index 0.
    assert_eq!(state.effective(None).layout(), LAYOUTS[0]);

    // Backward cycling across three full cycles with wrapping.
    for step in 0..(count * 3) {
        let expected_index = (count * 100 - step - 1) % count;
        let expected_layout = LAYOUTS[expected_index];
        let effects = apply_command(&mut state, Command::CycleLayout { forward: false })
            .expect("cycle backward should succeed");

        assert!(
            effects.iter().any(|e| matches!(e, Effect::ShowLayoutHud)),
            "CycleLayout backward must emit ShowLayoutHud at step {step}"
        );
        assert_eq!(
            state.effective(None).layout(),
            expected_layout,
            "layout after backward step {step} must match expected"
        );
        assert_all_invariants(&state);
    }

    // Explicit test of wrapping boundaries:
    // From index 0 (Tall), cycle backward wraps directly to the last layout.
    assert_eq!(state.effective(None).layout(), LAYOUTS[0]);
    apply_command(&mut state, Command::CycleLayout { forward: false }).unwrap();
    assert_eq!(state.effective(None).layout(), LAYOUTS[count - 1]);

    // From the last layout, cycle forward wraps directly to index 0 (Tall).
    apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
    assert_eq!(state.effective(None).layout(), LAYOUTS[0]);

    // Cycling starting from an unconfigured layout resets to configured boundary.
    state
        .set_configured_layouts(vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Column])
        .unwrap();
    apply_command(&mut state, Command::SelectLayout(LayoutId::Bsp)).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Bsp);

    // Forward cycle from unconfigured layout lands on the first configured layout.
    apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);

    // Backward cycle from unconfigured layout lands on the last configured layout.
    apply_command(&mut state, Command::SelectLayout(LayoutId::Bsp)).unwrap();
    apply_command(&mut state, Command::CycleLayout { forward: false }).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Column);
}

#[test]
fn cycle_layouts_independent_per_output() {
    let mut state = setup_state(4);
    state
        .set_configured_layouts(LAYOUTS.to_vec())
        .expect("configured layouts");

    // Add 2 windows per output.
    for output_idx in 0..4 {
        let output = OutputId::new(output_idx);
        let out_area = state.output_work_area(output).unwrap();
        for win_idx in 1..=2 {
            let win_id = output_idx as u64 * 10 + win_idx;
            let window = sample_window(win_id, output, WorkspaceId::new(0), out_area);
            apply_command(&mut state, Command::AddWindow(Box::new(window))).unwrap();
        }
    }

    // Switch to IndependentPerOutput arrangement.
    apply_command(
        &mut state,
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    )
    .unwrap();
    assert_eq!(
        state.policy.arrangement,
        ArrangementMode::IndependentPerOutput
    );

    // Cycling with no active window in independent mode must fail with NoActiveWindow.
    apply_command(&mut state, Command::SetActiveWindow(None)).unwrap();
    let err = apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap_err();
    assert_eq!(err, CoreError::NoActiveWindow);

    // Focus window on Output 0 and cycle forward 3 times.
    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(1)))).unwrap();
    for _ in 0..3 {
        let effects = apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
        // Only Output 0 must be retiled in effects.
        assert!(
            effects
                .iter()
                .any(|e| matches!(e, Effect::ApplyFrames { output, .. } if *output == OUTPUT_0))
        );
        assert!(
            !effects
                .iter()
                .any(|e| matches!(e, Effect::ApplyFrames { output, .. } if *output != OUTPUT_0))
        );
    }
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(OUTPUT_0))].layout(),
        LAYOUTS[3]
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(OUTPUT_1))].layout(),
        LAYOUTS[0]
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(OUTPUT_2))].layout(),
        LAYOUTS[0]
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(OUTPUT_3))].layout(),
        LAYOUTS[0]
    );
    assert_all_invariants(&state);

    // Focus window on Output 1 and cycle backward 2 times (wraps to the last layout, then the one before it).
    apply_command(
        &mut state,
        Command::SetActiveWindow(Some(WindowId::new(11))),
    )
    .unwrap();
    for _ in 0..2 {
        apply_command(&mut state, Command::CycleLayout { forward: false }).unwrap();
    }
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(OUTPUT_0))].layout(),
        LAYOUTS[3]
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(OUTPUT_1))].layout(),
        LAYOUTS[LAYOUTS.len() - 2]
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(OUTPUT_2))].layout(),
        LAYOUTS[0]
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(OUTPUT_3))].layout(),
        LAYOUTS[0]
    );
    assert_all_invariants(&state);

    // Focus window on Output 2 and cycle forward through every layout to complete a full wrap.
    apply_command(
        &mut state,
        Command::SetActiveWindow(Some(WindowId::new(21))),
    )
    .unwrap();
    for _ in 0..LAYOUTS.len() {
        apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
    }
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(OUTPUT_2))].layout(),
        LAYOUTS[0]
    );
    assert_all_invariants(&state);
}

#[test]
fn switching_between_shared_and_independent_arrangements_across_five_outputs() {
    let mut state = setup_state(5);
    state
        .set_configured_layouts(LAYOUTS.to_vec())
        .expect("configured layouts");

    // Populate each of the 5 outputs with windows.
    for (i, &(output, _)) in OUTPUT_AREAS.iter().enumerate() {
        let area = state.output_work_area(output).unwrap();
        for w in 1..=(i as u64 + 1) {
            let win_id = (i as u64 + 1) * 100 + w;
            let window = sample_window(win_id, output, WorkspaceId::new(0), area);
            apply_command(&mut state, Command::AddWindow(Box::new(window))).unwrap();
        }
    }

    // 1. Shared arrangement: selecting layout applies uniformly to all 5 outputs.
    assert_eq!(state.policy.arrangement, ArrangementMode::Shared);
    apply_command(&mut state, Command::SelectLayout(LayoutId::TwoPane)).unwrap();
    for &(output, _) in &OUTPUT_AREAS {
        assert_eq!(
            state.layouts()[&state.layout_slot(Some(output))].layout(),
            LayoutId::TwoPane
        );
    }
    assert_all_invariants(&state);

    // 2. Switch to IndependentPerOutput: effects include ApplyFrames for all 5 outputs.
    let effects = apply_command(
        &mut state,
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    )
    .unwrap();
    assert_eq!(
        state.policy.arrangement,
        ArrangementMode::IndependentPerOutput
    );
    for &(output, _) in &OUTPUT_AREAS {
        assert!(
            effects
                .iter()
                .any(|e| matches!(e, Effect::ApplyFrames { output: o, .. } if *o == output))
        );
    }

    // 3. Assign a distinct layout to each of the 5 outputs.
    let distinct_layouts = [
        (OUTPUT_0, WindowId::new(101), LayoutId::Tall),
        (OUTPUT_1, WindowId::new(201), LayoutId::ThreeColumnLeft),
        (OUTPUT_2, WindowId::new(301), LayoutId::MiddleWide),
        (OUTPUT_3, WindowId::new(401), LayoutId::Bsp),
        (OUTPUT_4, WindowId::new(501), LayoutId::Row),
    ];

    for (output, focus_win, target_layout) in distinct_layouts {
        apply_command(&mut state, Command::SetActiveWindow(Some(focus_win))).unwrap();
        apply_command(&mut state, Command::SelectLayout(target_layout)).unwrap();
        assert_eq!(
            state.layouts()[&state.layout_slot(Some(output))].layout(),
            target_layout
        );
    }

    for (output, _, target_layout) in distinct_layouts {
        assert_eq!(
            state.layouts()[&state.layout_slot(Some(output))].layout(),
            target_layout
        );
    }
    assert_all_invariants(&state);

    // 4. Switch back to Shared: shared layout takes precedence over all outputs.
    apply_command(
        &mut state,
        Command::SelectArrangement(ArrangementMode::Shared),
    )
    .unwrap();
    assert_eq!(state.policy.arrangement, ArrangementMode::Shared);
    apply_command(&mut state, Command::SelectLayout(LayoutId::Maximized)).unwrap();

    for &(output, _) in &OUTPUT_AREAS {
        assert_eq!(
            state.layouts()[&state.layout_slot(Some(output))].layout(),
            LayoutId::Maximized
        );
    }
    assert_all_invariants(&state);

    // 5. Switch back to IndependentPerOutput: per-output layouts persist across round-trips!
    apply_command(
        &mut state,
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    )
    .unwrap();
    assert_eq!(
        state.policy.arrangement,
        ArrangementMode::IndependentPerOutput
    );

    for (output, _, target_layout) in distinct_layouts {
        assert_eq!(
            state.layouts()[&state.layout_slot(Some(output))].layout(),
            target_layout,
            "output {output:?} must preserve independent layout across Shared round-trip"
        );
    }
    assert_all_invariants(&state);
}

#[test]
fn window_movement_between_outputs_and_workspaces() {
    let mut state = setup_state(5);
    state
        .set_configured_layouts(LAYOUTS.to_vec())
        .expect("configured layouts");

    // Distribute 20 windows across outputs and workspaces.
    let mut window_ids = Vec::new();
    for id in 1..=20 {
        let output = OutputId::new(((id - 1) % 5) as u32);
        let workspace = WorkspaceId::new(((id - 1) / 5) as u32);
        let area = state.output_work_area(output).unwrap();
        let window = sample_window(id, output, workspace, area);
        apply_command(&mut state, Command::AddWindow(Box::new(window))).unwrap();
        window_ids.push(WindowId::new(id));
    }

    // Verify workspace 0 has exactly the 5 windows with workspace == 0.
    assert_all_invariants(&state);

    // Move window 1 from Output 0 to Output 1.
    let effects = apply_command(
        &mut state,
        Command::MoveWindowToOutput {
            window: WindowId::new(1),
            output: OUTPUT_1,
        },
    )
    .unwrap();

    // Both source and destination outputs must be updated in effects.
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::ApplyFrames { output, .. } if *output == OUTPUT_0))
    );
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::ApplyFrames { output, .. } if *output == OUTPUT_1))
    );
    assert_eq!(state.window(WindowId::new(1)).unwrap().output(), OUTPUT_1);

    // Window 1 must be appended at the end of Output 1's window order.
    let placements_out1 = state.placements_for_output(OUTPUT_1).unwrap();
    assert_eq!(
        placements_out1.last().map(|p| p.window),
        Some(WindowId::new(1))
    );
    assert_all_invariants(&state);

    // Chain moves: move window 1 across all 5 outputs (1 -> 2 -> 3 -> 4 -> 0).
    for &target_output in &[OUTPUT_2, OUTPUT_3, OUTPUT_4, OUTPUT_0] {
        apply_command(
            &mut state,
            Command::MoveWindowToOutput {
                window: WindowId::new(1),
                output: target_output,
            },
        )
        .unwrap();
        assert_eq!(
            state.window(WindowId::new(1)).unwrap().output(),
            target_output
        );
        assert_all_invariants(&state);
    }

    // Moving a window to its current output is a Noop.
    let noop_effects = apply_command(
        &mut state,
        Command::MoveWindowToOutput {
            window: WindowId::new(1),
            output: OUTPUT_0,
        },
    )
    .unwrap();
    assert_eq!(noop_effects, Vec::<Effect>::new());

    // Atomic rejection: moving an unknown window returns UnknownWindow.
    let err_win = apply_command(
        &mut state,
        Command::MoveWindowToOutput {
            window: WindowId::new(9999),
            output: OUTPUT_0,
        },
    )
    .unwrap_err();
    assert_eq!(err_win, CoreError::UnknownWindow(WindowId::new(9999)));

    // Atomic rejection: moving to an unknown output returns UnknownOutput.
    let err_out = apply_command(
        &mut state,
        Command::MoveWindowToOutput {
            window: WindowId::new(1),
            output: OutputId::new(999),
        },
    )
    .unwrap_err();
    assert_eq!(err_out, CoreError::UnknownOutput(OutputId::new(999)));

    // Workspace transitions:
    // Focus window 1 on workspace 0.
    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(1)))).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(1)));

    // Switch to workspace 1:
    let ws_effects =
        apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();

    // Emits ActivateWorkspace for workspace 1.
    assert_eq!(
        ws_effects,
        vec![Effect::ActivateWorkspace {
            workspace: WorkspaceId::new(1)
        }]
    );

    // Window 1 was on workspace 0, so active_window must be cleared on workspace 1 switch!
    assert_eq!(state.active_window(), None);
    assert_eq!(state.workspace, WorkspaceId::new(1));
    assert_all_invariants(&state);

    // Switch through all workspaces and verify invariants at each one.
    for ws in [2, 3, 0] {
        apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(ws))).unwrap();
        assert_eq!(state.workspace, WorkspaceId::new(ws));
        assert_all_invariants(&state);
    }
}

#[test]
fn stress_test_mixed_operations_and_invariants() {
    let mut state = setup_state(5);
    state
        .set_configured_layouts(LAYOUTS.to_vec())
        .expect("configured layouts");

    // Add 25 windows distributed across outputs 0..5 and workspaces 0..4.
    let num_windows = 25u64;
    for id in 1..=num_windows {
        let output = OutputId::new(((id - 1) % 5) as u32);
        let workspace = WorkspaceId::new(((id - 1) % 4) as u32);
        let area = state.output_work_area(output).unwrap();
        let window = sample_window(id, output, workspace, area);
        apply_command(&mut state, Command::AddWindow(Box::new(window))).unwrap();
    }
    assert_all_invariants(&state);

    let mut rng = SimpleRng::new(0xDEAD_BEEF_CAFE_BABE);

    // 500 deterministic pseudo-random operations testing full state space.
    for iteration in 0..500 {
        let op_type = rng.gen_range(0, 12);
        let before_state = state.clone();

        let command = match op_type {
            // 0: Move window to output
            0 => {
                let win_id = WindowId::new(rng.gen_range(1, (num_windows + 2) as u32) as u64);
                let target_output = OutputId::new(rng.gen_range(0, 6)); // 5 is unknown output!
                Command::MoveWindowToOutput {
                    window: win_id,
                    output: target_output,
                }
            }
            // 1: Switch workspace
            1 => {
                let ws = rng.gen_range(0, 4);
                Command::SelectWorkspace(WorkspaceId::new(ws))
            }
            // 2: Cycle layout forward or backward
            2 => {
                let forward = rng.gen_bool();
                Command::CycleLayout { forward }
            }
            // 3: Select one of every layout
            3 => {
                let layout_idx = rng.gen_range(0, LAYOUTS.len() as u32) as usize;
                Command::SelectLayout(LAYOUTS[layout_idx])
            }
            // 4: Toggle arrangement mode
            4 => {
                let mode = if rng.gen_bool() {
                    ArrangementMode::Shared
                } else {
                    ArrangementMode::IndependentPerOutput
                };
                Command::SelectArrangement(mode)
            }
            // 5: Set active window
            5 => {
                let win = if rng.gen_bool() {
                    Some(WindowId::new(rng.gen_range(1, num_windows as u32) as u64))
                } else {
                    None
                };
                Command::SetActiveWindow(win)
            }
            // 6: Shrink or Expand main pane ratio
            6 => {
                if rng.gen_bool() {
                    Command::ShrinkMain
                } else {
                    Command::ExpandMain
                }
            }
            // 7: Increase or Decrease main pane count
            7 => {
                if rng.gen_bool() {
                    Command::IncreaseMainPaneCount
                } else {
                    Command::DecreaseMainPaneCount
                }
            }
            // 8: Directional swap of focused window
            8 => {
                let dirs = [
                    Direction::Up,
                    Direction::Down,
                    Direction::Left,
                    Direction::Right,
                ];
                let dir = dirs[rng.gen_range(0, 4) as usize];
                Command::SwapFocused { direction: dir }
            }
            // 9: Focus main pane
            9 => Command::FocusMain,
            // 10: Toggle float on active window
            10 => Command::ToggleFloat,
            // 11: Switch tiling scope
            _ => {
                let scope = if rng.gen_bool() {
                    TilingScope::AllOutputs
                } else {
                    TilingScope::Output(OutputId::new(rng.gen_range(0, 5)))
                };
                Command::SelectScope(scope)
            }
        };

        let result = apply_command(&mut state, command);
        match result {
            Ok(_) => {
                assert_all_invariants(&state);
            }
            Err(_) => {
                // Invariant: errors must leave state completely untouched (atomic rollback).
                assert_eq!(
                    state, before_state,
                    "state must be atomically preserved on error at iteration {iteration}"
                );
            }
        }
    }
}
