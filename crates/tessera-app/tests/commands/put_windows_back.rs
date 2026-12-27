// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_app::wiring::Input;
use tessera_app_test_support::harness::*;
use tessera_core::Command;
#[test]
fn put_windows_back_after_crash_and_user_move() {
    let mut fx = fixture_off_plan(CONFIG);
    for w in &snapshot().windows {
        fx.shared
            .metadata
            .lock()
            .unwrap()
            .insert(w.window, app_metadata("editor", "Editor", "private"));
    }
    settle(&mut fx.session);
    let file = fx.config.with_file_name("first-frames.json");
    fx.session
        .handle(Input::Command(Command::Relaunch))
        .result
        .unwrap();
    assert!(file.exists());
    fx.session = reopen(&fx.config, &fx.shared);
    let result = fx
        .session
        .handle(Input::Command(Command::RestoreWindowPositions));
    result.result.unwrap();
    assert!(!fx.session.state().policy.tiling_enabled);
    settle(&mut fx.session);
    assert!(
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .windows
            .iter()
            .all(|w| w.frame == OFF_PLAN_FRAME)
    );
    let moved = tessera_core::geometry::Rect::new(50, 50, 400, 400).unwrap();
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows[0]
        .frame = moved;
    settle(&mut fx.session);
    fx.session
        .handle(Input::Command(Command::RestoreWindowPositions))
        .result
        .unwrap();
    fx.session.handle(Input::Shutdown).result.unwrap();
    assert!(!file.exists());
    assert_eq!(
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .windows[0]
            .frame,
        moved
    );
}

use std::time::Duration;
use tessera_app::message_ids::WINDOWS_NOT_BACK;
use tessera_backend::{BackendEvent, WindowId};
use tessera_config::first_frames::{Entry, load, save};
use tessera_core::observed::InitialFrame;

fn recorded() -> Fixture {
    let mut fx = fixture_off_plan("tiling-enabled: false\nfloat-small-windows: false\n");
    *fx.shared.apply_frames.lock().unwrap() = true;
    for w in &snapshot().windows {
        fx.shared
            .metadata
            .lock()
            .unwrap()
            .insert(w.window, app_metadata("app", "App", "secret"));
    }
    fx.tick();
    fx.handle(Input::Command(Command::EnableTiling)).unwrap();
    fx.tick();
    fx.tick();
    fx
}
fn back(fx: &mut Fixture) -> String {
    let handled = fx
        .session
        .handle(Input::Action("restore-window-positions".into()));
    handled.result.unwrap();
    assert_eq!(handled.feedback.len(), 1);
    handled.feedback[0].text.clone()
}
/// The put-back that cannot place a window: it says so.
fn incomplete(fx: &mut Fixture) {
    let handled = fx
        .session
        .handle(Input::Action("restore-window-positions".into()));
    let error = handled.result.unwrap_err();
    assert_eq!(error.message_id(), WINDOWS_NOT_BACK);
    shown_not_back(&handled.feedback);
    assert!(!fx.session.state().policy.tiling_enabled);
}
/// The user reads it once, from the tray and from a shortcut as well.
fn shown_not_back(feedback: &[tessera_ui::hud::HudNotice]) {
    let text = tessera_i18n::Localizer::with_locale("en").text(WINDOWS_NOT_BACK);
    let cards = feedback.iter().filter(|card| card.text.contains(&text));
    assert_eq!(cards.count(), 1, "{feedback:?}");
}
/// The entry of the tray is on while a window still has a place to go back to, and its answer
/// always reaches the user.
#[test]
fn the_tray_offers_the_put_back_only_while_a_window_is_away_from_its_place() {
    let off = |fx: &Fixture| tessera_app::wiring::tray_model(&fx.session).nothing_to_put_back;
    let mut fx = recorded();
    assert!(!off(&fx));
    *fx.shared.apply_frames.lock().unwrap() = false;
    let refused = fx
        .session
        .handle(Input::Action("restore-window-positions".into()));
    assert!(refused.feedback.iter().all(|notice| notice.always));
    assert!(!off(&fx), "a window did not answer");
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.session
        .handle(Input::Action("restore-window-positions".into()))
        .result
        .unwrap();
    fx.tick();
    fx.tick();
    assert!(off(&fx), "every window is back");
}

