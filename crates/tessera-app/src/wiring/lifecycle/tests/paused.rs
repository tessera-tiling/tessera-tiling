// SPDX-License-Identifier: GPL-3.0-or-later
//! Commands received while the session cannot arrange windows.
use super::*;
use tessera_control::{AgentRequest, LocalRequest, Request, Response};
use tessera_core::layout::LayoutId;
use tessera_ui::{preferences::PreferencesChange as Change, tray::TrayAction};

fn submit(app: &mut App, request: Request) -> Response {
    use crate::control::{ControlJob, PendingOps};
    let (reply, mut receiver) = tokio::sync::oneshot::channel();
    PendingOps::default().submit(
        app,
        &|_| true,
        ControlJob {
            request,
            reply,
            deadline: tessera_control::CONFIRM_DEADLINE,
        },
        std::time::Instant::now(),
    );
    receiver.try_recv().unwrap()
}

fn refused(app: &mut App, input: Input, expected: &str) {
    // The Preferences window shows the answer itself; every other route needs the notice.
    let notices = usize::from(!matches!(input, Input::Preferences(_)));
    let answer = app.handle(input);
    let error = answer.result.unwrap_err();
    assert_eq!(error.message_id().as_str(), expected);
    let told: Vec<_> = answer.feedback.into_iter().map(|n| n.text).collect();
    assert_eq!(told, vec![error.render(app.localizer()); notices]);
}

fn routes(app: &mut App, expected: &str, unchanged: impl Fn()) {
    use tessera_core::mcp::Outcome;
    let commands = [
        (
            "select-tall-layout",
            Some(Command::SelectLayout(LayoutId::Tall)),
        ),
        ("select-custom-spiral", None),
        ("toggle-tiling", Some(Command::ToggleTiling)),
        (
            "toggle-focus-follows-mouse",
            Some(Command::ToggleFocusFollowsMouse),
        ),
        (
            "toggle-new-windows-to-main",
            Some(Command::ToggleNewWindowsToMain),
        ),
        (
            "save-focused-window-rule",
            Some(Command::SaveFocusedWindowRule),
        ),
    ];
    for (action, command) in commands {
        refused(app, Input::Action(action.into()), expected);
        unchanged();
        let Response::Json(value) =
            submit(app, Request::Local(LocalRequest::RunAction(action.into())))
        else {
            panic!("missing action reply")
        };
        assert_eq!(value["error_id"], expected, "{action}");
        unchanged();
        let request = match command {
            Some(command) => AgentRequest::Mutate {
                tool: "select_layout",
                command,
            },
            None => AgentRequest::SelectCustomLayout("spiral".into()),
        };
        let Response::Mutation(outcome, _) = submit(app, Request::Agent(request)) else {
            panic!("missing mutation reply")
        };
        let Outcome::Rejected {
            detail: Some(text), ..
        } = outcome
        else {
            panic!("wrong reply for {action}: {outcome:?}")
        };
        assert_eq!(text, app.localizer().text(expected));
        unchanged();
    }
    for input in [
        Input::Tray(TrayAction::SelectLayout(LayoutId::Tall)),
        Input::Tray(TrayAction::SelectCustomLayout("spiral".into())),
        Input::Tray(TrayAction::ToggleTiling),
        Input::Preferences(Change::SelectLayout(LayoutId::Tall)),
    ] {
        refused(app, input, expected);
        unchanged();
    }
}

