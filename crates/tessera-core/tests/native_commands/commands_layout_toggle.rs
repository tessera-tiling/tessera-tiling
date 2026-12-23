// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout toggle-back and per-layout main-pane ratio.

use crate::native_commands::commands_support::{A, B, apply_and_confirm as apply_command, state};
use tessera_core::commands::{Command, Effect};
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::Session;
use tessera_core::observed::{Observed, Unobserved};

fn ratio(state: &Session) -> f64 {
    state.effective(None).options.main_pane_ratio
}

#[test]
fn toggle_layout_of_the_current_layout_toggles_back_to_the_previous_one() {
    // `ScreenManager.selectLayout`:
    // `currentLayoutKey == layoutString ? previousLayoutKey: layoutString`.
    let mut state = state();
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);

    apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    assert_eq!(
        state.effective(None).layout(),
        LayoutId::Tall,
        "second select toggles back"
    );

    apply_command(&mut state, Command::ToggleLayout(LayoutId::Tall)).unwrap();
    assert_eq!(
        state.effective(None).layout(),
        LayoutId::Wide,
        "toggling again returns"
    );

    // A toggle that lands on a layout still emits its frames and the HUD.
    let effects = apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);
    assert!(effects.contains(&Effect::ShowLayoutHud));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ApplyFrames { .. }))
    );
}

#[test]
fn toggle_back_without_a_previous_layout_is_a_noop() {
    // Upstream returns early when `previousLayoutKey` is nil.
    let mut state = state();
    let before = state.clone();
    let effects =
        tessera_core::commands::apply_command(&mut state, Command::ToggleLayout(LayoutId::Tall))
            .unwrap()
            .effects;
    assert_eq!(effects, Vec::<Effect>::new());
    assert_eq!(state, before);
}

#[test]
fn cycling_does_not_record_a_previous_layout() {
    // Upstream only assigns `previousLayoutKey` inside `selectLayout`.
    let mut state = state();
    apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    let effects = apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    assert_eq!(effects, Vec::<Effect>::new());
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
}

#[test]
fn cycling_in_a_single_layout_list_does_not_toggle() {
    let mut state = state();
    state.set_configured_layouts(vec![LayoutId::Tall]).unwrap();
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Tall)).unwrap();
    // Cycle resolves to the current layout and must keep it, not toggle.
    apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);
}

#[test]
fn toggle_back_memory_is_per_output_when_arrangement_is_independent() {
    use tessera_core::model::ArrangementMode;
    let mut state = state();
    apply_command(
        &mut state,
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    )
    .unwrap();
    // Output A: Tall -> Wide.
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    // Output B: Tall -> Wide -> Column.
    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(4)))).unwrap();
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Column)).unwrap();

    apply_command(&mut state, Command::ToggleLayout(LayoutId::Column)).unwrap();
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(B))].layout(),
        LayoutId::Wide
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(A))].layout(),
        LayoutId::Wide
    );

    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(1)))).unwrap();
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(A))].layout(),
        LayoutId::Tall
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(B))].layout(),
        LayoutId::Wide
    );
}

#[test]
fn each_layout_keeps_its_own_main_pane_ratio_across_switches() {
    let mut state = state();
    assert!((ratio(&state) - 0.5).abs() < 1e-9);

    apply_command(&mut state, Command::ExpandMain).unwrap();
    assert!((ratio(&state) - 0.55).abs() < 1e-9);

    // An unvisited layout starts at its own default (0.5 for every upstream
    // layout), not at the ratio left behind by Tall.
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    assert!((ratio(&state) - 0.5).abs() < 1e-9, "got {}", ratio(&state));
    apply_command(&mut state, Command::ExpandMain).unwrap();
    apply_command(&mut state, Command::ExpandMain).unwrap();
    assert!((ratio(&state) - 0.6).abs() < 1e-9);

    // Round trip: neither layout overwrote the other's ratio.
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Tall)).unwrap();
    assert!((ratio(&state) - 0.55).abs() < 1e-9, "got {}", ratio(&state));
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    assert!((ratio(&state) - 0.6).abs() < 1e-9, "got {}", ratio(&state));
}

