// SPDX-License-Identifier: GPL-3.0-or-later
//! A relaunch leaves the windows where they are. The next run knows which ones were tiles.
use tessera_app::wiring::Input;
use tessera_app_test_support::harness::*;
use tessera_backend::WindowId;
use tessera_core::Command;
use tessera_core::geometry::Rect;

/// Four windows that `bsp` tiles, the last two below `small-window-size`, and a small dialog.
fn desk() -> Fixture {
    let mut inventory = snapshot();
    inventory.windows = (1..=5)
        .map(|id| {
            let side = if id == 5 { 200 } else { 600 };
            window(id, SCREEN_A, rect(10 * id as i32, 10, side, side))
        })
        .collect();
    let mut fx = fixture_with("layouts: [bsp]\n", Some(inventory));
    *fx.shared.apply_frames.lock().unwrap() = true;
    for id in 1..=5 {
        // Window 4 has a class of its own: a record of another window must not fit it.
        let class = if id == 4 { "Other" } else { "App" };
        let metadata = app_metadata("app", class, "private");
        let mut all = fx.shared.metadata.lock().unwrap();
        all.insert(WindowId::new(id), metadata);
    }
    settle(&mut fx.session);
    fx
}

fn focus(fx: &mut Fixture, id: u64) {
    let mut inventory = fx.shared.inventory.lock().unwrap();
    inventory.as_mut().unwrap().active_window = Some(WindowId::new(id));
    drop(inventory);
    settle(&mut fx.session);
}

fn relaunch(fx: &mut Fixture) {
    fx.handle(Input::Command(Command::Relaunch)).unwrap();
    fx.session = reopen(&fx.config, &fx.shared);
    settle(&mut fx.session);
}

fn floating(fx: &Fixture) -> Vec<u64> {
    let windows = fx.session.state().windows.values();
    let floating = windows.filter(|w| w.is_floating());
    floating.map(|w| w.id().raw()).collect()
}

fn frames(fx: &Fixture) -> Vec<Rect> {
    let inventory = fx.shared.inventory.lock().unwrap();
    let windows = inventory.as_ref().unwrap().windows.iter();
    windows.map(|w| w.frame).collect()
}

#[test]
fn a_small_tile_is_a_tile_and_a_small_dialog_floats_after_a_relaunch() {
    let mut fx = desk();
    let before = frames(&fx);
    assert!(before[3].width() < 500 && before[3].height() < 500);
    assert_eq!(floating(&fx), [5]);

    relaunch(&mut fx);

    assert_eq!(floating(&fx), [5]);
    assert_eq!(frames(&fx), before);
}

/// The relaunch comes before the main window and a small tile took each other's place.
#[test]
fn a_small_tile_that_has_not_moved_yet_is_a_tile_after_a_relaunch() {
    let mut fx = desk();
    let clock = fx.manual_clock();
    focus(&mut fx, 4);
    let slow = std::time::Duration::from_millis(300);
    let mut delays = fx.shared.apply_delay.lock().unwrap();
    delays.extend([1, 4].map(|id| (WindowId::new(id), slow)));
    drop(delays);
    let old = frames(&fx);
    fx.handle(Input::Command(Command::SwapMain)).unwrap();
    assert_eq!(frames(&fx), old, "the setup: no window has moved yet");

    fx.handle(Input::Command(Command::Relaunch)).unwrap();
    clock.advance(slow);
    fx.shared.land_late_frames();
    assert_eq!(frames(&fx)[0], old[3], "the setup: the windows moved after");
    fx.session = reopen(&fx.config, &fx.shared);
    settle(&mut fx.session);

    assert_eq!(floating(&fx), [5]);
}

/// The window that the user floated was large on its own, so only the record of the choice keeps
/// it out of the layout. The user made it small in one case.
#[test]
fn a_window_the_user_floated_floats_after_a_relaunch() {
    for own in [rect(300, 200, 640, 560), rect(300, 200, 300, 300)] {
        let mut fx = desk();
        focus(&mut fx, 2);
        fx.handle(Input::Command(Command::ToggleFloat)).unwrap();
        settle(&mut fx.session);
        let mut inventory = fx.shared.inventory.lock().unwrap();
        inventory.as_mut().unwrap().windows[1].frame = own;
        inventory.as_mut().unwrap().windows[1].client = own;
        drop(inventory);
        settle(&mut fx.session);
        assert_eq!(floating(&fx), [2, 5]);
        let before = frames(&fx);
        assert_eq!(before[1], own);

        relaunch(&mut fx);

        assert_eq!(floating(&fx), [2, 5], "{own:?}");
        assert_eq!(frames(&fx), before, "{own:?}");
    }
}

