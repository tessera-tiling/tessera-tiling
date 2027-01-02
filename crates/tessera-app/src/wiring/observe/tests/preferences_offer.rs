// SPDX-License-Identifier: GPL-3.0-or-later
//! What the Preferences offer and refuse for the outputs and window moves an
//! observed inventory carries.

use tessera_app_test_support::{NO_WINDOW_MOVE_FACTORY, NO_WORKSPACE_MOVE_FACTORY};
use tessera_backend::{BackendFactory, BackendRegistry, OutputInfo, Snapshot};
use tessera_core::{OutputId, geometry::Rect, layout::WindowId};
use tessera_ui::PreferencesChange;

use crate::wiring::{App, Input, preferences_model};
use crate::{AppError, message_ids};

/// The undo button raises the flag the poll loop turns into the restore, once.
#[test]
fn the_undo_button_raises_the_restore_flag_once() {
    let (mut session, _dir) = session_with(&NO_WINDOW_MOVE_FACTORY, false);
    apply_change(&mut session, PreferencesChange::UndoLastAgentAction).expect("accepted");
    assert!(session.take_undo_agent_request());
    assert!(!session.take_undo_agent_request());
}

fn apply_change(session: &mut App, change: PreferencesChange) -> Result<(), AppError> {
    session
        .handle(Input::Preferences(change))
        .result
        .map(|_| ())
}

fn scripted_session(path: std::path::PathBuf, factory: &'static dyn BackendFactory) -> App {
    let registry = BackendRegistry::new().register(factory);
    App::load_with_registry(path, "en", &registry)
        .expect("scripted fake backend session")
        .0
}

fn unsupported(field: &str) -> AppError {
    AppError::with_detail(message_ids::PREFERENCES_CHANGE, field)
}

fn session_with(factory: &'static dyn BackendFactory, follow: bool) -> (App, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        format!("layouts: [tall]\nfollow-monitor-thrown-windows: {follow}\n"),
    )
    .unwrap();
    let mut session = scripted_session(path, factory);
    let mut snapshot = snapshot(factory);
    let area = Rect::new(0, 0, 512, 768).unwrap();
    snapshot.outputs = (0..=2)
        .map(|raw| OutputInfo {
            identity: None,
            physical_size: tessera_core::PhysicalSize::Unknown(
                tessera_core::PhysicalUnknown::Unsupported,
            ),
            output: tessera_backend::OutputId::new(raw),
            name: format!("Monitor {raw}"),
            connector: None,
            // Side by side inside the fake's one 1024x768 work area, so each output keeps
            // the part of it that lies on that output.
            frame: Some(Rect::new(raw as i32 * 256, 0, 256, 768).unwrap()),
            primary: raw == 1,
            connected: raw != 0,
        })
        .collect();
    let mut window = tessera_app_test_support::native_drag::window_info(WindowId::new(7), area);
    window.output = Some(tessera_backend::OutputId::new(1));
    snapshot.windows.push(window);
    session.observe_backend_snapshot(snapshot).unwrap();
    (session, dir)
}

fn snapshot(factory: &dyn BackendFactory) -> Snapshot {
    factory.open(&factory.probe()).unwrap().snapshot().unwrap()
}

/// An adapter without the window move offers no monitor and refuses the move: never a
/// silent success.
#[test]
fn a_backend_without_window_move_offers_no_monitor_and_refuses_the_move() {
    let (mut session, _dir) = session_with(&NO_WINDOW_MOVE_FACTORY, false);

    assert!(preferences_model(&session).monitor_move_targets.is_empty());
    let refused = apply_change(
        &mut session,
        PreferencesChange::MoveWindowToMonitor {
            window: WindowId::new(7),
            output: 1,
        },
    )
    .unwrap_err();
    assert_eq!(refused, unsupported("areas.monitor-move"));
    assert_eq!(
        session.state().window(WindowId::new(7)).unwrap().output(),
        OutputId::new(0)
    );
}

/// Without the workspace move but with the window move, the monitors are offered and the
/// move reaches the core.
#[test]
fn a_backend_with_window_move_offers_monitors_and_dispatches_the_move() {
    let (mut session, _dir) = session_with(&NO_WORKSPACE_MOVE_FACTORY, false);

    let targets = preferences_model(&session).monitor_move_targets;
    assert_eq!(
        targets,
        vec![(0, "Monitor 1".to_owned()), (1, "Monitor 2".to_owned())]
    );
    apply_change(
        &mut session,
        PreferencesChange::MoveWindowToMonitor {
            window: WindowId::new(7),
            output: 1,
        },
    )
    .unwrap();
    assert_eq!(
        session.state().window(WindowId::new(7)).unwrap().output(),
        OutputId::new(1)
    );
}