/// A key that cannot put a window back is an answer to the user, not a failure of the session.
#[test]
fn a_shortcut_that_cannot_put_a_window_back_says_so_and_the_session_goes_on() {
    let mut fx = recorded();
    *fx.shared.apply_frames.lock().unwrap() = false;
    fx.push_event(BackendEvent::ShortcutTriggered(
        tessera_backend::ShortcutAction::RestoreWindowPositions,
    ));
    let handled = fx.session.handle(Input::Tick);
    handled.result.unwrap();
    shown_not_back(&handled.feedback);
}

#[test]
fn put_back_without_inventory_always_shows_arrange_again() {
    for presentation in [false, true] {
        let mut fx = recorded();
        if presentation {
            fx.session
                .handle(Input::Action("toggle-presentation-mode".into()))
                .result
                .unwrap();
        }
        *fx.shared.faults.no_inventory.lock().unwrap() = true;
        let handled = fx
            .session
            .handle(Input::Action("restore-window-positions".into()));
        handled.result.unwrap();
        assert_eq!(handled.feedback.len(), 1, "presentation={presentation}");
        let notice = &handled.feedback[0];
        assert!(notice.always, "presentation={presentation}: {notice:?}");
        let (action, _) = notice.actions.as_ref().expect("Arrange again action");
        assert_eq!(action.action, tessera_ui::tray::TrayAction::ArrangeAgain);
        assert_eq!(
            action
                .label
                .resolve(&tessera_i18n::Localizer::with_locale("en")),
            "Arrange again"
        );
    }
}
#[test]
fn a_late_window_claims_its_entry_only_by_class_and_frame() {
    for command_first in [false, true] {
        let mut inv = snapshot();
        inv.windows.clear();
        inv.active_window = None;
        let mut fx = fixture_with("tiling-enabled: false\n", Some(inv));
        let path = fx.config.with_file_name("first-frames.json");
        let expected = rect(90, 90, 500, 500);
        let row = Entry {
            class: "Editor".into(),
            last: OFF_PLAN_FRAME,
            before_order: None,
            first: InitialFrame {
                frame: expected,
                extents: None,
            },
            user_float: None,
            own_size: None,
        };
        save(
            &path,
            &[
                row.clone(),
                Entry {
                    class: "Other".into(),
                    first: InitialFrame {
                        frame: rect(2, 2, 300, 300),
                        extents: None,
                    },
                    ..row
                },
            ],
        )
        .unwrap();
        fx.session = reopen(&fx.config, &fx.shared);
        *fx.shared.apply_frames.lock().unwrap() = true;
        if command_first {
            assert!(back(&mut fx).contains("no window"));
        }
        for (i, class, frame) in [
            (4, "Editor", rect(20, 20, 500, 500)),
            (5, "Editor", OFF_PLAN_FRAME),
            (6, "Other", OFF_PLAN_FRAME),
        ] {
            let w = window(i, SCREEN_A, frame);
            fx.shared
                .metadata
                .lock()
                .unwrap()
                .insert(w.window, app_metadata("app", class, "private"));
            fx.push_event(BackendEvent::WindowAppeared(w.window));
            fx.shared
                .inventory
                .lock()
                .unwrap()
                .as_mut()
                .unwrap()
                .windows
                .push(w);
            fx.tick();
        }
        assert!(back(&mut fx).starts_with("Windows are back"));
        fx.tick();
        fx.tick();
        let inventory = fx.shared.inventory.lock().unwrap();
        let frame = |id| {
            inventory
                .as_ref()
                .unwrap()
                .window(WindowId::new(id))
                .unwrap()
                .frame
        };
        assert_eq!(frame(4), rect(20, 20, 500, 500));
        assert_eq!(frame(5), expected);
        assert_eq!(frame(6), rect(2, 2, 300, 300));
        drop(inventory);
        fx.handle(Input::Shutdown).unwrap();
        assert!(!path.exists());
    }
}

