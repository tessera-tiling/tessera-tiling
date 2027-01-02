// SPDX-License-Identifier: GPL-3.0-or-later
//! "Reorganize windows now" answers for each monitor by the layout of that monitor. The monitor
//! that has the focus, which may have another kind of layout, changes nothing.

use rstest::rstest;
use tessera_app::{EvaluationOutcome, LayoutResult};
use tessera_core::layout::Placement;
use tessera_ui::tray::TrayAction;

use super::readmission::edit;
use super::refused_size_per_monitor::{custom_on_the_monitor_of, focus};
use super::*;

/// Leaves `monitor`, which starts at `x`, one pixel: no built-in layout can run there.
fn leave_one_pixel(fx: &mut Fixture, monitor: tessera_backend::OutputId, x: i32) {
    let sliver = rect(x, 0, 1, 1);
    let mut areas = fx.shared.work_areas.lock().unwrap();
    areas.insert(monitor, sliver);
    drop(areas);
    edit(fx, |inventory| {
        let mut outputs = inventory.outputs.iter_mut();
        outputs.find(|o| o.output == monitor).unwrap().frame = Some(sliver);
    });
}

/// Presses the tray entry and returns the one notice it answers with.
fn reorganize(fx: &mut Fixture) -> String {
    fx.take_feedback();
    fx.handle(Input::Tray(TrayAction::Reevaluate)).unwrap();
    let notices = fx.take_feedback();
    assert_eq!(notices.len(), 1, "one notice: {notices:?}");
    // Fluent isolates each argument in direction marks.
    notices[0].replace(['\u{2068}', '\u{2069}'], "")
}

#[rstest]
#[case::focus_on_the_custom_layout(1)]
#[case::focus_on_the_blocked_monitor(3)]
fn a_built_in_layout_that_cannot_run_is_named_beside_a_custom_layout(#[case] focused: u64) {
    let (mut fx, _answers) = custom_on_the_monitor_of(1);
    focus(&mut fx, focused);
    leave_one_pixel(&mut fx, SCREEN_B, 1000);
    assert_eq!(
        reorganize(&mut fx),
        "2 windows in place\nMonitor B not arranged: area is too small for the requested layout"
    );
}

/// The built-in layout under the custom one could not run. It does not arrange the monitor, so
/// the script is asked and the monitor is not named.
#[rstest]
#[case::focus_on_the_custom_layout(1)]
#[case::focus_on_the_built_in_layout(3)]
fn a_custom_layout_is_not_judged_by_the_built_in_layout_under_it(#[case] focused: u64) {
    let (mut fx, answers) = custom_on_the_monitor_of(1);
    focus(&mut fx, focused);
    leave_one_pixel(&mut fx, SCREEN_A, 0);
    let given = rect(0, 0, 300, 300);
    let outcome = EvaluationOutcome {
        main_window: None,
        placements: vec![Placement {
            window: WindowId::new(1),
            frame: given,
        }],
        state: None,
    };
    let a = output_id(&fx.session, "A");
    answers
        .lock()
        .unwrap()
        .push((a, LayoutResult::Done(outcome)));
    assert_eq!(reorganize(&mut fx), "4 windows in place");
    settle(&mut fx);
    assert_eq!(frames(&fx)[0], given, "the script is asked");
}

/// The script answers after the notice, so the notice cannot say that nothing had to move.
#[rstest]
#[case::focus_on_the_custom_layout(1)]
#[case::focus_on_the_built_in_layout(3)]
fn a_script_that_still_computes_is_not_told_as_in_place(#[case] focused: u64) {
    let (mut fx, _answers) = custom_on_the_monitor_of(1);
    focus(&mut fx, focused);
    settle(&mut fx);
    assert_eq!(reorganize(&mut fx), "4 windows in place");
}
