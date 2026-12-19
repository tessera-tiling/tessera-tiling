// SPDX-License-Identifier: GPL-3.0-or-later
//! The `disable-padding-on-builtin-display` preference drops the screen padding
//! on the display built into the machine and on no other output.

use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;

/// Two outputs side by side, each with one tiled window.
fn state() -> Session {
    let mut state = Session::default();
    for output in 0..2u32 {
        state.set_work_area(
            OutputId::new(output),
            Rect::new(output as i32 * 1000, 0, 1000, 800).unwrap(),
        );
    }
    let slot = state.layout_slot(None);
    {
        let mut options = state
            .layouts()
            .get(&slot)
            .cloned()
            .unwrap_or_default()
            .options;
        options.margins = Insets {
            top: 10,
            right: 10,
            bottom: 10,
            left: 10,
        };
        tessera_core::commands::apply_command(
            &mut state,
            tessera_core::commands::Command::RestoreSlotOptions { slot, options },
        )
        .unwrap();
    }
    state.windows = (1..=2)
        .map(|id| {
            let mut w = Window::new(
                WindowId::new(id),
                OutputId::new(u32::from(id == 2)),
                WorkspaceId::new(0),
            );
            w.observed.identity.instance = "test".into();
            w.observed.identity.class = "Test".into();
            w.observed.client = Rect::new(0, 0, 800, 600);
            (w.id(), w)
        })
        .collect();
    state
        .record_focus(Some(WindowId::new(1)))
        .expect("focus a known window");
    state
}

/// The frame of the window tiled on `output`.
fn frame(state: &Session, output: OutputId) -> Rect {
    let placements = state
        .placements_for_output(output)
        .expect("the output has a tiled window");
    placements
        .first()
        .expect("the output has a placement")
        .frame
}

#[test]
fn the_builtin_output_keeps_no_padding_when_the_preference_is_on() {
    let mut state = state();
    state.outputs[0].builtin = true;
    state.update_policy(|policy| policy.screen_padding.disabled_on_builtin = true);

    // The built-in output fills its work area: no inset at all.
    assert_eq!(
        frame(&state, OutputId::new(0)),
        Rect::new(0, 0, 1000, 800).unwrap()
    );
}

#[test]
fn the_builtin_output_keeps_its_padding_when_the_preference_is_off() {
    let mut state = state();
    state.outputs[0].builtin = true;
    state.update_policy(|policy| policy.screen_padding.disabled_on_builtin = false);

    assert_eq!(
        frame(&state, OutputId::new(0)),
        Rect::new(10, 10, 980, 780).unwrap()
    );
}

#[test]
fn an_output_that_is_not_the_builtin_one_keeps_its_padding() {
    let mut state = state();
    state.outputs[0].builtin = true;
    state.update_policy(|policy| policy.screen_padding.disabled_on_builtin = true);

    assert_eq!(
        frame(&state, OutputId::new(1)),
        Rect::new(1010, 10, 980, 780).unwrap()
    );
}

#[test]
fn without_a_known_builtin_output_padding_is_kept_on_every_output() {
    let mut state = state();
    state.update_policy(|policy| policy.screen_padding.disabled_on_builtin = true);

    assert_eq!(
        frame(&state, OutputId::new(0)),
        Rect::new(10, 10, 980, 780).unwrap()
    );
    assert_eq!(
        frame(&state, OutputId::new(1)),
        Rect::new(1010, 10, 980, 780).unwrap()
    );
}
