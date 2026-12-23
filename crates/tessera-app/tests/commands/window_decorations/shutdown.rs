// SPDX-License-Identifier: GPL-3.0-or-later
//! The exit: every decoration Tessera took comes back, and every window goes
//! back to the frame it had.

use crate::window_decorations::common::count;
use crate::window_decorations::fake::{EXTENTS, id, inventory};
use crate::window_decorations::fixture::{
    HIDE_TILED, fixture, fixture_with, hides, left_bare_fixture, restores, set_fullscreen,
    set_minimized,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tessera_app::message_ids;
use tessera_app::runtime::daemon::DaemonNotifier;
use tessera_app::runtime::poller::stop_controller;
use tessera_app::wiring::{Input, Reply};
use tessera_backend::{DecorationRefusal, FrameExtents};
use tessera_core::geometry::Rect;
use tessera_ui::tray::TrayAction;

#[test]
fn a_clean_shutdown_restores_every_window() {
    let mut fx = fixture(HIDE_TILED);
    fx.tick();
    fx.tick();
    assert!(fx.decor.is_hidden(id(1)) && fx.decor.is_hidden(id(2)));
    fx.decor.take();

    fx.session.handle(Input::Shutdown).result.unwrap();

    assert_eq!(fx.decor.take(), vec!["restore:1,2".to_owned()], "one batch");
    for window in [1, 2, 3] {
        assert!(!fx.decor.is_hidden(id(window)), "window {window}");
        assert_eq!(fx.window(id(window)).extents, Some(EXTENTS));
    }
}

#[test]
fn quitting_from_the_tray_puts_every_window_back_in_its_original_frame() {
    let mut fx = fixture(HIDE_TILED);
    // The frames the windows had when the session first saw them.
    let first = inventory();
    let originals: Vec<Rect> = [1, 2, 3]
        .map(|window| first.window(id(window)).unwrap().frame)
        .to_vec();
    for _ in 0..4 {
        fx.tick();
    }
    assert!(fx.decor.is_hidden(id(1)) && fx.decor.is_hidden(id(2)));
    assert_ne!(fx.window(id(1)).frame, originals[0], "the window is tiled");

    // The poll loop sees `Reply::Quit` and stops the controller the way a
    // termination signal does.
    let handled = fx.session.handle(Input::Tray(TrayAction::Quit));
    assert_eq!(handled.result.unwrap(), Reply::Quit);
    let localizer = tessera_i18n::Localizer::with_locale("en");
    stop_controller(
        &mut fx.session,
        &DaemonNotifier::with_notify(|_| Ok(())),
        &localizer,
    );

    for (window, original) in [1, 2, 3].into_iter().zip(originals) {
        let info = fx.window(id(window));
        assert_eq!(info.frame, original, "window {window} is where it started");
        assert_eq!(info.extents, Some(EXTENTS), "window {window} is decorated");
        assert!(!fx.decor.is_hidden(id(window)));
    }
}

#[test]
fn a_terminal_backend_failure_puts_every_window_back_before_quitting() {
    let mut fx = fixture(HIDE_TILED);
    let first = inventory();
    let originals: Vec<Rect> = [1, 2, 3]
        .map(|window| first.window(id(window)).unwrap().frame)
        .to_vec();
    for _ in 0..4 {
        fx.tick();
    }
    assert!(fx.decor.is_hidden(id(1)) && fx.decor.is_hidden(id(2)));

    // The poll loop gives up after its streak of failed reconciliations: it
    // stops the controller the way a termination signal does, then quits
    // with the error.
    let error = tessera_app::AppError::backend_runtime("inventory lost");
    let sent = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&sent);
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let terminal = tessera_app::runtime::poller::stop_after_backend_failure(
        &mut fx.session,
        &DaemonNotifier::with_notify(move |notification| {
            recorded.lock().unwrap().push(notification);
            Ok(())
        }),
        &localizer,
        error.clone(),
    );

    assert_eq!(terminal, error, "the error still ends the run");
    assert_eq!(sent.lock().unwrap().len(), 1, "the service manager is told");
    for (window, original) in [1, 2, 3].into_iter().zip(originals) {
        let info = fx.window(id(window));
        assert_eq!(info.frame, original, "window {window} is where it started");
        assert_eq!(info.extents, Some(EXTENTS), "window {window} is decorated");
        assert!(!fx.decor.is_hidden(id(window)));
    }
}

