// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray's "Reorganize windows now" puts a window the user moved back on its
//! tile, through the same session input the tray activation reaches.

#[allow(unused_imports)]
use crate::ui_and_parity::common;
use common::*;

use tessera_app::wiring::{Input, Reply};
use tessera_backend::facets::WindowMetadata;
use tessera_backend::{MinimumClientSize, WindowId};
use tessera_core::Command;
use tessera_core::geometry::Rect;
use tessera_ui::tray::TrayAction;

/// The frame the fake window manager keeps for `window` now.
fn frame_of(fx: &Fixture, window: u64) -> Rect {
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .clone()
        .unwrap_or_else(snapshot)
        .windows
        .iter()
        .find(|info| info.window.raw() == window)
        .map(|info| info.frame)
        .expect("the window is in the inventory")
}

/// The user drags window 2 away from its tile.
fn user_moves(fx: &Fixture, window: u64, to: Rect) {
    let mut guard = fx.shared.inventory.lock().unwrap();
    let inventory = guard.get_or_insert_with(snapshot);
    let info = inventory
        .windows
        .iter_mut()
        .find(|info| info.window.raw() == window)
        .expect("the window is in the inventory");
    info.frame = to;
    info.client = to;
}

fn tiled_fixture() -> Fixture {
    let mut fx = fixture(CONFIG);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(tessera_app::wiring::Input::Start).unwrap();
    fx.tick();
    fx
}

#[test]
fn tray_rearrange_restores_a_window_the_user_moved_before_any_tick_saw_it() {
    let mut fx = tiled_fixture();
    let tile = frame_of(&fx, 2);
    let dragged = rect(13, 17, 333, 222);
    user_moves(&fx, 2, dragged);

    let reply = fx
        .session
        .handle(Input::Tray(TrayAction::Reevaluate))
        .result
        .expect("rearrange succeeds");
    assert_eq!(reply, Reply::Applied);

    assert_eq!(
        frame_of(&fx, 2),
        tile,
        "the tray's rearrange must put the moved window back on its tile"
    );
}

#[test]
fn tray_rearrange_restores_a_window_the_user_moved_after_ticks_saw_it() {
    let mut fx = tiled_fixture();
    let tile = frame_of(&fx, 2);
    // The window manager refuses the frames the ticks request, so the ticks
    // see the moved window and leave it displaced.
    *fx.shared.apply_frames.lock().unwrap() = false;
    let dragged = rect(13, 17, 333, 222);
    user_moves(&fx, 2, dragged);
    fx.tick();
    fx.tick();
    assert_eq!(
        frame_of(&fx, 2),
        dragged,
        "precondition: the ticks alone leave the moved window displaced"
    );

    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.session
        .handle(Input::Tray(TrayAction::Reevaluate))
        .result
        .expect("rearrange succeeds");

    assert_eq!(
        frame_of(&fx, 2),
        tile,
        "the tray's rearrange must put the moved window back on its tile"
    );
}

/// A window the window manager did not move on the orders it was given exhausts
/// the conciliator's budget and is given up. The user's explicit request
/// ("Reorganize windows now") is a new request: it must be sent again, not
/// swallowed because the same frame is already planned.
#[test]
fn tray_rearrange_sends_again_the_frames_a_given_up_order_left_unapplied() {
    let mut fx = fixture_off_plan(CONFIG);
    let clock = fx.manual_clock();
    fx.handle(Input::Start).unwrap();
    // The window manager ignores every frame request: the budget runs out.
    for _ in 0..12 {
        clock.advance(std::time::Duration::from_secs(2));
        fx.tick();
    }
    let _ = fx.shared.take();
    clock.advance(std::time::Duration::from_secs(2));
    fx.tick();
    assert!(
        !fx.shared
            .take()
            .iter()
            .any(|line| line.starts_with("geometry:")),
        "precondition: the conciliator gave up and sends nothing more by itself"
    );

    // The window manager works again; the user asks for the rearrangement.
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.session
        .handle(Input::Tray(TrayAction::Reevaluate))
        .result
        .expect("rearrange succeeds");

    let log = fx.shared.take();
    assert!(
        log.iter().any(|line| line.starts_with("geometry:")),
        "the tray's rearrange must request the frames again, log: {log:?}"
    );
}

const DESK: &str = "\
per-workspace-layouts: false
layouts: [column, grid]
independent-layouts-per-output: true
tessera-output-layouts: { A: column, B: grid }
";

/// Two monitors of 1000 px with a layout each and a stored split on A: windows 1 and 2 in
/// columns on A, window 3 in the grid of B. Every window is titled `W<id>` and at least
/// `minimums` wide.
fn desk(minimums: [u32; 3]) -> Fixture {
    let mut fx = fixture(DESK);
    for (id, width) in (1..).zip(minimums) {
        fx.shared.metadata.lock().unwrap().insert(
            WindowId::new(id),
            WindowMetadata {
                title: format!("W{id}"),
                minimum_size: Some(MinimumClientSize { width, height: 100 }),
                ..WindowMetadata::default()
            },
        );
    }
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    fx.handle(Input::Command(Command::SetActiveWindow(Some(
        WindowId::new(1),
    ))))
    .unwrap();
    fx.handle(Input::Command(Command::ExpandMain)).unwrap();
    fx.tick();
    fx.tick();
    fx.take_feedback();
    fx
}

