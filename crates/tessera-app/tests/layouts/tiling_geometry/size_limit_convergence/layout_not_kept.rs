// SPDX-License-Identifier: GPL-3.0-or-later
//! Reading the configuration selects its first layout for a moment. No window leaves a monitor
//! for a layout that the monitor does not keep.

use super::readmission::desk;
use super::*;

use std::sync::Arc;

use tessera_app_test_support::{FakeContextProfiles, FakeWallClock};
use tessera_core::layout::LayoutId;
use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
use tessera_ui::preferences::PreferencesChange;

/// The three windows of A fit in `tall`, and not in `column`, the first configured layout.
const TALL_ON_A: &str = "\
per-workspace-layouts: false
layouts: [column, grid, tall, wide]
independent-layouts-per-output: true
tessera-output-layouts: { A: tall, B: grid }
";
const MINIMUMS: [(u64, u32); 4] = [(1, 500), (2, 480), (3, 700), (4, 400)];

/// Windows 1 to 3 on A, which has the focus, and window 4 on B.
fn desk_that_fits(config: &str) -> Fixture {
    let mut inventory = desk();
    inventory.windows.retain(|w| w.window.raw() <= 4);
    let mut fx = fixture_with(config, Some(inventory));
    declare(&fx, &MINIMUMS);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    fx.handle(Input::Command(Command::FocusWindow(WindowId::new(1))))
        .unwrap();
    settle(&mut fx);
    fx.take_feedback();
    assert_everything_in_place(&fx);
    fx
}

fn assert_everything_in_place(fx: &Fixture) {
    assert_eq!(layout_of_a(fx), LayoutId::Tall);
    assert_eq!(tiled(fx, "A"), [1, 2, 3]);
    assert_eq!(tiled(fx, "B"), [4]);
}

fn layout_of_a(fx: &Fixture) -> LayoutId {
    let state = fx.session.state();
    state
        .stored_layout(
            state.layout_slot(None).workspace,
            Some(output_id(&fx.session, "A")),
        )
        .unwrap()
        .layout()
}

fn tiled(fx: &Fixture, monitor: &str) -> Vec<u64> {
    let output = output_id(&fx.session, monitor);
    let ids = fx.session.state().tiled_window_ids(output);
    ids.into_iter().map(WindowId::raw).collect()
}

#[test]
fn a_reload_keeps_the_windows_of_a_monitor_whose_layout_fits() {
    let mut fx = desk_that_fits(TALL_ON_A);
    fx.handle(Input::Reload).unwrap();
    settle(&mut fx);
    assert_everything_in_place(&fx);
    // Reload returns the fixture to Free. Only the licence notice is expected.
    assert_eq!(
        fx.take_feedback(),
        vec![tessera_i18n::Localizer::with_locale("en").text(tessera_i18n::ids::UI_PRO_ENDED)]
    );
}

#[test]
fn a_profile_switch_keeps_the_windows_of_a_monitor_whose_layout_fits() {
    let config = format!(
        "{TALL_ON_A}profiles:
  - name: evening
    when:
      time: {{ days: [mon], from: \"18:00\", to: \"23:00\" }}
    set:
      window-margins: false
"
    );
    let monday = |hour| {
        Fact::Known(LocalTime {
            day: Weekday::Mon,
            minute: LocalMinute::from_hm(hour, 0).unwrap(),
        })
    };
    let mut fx = desk_that_fits(&config);
    let clock = Arc::new(FakeWallClock::default());
    clock.set(monday(12));
    fx.session
        .install_context_profiles(Box::new(FakeContextProfiles::new(clock.clone())));
    settle(&mut fx);
    clock.set(monday(19));
    settle(&mut fx);
    assert!(fx.session.active_profile().is_some());
    assert_everything_in_place(&fx);
}

/// The reset is no passing selection: A keeps the first configured layout, and the overflow
/// rule applies to it.
#[test]
fn a_layout_reset_shows_the_first_layout_and_keeps_every_window_in_view() {
    let mut fx = desk_that_fits(TALL_ON_A);
    fx.handle(Input::Preferences(PreferencesChange::ResetLayouts))
        .unwrap();
    settle(&mut fx);
    assert_eq!(layout_of_a(&fx), LayoutId::Column);
    assert_eq!(tiled(&fx, "A"), [1, 2]);
    assert_eq!(tiled(&fx, "B"), [4, 3]);
}