#[test]
fn a_user_move_is_the_start_only_if_tessera_then_arranges() {
    for arrange in [false, true] {
        let mut fx = fixture_off_plan("tiling-enabled: false\n");
        *fx.shared.apply_frames.lock().unwrap() = true;
        let frame = rect(31, 40, 600, 600);
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .windows[0]
            .frame = frame;
        fx.push_event(BackendEvent::WindowFrameChanged {
            window: WindowId::new(1),
            frame,
        });
        fx.tick();
        if arrange {
            fx.handle(Input::Command(Command::EnableTiling)).unwrap();
            fx.tick();
        }
        let reply = fx.session.handle(Input::Shutdown);
        reply.result.unwrap();
        assert!(reply.feedback.is_empty());
        assert_eq!(
            fx.shared
                .inventory
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .windows[0]
                .frame,
            frame
        );
    }
}
#[test]
fn ignored_orders_can_be_retried_and_reenabling_preserves_the_original() {
    for enable in [false, true] {
        let mut fx = recorded();
        let clock = fx.manual_clock();
        *fx.shared.apply_frames.lock().unwrap() = false;
        incomplete(&mut fx);
        if enable {
            fx.handle(Input::Command(Command::EnableTiling)).unwrap();
        }
        for _ in 0..20 {
            clock.advance(Duration::from_secs(2));
            fx.tick();
        }
        *fx.shared.apply_frames.lock().unwrap() = true;
        back(&mut fx);
        for _ in 0..4 {
            clock.advance(Duration::from_secs(1));
            fx.tick();
        }
        assert!(
            fx.shared
                .inventory
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .windows
                .iter()
                .all(|w| w.frame == OFF_PLAN_FRAME)
        );
        assert!(back(&mut fx).contains("already in place"));
    }
}
#[test]
fn the_mirror_is_removed_on_close_or_quit_and_waiting_entries_survive_only_a_crash() {
    for close in [true, false] {
        let mut fx = recorded();
        let path = fx.config.with_file_name("first-frames.json");
        fx.handle(Input::Command(Command::Relaunch)).unwrap();
        assert_eq!(load(&path).unwrap().len(), 3);
        if close {
            let mut inv = snapshot();
            inv.windows.clear();
            inv.active_window = None;
            *fx.shared.inventory.lock().unwrap() = Some(inv);
            for w in snapshot().windows {
                fx.push_event(BackendEvent::WindowDisappeared(w.window));
            }
            fx.tick();
            fx.write_scheduled_save();
            assert!(!path.exists());
        } else {
            fx.shared
                .inventory
                .lock()
                .unwrap()
                .as_mut()
                .unwrap()
                .windows
                .pop();
            fx.session = reopen(&fx.config, &fx.shared);
            fx.handle(Input::Shutdown).unwrap();
            assert!(!path.exists());
        }
    }
}
#[test]
fn put_windows_back_warns_once_on_disk_failure() {
    let mut fx = recorded();
    std::fs::create_dir(fx.config.with_file_name("first-frames.json")).unwrap();
    let (_, log) = capture_logs("warn", || {
        for _ in 0..2 {
            fx.handle(Input::Command(Command::Relaunch)).unwrap();
        }
    });
    assert_eq!(log.matches("first-frames.json").count(), 1);
    assert!(back(&mut fx).contains("Windows are back"));
}
#[test]
fn put_windows_back_records_floating_placement_before_submission() {
    let mut fx = fixture(
        "floating:\n  - id: Tool\n    float-placement: {x_percent: 10, y_percent: 10, width_percent: 40, height_percent: 40}\n",
    );
    let id = WindowId::new(40);
    fx.shared
        .metadata
        .lock()
        .unwrap()
        .insert(id, app_metadata("app", "Tool", "private"));
    let mut inv = snapshot();
    inv.windows.push(window(40, SCREEN_A, OFF_PLAN_FRAME));
    *fx.shared.inventory.lock().unwrap() = Some(inv);
    fx.push_event(BackendEvent::WindowAppeared(id));
    fx.tick();
    assert_eq!(
        fx.session
            .state()
            .window(id)
            .unwrap()
            .model
            .initial
            .unwrap()
            .frame,
        OFF_PLAN_FRAME
    );
}

