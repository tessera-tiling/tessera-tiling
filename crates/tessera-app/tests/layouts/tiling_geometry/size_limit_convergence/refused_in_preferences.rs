// SPDX-License-Identifier: GPL-3.0-or-later
//! A layout or a size set in Preferences that leaves a monitor no room is refused as the command
//! is: the change says why, nothing is saved and no window leaves its monitor.

use rstest::rstest;
use tessera_app_test_support::FakeCustomLayouts;
use tessera_core::ArrangementMode;
use tessera_core::layout::LayoutId;
use tessera_ui::{PreferencesChange, uniform_margins};

use super::readmission::desk;
use super::refused_command::{REFUSED, start, tiled};
use super::*;

/// Windows 1 to 3 fit `tall` on A with 80 pixels to spare, and no other layout there.
const MINIMUMS: [(u64, u32); 4] = [(1, 500), (2, 480), (3, 700), (4, 400)];

fn config(per_workspace: bool, per_monitor: bool) -> String {
    format!(
        "per-workspace-layouts: {per_workspace}\nlayouts: [tall, column]\n\
         independent-layouts-per-output: {per_monitor}\nwindow-margin-size: 100\n"
    )
}

/// `change` is refused with the one notice `told`, and the session and the file stay as they are.
fn assert_refused(fx: &mut Fixture, change: PreferencesChange, told: &str) {
    fx.write_scheduled_save();
    let shown = frames(fx);
    let file = std::fs::read_to_string(&fx.config).unwrap();
    let layouts = fx.session.state().layouts().clone();
    let policy = fx.session.state().policy.clone();

    let error = fx.handle(Input::Preferences(change.clone())).unwrap_err();
    let reason = error.render(&tessera_i18n::Localizer::with_locale("en"));
    assert!(
        reason.contains("cannot fit the windows"),
        "{change:?}: {reason}"
    );
    let notices = fx.take_feedback();
    assert_eq!(notices.len(), 1, "{change:?}: {notices:?}");
    assert!(notices[0].contains(told), "{change:?}: {notices:?}");
    settle(fx);
    fx.write_scheduled_save();

    assert_eq!(tiled(fx, "A"), [1, 2, 3], "{change:?}");
    assert_eq!(tiled(fx, "B"), [4], "{change:?}");
    assert_eq!(frames(fx), shown, "{change:?}");
    assert_eq!(*fx.session.state().layouts(), layouts, "{change:?}");
    assert_eq!(fx.session.state().policy, policy, "{change:?}");
    assert_eq!(std::fs::read_to_string(&fx.config).unwrap(), file);
    assert_eq!(fx.take_feedback(), Vec::<String>::new(), "{change:?}");
}

fn for_the_monitor(output: &str, layout: LayoutId) -> PreferencesChange {
    PreferencesChange::SetWorkspaceOutputLayout {
        workspace: 0,
        output: output.to_owned(),
        layout,
    }
}

fn for_the_area(layout: LayoutId) -> PreferencesChange {
    PreferencesChange::SetWorkspaceLayout {
        workspace: 0,
        layout,
    }
}

/// The focus is on B in half of the cases: the notice names the monitor without room.
#[rstest]
fn a_picked_layout_without_room_is_refused(
    #[values(true, false)] per_workspace: bool,
    #[values(true, false)] per_monitor: bool,
    #[values(1, 4)] focused: u64,
) {
    let mut fx = start(&config(per_workspace, per_monitor), &[], &MINIMUMS);
    fx.handle(Input::Command(Command::FocusWindow(WindowId::new(focused))))
        .unwrap();
    settle(&mut fx);
    fx.take_feedback();
    assert_refused(&mut fx, for_the_monitor("A", LayoutId::Column), REFUSED);
    assert_refused(&mut fx, for_the_area(LayoutId::Column), REFUSED);

    fx.handle(Input::Preferences(for_the_monitor("B", LayoutId::Column)))
        .expect("B has room");
    settle(&mut fx);
    assert_eq!(tiled(&fx, "A"), [1, 2, 3]);
    let state = fx.session.state();
    assert_eq!(
        state.policy.arrangement,
        ArrangementMode::IndependentPerOutput
    );
    let layout = |name| state.effective(Some(output_id(&fx.session, name))).layout();
    assert_eq!(
        (layout("A"), layout("B")),
        (LayoutId::Tall, LayoutId::Column)
    );
}

fn with_a_custom_layout_on_a() -> Fixture {
    let mut fx = start(&config(false, true), &[], &MINIMUMS);
    let layouts = FakeCustomLayouts::with_scripts(&[("spiral", "x")]);
    fx.session.install_custom_layouts(Box::new(layouts));
    fx.handle(Input::Action("select-custom-spiral".into()))
        .unwrap();
    settle(&mut fx);
    fx.take_feedback();
    fx
}

#[test]
fn a_refused_layout_leaves_the_custom_layout_in_force() {
    let mut fx = with_a_custom_layout_on_a();
    assert_refused(&mut fx, for_the_monitor("A", LayoutId::Column), REFUSED);
    assert_refused(&mut fx, for_the_area(LayoutId::Column), REFUSED);
    let a = output_id(&fx.session, "A");
    assert_eq!(
        fx.session.state().custom_layout_key(Some(a)),
        Some("spiral")
    );
}

/// A script makes its own frames, so the built-in layout under it refuses nothing.
#[test]
fn a_custom_layout_is_not_judged_by_the_built_in_layout_under_it() {
    let mut fx = with_a_custom_layout_on_a();
    for change in [
        PreferencesChange::SetPadding(50),
        PreferencesChange::SetWindowMinimumWidth(700),
    ] {
        fx.handle(Input::Preferences(change)).expect("it applies");
    }
}

