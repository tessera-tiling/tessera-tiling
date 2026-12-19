// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::wiring::session_helpers::RecordingAdapter;
use crate::wiring::session_helpers::session_with_config;

/// The actions the provider ran when the running session reloaded `file`.
fn actions_run_by_a_reload_of(file: &str, offers: bool) -> Vec<String> {
    let (dir, session) = session_with_config("");
    let session = Rc::new(RefCell::new(session));
    std::fs::write(dir.path().join("tessera.yml"), file).unwrap();
    let ran = Rc::new(RefCell::new(Vec::new()));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        if offers {
            vec![tessera_ui::PREFERENCES_RELOADED_ACTION]
        } else {
            Vec::new()
        },
    ));

    apply_reload(
        &session,
        None,
        Some(&application),
        &DaemonNotifier::with_notify(|_| Ok(())),
        &ReadinessGate::new(),
        &Localizer::with_locale("en"),
        &tessera_i18n::LocaleEnv::default(),
    );

    ran.take()
}

/// The open preferences window shows the configuration it was built from: a
/// reload that replaced it must reach the window (macOS: margin 24 stayed on
/// the Spacing page while the file said 31).
#[test]
fn an_applied_reload_tells_the_provider_to_rebuild_its_preferences_window() {
    assert_eq!(
        actions_run_by_a_reload_of("layouts:\n  - wide\n", true),
        [tessera_ui::PREFERENCES_RELOADED_ACTION]
    );
}

#[test]
fn a_refused_reload_leaves_the_preferences_window_alone() {
    assert!(actions_run_by_a_reload_of("layouts: [\n", true).is_empty());
}

#[test]
fn a_provider_without_the_action_is_not_asked_for_it() {
    assert!(actions_run_by_a_reload_of("layouts:\n  - wide\n", false).is_empty());
}

/// A window that opened on its own reaches the provider as the session-changed action, not
/// as a rebuild, and only once.
#[test]
fn a_window_changed_by_itself_runs_the_session_changed_action_not_the_reload() {
    let (_dir, session) = session_with_config("");
    let session = Rc::new(RefCell::new(session));
    let ran = Rc::new(RefCell::new(Vec::new()));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        vec![
            tessera_ui::PREFERENCES_RELOADED_ACTION,
            tessera_ui::SESSION_CHANGED_ACTION,
        ],
    ));
    session
        .borrow_mut()
        .record_preferences_change(tessera_ui::SessionChange::Windows);

    follow_session_changes(&session, &application);
    follow_session_changes(&session, &application);

    assert_eq!(ran.take(), [tessera_ui::SESSION_CHANGED_ACTION]);
}

/// The shortcut's toggle (`SetFocusFollowsMouse`, saved by its effect) reaches an open Mouse
/// page as the session-changed action, not as a rebuild: the page object — its control and
/// confirmed value, and its confirm/revert state — survives and reads the session again,
/// with no edit flowing back through the page.
#[test]
fn the_shortcut_toggle_runs_the_session_changed_action_not_the_reload() {
    let (_dir, session) = session_with_config("");
    let session = Rc::new(RefCell::new(session));
    let ran = Rc::new(RefCell::new(Vec::new()));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        vec![
            tessera_ui::PREFERENCES_RELOADED_ACTION,
            tessera_ui::SESSION_CHANGED_ACTION,
        ],
    ));
    session
        .borrow_mut()
        .record_preferences_change(tessera_ui::SessionChange::Values);

    follow_session_changes(&session, &application);
    follow_session_changes(&session, &application);

    assert_eq!(ran.take(), [tessera_ui::SESSION_CHANGED_ACTION]);
}

/// A provider that only reloads its open window (WinUI 3, iced) still hears a monitor that
/// changed its size: the reload is the one way it reads the session again.
#[test]
fn a_resolution_change_reloads_a_window_without_the_session_changed_action() {
    let (_dir, session) = session_with_config("");
    let session = Rc::new(RefCell::new(session));
    let ran = Rc::new(RefCell::new(Vec::new()));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        vec![tessera_ui::PREFERENCES_RELOADED_ACTION],
    ));
    session
        .borrow_mut()
        .record_preferences_change(tessera_ui::SessionChange::Geometry);

    assert!(follow_session_changes(&session, &application));
    assert!(!follow_session_changes(&session, &application));

    assert_eq!(ran.take(), [tessera_ui::PREFERENCES_RELOADED_ACTION]);
}

/// A monitor plugged in during the same tick as a window that opened on its own rebuilds the
/// window once; the rebuilt window reads the fresh session, so no re-read follows.
#[test]
fn a_monitor_and_a_window_in_one_tick_run_only_the_reload() {
    let (_dir, session) = session_with_config("");
    let session = Rc::new(RefCell::new(session));
    let ran = Rc::new(RefCell::new(Vec::new()));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        vec![
            tessera_ui::PREFERENCES_RELOADED_ACTION,
            tessera_ui::SESSION_CHANGED_ACTION,
        ],
    ));
    {
        let mut session = session.borrow_mut();
        session.record_preferences_change(tessera_ui::SessionChange::Windows);
        session.record_preferences_change(tessera_ui::SessionChange::Outputs);
    }

    assert!(follow_session_changes(&session, &application));
    assert!(!follow_session_changes(&session, &application));

    assert_eq!(ran.take(), [tessera_ui::PREFERENCES_RELOADED_ACTION]);
}

/// What the provider ran when the tray asked to confirm "Reset layouts".
fn actions_run_by_a_confirm(also: Option<&'static str>) -> Vec<String> {
    let ran = Rc::new(RefCell::new(Vec::new()));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        also.into_iter().collect(),
    ));
    confirm_reset_layouts(&application);
    ran.take()
}

/// GTK and Qt register no prompt action: the tray opens About, whose button
/// asks the same question.
#[test]
fn confirm_reset_layouts_without_the_prompt_action_opens_about() {
    assert_eq!(actions_run_by_a_confirm(None), [PREFERENCES_ACTION]);
}

/// macOS and Windows register the prompt: it runs and About stays closed.
#[test]
fn confirm_reset_layouts_with_the_prompt_action_does_not_open_about() {
    assert_eq!(
        actions_run_by_a_confirm(Some(tessera_ui::RESET_LAYOUTS_ACTION)),
        [tessera_ui::RESET_LAYOUTS_ACTION]
    );
}