/// No tick reads the desktop while the put-back waits: its own read must show the late frame.
#[test]
fn a_title_bar_that_comes_back_late_is_no_failure() {
    for input in [
        Input::Shutdown,
        Input::Action("restore-window-positions".into()),
    ] {
        let mut fx = fixture_with(HIDE_TILED, |_, decor| {
            *decor.frame_lag.lock().unwrap() = Duration::from_millis(30);
        });
        fx.tick();
        fx.tick();
        fx.tick();
        assert_eq!(fx.window(id(1)).extents, Some(FrameExtents::default()));

        fx.session.handle(input).result.unwrap();

        for window in [1, 2] {
            assert!(!fx.decor.is_hidden(id(window)), "window {window}");
            assert_eq!(fx.window(id(window)).extents, Some(EXTENTS));
        }
    }
}

#[test]
fn a_failed_restore_at_shutdown_names_the_decorations() {
    let mut fx = fixture(HIDE_TILED);
    fx.tick();
    fx.tick();
    fx.decor.fail.lock().unwrap().insert(id(1));

    let error = fx.session.handle(Input::Shutdown).result.unwrap_err();

    let window = tessera_ui::preferences::window_code(id(1));
    assert_eq!(error.message_id(), message_ids::DECORATIONS_RESTORE);
    assert_eq!(error.detail(), Some(window.as_str()));
    for locale in tessera_i18n::shipped_locales() {
        let localizer = tessera_i18n::Localizer::with_locale(locale);
        let rendered = error.render(&localizer);
        assert!(
            rendered.contains(&localizer.text(message_ids::DECORATIONS_RESTORE)),
            "{locale}: {rendered}"
        );
        assert!(rendered.contains(&window), "{locale}: {rendered}");
    }
}

#[test]
fn a_refused_window_is_restored_at_shutdown_when_its_restore_failed() {
    let mut fx = fixture_with(HIDE_TILED, |shared, decor| {
        decor.hidden.lock().unwrap().insert(id(1));
        decor
            .refuse
            .lock()
            .unwrap()
            .insert(id(1), DecorationRefusal::ClientSide);
        decor.fail_restore.lock().unwrap().insert(id(1));
        let mut inventory = shared.inventory.lock().unwrap();
        let info = &mut inventory.as_mut().unwrap().windows[0];
        info.extents = Some(FrameExtents::default());
        info.frame = info.client;
    });
    fx.tick();
    assert!(
        fx.decor.is_hidden(id(1)),
        "the restore failed: the memento stays"
    );
    fx.decor.fail_restore.lock().unwrap().clear();
    fx.decor.take();

    fx.session.handle(Input::Shutdown).result.unwrap();

    assert_eq!(fx.decor.take(), vec!["restore:1,2".to_owned()]);
    assert!(!fx.decor.is_hidden(id(1)));
}

/// The shutdown must give a window the client it had, not the frame it was
/// first seen with under other extents: the first sight restored the
/// decorations the crashed session hid, which grew the frame around the
/// client. Re-sending the bare frame as it was recorded would be read as a
/// frame around the *decorated* extents and shrink the client by them.
#[test]
fn shutdown_leaves_an_unmapped_window_on_another_workspace_untouched() {
    let (mut fx, original_client) = left_bare_fixture(true);
    fx.tick();
    assert_eq!(restores(&fx.decor.calls()), vec![1, 2, 3]);
    assert_eq!(
        fx.window(id(1)).extents,
        Some(EXTENTS),
        "first sight restored"
    );
    assert_eq!(fx.window(id(1)).client, original_client);
    fx.shared.take();

    fx.session.handle(Input::Shutdown).result.unwrap();

    let log = fx.shared.take();
    assert!(
        !log.iter().any(|entry| entry.starts_with("geometry:1:")),
        "the window is not on this workspace and already where it was: {log:?}"
    );
    assert_eq!(fx.window(id(1)).client, original_client);
}

#[test]
fn shutdown_gives_a_recovered_window_the_client_it_had() {
    let (mut fx, original_client) = left_bare_fixture(false);
    fx.tick();
    fx.tick();
    assert_ne!(fx.window(id(1)).client, original_client, "tiled meanwhile");

    fx.session.handle(Input::Shutdown).result.unwrap();

    assert_eq!(fx.window(id(1)).client, original_client);
}