/// The monitor move leaves the focus where it was unless the configuration asks to follow
/// it (`follow-monitor-thrown-windows`, set only in the configuration file).
#[test]
fn the_monitor_move_takes_the_focus_along_only_when_following() {
    let (mut session, _dir) = session_with(&NO_WORKSPACE_MOVE_FACTORY, false);
    let move_to = |output| PreferencesChange::MoveWindowToMonitor {
        window: WindowId::new(7),
        output,
    };

    apply_change(&mut session, move_to(1)).unwrap();
    assert_ne!(session.state().active_window(), Some(WindowId::new(7)));

    let (mut session, _dir) = session_with(&NO_WORKSPACE_MOVE_FACTORY, true);
    assert!(session.state().policy.follow_monitor_thrown_windows);
    apply_change(&mut session, move_to(1)).unwrap();
    assert_eq!(
        session
            .state()
            .intent
            .active_window
            .as_ref()
            .map(|i| i.value),
        Some(Some(WindowId::new(7)))
    );
}

/// The follow-monitor lock (what a monitor move does beside moving, kept in the
/// configuration file) tracks the alternative monitor choice: with the alternative
/// naming the monitors (`monitor_alternative`) the move it offers takes the focus
/// along, and with no alternative to offer the same change is refused and the focus
/// stays put — the lock never follows a move the page does not offer. (The switch
/// itself left with the Windows areas board; the lock lives on in the policy.)
#[test]
fn the_follow_monitor_lock_tracks_the_alternative_monitor() {
    let move_to = |output| PreferencesChange::MoveWindowToMonitor {
        window: WindowId::new(7),
        output,
    };
    let (mut session, _dir) = session_with(&NO_WORKSPACE_MOVE_FACTORY, true);
    assert_eq!(
        tessera_ui::preferences::monitor_alternative(&preferences_model(&session))
            .map(<[_]>::to_vec),
        Some(vec![
            (0, "Monitor 1".to_owned()),
            (1, "Monitor 2".to_owned())
        ])
    );
    apply_change(&mut session, move_to(1)).unwrap();
    assert_eq!(
        session
            .state()
            .intent
            .active_window
            .as_ref()
            .map(|i| i.value),
        Some(Some(WindowId::new(7)))
    );

    let (mut session, _dir) = session_with(&NO_WINDOW_MOVE_FACTORY, true);
    assert!(tessera_ui::preferences::monitor_alternative(&preferences_model(&session)).is_none());
    assert_eq!(
        apply_change(&mut session, move_to(1)).unwrap_err(),
        unsupported("areas.monitor-move")
    );
    assert_ne!(session.state().active_window(), Some(WindowId::new(7)));
}

/// A monitor plugged in while the preferences are open changes what the App page
/// offers (`monitor_alternative`): the session asks
/// for a rebuild. A change that plugs no monitor in or out (a resolution) asks for none.
#[test]
fn a_changed_monitor_set_marks_the_preferences_stale_and_a_resolution_change_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").unwrap();
    let mut session = scripted_session(path, &NO_WORKSPACE_MOVE_FACTORY);
    let output = |raw: u64, name: &str, width: u32| tessera_backend::OutputInfo {
        identity: None,
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::Unsupported,
        ),
        output: tessera_backend::OutputId::new(raw),
        name: name.to_owned(),
        connector: None,
        frame: Some(Rect::new(0, 0, width, 768).unwrap()),
        primary: raw == 1,
        connected: true,
    };
    let observe = |session: &mut App, outputs| {
        let mut snapshot = snapshot(&NO_WORKSPACE_MOVE_FACTORY);
        snapshot.outputs = outputs;
        session.observe_backend_snapshot(snapshot).unwrap();
    };
    let offered = |session: &App| {
        tessera_ui::preferences::monitor_alternative(&preferences_model(session)).map(<[_]>::to_vec)
    };

    observe(&mut session, vec![output(1, "A", 1024)]);
    session.take_preferences_changes();
    let before = offered(&session);

    observe(
        &mut session,
        vec![output(1, "A", 1024), output(2, "B", 800)],
    );
    assert_ne!(offered(&session), before, "the plug changes the offer");
    assert!(
        session
            .take_preferences_changes()
            .contains(tessera_ui::SessionChange::Outputs)
    );
    assert!(
        !session
            .take_preferences_changes()
            .contains(tessera_ui::SessionChange::Outputs),
        "asked once per change"
    );

    let plugged = offered(&session);
    observe(
        &mut session,
        vec![output(1, "A", 1280), output(2, "B", 800)],
    );
    assert_eq!(offered(&session), plugged);
    assert!(
        !session
            .take_preferences_changes()
            .contains(tessera_ui::SessionChange::Outputs)
    );
}
