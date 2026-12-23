// SPDX-License-Identifier: GPL-3.0-or-later
//! A window Tessera floated because the layout had no room is tiled again when a place
//! opens, whatever opened it, and a window the user floated never is.
//!
//! The desk is the owner's: two monitors with a layout each, three windows in columns on
//! A and four in a grid on B, and nowhere for the third window of A.

use super::*;

use std::sync::Arc;

use tessera_app_test_support::{FakeContextProfiles, FakeWallClock};
use tessera_backend::BackendEvent;
use tessera_core::layout::LayoutId;
use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
use tessera_core::rules::WindowPlacementClass;

pub(super) const DESK: &str = "\
per-workspace-layouts: false
layouts: [column, grid, tall, wide]
independent-layouts-per-output: true
tessera-output-layouts: { A: column, B: grid }
";

/// The window of A that finds no room: 500 + 480 + 700 is more than the 1280 of A, and a
/// fifth window in the grid of B gets a third column 480 wide.
pub(super) const WAITING: u64 = 3;
pub(super) const NEIGHBOUR: u64 = 2;

fn frame_on(output: tessera_backend::OutputId) -> Rect {
    let x = if output == SCREEN_A { 0 } else { AREA as i32 };
    rect(x, 0, AREA, 800)
}

pub(super) fn desk() -> Snapshot {
    let mut inventory = snapshot();
    inventory.screen = rect(0, 0, 2 * AREA, 800);
    inventory.outputs[0].frame = Some(frame_on(SCREEN_A));
    inventory.outputs[1].frame = Some(frame_on(SCREEN_B));
    inventory.windows = (1..=7)
        .map(|id| {
            let output = if id <= WAITING { SCREEN_A } else { SCREEN_B };
            let area = frame_on(output);
            window(id, output, rect(area.x() + 10, 10, 640, 700))
        })
        .collect();
    inventory
}

pub(super) const MINIMUMS: [(u64, u32); 7] = [
    (1, 500),
    (NEIGHBOUR, 480),
    (WAITING, 700),
    (4, 400),
    (5, 400),
    (6, 400),
    (7, 400),
];

/// The desk of the module, settled, with window 3 floating for lack of space.
pub(super) fn crowded(config: &str, inventory: Snapshot) -> Fixture {
    crowded_with(config, inventory, &MINIMUMS)
}

fn crowded_with(config: &str, inventory: Snapshot, minimums: &[(u64, u32)]) -> Fixture {
    let mut fx = fixture_with(config, Some(inventory));
    declare(&fx, minimums);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    let state = fx.session.state();
    for (name, layout) in [("A", LayoutId::Column), ("B", LayoutId::Grid)] {
        let output = output_id(&fx.session, name);
        assert_eq!(
            state.layouts()[&state.layout_slot(Some(output))].layout(),
            layout
        );
    }
    assert!(floats(&fx, WAITING), "the desk has no room for window 3");
    for id in (1..=7).filter(|id| *id != WAITING && listed(&fx, *id)) {
        assert!(tiled_on(&fx, id).is_some(), "window {id} is tiled");
    }
    fx
}

fn listed(fx: &Fixture, id: u64) -> bool {
    fx.session.state().window(WindowId::new(id)).is_some()
}

/// The name of the monitor that tiles window `id`.
pub(super) fn tiled_on(fx: &Fixture, id: u64) -> Option<&'static str> {
    let state = fx.session.state();
    let window = state.window(WindowId::new(id))?;
    (state.placement_class(window.id()) == Some(WindowPlacementClass::Tiled)).then(|| {
        if window.output() == output_id(&fx.session, "A") {
            "A"
        } else {
            "B"
        }
    })
}