#[test]
fn toggle_back_restores_the_ratio_of_the_previous_layout() {
    let mut state = state();
    apply_command(&mut state, Command::ExpandMain).unwrap();
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    apply_command(&mut state, Command::ShrinkMain).unwrap();
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);
    assert!((ratio(&state) - 0.55).abs() < 1e-9);
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Tall)).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    assert!((ratio(&state) - 0.45).abs() < 1e-9);
}

#[test]
fn a_failed_toggle_layout_rolls_back_the_previous_layout_memory() {
    let mut state = state();
    // Poison Wide's remembered options so framing it fails after the writes:
    // leaving Wide remembers the ratio it has on screen.
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    let slot = state.layout_slot(state.focused_output());
    {
        let mut options = state
            .layouts()
            .get(&slot)
            .cloned()
            .unwrap_or_default()
            .options;
        options.main_pane_ratio = 1.5;
        tessera_core::commands::apply_command(
            &mut state,
            tessera_core::commands::Command::RestoreSlotOptions {
                workspace: slot.workspace,
                output: slot.output,
                options,
            },
        )
        .unwrap();
    }
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Column)).unwrap();
    let before = state.clone();
    assert!(apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).is_err());
    assert_eq!(state, before, "previous-layout memory is transactional");
}

#[test]
fn select_layout_of_the_current_layout_sets_it_without_toggling() {
    // Configuration load/reload, preferences and tray use `SelectLayout` to
    // set a layout: re-selecting the current one must not toggle back.
    let mut state = state();
    apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    assert!(!state.previous_layouts.is_empty());

    let effects = apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();
    assert_eq!(
        state.effective(None).layout(),
        LayoutId::Wide,
        "set, not toggled back"
    );
    assert_ne!(effects, Vec::<Effect>::new());
    assert!(effects.contains(&Effect::ShowLayoutHud));
}

#[test]
fn select_layout_without_a_previous_layout_is_not_a_noop() {
    let mut state = state();
    let effects = apply_command(&mut state, Command::SelectLayout(LayoutId::Tall)).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);
    assert_ne!(effects, Vec::<Effect>::new());
}

#[test]
fn select_layout_does_not_record_a_previous_layout() {
    let mut state = state();
    apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();
    assert!(state.previous_layouts.is_empty());
    // With nothing recorded, the shortcut for the current layout does nothing.
    let effects = apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
    assert_eq!(effects, Vec::<Effect>::new());
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
}

/// Gives the focused window (1) an OS-level state the user chose.
fn focused_window_in(state: &mut Session, mark: impl FnOnce(&mut tessera_core::observed::Window)) {
    let window = state.active_window().expect("window 1 is focused");
    mark(state.window_mut(window).expect("focused window is known"));
}

#[test]
fn the_layout_hud_stays_silent_over_a_window_the_user_maximized() {
    let mut state = state();
    focused_window_in(&mut state, |window| {
        window.observed.maximized = Observed::Known(true)
    });

    let effects = apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();
    assert_eq!(
        state.effective(None).layout(),
        LayoutId::Wide,
        "layout still changes"
    );
    assert!(!effects.contains(&Effect::ShowLayoutHud));
    assert_eq!(
        apply_command(&mut state, Command::DisplayLayoutHud).unwrap(),
        Vec::<Effect>::new()
    );
}

#[test]
fn the_layout_hud_stays_silent_over_a_fullscreen_window() {
    let mut state = state();
    focused_window_in(&mut state, |window| {
        window.observed.fullscreen = Observed::Known(true)
    });

    let effects = apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();
    assert!(!effects.contains(&Effect::ShowLayoutHud));
    assert_eq!(
        apply_command(&mut state, Command::DisplayLayoutHud).unwrap(),
        Vec::<Effect>::new()
    );
}