#[test]
fn broken_configuration_refuses_every_command_route_without_writing() {
    static SCRIPT: Script = Script::new();
    static FACTORY: IsolatedFactory = IsolatedFactory(Some(&SCRIPT));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let bytes = b"# private\nwindow-max-count: ]\n";
    std::fs::write(&path, bytes).unwrap();
    let mut app = scripted_session(path.clone(), &FACTORY);
    let unchanged = || assert_eq!(std::fs::read(&path).unwrap(), bytes);
    routes(&mut app, "error-config-paused", unchanged);
    for edit in [
        Change::SetTilingEnabled(true),
        Change::SetWindowMargins(true),
        Change::SetWindowMaxCount(7),
        Change::SetFocusFollowsMouse(true),
        Change::SetNewWindowsToMain(true),
        Change::ResetLayouts,
    ] {
        refused(&mut app, Input::Preferences(edit), "error-config-paused");
        unchanged();
    }
    // The temporary defaults hold no profile: "unknown" would be the wrong reason.
    for name in [Some("work".to_owned()), None] {
        let request = Request::Local(LocalRequest::UseProfile(name.clone()));
        let Response::Json(value) = submit(&mut app, request) else {
            panic!("missing profile reply")
        };
        assert_eq!(value["error_id"], "error-config-paused", "{name:?}");
        refused(
            &mut app,
            Input::Tray(TrayAction::UseProfile(name)),
            "error-config-paused",
        );
        unchanged();
    }
    app.schedule_save();
    assert!(app.store.save_due().is_none());
    app.flush_scheduled_save(true);
    unchanged();
    app.handle(Input::Shutdown).result.unwrap();
    unchanged();
    assert_eq!(SCRIPT.frames.load(std::sync::atomic::Ordering::SeqCst), 0);
}

/// A key press arrives as an event of the backend, not as an input of its own.
#[test]
fn broken_configuration_answers_a_pressed_shortcut_with_one_notice() {
    use std::sync::Arc;
    use tessera_app_test_support::harness::{Factory, Shared};
    use tessera_core::actions::ShortcutAction;
    let shared = Arc::new(Shared::default());
    let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&shared))));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let bytes = b"window-max-count: ]\n";
    std::fs::write(&path, bytes).unwrap();
    let mut app = scripted_session(path.clone(), factory);
    app.handle(Input::Start).result.unwrap();
    let mut press = |action| {
        let event = tessera_backend::BackendEvent::ShortcutTriggered(action);
        shared.buffered.lock().unwrap().push(event);
        let answer = app.handle(Input::Tick);
        answer.result.unwrap();
        let told: Vec<_> = answer.feedback.into_iter().map(|n| n.text).collect();
        told
    };
    let refusal = "Fix the file to change settings".to_owned();
    assert_eq!(press(ShortcutAction::ToggleTiling), [refusal.as_str()]);
    // It writes no setting, so its own notice is the only one.
    assert!(!press(ShortcutAction::RestoreWindowPositions).contains(&refusal));
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

#[test]
fn ten_failed_ticks_stop_every_arrangement_route() {
    let (_dir, mut app) = session_with_config("");
    app.stop_arranging();
    routes(&mut app, "error-window-stopped", || {});
}

#[test]
fn broken_configuration_one_recovery_notice_for_each_switch_position() {
    use tessera_backend_test_support::FakeClock;
    for enabled in [true, false] {
        let (dir, mut app) = session_with_config("window-max-count: ]");
        let clock = FakeClock::new();
        app.set_clock(Box::new(clock.clone()));
        let path = dir.path().join("tessera.yml");
        let tick = |app: &mut App| {
            clock.advance(std::time::Duration::from_secs(1));
            if app.correction_due() {
                app.handle(Input::Reload).feedback
            } else {
                Vec::new()
            }
        };
        std::fs::write(&path, "tiling-enabled: true").unwrap();
        assert!(tick(&mut app).is_empty());
        std::fs::remove_file(&path).unwrap();
        assert!(tick(&mut app).is_empty());
        assert!(app.store.fault.is_some());
        std::fs::write(
            &path,
            format!("tiling-enabled: {enabled}\nwindow-max-count: 7\n"),
        )
        .unwrap();
        let notices: Vec<_> = (0..5).flat_map(|_| tick(&mut app)).collect();
        assert!(app.store.fault.is_none());
        assert_eq!(app.state.policy.tiling_enabled, enabled);
        assert_eq!(notices.len(), 1);
        assert_eq!(
            notices[0].text,
            app.localizer().text(if enabled {
                "ui-config-back"
            } else {
                "ui-config-off"
            })
        );
    }
}