/// Tessera moved the window while it was small, so its first frame is small too. It became a tile
/// only after it grew.
#[test]
fn a_small_window_that_grew_into_a_tile_is_a_tile_after_a_relaunch() {
    let mut fx = desk();
    let output = output_id(&fx.session, "B");
    let window = WindowId::new(5);
    fx.handle(Input::Command(Command::MoveWindowToOutput {
        window,
        output,
    }))
    .unwrap();
    settle(&mut fx.session);
    assert_eq!(floating(&fx), [5]);
    let mut inventory = fx.shared.inventory.lock().unwrap();
    let grown = &mut inventory.as_mut().unwrap().windows[4];
    grown.frame = rect(grown.frame.x(), grown.frame.y(), 600, 600);
    grown.client = grown.frame;
    drop(inventory);
    settle(&mut fx.session);
    assert!(floating(&fx).is_empty(), "the setup");

    relaunch(&mut fx);

    assert!(floating(&fx).is_empty());
}

/// Without the record, a window is judged by the size it has.
#[test]
fn without_the_record_a_small_tile_floats_after_a_relaunch() {
    let mut fx = desk();
    fx.handle(Input::Command(Command::Relaunch)).unwrap();
    std::fs::remove_file(fx.config.with_file_name("first-frames.json")).unwrap();
    fx.session = reopen(&fx.config, &fx.shared);
    settle(&mut fx.session);
    assert_eq!(floating(&fx), [3, 4, 5]);
}

#[test]
fn a_small_tile_that_never_moves_stays_tiled_after_relaunch() {
    let mut fx = desk();
    let _clock = fx.manual_clock();
    focus(&mut fx, 4);
    let old = frames(&fx);
    assert!(old[3].width() < 500 && old[3].height() < 500);
    let tile = WindowId::new(4);
    fx.shared
        .apply_delay
        .lock()
        .unwrap()
        .insert(tile, std::time::Duration::from_secs(5));
    fx.handle(Input::Command(Command::SwapMain)).unwrap();
    fx.handle(Input::Command(Command::Relaunch)).unwrap();
    assert_eq!(frames(&fx)[3], old[3]);
    assert!(
        fx.shared
            .late_frames
            .lock()
            .unwrap()
            .iter()
            .any(|&(_, id, target)| id == tile && target == old[0])
    );
    fx.session = reopen(&fx.config, &fx.shared);
    settle(&mut fx.session);
    assert_eq!(floating(&fx), [5]);
    assert_eq!(
        fx.session
            .state()
            .window(tile)
            .unwrap()
            .model
            .initial
            .unwrap()
            .frame,
        rect(40, 10, 600, 600)
    );
}

#[test]
fn the_ordered_frame_wins_when_two_windows_of_one_class_swap() {
    use tessera_config::first_frames::{load, save};
    let mut fx = desk();
    let clock = fx.manual_clock();
    focus(&mut fx, 3);
    let old = frames(&fx);
    let delay = std::time::Duration::from_millis(300);
    fx.shared
        .apply_delay
        .lock()
        .unwrap()
        .extend([(WindowId::new(1), delay), (WindowId::new(3), delay * 2)]);
    fx.handle(Input::Command(Command::SwapMain)).unwrap();
    fx.handle(Input::Command(Command::Relaunch)).unwrap();
    assert_eq!(frames(&fx), old);

    // Put window 3 first in the file. Its old frame will also fit window 1.
    let path = fx.config.with_file_name("first-frames.json");
    let mut rows = load(&path).unwrap();
    rows.sort_by_key(|row| row.first.frame != rect(30, 10, 600, 600));
    assert_eq!(rows[0].last, old[0]);
    save(&path, &rows).unwrap();
    clock.advance(delay);
    fx.shared.land_late_frames();
    assert_eq!(frames(&fx)[0], old[2]);
    assert_eq!(frames(&fx)[2], old[2]);

    fx.session = reopen(&fx.config, &fx.shared);
    settle(&mut fx.session);
    for id in [1, 3] {
        let window = fx.session.state().window(WindowId::new(id)).unwrap();
        assert_eq!(
            window.model.initial.unwrap().frame,
            rect(10 * id as i32, 10, 600, 600)
        );
    }
}