/// `Input::Shutdown` is the whole exit, in one call through the single entry
/// point: every decoration Tessera took comes back, a minimized
/// and a fullscreen window's too, and every window
/// goes back to the frame it had when it was first seen.
#[test]
fn the_shutdown_input_gives_back_the_frames_and_every_decoration() {
    let mut fx = fixture_with(HIDE_TILED, |shared, _| {
        // No floating rule matches: all three windows are tiled.
        shared.metadata.lock().unwrap().clear();
    });
    fx.tick();
    fx.tick();
    assert_eq!(hides(&fx.decor.take()), vec![1, 2, 3]);
    set_minimized(&fx.shared, id(1), true);
    set_fullscreen(&fx.shared, id(2), true);
    fx.tick();
    fx.decor.take();
    fx.shared.take();

    let handled = fx.session.handle(Input::Shutdown);

    assert_eq!(handled.result, Ok(Reply::Applied));
    assert_eq!(
        fx.decor.take(),
        vec!["restore:1,2,3".to_owned()],
        "one batch, the minimized and the fullscreen window included"
    );
    let log = fx.shared.take();
    assert_eq!(count(&log, "shortcuts:unregister"), 1, "{log:?}");
    assert!(
        log.iter().any(|entry| entry == "geometry:3:70,70,600x500"),
        "the window goes back to its first frame: {log:?}"
    );
}
#[test]
fn put_windows_back_restores_title_bars_and_arranges_again() {
    let mut fx = fixture(HIDE_TILED);
    for _ in 0..4 {
        fx.tick();
    }
    let result = fx
        .session
        .handle(Input::Tray(TrayAction::RestoreWindowPositions));
    result.result.unwrap();
    assert_eq!(result.feedback.len(), 1);
    let button = result.feedback[0]
        .actions
        .as_ref()
        .unwrap()
        .0
        .action
        .clone();
    assert!(!fx.session.state().policy.tiling_enabled);
    for _ in 0..3 {
        fx.tick();
    }
    for n in [1, 2] {
        assert!(!fx.decor.is_hidden(id(n)));
        assert_eq!(
            fx.window(id(n)).frame,
            inventory().window(id(n)).unwrap().frame
        );
    }
    fx.session
        .handle(Input::Tray(button.clone()))
        .result
        .unwrap();
    fx.session.handle(Input::Tray(button)).result.unwrap();
    assert!(fx.session.state().policy.tiling_enabled);
}

/// The title bar of the first window does not come back. The command says so, and both windows
/// still go to their first place, the other one with its title bar.
#[test]
fn put_windows_back_serves_the_other_windows_when_one_title_bar_fails() {
    let mut fx = fixture(HIDE_TILED);
    for _ in 0..4 {
        fx.tick();
    }
    fx.decor.fail_restore.lock().unwrap().insert(id(1));

    let error = fx
        .session
        .handle(Input::Tray(TrayAction::RestoreWindowPositions))
        .result
        .unwrap_err();

    assert_eq!(error.message_id(), message_ids::DECORATIONS_RESTORE);
    fx.tick();
    assert!(fx.decor.is_hidden(id(1)) && !fx.decor.is_hidden(id(2)));
    let first = inventory();
    let second = first.window(id(2)).unwrap();
    assert_eq!(fx.window(id(2)).frame, second.frame);
    assert_eq!(
        fx.window(id(1)).client,
        first.window(id(1)).unwrap().client,
        "without a title bar the content is where it was"
    );
}

#[test]
fn a_stale_session_gives_the_decorations_back_at_shutdown() {
    let mut fx = fixture(HIDE_TILED);
    fx.tick();
    fx.tick();
    assert!(fx.decor.is_hidden(id(1)) && fx.decor.is_hidden(id(2)));
    *fx.decor.stale.lock().unwrap() = 1;

    fx.session.handle(Input::Shutdown).result.unwrap();

    assert!(!fx.decor.is_hidden(id(1)) && !fx.decor.is_hidden(id(2)));
}

#[test]
fn a_session_that_stays_stale_at_shutdown_names_the_decorations() {
    let mut fx = fixture(HIDE_TILED);
    fx.tick();
    fx.tick();
    assert!(fx.decor.is_hidden(id(1)));
    *fx.decor.stale.lock().unwrap() = usize::MAX;

    let error = fx
        .session
        .handle(Input::Shutdown)
        .result
        .expect_err("the windows stay bare");

    assert_eq!(error.message_id(), message_ids::DECORATIONS_RESTORE);
}

#[test]
fn broken_configuration_leaves_windows_in_place_and_allows_put_back() {
    let mut fx = fixture("window-max-count: ]");
    for _ in 0..4 {
        fx.tick();
    }
    for n in [1, 2] {
        assert_eq!(
            fx.window(id(n)).frame,
            inventory().window(id(n)).unwrap().frame
        );
    }
    let reply = fx
        .session
        .handle(Input::Tray(TrayAction::RestoreWindowPositions));
    reply.result.unwrap();
    assert_eq!(reply.feedback.len(), 1);
    assert!(reply.feedback[0].actions.is_none());
    assert!(!fx.session.state().policy.tiling_enabled);
    assert!(
        fx.session
            .handle(Input::Tray(TrayAction::ArrangeAgain))
            .result
            .is_err()
    );
}