/// Presses the tray entry and returns the one notice it answers with.
fn reorganize(fx: &mut Fixture) -> String {
    fx.shared.take();
    fx.handle(Input::Tray(TrayAction::Reevaluate)).unwrap();
    let notices = fx.take_feedback();
    assert_eq!(notices.len(), 1, "one notice: {notices:?}");
    // Fluent isolates each argument in direction marks.
    notices[0].replace(['\u{2068}', '\u{2069}'], "")
}

fn is_floating(fx: &Fixture, id: u64) -> bool {
    let window = fx.session.state().window(WindowId::new(id)).unwrap();
    window.is_floating()
}

#[test]
fn every_monitor_gets_its_own_layout_and_split_back() {
    let mut fx = desk([100, 100, 100]);
    let tiles = [1, 2, 3].map(|id| frame_of(&fx, id));
    assert!(tiles[0].width() > tiles[1].width(), "the split is stored");
    for id in [1, 2, 3] {
        user_moves(&fx, id, rect(13, 17, 333, 222));
    }

    let notice = reorganize(&mut fx);

    assert_eq!([1, 2, 3].map(|id| frame_of(&fx, id)), tiles);
    assert_eq!(notice, "3 windows in place");
}

#[test]
fn a_press_with_nothing_to_do_says_so() {
    let mut fx = desk([100, 100, 100]);
    assert_eq!(reorganize(&mut fx), "The windows are already in place");
}

#[test]
fn a_window_that_finds_room_again_returns_and_is_named() {
    let mut fx = desk([500, 700, 400]);
    assert!(
        is_floating(&fx, 2),
        "500 + 700 do not fit A, 400 + 700 not B"
    );
    let mut inventory = fx.shared.inventory.lock().unwrap();
    let windows = &mut inventory.as_mut().unwrap().windows;
    windows.retain(|info| info.window.raw() != 1);
    drop(inventory);

    let notice = reorganize(&mut fx);

    assert!(!is_floating(&fx, 2));
    assert_eq!(frame_of(&fx, 2), OUTPUT_A_FRAME);
    assert_eq!(notice, "2 windows in place\nBack in the layout: W2");
}

#[test]
fn a_window_that_still_finds_no_room_is_named() {
    let mut fx = desk([500, 700, 400]);
    let notice = reorganize(&mut fx);
    assert!(is_floating(&fx, 2));
    assert_eq!(
        notice,
        "The windows are already in place\nNo room in the layout: W2"
    );
}

#[test]
fn a_window_the_user_floated_stays_where_it_is() {
    let mut fx = desk([100, 100, 100]);
    fx.handle(Input::Command(Command::SetWindowFloating {
        window: WindowId::new(2),
        floating: true,
    }))
    .unwrap();
    fx.tick();
    fx.take_feedback();
    let place = rect(40, 50, 640, 500);
    user_moves(&fx, 2, place);

    let notice = reorganize(&mut fx);

    assert!(is_floating(&fx, 2));
    assert_eq!(frame_of(&fx, 2), place);
    assert!(!notice.contains("W2"), "a choice is no failure: {notice}");
}

#[test]
fn a_monitor_whose_layout_cannot_run_is_named_and_the_others_are_arranged() {
    let mut fx = desk([100, 100, 0]);
    let tiles = [1, 2].map(|id| frame_of(&fx, id));
    user_moves(&fx, 1, rect(13, 17, 333, 222));
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let inventory = inventory.as_mut().unwrap();
        // Two windows and one pixel.
        let sliver = rect(1000, 0, 1, 1);
        inventory.outputs[1].frame = Some(sliver);
        fx.shared
            .work_areas
            .lock()
            .unwrap()
            .insert(SCREEN_B, sliver);
        inventory.windows[2] = window(4, SCREEN_B, rect(1000, 0, 640, 700));
        inventory
            .windows
            .push(window(5, SCREEN_B, rect(1000, 0, 640, 700)));
    }

    let notice = reorganize(&mut fx);

    assert_eq!([1, 2].map(|id| frame_of(&fx, id)), tiles);
    assert_eq!(
        notice,
        "2 windows in place\nMonitor B not arranged: area is too small for the requested layout"
    );
}

#[test]
fn while_tiling_is_paused_the_command_says_so_and_moves_nothing() {
    let mut fx = desk([100, 100, 100]);
    fx.handle(Input::Command(Command::DisableTiling)).unwrap();
    fx.tick();
    fx.take_feedback();
    let place = rect(40, 50, 640, 500);
    user_moves(&fx, 2, place);
    fx.shared.take();

    let model = tessera_app::wiring::tray_model(&fx.session);
    let menu = tessera_ui::toolkit::tray::tray_menu(&model);
    let entry = menu
        .nodes()
        .find(|node| node.id.to_string() == "tray/menu/reevaluate")
        .unwrap();
    assert!(!entry.enabled, "the entry has nothing to do");

    fx.handle(Input::Action("reevaluate-windows".into()))
        .unwrap();
    assert_eq!(
        fx.take_feedback(),
        ["Window organization is paused."],
        "the shortcut answers"
    );
    assert_eq!(frame_of(&fx, 2), place);
    assert!(requested_frames(&fx.shared.take()).is_empty());
}