#[test]
fn quit_uses_the_outputs_still_connected_when_it_reads_the_desktop() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.tick();
    {
        let mut guard = fx.shared.inventory.lock().unwrap();
        let inv = guard.as_mut().unwrap();
        inv.outputs.pop();
        inv.screen = OUTPUT_A_FRAME;
        inv.windows[2].output = Some(SCREEN_A);
        inv.windows[2].frame = rect(20, 20, 400, 400);
    }
    fx.handle(Input::Shutdown).unwrap();
    assert_eq!(
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .windows[2]
            .frame,
        OUTPUT_A_FRAME
    );
}
#[test]
fn already_at_target_is_forgotten_before_the_next_user_move() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    for w in snapshot().windows {
        fx.shared
            .metadata
            .lock()
            .unwrap()
            .insert(w.window, app_metadata("app", "Editor", "x"));
    }
    fx.tick();
    fx.handle(Input::Command(Command::Relaunch)).unwrap();
    let path = fx.config.with_file_name("first-frames.json");
    assert!(path.exists());
    assert!(back(&mut fx).contains("already"));
    fx.tick();
    fx.tick();
    fx.write_scheduled_save();
    assert!(!path.exists());
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows[0]
        .frame = OFF_PLAN_FRAME;
    back(&mut fx);
    assert_eq!(
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .windows[0]
            .frame,
        OFF_PLAN_FRAME
    );
}
#[test]
fn scratchpad_and_monitor_moves_remember_a_floating_window() {
    for actions in [
        &[
            "assign-scratchpad",
            "toggle-scratchpad",
            "toggle-scratchpad",
        ][..],
        &["throw-screen-2"][..],
    ] {
        let mut fx = fixture_off_plan("floating: ['*']\n");
        let id = WindowId::new(1);
        fx.shared
            .metadata
            .lock()
            .unwrap()
            .insert(id, app_metadata("app", "Editor", "x"));
        fx.session = reopen(&fx.config, &fx.shared);
        fx.tick();
        assert!(
            fx.session
                .state()
                .window(id)
                .unwrap()
                .model
                .initial
                .is_none()
        );
        for action in actions {
            fx.handle(Input::Action((*action).into())).unwrap();
            fx.tick();
        }
        assert_eq!(
            fx.session
                .state()
                .window(id)
                .unwrap()
                .model
                .initial
                .map(|f| f.frame),
            Some(OFF_PLAN_FRAME),
            "{actions:?}"
        );
    }
}

#[test]
fn a_refusal_does_not_block_other_windows() {
    let mut fx = recorded();
    let id = WindowId::new(1);
    *fx.shared.faults.deny_geometry_window.lock().unwrap() = Some(id);
    incomplete(&mut fx);
    fx.tick();
    assert!(
        fx.session
            .state()
            .window(id)
            .unwrap()
            .model
            .initial
            .is_some()
    );
    assert_eq!(
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .windows[1]
            .frame,
        OFF_PLAN_FRAME
    );
}

/// The window ignored the order, the user then placed it by hand, and Tessera quits.
#[test]
fn quit_leaves_a_window_the_user_moved_after_an_ignored_put_back() {
    let mut fx = recorded();
    let clock = fx.manual_clock();
    *fx.shared.apply_frames.lock().unwrap() = false;
    incomplete(&mut fx);
    for _ in 0..20 {
        clock.advance(Duration::from_secs(2));
        fx.tick();
    }
    let by_hand = rect(50, 60, 400, 400);
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows[0]
        .frame = by_hand;
    fx.push_event(BackendEvent::WindowFrameChanged {
        window: WindowId::new(1),
        frame: by_hand,
    });
    fx.tick();
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Shutdown).unwrap();
    assert_eq!(
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .windows[0]
            .frame,
        by_hand
    );
}

