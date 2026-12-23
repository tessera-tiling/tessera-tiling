// SPDX-License-Identifier: Elastic-2.0
//! Folder sync is a Pro feature: the requests that write the sync folder are
//! refused unless the session may use it, the MCP server cannot drive sync at
//! all, and losing Pro stops the follower without touching the folder.

use std::path::Path;
use std::time::{Duration, Instant};

use rstest::rstest;
use serde_json::Value;
use tessera_app::control::ControlJob;
use tessera_app::control::PendingOps;
use tessera_app::wiring::{App, Input, preferences_model};
use tessera_app_test_support::assert_eq;
use tessera_backend_test_support::FakeClock;
use tessera_config::sync_state::SyncState;
use tessera_control::{CONFIRM_DEADLINE, Request, Response};
use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
use tessera_pro::preferences::sync::{SECTION, state};
use tessera_pro::preferences::sync_pane::{SyncAccess, SyncChange};
use tessera_ui::extension::contributed_change;
use tokio::sync::oneshot;

use crate::session::session_with_access;

fn submit(session: &mut App, request: Request) -> Response {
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
    receiver.try_recv().expect("answered at once")
}

fn ask(session: &mut App, request: Request) -> Value {
    match submit(session, request) {
        Response::Json(value) => value,
        other => panic!("expected a JSON reply, got {other:?}"),
    }
}

fn pro() -> FeatureAccess {
    FeatureAccess::offered(ProStatus::Licensed { holder: None })
}

fn free() -> FeatureAccess {
    FeatureAccess::offered(ProStatus::Free(FreeReason::Absent))
}

struct Machine {
    config: tempfile::TempDir,
    state: tempfile::TempDir,
    clock: FakeClock,
    app: App,
}

impl Machine {
    fn new(access: FeatureAccess) -> Self {
        let state = tempfile::tempdir().unwrap();
        let (config, mut app) = session_with_access("", crate::session::uniform(&free()));
        let clock = FakeClock::new();
        app.set_clock(Box::new(clock.clone()));
        app.with_feature_access(crate::session::uniform(&access));
        app.open_sync(Some(state.path().join("sync")));
        Self {
            config,
            state,
            clock,
            app,
        }
    }

    fn settings_enabled(&self) -> bool {
        SyncState::open(&self.state.path().join("sync"))
            .unwrap()
            .settings()
            .unwrap()
            .enabled
    }
}

/// Every file under `folder`, with its contents.
fn tree(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let mut dirs = vec![folder.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                let name = path.strip_prefix(folder).unwrap().display().to_string();
                files.push((name, std::fs::read(&path).unwrap()));
            }
        }
    }
    files.sort();
    files
}

fn gated(folder: &Path) -> [Request; 3] {
    [
        Request::Local(tessera_control::LocalRequest::SetSyncFolder(
            folder.to_string_lossy().into_owned(),
        )),
        Request::Local(tessera_control::LocalRequest::SyncNow),
        Request::Local(tessera_control::LocalRequest::ResolveSyncConflict {
            key: "window-max-count".to_owned(),
            take_remote: true,
        }),
    ]
}

#[rstest]
#[case::locked(free(), "error-pro-required")]
#[case::unknown_platform(FeatureAccess::unknown_platform(), "error-access-platform-unavailable")]
fn requests_that_write_the_folder_are_refused_without_pro(
    #[case] access: FeatureAccess,
    #[case] error_id: &str,
) {
    let folder = tempfile::tempdir().unwrap();
    let mut desk = Machine::new(access);

    for request in gated(folder.path()) {
        let answer = ask(&mut desk.app, request.clone());

        assert_eq!(answer["ok"], false, "{request:?}");
        assert_eq!(answer["error_id"], error_id, "{request:?}");
        assert_eq!(answer["sync"]["enabled"], false, "{request:?}");
    }
    assert!(!desk.settings_enabled());
    assert_eq!(tree(folder.path()), Vec::new(), "the folder is untouched");
}

#[rstest]
#[case::locked(free())]
fn reading_and_turning_sync_off_stay_free(#[case] access: FeatureAccess) {
    let mut desk = Machine::new(access);

    let read = ask(
        &mut desk.app,
        Request::Local(tessera_control::LocalRequest::ReadSync),
    );
    let off = ask(
        &mut desk.app,
        Request::Local(tessera_control::LocalRequest::DisableSync),
    );

    assert_eq!(read["ok"], true, "{read}");
    assert_eq!(off["ok"], true, "{off}");
}

#[test]
fn with_pro_the_folder_is_set_and_synced() {
    let folder = tempfile::tempdir().unwrap();
    let mut desk = Machine::new(pro());

    let set = ask(
        &mut desk.app,
        Request::Local(tessera_control::LocalRequest::SetSyncFolder(
            folder.path().to_string_lossy().into_owned(),
        )),
    );

    assert_eq!(set["ok"], true, "{set}");
    assert!(desk.settings_enabled());
    assert_ne!(tree(folder.path()), Vec::new());
}

