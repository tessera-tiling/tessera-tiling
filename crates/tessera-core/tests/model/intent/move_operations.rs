// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_core::observed::{FocusOrigin, WindowMove};

fn focus_movement(state: &Session) -> WindowMove {
    let FocusOrigin::Move(movement) = &state.intent.active_window.as_ref().unwrap().origin else {
        panic!("the accepted move owns its focus");
    };
    movement.clone()
}

#[test]
fn pending_destination_is_not_an_observed_output_noop() {
    let (mut state, window, _) = user_move_with_focus(false);
    let first = focus_movement(&state);
    let generation = state.observed_seq;
    let effects = apply_command(
        &mut state,
        Command::MoveWindowToOutput {
            window,
            output: OutputId::new(1),
        },
    )
    .unwrap()
    .effects;
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, tessera_core::Effect::MoveWindowToOutput { .. })),
        "a pending destination needs a new move receipt"
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, tessera_core::Effect::AfterMove { .. }))
    );
    assert_eq!(state.observed_seq, generation);
    let pending = state.window(window).unwrap().intent.clone();
    let focus = state.intent.active_window.clone();
    assert!(!state.withdraw_refused_intent(&first));
    assert_eq!(state.window(window).unwrap().intent, pending);
    assert_eq!(state.intent.active_window, focus);
    assert_eq!(
        tessera_core::Effect::after_refused_moves(effects, std::slice::from_ref(&first)),
        [
            tessera_core::Effect::MoveWindowToOutput {
                window,
                output: OutputId::new(1),
                operation: pending.output.as_ref().unwrap().operation.clone(),
            },
            tessera_core::Effect::Retile {
                output: OutputId::new(1)
            },
            tessera_core::Effect::AfterMove {
                movement: focus_movement(&state),
                effect: Box::new(tessera_core::Effect::FocusWindow { window }),
            },
        ]
    );
}

#[test]
fn an_observed_output_noop_has_independent_focus() {
    let (mut state, window, _) = user_move_with_focus(false);
    apply_command(
        &mut state,
        Command::MoveWindowToOutput {
            window,
            output: OUTPUT,
        },
    )
    .unwrap();
    let earlier = focus_movement(&state);
    let generation = state.observed_seq;
    assert!(state.drop_intent(window, WindowIntentKind::Output));
    assert!(state.intent.active_window.is_some());

    let effects = apply_command(
        &mut state,
        Command::MoveWindowToOutput {
            window,
            output: OUTPUT,
        },
    )
    .unwrap()
    .effects;
    assert_eq!(effects, [tessera_core::Effect::FocusWindow { window }]);
    assert_eq!(state.observed_seq, generation);
    let focus = state.intent.active_window.clone();
    assert_eq!(focus.as_ref().unwrap().origin, FocusOrigin::Independent);
    assert!(!state.withdraw_refused_intent(&earlier));
    assert_eq!(state.intent.active_window, focus);
    assert_eq!(
        tessera_core::Effect::after_refused_moves(effects.clone(), std::slice::from_ref(&earlier)),
        effects
    );
}