/// Window 3 is tiled on `monitor`: its frame lies in that monitor, at its minimum or wider.
fn assert_returned(fx: &Fixture, monitor: &str) {
    assert_eq!(tiled_on(fx, WAITING), Some(monitor), "window 3 returns");
    let inventory = fx.shared.inventory.lock().unwrap();
    let info = inventory
        .as_ref()
        .unwrap()
        .window(WindowId::new(WAITING))
        .unwrap();
    let area = frame_on(if monitor == "A" { SCREEN_A } else { SCREEN_B });
    assert!(
        info.frame.width() >= 700
            && info.frame.x() >= area.x()
            && info.frame.x() + info.frame.width() as i32 <= area.x() + area.width() as i32,
        "the frame is a slot of {monitor}: {:?}",
        info.frame
    );
}

pub(super) fn edit(fx: &Fixture, change: impl FnOnce(&mut Snapshot)) {
    change(fx.shared.inventory.lock().unwrap().as_mut().unwrap());
}

/// The user moves window `id` to B.
fn move_to_b(fx: &Fixture, id: u64) {
    let frame = rect(AREA as i32 + 50, 50, 640, 700);
    edit(fx, |inventory| {
        let info = inventory
            .windows
            .iter_mut()
            .find(|w| w.window.raw() == id)
            .unwrap();
        info.output = Some(SCREEN_B);
        info.frame = frame;
        info.client = frame;
    });
    fx.push_event(BackendEvent::WindowFrameChanged {
        window: WindowId::new(id),
        frame,
    });
}

/// The relayout `event` asks for waits for an inventory, and window 2 closes before it comes.
fn close_while_a_relayout_is_owed(fx: &mut Fixture, event: BackendEvent) {
    *fx.shared.faults.fail_snapshot.lock().unwrap() = true;
    fx.push_event(event);
    fx.handle(Input::Tick).unwrap();
    *fx.shared.faults.fail_snapshot.lock().unwrap() = false;
    close(fx, NEIGHBOUR);
    settle(fx);
}

#[test]
fn case_a_a_window_closes_while_the_relayout_of_a_workspace_change_is_owed() {
    let mut fx = crowded(DESK, desk());
    let workspace = BackendEvent::WorkspaceChanged(tessera_core::WorkspaceId::new(0));
    close_while_a_relayout_is_owed(&mut fx, workspace);
    assert_returned(&fx, "A");
}

#[test]
fn case_a_a_window_closes_while_the_relayout_of_a_snapshot_is_owed() {
    let mut fx = crowded(DESK, desk());
    let epoch = fx.session.state().epoch;
    close_while_a_relayout_is_owed(&mut fx, BackendEvent::SnapshotReady { epoch, sequence: 1 });
    assert_returned(&fx, "A");
}

#[test]
fn case_b_a_tiled_neighbour_moves_to_the_other_monitor() {
    let mut fx = crowded(DESK, desk());
    move_to_b(&fx, NEIGHBOUR);
    settle(&mut fx);
    assert_eq!(tiled_on(&fx, NEIGHBOUR), Some("B"), "the neighbour moved");
    assert_returned(&fx, "A");
}

#[test]
fn case_c_a_window_closes_on_the_other_monitor() {
    let mut fx = crowded(DESK, desk());
    close(&mut fx, 4);
    settle(&mut fx);
    assert_returned(&fx, "B");
}

#[test]
fn case_d_the_user_drags_the_floating_window_to_a_monitor_with_room() {
    let mut inventory = desk();
    inventory.windows.retain(|w| w.window.raw() != 4);
    let mut fx = crowded(
        &format!("{DESK}overflow-policy: shrink-neighbors\n"),
        inventory,
    );
    move_to_b(&fx, WAITING);
    fx.push_event(BackendEvent::WindowDropped {
        window: WindowId::new(WAITING),
        target: tessera_backend::DropTarget::Position {
            x: AREA as i32 + 100,
            y: 60,
        },
    });
    settle(&mut fx);
    assert_returned(&fx, "B");
}

