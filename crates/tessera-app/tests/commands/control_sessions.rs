// SPDX-License-Identifier: GPL-3.0-or-later
//! The control port saves, lists, restores, renames and deletes window sessions in the
//! sessions folder the session started with, launching through the platform launcher.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use serde_json::{Value, json};
use tessera_app::control::ControlJob;
use tessera_app::control::PendingOps;
use tessera_app::wiring::{App, StartupEnv, SystemClock};
use tessera_app_test_support::assert_eq;
use tessera_app_test_support::harness::{Factory, Shared, snapshot};
use tessera_app_test_support::launcher::FakeLauncher;
use tessera_backend::BackendRegistry;
use tessera_control::{CONFIRM_DEADLINE, Request, Response};

use tessera_core::model::{IdentityField, OutputKey};
use tessera_core::saved_session::{
    AppKey, LaunchHandle, SESSION_FORMAT_VERSION, SavedSession, SessionEntry, SessionName,
    SlotPlacement, WindowStateFlags,
};
use tessera_i18n::ids;
use tokio::sync::oneshot;

/// A session on a desktop with its monitors and no open window.
fn session(dir: &Path, sessions_dir: Option<PathBuf>, launcher: Rc<FakeLauncher>) -> App {
    let config = dir.join("tessera.yml");
    std::fs::write(&config, "layouts:\n  - tall\n").unwrap();
    let mut inventory = snapshot();
    inventory.windows.clear();
    inventory.active_window = None;
    let shared = Shared::default();
    *shared.inventory.lock().unwrap() = Some(inventory);
    let registry = BackendRegistry::new().register(Box::leak(Box::new(Factory(Arc::new(shared)))));
    App::load_with_registry_and_env(
        config,
        "en",
        &registry,
        Box::new(SystemClock),
        StartupEnv {
            sessions_dir,
            launcher,
            extensions: tessera_app::Extensions::none().with_license(
                tessera_app_test_support::extension::FakeLicense(tessera_app::uniform_state(
                    tessera_ui::extension::FeatureGate::Locked,
                )),
            ),
            ..StartupEnv::hermetic()
        },
    )
    .expect("session loads")
    .0
}

fn pro(session: &mut App) {
    session.with_feature_access(tessera_app::uniform_state(
        tessera_ui::extension::FeatureGate::Available,
    ));
}

fn ask(session: &mut App, request: Request) -> Value {
    let (reply, mut receiver) = oneshot::channel();
    PendingOps::default().submit(
        session,
        &|_| true,
        ControlJob {
            request,
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        Instant::now(),
    );
    match receiver
        .try_recv()
        .expect("the request is answered at once")
    {
        Response::Json(value) => value,
        other => panic!("expected a JSON answer, got {other:?}"),
    }
}

fn names(read: &Value) -> Vec<String> {
    read["sessions"]
        .as_array()
        .expect("a session list")
        .iter()
        .map(|entry| entry["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_session_is_saved_listed_renamed_restored_and_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let sessions = dir.path().join("sessions");
    let mut session = session(dir.path(), Some(sessions), Rc::default());
    pro(&mut session);

    let saved = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::SaveSession {
            name: "work".into(),
            replace: false,
        }),
    );
    assert_eq!(saved, json!({ "ok": true }));
    let read = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::ReadSessions),
    );
    assert_eq!(read["ok"], json!(true));
    assert_eq!(names(&read), ["work"]);
    assert_eq!(read["sessions"][0]["entries"], json!(0));
    assert_eq!(read["sessions"][0]["apps"], json!([]));
    assert_eq!(read["report"], Value::Null);
    assert!(read["sessions"][0]["saved_at_unix"].as_u64().unwrap() > 0);

    let renamed = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::RenameSession {
            from: "work".into(),
            to: "home".into(),
        }),
    );
    assert_eq!(renamed, json!({ "ok": true }));
    assert_eq!(
        names(&ask(
            &mut session,
            Request::Local(tessera_control::LocalRequest::ReadSessions)
        )),
        ["home"]
    );

    let restored = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::RestoreSession {
            name: "home".into(),
            launch: true,
        }),
    );
    assert_eq!(restored, json!({ "ok": true }));
    let after = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::ReadSessions),
    );
    assert_eq!(after["restoring"], json!(false));
    assert_eq!(
        after["report"],
        json!({ "name": "home", "complete": true, "entries": [] })
    );

    let deleted = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::DeleteSession {
            name: "home".into(),
            force: false,
        }),
    );
    assert_eq!(deleted, json!({ "ok": true }));
    assert!(
        names(&ask(
            &mut session,
            Request::Local(tessera_control::LocalRequest::ReadSessions)
        ))
        .is_empty()
    );
}

