// SPDX-License-Identifier: GPL-3.0-or-later
//! A manual command (tray "Arrange windows", a shortcut, an action) given while the session
//! waits for a validated snapshot tells the user why no window moved, in the reader's
//! language, instead of dropping its effects without a word.

#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::*;

use tessera_app::wiring::Input;
use tessera_backend::{BackendEvent, SessionInvalidation};
use tessera_core::SessionEpoch;
use tessera_i18n::Localizer;
use tessera_ui::tray::TrayAction;

const REASON_ID: tessera_i18n::Message = tessera_app::message_ids::EFFECTS_DROPPED_SESSION_RESYNC;

fn suspend(fx: &mut Fixture) {
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::SessionInvalidated {
            epoch: SessionEpoch::initial(),
            reason: SessionInvalidation::IntegrationLost,
        });
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();
}

fn texts(handled: &tessera_app::wiring::Handled) -> Vec<&str> {
    handled.feedback.iter().map(|n| n.text.as_str()).collect()
}

#[test]
fn a_manual_command_in_a_suspended_session_says_why_nothing_moved() {
    let mut fx = fixture_off_plan(CONFIG);
    suspend(&mut fx);
    let reason = Localizer::with_locale("en").text(REASON_ID);

    // Tiling off needs no window, so it is done and there is nothing to explain.
    let off = fx.session.handle(Input::Tray(TrayAction::ToggleTiling));
    assert!(texts(&off).is_empty(), "{:?}", off.feedback);

    // The tray's "Arrange windows", then the action a shortcut reaches.
    let tray = fx.session.handle(Input::Tray(TrayAction::ToggleTiling));
    assert!(tray.result.is_ok(), "{:?}", tray.result);
    let action = fx
        .session
        .handle(Input::Action("reevaluate-windows".into()));
    assert!(action.result.is_ok(), "{:?}", action.result);
    assert!(
        fx.shared.take().iter().all(|e| !e.starts_with("geometry:")),
        "nothing is sent to the backend while suspended"
    );
    assert_eq!(texts(&tray), [reason.as_str()]);
    assert_eq!(texts(&action), [reason.as_str()]);
}

#[test]
fn a_command_without_effects_or_a_live_session_adds_no_notice() {
    let mut fx = fixture_off_plan(CONFIG);
    fx.session.handle(Input::Tick).result.unwrap();
    let live = fx.session.handle(Input::Tray(TrayAction::ToggleTiling));
    assert!(texts(&live).is_empty(), "{:?}", live.feedback);

    let mut suspended = fixture_off_plan(CONFIG);
    suspend(&mut suspended);
    let tick = suspended.session.handle(Input::Tick);
    assert!(
        texts(&tick).is_empty(),
        "a tick drops its stale frames without a notice: {:?}",
        tick.feedback
    );
}

#[test]
fn a_built_in_display_change_in_a_suspended_session_re_tiles_nothing_and_says_nothing() {
    let mut fx = fixture_off_plan(
        "layouts:\n  - tall\n  - wide\n\
         screen-padding-top: 20\n\
         screen-padding-right: 20\n\
         screen-padding-bottom: 20\n\
         screen-padding-left: 20\n\
         disable-padding-on-builtin-display: true\n",
    );
    fx.session.handle(Input::Start).result.unwrap();
    suspend(&mut fx);

    // The panel is identified while the session waits: no user command asked
    // for anything, so the padding re-tile must be dropped like a tick's own.
    *fx.shared.builtin_output.lock().unwrap() = Some(SCREEN_A);
    let tick = fx.session.handle(Input::Tick);
    assert!(tick.result.is_ok(), "{:?}", tick.result);
    assert!(
        texts(&tick).is_empty(),
        "no user command is behind this re-tile: {:?}",
        tick.feedback
    );
    assert!(
        fx.shared.take().iter().all(|e| !e.starts_with("geometry:")),
        "nothing is sent to the backend while suspended"
    );
}

#[test]
fn a_padding_changed_while_suspended_is_applied_when_the_session_resumes() {
    let mut fx = fixture_off_plan(
        "layouts:\n  - tall\n  - wide\n\
         screen-padding-top: 20\n\
         screen-padding-right: 20\n\
         screen-padding-bottom: 20\n\
         screen-padding-left: 20\n\
         disable-padding-on-builtin-display: true\n",
    );
    fx.session.handle(Input::Start).result.unwrap();
    suspend(&mut fx);

    *fx.shared.builtin_output.lock().unwrap() = Some(SCREEN_A);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::SnapshotReady {
            epoch: SessionEpoch::initial(),
            sequence: 1,
        });
    let resumed = fx.session.handle(Input::Tick);
    assert!(resumed.result.is_ok(), "{:?}", resumed.result);
    let log = fx.shared.take();
    // The built-in panel drops the padding: window 1 fills the screen's corner.
    assert!(
        log.iter().any(|e| e.starts_with("geometry:1:0,0,")),
        "windows on the built-in output are placed without padding: {log:?}"
    );
    assert!(
        log.iter().all(|e| !e.starts_with("geometry:1:20,20,")),
        "the old padding is gone: {log:?}"
    );
}

/// While the desktop integration is gone, no window can move. What needs no window still runs.
#[test]
fn a_command_that_needs_no_window_runs_and_is_saved_while_suspended() {
    let mut fx = fixture_off_plan(CONFIG);
    suspend(&mut fx);
    let policy = &fx.session.state().policy;
    let (follows, to_main) = (policy.focus_follows_mouse, policy.new_windows_to_main);

    for input in [
        Input::Tray(TrayAction::ToggleTiling),
        Input::Action("toggle-focus-follows-mouse".into()),
        Input::Action("toggle-new-windows-to-main".into()),
        Input::Tray(TrayAction::Relaunch),
    ] {
        let handled = fx.session.handle(input);
        assert!(handled.result.is_ok(), "{:?}", handled.result);
    }

    assert!(fx.session.relaunch_requested());
    let (saved, _) = tessera_config::load_config(&fx.config).unwrap();
    let prefs = saved.preferences().unwrap();
    assert_eq!(
        (
            saved.tiling_enabled,
            prefs.focus_follows_mouse,
            prefs.new_windows_to_main
        ),
        (false, !follows, !to_main)
    );
}

/// The layout changes at once and its windows follow later: the reason is the card that stays.
#[test]
fn a_layout_chosen_while_suspended_names_the_layout_and_then_the_reason() {
    let mut fx = fixture_off_plan(CONFIG);
    suspend(&mut fx);
    let before = fx
        .session
        .state()
        .effective(fx.session.state().command_output())
        .layout();

    let cycled = fx.session.handle(Input::Action("cycle-layout".into()));

    assert_ne!(
        fx.session
            .state()
            .effective(fx.session.state().command_output())
            .layout(),
        before
    );
    let shown = texts(&cycled);
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert_eq!(
        shown.last(),
        Some(&Localizer::with_locale("en").text(REASON_ID).as_str())
    );
}