#[test]
fn layout_hud_silenced_over_a_floating_fullscreen_or_maximized_window() {
    let marks: [fn(&mut tessera_core::observed::Window); 2] = [
        |window| window.observed.fullscreen = Observed::Known(true),
        |window| window.observed.maximized = Observed::Known(true),
    ];
    for mark in marks {
        let mut state = state();
        focused_window_in(&mut state, |window| {
            window.model.set_user_float(true);
            mark(window);
        });
        assert!(state.layout_hud_silenced());
    }
}

#[test]
fn the_maximized_layout_still_announces_itself() {
    // Tessera's Maximized layout fills the area with tile frames; it is not
    // the OS maximized state, so the HUD keeps announcing it.
    let mut state = state();
    let effects = apply_command(&mut state, Command::SelectLayout(LayoutId::Maximized)).unwrap();
    assert!(effects.contains(&Effect::ShowLayoutHud));
    assert!(!state.layout_hud_silenced());
    assert_eq!(
        apply_command(&mut state, Command::DisplayLayoutHud).unwrap(),
        vec![Effect::ShowLayoutHud]
    );
}

#[test]
fn the_fullscreen_tessera_placed_for_the_zoom_slot_keeps_the_hud() {
    let mut state = state();
    let zoomed = state.active_window().expect("window 1 is focused");
    state.zoomed_window = Some(zoomed);
    focused_window_in(&mut state, |window| {
        window.observed.fullscreen = Observed::Known(true)
    });

    assert!(!state.layout_hud_silenced());
    assert_eq!(
        apply_command(&mut state, Command::DisplayLayoutHud).unwrap(),
        vec![Effect::ShowLayoutHud]
    );
}

#[test]
fn an_unread_maximized_or_fullscreen_window_keeps_the_hud() {
    const UNREAD: Observed<bool> = Observed::Unknown(Unobserved::Unread);
    let marks: [fn(&mut tessera_core::observed::Window); 2] = [
        |window| window.observed.maximized = UNREAD,
        |window| window.observed.fullscreen = UNREAD,
    ];
    for mark in marks {
        let mut state = state();
        focused_window_in(&mut state, mark);

        assert!(!state.layout_hud_silenced());
    }
}

#[test]
fn a_platform_without_a_maximized_read_keeps_the_hud_and_the_tile() {
    // macOS has no public zoom state: every window reports maximized unsupported.
    let mut state = state();
    focused_window_in(&mut state, |window| {
        window.observed.maximized = Observed::Unknown(Unobserved::Unsupported)
    });
    let focused = state.active_window().expect("window 1 is focused");

    assert!(!state.layout_hud_silenced());
    assert!(
        state
            .window(focused)
            .expect("tracked")
            .placement()
            .is_tiled()
    );
    assert_eq!(
        apply_command(&mut state, Command::DisplayLayoutHud).unwrap(),
        vec![Effect::ShowLayoutHud]
    );
}

#[test]
fn a_layout_command_with_a_target_output_changes_only_that_output_while_focus_is_elsewhere() {
    use crate::native_commands::rects::rect;
    use tessera_core::model::{ArrangementMode, OutputId};

    const C: OutputId = OutputId::new(2);
    let mut state = state();
    state.set_work_area(C, rect(2000, 0, 1000, 800));
    state
        .set_configured_layouts(vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Column])
        .unwrap();
    apply_command(
        &mut state,
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    )
    .unwrap();
    assert_eq!(state.focused_output(), Some(A));

    apply_command(
        &mut state,
        Command::OnOutput {
            output: C,
            command: Box::new(Command::CycleLayout { forward: true }),
        },
    )
    .unwrap();

    assert_eq!(
        state.layouts()[&state.layout_slot(Some(C))].layout(),
        LayoutId::Wide
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(A))].layout(),
        LayoutId::Tall
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(B))].layout(),
        LayoutId::Tall
    );

    apply_command(
        &mut state,
        Command::OnOutput {
            output: C,
            command: Box::new(Command::ToggleLayout(LayoutId::Column)),
        },
    )
    .unwrap();
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(C))].layout(),
        LayoutId::Column
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(A))].layout(),
        LayoutId::Tall
    );
}
