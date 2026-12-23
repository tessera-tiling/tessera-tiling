// SPDX-License-Identifier: Elastic-2.0
//! The control port reads the sync state, sets and turns off the sync folder,
//! syncs at once and resolves a recorded conflict.

use std::path::Path;
use std::time::Instant;

use serde_json::{Value, json};
use tessera_app::control::ControlJob;
use tessera_app::control::PendingOps;
use tessera_app::wiring::{App, Input};
use tessera_app_test_support::assert_eq;
use tessera_backend_test_support::FakeClock;
use tessera_config::sync_state::SyncState;
use tessera_control::{CONFIRM_DEADLINE, Request, Response};
use tokio::sync::oneshot;

use crate::session::licensed_session_with_config;

fn ask(session: &mut App, request: Request) -> Value {
    let (reply, mut receiver) = oneshot::channel();
    PendingOps::default().submit(
        session,
        &|_| true,
        ControlJob {
            number: None,
            request,
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        Instant::now(),
    );
    match receiver.try_recv() {
        Ok(Response::Json(value)) => value,
        other => panic!("expected a JSON reply, got {other:?}"),
    }
}

struct Machine {
    config: tempfile::TempDir,
    state: tempfile::TempDir,
    app: App,
}

impl Machine {
    fn new(extra: &str) -> Self {
        let state = tempfile::tempdir().unwrap();
        let (config, mut app) = licensed_session_with_config(extra);
        app.set_clock(Box::new(FakeClock::new()));
        app.open_sync(Some(state.path().join("sync")));
        Self { config, state, app }
    }

    fn join(&mut self, folder: &Path) -> Value {
        ask(
            &mut self.app,
            Request::Local(tessera_control::LocalRequest::SetSyncFolder(
                folder.to_string_lossy().into_owned(),
            )),
        )
    }

    fn edit(&mut self, text: &str) {
        std::fs::write(
            self.config.path().join("tessera.yml"),
            format!("layouts:\n  - tall\n{text}"),
        )
        .unwrap();
        self.app.handle(Input::Reload).result.unwrap();
    }

    fn config_text(&self) -> String {
        std::fs::read_to_string(self.config.path().join("tessera.yml")).unwrap()
    }
}

#[test]
fn read_sync_reports_sync_off_until_a_folder_is_set() {
    let folder = tempfile::tempdir().unwrap();
    let mut desk = Machine::new("");

    let before = ask(
        &mut desk.app,
        Request::Local(tessera_control::LocalRequest::ReadSync),
    );
    assert_eq!(before["ok"], true);
    assert_eq!(before["sync"]["enabled"], false);

    let set = desk.join(folder.path());
    assert_eq!(set["ok"], true, "{set}");
    assert_eq!(set["sync"]["enabled"], true);
    assert_eq!(
        set["sync"]["folder"],
        json!(folder.path().canonicalize().unwrap())
    );
    let settings = SyncState::open(&desk.state.path().join("sync"))
        .unwrap()
        .settings()
        .unwrap();
    assert!(settings.enabled);
    assert!(
        folder.path().join("Tessera").join("machines").is_dir(),
        "setting the folder synced at once"
    );
}

#[test]
fn a_folder_inside_tessera_s_own_folders_is_refused() {
    let mut desk = Machine::new("");
    let inside = desk.config.path().join("sub");
    std::fs::create_dir(&inside).unwrap();

    let set = desk.join(&inside);

    assert_eq!(set["ok"], false);
    assert!(
        set["error"]
            .as_str()
            .unwrap()
            .starts_with("error-sync-folder"),
        "{set}"
    );
    assert_eq!(set["sync"]["enabled"], false);
}

#[test]
fn disable_sync_stops_following_and_keeps_the_folder_files() {
    let folder = tempfile::tempdir().unwrap();
    let mut desk = Machine::new("");
    desk.join(folder.path());

    let off = ask(
        &mut desk.app,
        Request::Local(tessera_control::LocalRequest::DisableSync),
    );

    assert_eq!(off["ok"], true);
    assert_eq!(off["sync"]["enabled"], false);
    assert!(folder.path().join("Tessera").join("machines").is_dir());
    assert_eq!(
        ask(
            &mut desk.app,
            Request::Local(tessera_control::LocalRequest::SyncNow)
        )["ok"],
        false,
        "sync now needs sync on"
    );
}

#[test]
fn sync_now_imports_at_once_and_a_conflict_is_resolved_either_way() {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new("");
    let mut desk = Machine::new("");
    laptop.join(folder.path());
    desk.join(folder.path());

    laptop.edit("hud-duration-ms: 1500\nwindow-margin-size: 3\n");
    assert_eq!(
        ask(
            &mut laptop.app,
            Request::Local(tessera_control::LocalRequest::SyncNow)
        )["ok"],
        true
    );
    desk.edit("hud-duration-ms: 2500\n");
    let now = ask(
        &mut desk.app,
        Request::Local(tessera_control::LocalRequest::SyncNow),
    );
    assert_eq!(now["ok"], true, "{now}");
    assert!(desk.config_text().contains("window-margin-size: 3"));
    assert!(desk.config_text().contains("hud-duration-ms: 2500"));
    assert_eq!(now["sync"]["conflicts"][0]["key"], "hud-duration-ms");

    let unknown = ask(
        &mut desk.app,
        Request::Local(tessera_control::LocalRequest::ResolveSyncConflict {
            key: "theme".to_owned(),
            take_remote: true,
        }),
    );
    assert_eq!(unknown["ok"], false);

    let taken = ask(
        &mut desk.app,
        Request::Local(tessera_control::LocalRequest::ResolveSyncConflict {
            key: "hud-duration-ms".to_owned(),
            take_remote: true,
        }),
    );
    assert_eq!(taken["ok"], true, "{taken}");
    assert!(desk.config_text().contains("hud-duration-ms: 1500"));
    assert_eq!(taken["sync"]["conflicts"], json!([]));
}

#[test]
fn keeping_the_local_value_drops_the_record_only() {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new("");
    let mut desk = Machine::new("");
    laptop.join(folder.path());
    desk.join(folder.path());
    laptop.edit("hud-duration-ms: 1500\n");
    ask(
        &mut laptop.app,
        Request::Local(tessera_control::LocalRequest::SyncNow),
    );
    desk.edit("hud-duration-ms: 2500\n");
    ask(
        &mut desk.app,
        Request::Local(tessera_control::LocalRequest::SyncNow),
    );

    let kept = ask(
        &mut desk.app,
        Request::Local(tessera_control::LocalRequest::ResolveSyncConflict {
            key: "hud-duration-ms".to_owned(),
            take_remote: false,
        }),
    );

    assert_eq!(kept["ok"], true, "{kept}");
    assert!(desk.config_text().contains("hud-duration-ms: 2500"));
    assert_eq!(kept["sync"]["conflicts"], json!([]));
}
