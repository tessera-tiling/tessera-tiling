// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::{Arc, Mutex};

use tessera_app::{EvaluationOutcome, LayoutResult, swap_search::SwapSearch};
use tessera_app_test_support::FakeCustomLayouts;
use tessera_core::commands::{Command, apply_command};
use tessera_core::geometry::Rect;
use tessera_core::layout::{
    LayoutId, Placement, SwapChoice, SwapSearchResult, WindowFrameMargins, WindowId,
};
use tessera_core::overflow::LearnedMinimum;
use tessera_core::{CoreError, OutputId, Session, Window, WorkspaceId};
use tessera_i18n::Localizer;

fn refused_swap() -> (Session, Box<tessera_core::error::ExchangeRefusal>) {
    let output = OutputId::new(0);
    let mut state = Session::default();
    state.set_work_area(output, Rect::new(0, 40, 1800, 1129).unwrap());
    state.set_output_layout(output, LayoutId::Tall);
    state.update_policy(|policy| {
        policy.new_windows_to_main = false;
        policy.custom_layouts = true;
        policy.window_frame_margins = WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 5,
        };
    });
    for id in 1..=4 {
        apply_command(
            &mut state,
            Command::AddWindow(Box::new(Window::new(
                WindowId::new(id),
                output,
                WorkspaceId::new(0),
            ))),
        )
        .unwrap();
    }
    apply_command(&mut state, Command::SetMainPaneRatio(0.751)).unwrap();
    for id in [1, 3] {
        state.set_declared_minimum(
            WindowId::new(id),
            LearnedMinimum {
                width: 800,
                height: 600,
            },
        );
    }
    let CoreError::ExchangeRefused(refusal) = apply_command(
        &mut state,
        Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(4),
        },
    )
    .unwrap_err() else {
        panic!("expected refusal")
    };
    (state, refusal)
}

#[test]
fn swap_offer_trial_can_select_a_better_custom_layout_without_mutation() {
    let (state, refusal) = refused_swap();
    let original = state.clone();
    let output = OutputId::new(0);
    let answers = Arc::new(Mutex::new(Vec::new()));
    let mut port =
        FakeCustomLayouts::with_scripts(&[("balanced", "source")]).trial_answered_by(&answers);
    let localizer = Localizer::with_locale("en-US");
    let mut search = SwapSearch::begin(&mut port, &state, &refusal, &localizer, 11, true).unwrap();
    assert_eq!(
        search.poll(&mut port, &state, &localizer),
        SwapSearchResult::Waiting
    );
    let frames = [
        (4, 0, 40, 1000, 520),
        (2, 1000, 40, 800, 520),
        (3, 0, 560, 900, 609),
        (1, 900, 560, 900, 609),
    ]
    .into_iter()
    .map(|(id, x, y, w, h)| Placement {
        window: WindowId::new(id),
        frame: Rect::new(x, y, w, h).unwrap(),
    })
    .collect();
    answers.lock().unwrap().push((
        output,
        LayoutResult::Done(EvaluationOutcome {
            placements: frames,
            main_window: Some(WindowId::new(4)),
            state: None,
        }),
    ));
    assert_eq!(
        search.poll(&mut port, &state, &localizer),
        SwapSearchResult::Found(SwapChoice::Custom("balanced".into()))
    );
    assert_eq!(state, original);
}

#[test]
fn swap_offer_trial_stays_invalid_after_the_output_changes_back() {
    let (state, refusal) = refused_swap();
    let mut port = FakeCustomLayouts::with_scripts(&[("balanced", "source")]);
    let localizer = Localizer::with_locale("en-US");
    let mut search = SwapSearch::begin(&mut port, &state, &refusal, &localizer, 12, true).unwrap();
    let mut changed = state.clone();
    changed.set_work_area(OutputId::new(0), Rect::new(0, 40, 1600, 1129).unwrap());
    assert_eq!(
        search.poll(&mut port, &changed, &localizer),
        SwapSearchResult::Incomplete
    );
    assert_eq!(
        search.poll(&mut port, &state, &localizer),
        SwapSearchResult::Incomplete
    );
}

#[test]
fn swap_offer_trial_failure_does_not_erase_a_valid_builtin() {
    let (state, refusal) = refused_swap();
    let answers = Arc::new(Mutex::new(Vec::new()));
    let mut port =
        FakeCustomLayouts::with_scripts(&[("broken", "source")]).trial_answered_by(&answers);
    let localizer = Localizer::with_locale("en-US");
    let mut search = SwapSearch::begin(&mut port, &state, &refusal, &localizer, 13, true).unwrap();
    answers.lock().unwrap().push((
        OutputId::new(0),
        LayoutResult::Failed {
            feedback: "timeout".into(),
        },
    ));
    assert_eq!(
        search.poll(&mut port, &state, &localizer),
        SwapSearchResult::Found(SwapChoice::Builtin(LayoutId::Wide))
    );
}