#[test]
fn a_restore_launches_a_missing_application_through_the_startup_launcher() {
    let dir = tempfile::tempdir().unwrap();
    let sessions = dir.path().join("sessions");
    let gimp = AppKey {
        field: IdentityField::WmClass,
        value: "Gimp".into(),
    };
    let handle = LaunchHandle::Command(vec!["gimp".into()]);
    tessera_config::write_session(
        &sessions,
        &SavedSession {
            version: SESSION_FORMAT_VERSION,
            name: SessionName::new("draw").unwrap(),
            saved_at_unix: 1,
            entries: vec![SessionEntry {
                app: gimp.clone(),
                title_pattern: None,
                output: OutputKey::new("DP-1"),
                workspace: None,
                slot: SlotPlacement::Tiled { order: 0 },
                state: WindowStateFlags::default(),
            }],
        },
    )
    .unwrap();
    let launcher = Rc::new(FakeLauncher::default().with_app(gimp, handle.clone()));
    let mut session = session(dir.path(), Some(sessions), Rc::clone(&launcher));
    pro(&mut session);

    let restored = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::RestoreSession {
            name: "draw".into(),
            launch: true,
        }),
    );

    assert_eq!(restored, json!({ "ok": true }));
    assert_eq!(launcher.launched(), [handle]);
    assert!(session.restore_in_progress());
}

#[test]
fn a_free_session_lists_and_deletes_but_does_not_save() {
    let dir = tempfile::tempdir().unwrap();
    let sessions = dir.path().join("sessions");
    let mut session = session(dir.path(), Some(sessions.clone()), Rc::default());
    pro(&mut session);
    ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::SaveSession {
            name: "work".into(),
            replace: false,
        }),
    );
    session.with_feature_access(tessera_app::uniform_state(
        tessera_ui::extension::FeatureGate::Locked,
    ));

    let refused = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::SaveSession {
            name: "other".into(),
            replace: false,
        }),
    );
    assert_eq!(refused["ok"], json!(false));
    assert_eq!(refused["error_id"], json!(ids::ERROR_PRO_REQUIRED.as_str()));
    assert_eq!(
        names(&ask(
            &mut session,
            Request::Local(tessera_control::LocalRequest::ReadSessions)
        )),
        ["work"]
    );
    let deleted = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::DeleteSession {
            name: "work".into(),
            force: false,
        }),
    );
    assert_eq!(deleted, json!({ "ok": true }));
}

#[test]
fn an_invalid_name_is_refused_with_its_own_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path(), Some(dir.path().join("sessions")), Rc::default());
    pro(&mut session);
    let refused = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::SaveSession {
            name: "Not A Name".into(),
            replace: false,
        }),
    );
    assert_eq!(refused["ok"], json!(false));
    assert_eq!(refused["error_id"], json!(ids::ERROR_SESSION_NAME.as_str()));
}

#[test]
fn without_a_sessions_folder_every_session_request_is_unsupported() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path(), None, Rc::default());
    pro(&mut session);
    for request in [
        Request::Local(tessera_control::LocalRequest::ReadSessions),
        Request::Local(tessera_control::LocalRequest::DeleteSession {
            name: "work".into(),
            force: true,
        }),
    ] {
        let refused = ask(&mut session, request);
        assert_eq!(refused["ok"], json!(false));
        assert_eq!(
            refused["error_id"],
            json!(ids::ERROR_APP_PLATFORM_UNSUPPORTED.as_str())
        );
    }
}

/// A saved session shows in the tray, and the tray entry restores it; the Window
/// sessions page belongs to the extension that contributes it.
#[test]
fn a_saved_session_is_listed_and_restored_from_the_tray() {
    use tessera_app::wiring::{Input, tray_model};
    use tessera_ui::tray::TrayAction;

    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path(), Some(dir.path().join("sessions")), Rc::default());
    pro(&mut session);
    let saved = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::SaveSession {
            name: "work".into(),
            replace: false,
        }),
    );
    assert_eq!(saved, json!({ "ok": true }));

    let tray = tray_model(&session);
    assert_eq!(
        tray.window_sessions_access,
        tessera_ui::extension::FeatureGate::Available
    );
    assert_eq!(tray.window_sessions, ["work"]);

    session
        .handle(Input::Tray(TrayAction::RestoreSession("work".into())))
        .result
        .expect("the tray restores the session");
    let read = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::ReadSessions),
    );
    assert_eq!(read["report"]["name"], json!("work"));
}

/// Without a sessions folder the platform keeps no sessions: no tray submenu.
#[test]
fn without_a_sessions_folder_the_tray_offers_no_sessions() {
    use tessera_app::wiring::tray_model;
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path(), None, Rc::default());
    pro(&mut session);
    assert!(tray_model(&session).window_sessions.is_empty());
}