#[test]
fn losing_pro_stops_the_follower_and_leaves_folder_and_state_untouched() {
    let folder = tempfile::tempdir().unwrap();
    let mut desk = Machine::new(pro());
    let set = ask(
        &mut desk.app,
        Request::Local(tessera_control::LocalRequest::SetSyncFolder(
            folder.path().to_string_lossy().into_owned(),
        )),
    );
    assert_eq!(set["ok"], true, "{set}");
    let published = tree(folder.path());
    let state = tree(desk.state.path());

    desk.app
        .with_feature_access(crate::session::uniform(&free()));
    desk.app
        .handle(Input::Preferences(
            tessera_ui::PreferencesChange::SetFocusFollowsMouse(true),
        ))
        .result
        .unwrap();
    for _ in 0..3 {
        desk.clock.advance(Duration::from_secs(120));
        desk.app.handle(Input::Tick).result.unwrap();
    }

    assert_eq!(tree(folder.path()), published, "nothing exported");
    assert_eq!(tree(desk.state.path()), state, "base and settings kept");
    assert!(desk.settings_enabled(), "the folder stays configured");
}

fn change(session: &mut App, change: SyncChange) -> Result<(), tessera_app::AppError> {
    session
        .handle(Input::Preferences(contributed_change(
            SECTION, &change, false,
        )))
        .result
        .map(|_| ())
}

#[rstest]
#[case::locked(free(), SyncAccess::Locked)]
#[case::unknown_platform(FeatureAccess::unknown_platform(), SyncAccess::Unsupported)]
fn without_pro_the_preferences_window_cannot_write_the_folder(
    #[case] access: FeatureAccess,
    #[case] shown: SyncAccess,
) {
    let folder = tempfile::tempdir().unwrap();
    let mut desk = Machine::new(access);
    let preferences = preferences_model(&desk.app);
    assert_eq!(state(&preferences).access, shown);
    assert_eq!(
        SECTION.offered(&preferences),
        shown != SyncAccess::Unsupported
    );

    for request in [
        SyncChange::SetFolder(folder.path().to_string_lossy().into_owned()),
        SyncChange::Now,
        SyncChange::Resolve {
            key: "window-max-count".to_owned(),
            take_remote: true,
        },
    ] {
        assert!(
            change(&mut desk.app, request.clone()).is_err(),
            "{request:?}"
        );
    }
    change(&mut desk.app, SyncChange::Disable).expect("turning off stays free");
    assert!(!desk.settings_enabled());
    assert_eq!(tree(folder.path()), Vec::new(), "the folder is untouched");
}

#[test]
fn with_pro_the_preferences_window_sets_the_folder_and_shows_it() {
    let folder = tempfile::tempdir().unwrap();
    let mut desk = Machine::new(pro());
    let path = folder.path().to_string_lossy().into_owned();

    change(&mut desk.app, SyncChange::SetFolder(path)).expect("set");

    assert!(desk.settings_enabled());
    let sync = state(&preferences_model(&desk.app));
    assert_eq!(sync.access, SyncAccess::Available);
    assert!(sync.enabled);
    assert!(sync.folder.is_some());
    assert_eq!(sync.last_export_minutes, Some(0));
    assert_eq!(sync.last_error, None);

    change(&mut desk.app, SyncChange::Disable).expect("off");
    assert!(!desk.settings_enabled());
    assert!(!state(&preferences_model(&desk.app)).enabled);
}

/// A folder that passes the check and whose first sync fails: `Tessera` in it is a link.
#[cfg(unix)]
fn folder_that_does_not_sync() -> (tempfile::TempDir, String) {
    let folder = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(folder.path(), folder.path().join("Tessera")).unwrap();
    let path = folder.path().to_string_lossy().into_owned();
    (folder, path)
}

#[cfg(unix)]
#[test]
fn a_folder_whose_first_sync_fails_is_chosen_and_shows_the_error() {
    let (_folder, path) = folder_that_does_not_sync();
    let mut desk = Machine::new(pro());

    change(&mut desk.app, SyncChange::SetFolder(path)).expect("the folder passes the check");

    let sync = state(&preferences_model(&desk.app));
    assert!(desk.settings_enabled() && sync.enabled && sync.folder.is_some());
    assert!(sync.last_error.is_some());
}

#[cfg(unix)]
#[test]
fn the_answer_to_set_folder_is_a_success_that_carries_the_sync_error() {
    let (_folder, path) = folder_that_does_not_sync();
    let mut desk = Machine::new(pro());

    let set = ask(
        &mut desk.app,
        Request::Local(tessera_control::LocalRequest::SetSyncFolder(path)),
    );

    assert_eq!(set["ok"], true, "{set}");
    assert_eq!(set["sync"]["enabled"], true, "{set}");
    assert!(set["sync"]["last_error"].is_string(), "{set}");
    let now = ask(
        &mut desk.app,
        Request::Local(tessera_control::LocalRequest::SyncNow),
    );
    assert_eq!(now["ok"], false, "sync now still answers its own failure");
}

#[test]
fn a_folder_that_fails_the_check_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let mut desk = Machine::new(pro());
    let refused = desk.config.path().join("inside");
    std::fs::create_dir(&refused).unwrap();
    let refuse = |desk: &mut Machine| {
        let path = refused.to_string_lossy().into_owned();
        change(&mut desk.app, SyncChange::SetFolder(path)).expect_err("inside Tessera's folder");
        state(&preferences_model(&desk.app))
    };

    let sync = refuse(&mut desk);
    assert!(!desk.settings_enabled() && !sync.enabled);
    assert_eq!(sync.folder, None);

    let path = folder.path().to_string_lossy().into_owned();
    change(&mut desk.app, SyncChange::SetFolder(path)).expect("set");
    let before = state(&preferences_model(&desk.app)).folder;
    let sync = refuse(&mut desk);
    assert!(desk.settings_enabled() && sync.enabled);
    assert_eq!(sync.folder, before);
}