#[test]
fn case_e_the_windows_are_reevaluated() {
    let mut fx = crowded(DESK, desk());
    edit(&fx, |inventory| {
        inventory.windows.retain(|w| w.window.raw() != NEIGHBOUR);
    });
    fx.handle(Input::Command(Command::ReevaluateWindows))
        .unwrap();
    assert_returned(&fx, "A");
}

/// Minimums that fill A to the last pixel, so window 3 fits only without window margins.
const EXACT: [(u64, u32); 7] = [
    (1, 300),
    (NEIGHBOUR, 280),
    (WAITING, 700),
    (4, 400),
    (5, 400),
    (6, 400),
    (7, 400),
];
const MARGINS: &str = "window-margins: true\nwindow-margin-size: 10\n";

#[test]
fn case_e_the_configuration_is_reloaded() {
    let mut fx = crowded_with(&format!("{DESK}{MARGINS}"), desk(), &EXACT);
    std::fs::write(&fx.config, DESK).unwrap();
    fx.handle(Input::Reload).unwrap();
    settle(&mut fx);
    assert_returned(&fx, "A");
}

#[test]
fn case_e_the_reload_is_the_first_to_see_a_closed_window() {
    let mut fx = crowded(DESK, desk());
    edit(&fx, |inventory| {
        inventory.windows.retain(|w| w.window.raw() != NEIGHBOUR);
    });
    fx.handle(Input::Reload).unwrap();
    settle(&mut fx);
    assert_returned(&fx, "A");
}

#[test]
fn case_e_another_profile_becomes_active() {
    let config = format!(
        "{DESK}{MARGINS}profiles:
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
    let mut fx = crowded_with(&config, desk(), &EXACT);
    let clock = Arc::new(FakeWallClock::default());
    clock.set(monday(12));
    fx.session
        .install_context_profiles(Box::new(FakeContextProfiles::new(clock.clone())));
    settle(&mut fx);
    assert!(floats(&fx, WAITING), "the profile is not active yet");

    clock.set(monday(19));
    settle(&mut fx);
    assert!(fx.session.active_profile().is_some());
    assert_returned(&fx, "A");
}

/// Policy "float" leaves the neighbours alone: a window returns to a slot that already is
/// as wide as its minimum, never to one the neighbours have to shrink for.
#[test]
fn case_f_a_command_does_not_shrink_the_neighbours_under_the_policy_float() {
    let config = format!(
        "{}overflow-policy: float\n",
        DESK.replace("A: column", "A: tall")
    );
    let mut fx = fixture_with(&config, Some(desk()));
    fx.shared
        .min_widths
        .lock()
        .unwrap()
        .insert(WindowId::new(WAITING), 700);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    assert!(floats(&fx, WAITING), "half of A is narrower than 700");

    fx.handle(Input::Command(Command::FocusWindow(WindowId::new(1))))
        .unwrap();
    fx.handle(Input::Command(Command::SetMainPaneCount(2)))
        .unwrap();
    settle(&mut fx);
    assert!(floats(&fx, WAITING), "its natural slot is still 640 wide");
}

#[test]
fn a_window_the_user_floated_stays_floating_when_a_place_opens() {
    let mut fx = crowded(DESK, desk());
    fx.handle(Input::Command(Command::SetWindowFloating {
        window: WindowId::new(WAITING),
        floating: true,
    }))
    .unwrap();
    let stays = |fx: &Fixture| {
        let window = fx.session.state().window(WindowId::new(WAITING)).unwrap();
        assert_eq!(window.model.user_float(), Some(true));
        assert_eq!(tiled_on(fx, WAITING), None);
    };
    close(&mut fx, NEIGHBOUR);
    close(&mut fx, 4);
    settle(&mut fx);
    stays(&fx);
    fx.handle(Input::Command(Command::ReevaluateWindows))
        .unwrap();
    settle(&mut fx);
    stays(&fx);
    move_to_b(&fx, WAITING);
    settle(&mut fx);
    stays(&fx);
}