#[rstest]
#[case::padding(PreferencesChange::SetPadding(50), REFUSED)]
#[case::one_side(
    PreferencesChange::SetPaddingSides { top: 0, right: 0, bottom: 0, left: 100 },
    REFUSED
)]
#[case::gap(PreferencesChange::SetMargins(uniform_margins(true, 100)), REFUSED)]
#[case::gap_switched_on(PreferencesChange::SetWindowMargins(true), REFUSED)]
#[case::smallest_size(
    PreferencesChange::SetWindowMinimumWidth(700),
    "minimum window size in the preferences"
)]
fn a_size_without_room_is_refused(#[case] change: PreferencesChange, #[case] told: &str) {
    let mut fx = start(&config(false, true), &[], &MINIMUMS);
    assert_refused(&mut fx, change, told);
}

/// Two windows 700 pixels wide fit stacked on the 1280-pixel output, not side by side.
#[test]
fn a_main_count_without_room_keeps_the_saved_layout() {
    let mut inventory = desk();
    inventory
        .windows
        .retain(|window| matches!(window.window.raw(), 1 | 2 | 4));
    let file =
        "layouts: [wide]\nper-workspace-layouts: true\nindependent-layouts-per-output: true\n";
    let mut fx = fixture_with(file, Some(inventory));
    declare(&fx, &[(1, 700), (2, 700)]);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    fx.write_scheduled_save();
    let output = output_id(&fx.session, "A");
    let before = frames(&fx);
    let saved = std::fs::read_to_string(&fx.config).unwrap();
    assert_eq!(tiled(&fx, "A"), [1, 2]);
    assert_eq!(
        fx.session.state().effective(Some(output)).layout(),
        LayoutId::Wide
    );
    fx.take_feedback();

    let error = fx
        .handle(Input::Preferences(PreferencesChange::OnOutput {
            output: output.raw(),
            change: Box::new(PreferencesChange::SetMainPaneCount(2)),
        }))
        .expect_err("two main windows do not fit side by side");
    assert!(
        error
            .render(&tessera_i18n::Localizer::with_locale("en"))
            .contains("monitor A")
    );
    settle(&mut fx);
    fx.write_scheduled_save();
    assert_eq!(
        fx.session
            .state()
            .effective(Some(output))
            .options
            .main_pane_count,
        1
    );
    assert_eq!(tiled(&fx, "A"), [1, 2]);
    assert_eq!(frames(&fx), before);
    assert_eq!(std::fs::read_to_string(&fx.config).unwrap(), saved);
}
/// One step can help and not be enough, so a monitor that is already full refuses nothing.
#[test]
fn a_size_can_go_down_step_by_step_on_a_monitor_that_is_already_full() {
    let mut inventory = desk();
    inventory.windows.retain(|w| w.window.raw() <= 4);
    let file = config(false, true) + "window-minimum-width: 720\n";
    let mut fx = fixture_with(&file, Some(inventory));
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    assert_eq!(tiled(&fx, "A"), [1, 2, 3], "the setup");
    for width in [700, 680, 600] {
        fx.handle(Input::Preferences(
            PreferencesChange::SetWindowMinimumWidth(width),
        ))
        .unwrap_or_else(|error| panic!("{width}: {error:?}"));
        settle(&mut fx);
        assert_eq!(tiled(&fx, "A"), [1, 2, 3], "{width}");
    }
}

#[rstest]
#[case::already_full(300, true)]
#[case::derived_fit(1280, true)]
fn a_shared_pick_on_a_checks_only_new_crowding_on_b(#[case] width: u32, #[case] accepted: bool) {
    let mut inventory = desk();
    inventory.screen = rect(0, 0, AREA + width, 800);
    inventory.outputs[1].frame = Some(rect(AREA as i32, 0, width, 800));
    for window in &mut inventory.windows[3..] {
        window.frame = rect(AREA as i32, 0, width, 700);
        window.client = window.frame;
    }
    // A shared selection must retain existing crowding and use derived fits where available.
    let mut fx = fixture_with(
        // Silence the successful selection HUD so any feedback here is unexpected.
        "enables-layout-hud: false\nlayouts: [tall, column]\nindependent-layouts-per-output: false\nwindow-minimum-width: 310\nfloat-small-windows: false\n",
        Some(inventory),
    );
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    fx.take_feedback();
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    assert_eq!(
        tessera_core::floors_fit(fx.session.state(), b),
        width != 300
    );
    let before = frames(&fx);
    let result = fx.handle(Input::Preferences(PreferencesChange::OnOutput {
        output: a.raw(),
        change: Box::new(PreferencesChange::SelectLayout(LayoutId::Column)),
    }));
    assert_eq!(result.is_ok(), accepted, "{result:?}");
    settle(&mut fx);
    let after = frames(&fx);
    if width == 300 {
        assert_eq!(before[3..], after[3..]);
    } else {
        assert_ne!(before[3..], after[3..]);
    }
    assert_eq!(tiled(&fx, "B"), [4, 5, 6, 7]);
    if accepted {
        assert_ne!(before[..3], after[..3]);
        assert_eq!(
            fx.session.state().effective(Some(a)).layout(),
            LayoutId::Column
        );
        assert!(fx.take_feedback().is_empty());
    } else {
        assert_eq!(before, after);
        assert!(
            fx.take_feedback()
                .iter()
                .any(|text| text.contains("monitor B"))
        );
    }
}