/// A clean quit deletes the file in every case, a damaged one included.
#[test]
fn a_clean_quit_deletes_a_damaged_file() {
    let mut fx = fixture_off_plan("tiling-enabled: false\n");
    let path = fx.config.with_file_name("first-frames.json");
    std::fs::write(&path, "{ not json").unwrap();
    fx.session = reopen(&fx.config, &fx.shared);
    fx.tick();
    fx.handle(Input::Shutdown).unwrap();
    assert!(!path.exists());
}

/// A damaged file is evidence: it stays until there is something to write or the user quits.
#[test]
fn a_damaged_file_stays_until_a_window_is_arranged() {
    let mut fx = fixture_off_plan("tiling-enabled: false\n");
    let path = fx.config.with_file_name("first-frames.json");
    std::fs::write(&path, "{ not json").unwrap();
    fx.session = reopen(&fx.config, &fx.shared);
    let clock = fx.manual_clock();
    for _ in 0..5 {
        clock.advance(Duration::from_secs(2));
        fx.tick();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
}

fn crash_fixture(small: bool) -> Fixture {
    let mut inventory = inventory_with_window_four();
    if small {
        *inventory.windows.last_mut().unwrap() = window(4, SCREEN_A, rect(20, 20, 300, 200));
    }
    let mut fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    for id in 1..=4 {
        fx.shared
            .metadata
            .lock()
            .unwrap()
            .insert(WindowId::new(id), app_metadata("app", "Editor", "x"));
    }
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    fx.handle(Input::Action("expand-main".into())).unwrap();
    fx.tick();
    fx.write_scheduled_save();
    fx
}

#[test]
fn small_tiles_stay_tiles_after_a_crash() {
    let mut fx = crash_fixture(false);
    let frames = |fx: &Fixture| {
        [1, 2, 4].map(|n| {
            let w = fx.session.state().window(WindowId::new(n)).unwrap();
            assert!(!w.is_floating(), "{n}: {:?}", w.float_cause());
            w.observed.frame.unwrap()
        })
    };
    let before = frames(&fx);
    assert_eq!((before[1].width(), before[1].height()), (450, 400));
    fx.session = reopen(&fx.config, &fx.shared);
    fx.handle(Input::Start).unwrap();
    fx.tick();
    assert_eq!(frames(&fx), before);
}

#[test]
fn a_small_window_floats_after_a_crash() {
    let mut fx = crash_fixture(true);
    let check = |fx: &Fixture| {
        let w = fx.session.state().window(WindowId::new(4)).unwrap();
        assert!(w.is_floating());
        assert_eq!(w.observed.frame, Some(rect(20, 20, 300, 200)));
    };
    check(&fx);
    fx.session = reopen(&fx.config, &fx.shared);
    fx.handle(Input::Start).unwrap();
    fx.tick();
    check(&fx);
}

#[test]
fn broken_configuration_put_windows_back_restores_the_recorded_frames_without_saving() {
    let mut fx = recorded();
    fx.session
        .handle(Input::Command(Command::Relaunch))
        .result
        .unwrap();
    let bad = b"window-max-count: ]";
    std::fs::write(&fx.config, bad).unwrap();
    fx.session = reopen(&fx.config, &fx.shared);
    settle(&mut fx.session);
    assert!(back(&mut fx).contains("paused"));
    settle(&mut fx.session);
    assert!(
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .windows
            .iter()
            .all(|w| w.frame == OFF_PLAN_FRAME)
    );
    assert_eq!(std::fs::read(&fx.config).unwrap(), bad);
    assert!(!fx.session.state().policy.tiling_enabled);
}
