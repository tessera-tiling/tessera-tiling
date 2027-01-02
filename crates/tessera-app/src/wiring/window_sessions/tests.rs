// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::extensions::FeatureGate;
use crate::extensions::PageHost;
use tessera_app_test_support::launcher::FakeLauncher;
use tessera_core::{
    model::{IdentityField, OutputKey},
    saved_session::{
        AppKey, LaunchHandle, SESSION_FORMAT_VERSION, SessionEntry, SlotPlacement, WindowStateFlags,
    },
};

/// A session that has read the desktop once: a save and a restore are refused before that.
fn session_with_config(extra_yaml: &str) -> (tempfile::TempDir, App) {
    let (dir, mut app) = crate::wiring::session_helpers::session_with_config(extra_yaml);
    app.state.outputs.push(tessera_core::observed::Output {
        id: tessera_core::OutputId::new(1),
        key: OutputKey::new("primary"),
        name: "primary".into(),
        connector: None,
        frame: None,
        reported_work_area: None,
        work_area_provenance: None,
        scale: None,
        rotation: None,
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::Unsupported,
        ),
        primary: true,
        builtin: false,
    });
    (dir, app)
}

#[test]
fn working_set_shortcut_obeys_license_and_cancels_once_per_run() {
    let (dir, mut app) = session_with_config(
        "session-shortcuts: {desk: '<Control><Alt>F9', absent: '<Control><Alt>F8'}\n",
    );
    let key = AppKey {
        field: IdentityField::WmClass,
        value: "Editor".into(),
    };
    let launcher = Rc::new(
        FakeLauncher::default().with_app(key.clone(), LaunchHandle::Activate("editor".into())),
    );
    app.window_sessions = WindowSessions::new(Some(dir.path().to_owned()), launcher.clone());
    let name = SessionName::new("desk").unwrap();
    let entry = SessionEntry {
        app: key,
        title_pattern: None,
        output: OutputKey::new("primary"),
        workspace: None,
        slot: SlotPlacement::Tiled { order: 0 },
        state: WindowStateFlags::default(),
    };
    session_files::write_session(
        dir.path(),
        &SavedSession {
            version: SESSION_FORMAT_VERSION,
            name,
            saved_at_unix: 1,
            entries: vec![entry.clone(), entry],
        },
    )
    .unwrap();
    let mut keys = vec![];
    app.window_sessions.bindings = app.add_session_keys(&mut keys);
    assert_eq!(keys.len(), 1);
    app.drain_feedback();
    app.press_session(0);
    let notices = app.drain_feedback();
    assert_eq!(notices.len(), 1);
    assert_eq!(
        notices[0].text,
        app.localizer.text(tessera_i18n::ids::UI_WORKING_LICENSE)
    );
    assert!(!app.restore_in_progress());
    keys.clear();
    assert!(launcher.launched().is_empty());
    app.with_feature_access(crate::extensions::uniform_state(FeatureGate::Available));
    app.window_sessions.bindings = app.add_session_keys(&mut keys);
    assert_eq!(keys.len(), 1);
    assert_eq!(
        keys[0].action,
        tessera_backend::ShortcutAction::OpenSession(0)
    );
    assert!(!app.restore_in_progress());
    for via in 0..3 {
        app.press_session(0);
        assert_eq!(launcher.launched().len(), via + 1);
        assert!(app.opening_card().is_some());
        match via {
            0 => app.press_session(0),
            1 => app.cancel_session(),
            _ => app.card_input(tessera_ui::working_set::CardEvent::Cancel),
        }
        assert_eq!(
            app.last_restore_report().unwrap().outcomes,
            vec![RestoreOutcome::Canceled; 2]
        );
    }
    app.rename_session("desk", "office").unwrap();
    assert_eq!(
        app.config().session_shortcuts()["office"],
        "<Control><Alt>F9"
    );
    assert!(!app.config().session_shortcuts().contains_key("desk"));
    app.delete_session("office").unwrap();
    assert!(!app.config().session_shortcuts().contains_key("office"));
}

#[test]
fn working_set_uses_the_current_desktop_for_imported_sessions() {
    use tessera_core::saved_session::WorkspacePlacement;
    use tessera_ui::Platform;
    for platform in [Platform::MacOs, Platform::Windows, Platform::Linux] {
        let (_dir, mut app) = session_with_config("");
        app.with_feature_access(crate::extensions::uniform_state(FeatureGate::Available));
        app.platform = Some(platform);
        let key = AppKey {
            field: IdentityField::WmClass,
            value: "Editor".into(),
        };
        let launcher = Rc::new(
            FakeLauncher::default().with_app(key.clone(), LaunchHandle::Activate("editor".into())),
        );
        let saved = SavedSession {
            version: SESSION_FORMAT_VERSION,
            name: SessionName::new("imported").unwrap(),
            saved_at_unix: 1,
            entries: vec![SessionEntry {
                app: key,
                title_pattern: None,
                output: OutputKey::new("primary"),
                workspace: Some(WorkspacePlacement {
                    index: 2,
                    name: "Dev".into(),
                }),
                slot: SlotPlacement::Tiled { order: 0 },
                state: WindowStateFlags::default(),
            }],
        };
        app.start_restore(saved, launcher, true).unwrap();
        let run = &app.window_sessions.active.as_ref().unwrap().run;
        // An imported workspace survives where the backend moves windows
        // between workspaces, and falls back to the current desktop where
        // it has no counterpart.
        assert_eq!(
            run.entries()[0].workspace.is_some(),
            platform == Platform::Linux || app.workspace_moves()
        );
    }
}

#[test]
fn working_set_empty_selection_requests_a_window() {
    let (dir, mut app) = session_with_config("");
    app.with_feature_access(crate::extensions::uniform_state(FeatureGate::Available));
    let name = SessionName::new("desk").unwrap();
    let error = app
        .save_selection(dir.path(), name.clone(), false, 0, Some(&[]))
        .unwrap_err();
    assert_eq!(error.message_id().as_str(), "error-session-selection");
    assert!(!session_files::session_path(dir.path(), &name).exists());
}

#[test]
fn working_set_binding_save_failure_preserves_the_session() {
    for rename in [true, false] {
        let (dir, mut app) = session_with_config("session-shortcuts: {desk: '<Control><Alt>F9'}\n");
        app.with_feature_access(crate::extensions::uniform_state(FeatureGate::Available));
        let name = SessionName::new("desk").unwrap();
        let other = SessionName::new("office").unwrap();
        app.save_window_session(dir.path(), name.clone(), false, 1)
            .unwrap();
        let original = app.config().session_shortcuts();
        let path = dir.path().join("tessera.yml");
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        let result = if rename {
            app.rename_window_session(dir.path(), &name, &other)
        } else {
            app.delete_window_session(dir.path(), &name, false)
        };
        result.expect_err("the binding must be saved before removing the session");
        assert!(app.store.unsaved.is_none());
        assert!(session_files::read_session(dir.path(), &name).is_ok());
        assert!(!session_files::session_path(dir.path(), &other).exists());
        assert_eq!(app.config().session_shortcuts(), original);
    }
}

fn scripted_windows_session() -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: false\n").unwrap();
    let factory = Box::leak(Box::new(tessera_app_test_support::harness::Factory(
        Default::default(),
    )));
    // A frame without a class is deliberately excluded from session capture.
    for id in 1..=3 {
        factory.0.metadata.lock().unwrap().insert(
            tessera_backend::WindowId::new(id),
            tessera_app_test_support::harness::app_metadata("editor", "Editor", ""),
        );
    }
    let mut app = crate::wiring::session_helpers::scripted_session(path, factory);
    app.with_feature_access(crate::extensions::uniform_state(FeatureGate::Available));
    app.handle(crate::wiring::Input::Start).result.unwrap();
    app.platform = Some(tessera_ui::Platform::Windows);
    (dir, app)
}

#[test]
fn session_save_during_capture() {
    struct OtherWriter(PathBuf);

    impl Launcher for OtherWriter {
        fn application_id(&self, _: Option<u32>, _: &str) -> Option<String> {
            let name = SessionName::new("desk").unwrap();
            if !session_files::session_path(&self.0, &name).exists() {
                session_files::write_session(
                    &self.0,
                    &SavedSession {
                        version: SESSION_FORMAT_VERSION,
                        name,
                        saved_at_unix: 1,
                        entries: vec![],
                    },
                )
                .unwrap();
            }
            None
        }

        fn resolve(&self, _: &AppKey) -> Resolution {
            unreachable!()
        }

        fn launch(&self, _: &LaunchHandle) -> Result<(), LaunchError> {
            unreachable!()
        }
    }

    for replace in [true, false] {
        let (dir, mut app) = scripted_windows_session();
        let name = SessionName::new("desk").unwrap();
        let writer = Rc::new(OtherWriter(dir.path().into()));
        app.window_sessions = WindowSessions::new(Some(dir.path().into()), writer);
        let result = app.save_window_session(dir.path(), name.clone(), replace, 2);
        let saved = session_files::read_session(dir.path(), &name).unwrap();
        if replace {
            result.unwrap();
            assert_eq!(saved.saved_at_unix, 2);
        } else {
            let error = result.unwrap_err();
            assert_eq!(error.message_id().as_str(), "error-session-exists");
            assert_eq!(saved.saved_at_unix, 1);
        }
    }
}

#[test]
fn working_set_reads_each_windows_identity_once_per_restore() {
    #[derive(Default)]
    struct Counter(std::cell::Cell<usize>);
    impl Launcher for Counter {
        fn application_id(&self, _: Option<u32>, _: &str) -> Option<String> {
            self.0.set(self.0.get() + 1);
            None
        }
        fn resolve(&self, _: &AppKey) -> Resolution {
            Resolution::Launchable(LaunchHandle::Activate("absent".into()))
        }
        fn launch(&self, _: &LaunchHandle) -> Result<(), LaunchError> {
            Ok(())
        }
    }
    let (dir, mut app) = scripted_windows_session();
    let counter = Rc::new(Counter::default());
    app.window_sessions = WindowSessions::new(Some(dir.path().into()), counter.clone());
    let saved = SavedSession {
        name: SessionName::new("desk").unwrap(),
        version: SESSION_FORMAT_VERSION,
        saved_at_unix: 0,
        entries: vec![SessionEntry {
            app: AppKey {
                field: IdentityField::AppUserModelId,
                value: "absent".into(),
            },
            title_pattern: None,
            output: OutputKey::new("primary"),
            workspace: None,
            slot: SlotPlacement::Tiled { order: 0 },
            state: WindowStateFlags::default(),
        }],
    };
    let count = app.state.windows.values().filter(|w| capturable(w)).count();
    assert_eq!(count, 3);
    for pass in 1..=2 {
        app.start_restore(saved.clone(), counter.clone(), true)
            .unwrap();
        assert!(app.restore_in_progress());
        app.advance_restore().unwrap();
        app.cancel_opening();
        assert_eq!(counter.0.get(), pass * count);
    }
}

#[test]
fn working_set_panel_dispatches_cancel_and_close_without_changing_focus() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: false\n").unwrap();
    let factory = Box::leak(Box::new(tessera_app_test_support::harness::Factory(
        Default::default(),
    )));
    let mut app = crate::wiring::session_helpers::scripted_session(path, factory);
    app.with_feature_access(crate::extensions::uniform_state(FeatureGate::Available));
    app.handle(crate::wiring::Input::Start).result.unwrap();
    let key = AppKey {
        field: IdentityField::WmClass,
        value: "Absent".into(),
    };
    let launcher = Rc::new(
        FakeLauncher::default().with_app(key.clone(), LaunchHandle::Activate("absent".into())),
    );
    app.window_sessions = WindowSessions::new(Some(dir.path().into()), launcher);
    session_files::write_session(
        dir.path(),
        &SavedSession {
            version: SESSION_FORMAT_VERSION,
            name: SessionName::new("desk").unwrap(),
            saved_at_unix: 1,
            entries: vec![SessionEntry {
                app: key,
                title_pattern: None,
                output: OutputKey::new("primary"),
                workspace: None,
                slot: SlotPlacement::Tiled { order: 0 },
                state: WindowStateFlags::default(),
            }],
        },
    )
    .unwrap();
    let focused = app.state.active_window();
    app.restore_session_named("desk").unwrap();
    crate::runtime::poller::assert_card_cancel(&mut app);
    assert_eq!(app.state.active_window(), focused);
    assert_eq!(
        app.last_restore_report().unwrap().outcomes,
        [RestoreOutcome::Canceled]
    );
}

#[test]
fn working_set_card_says_that_a_refused_window_was_not_placed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: false\n").unwrap();
    let factory = Box::leak(Box::new(tessera_app_test_support::harness::Factory(
        Default::default(),
    )));
    let shared = Arc::clone(&factory.0);
    let window = tessera_backend::WindowId::new(1);
    shared.metadata.lock().unwrap().insert(
        window,
        tessera_app_test_support::harness::app_metadata("editor", "Editor", ""),
    );
    let mut app = crate::wiring::session_helpers::scripted_session(path, factory);
    app.with_feature_access(crate::extensions::uniform_state(FeatureGate::Available));
    app.handle(crate::wiring::Input::Start).result.unwrap();
    let clock = tessera_app_test_support::harness::ManualClock::new();
    app.set_clock(Box::new(clock.clone()));
    app.window_sessions =
        WindowSessions::new(Some(dir.path().into()), Rc::new(FakeLauncher::default()));
    let mut desk = SavedSession::capture(
        &app.state,
        SessionName::new("desk").unwrap(),
        1,
        false,
        None,
    );
    assert_eq!(desk.entries.len(), 1);
    desk.entries[0].slot = SlotPlacement::Floating {
        frame: Some(tessera_core::saved_session::RelativeRect {
            x: 100,
            y: 200,
            width: 3200,
            height: 4300,
        }),
    };
    session_files::write_session(dir.path(), &desk).unwrap();
    *shared.faults.deny_geometry_window.lock().unwrap() = Some(window);

    app.restore_session_named("desk").unwrap();
    for wait in [500, 500, 500, 2000] {
        clock.advance(std::time::Duration::from_millis(wait));
        app.handle(crate::wiring::Input::Tick).result.unwrap();
    }

    let card = app.opening_card().unwrap();
    assert_eq!((card.placed, card.total), (0, 1));
    let reason = app.localizer.text(tessera_i18n::ids::UI_WORKING_FAILED);
    assert_eq!(card.lines, [format!("Editor \u{2014} {reason}")]);
    assert!(card.action.is_some(), "the user can try again");
}

#[test]
fn moved_during_restore_marks_the_entry_moved_by_user() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: false\n").unwrap();
    let factory = Box::leak(Box::new(tessera_app_test_support::harness::Factory(
        Default::default(),
    )));
    factory.0.metadata.lock().unwrap().insert(
        WindowId::new(1),
        tessera_app_test_support::harness::app_metadata("xterm", "XTerm", ""),
    );
    let mut app = crate::wiring::session_helpers::scripted_session(path, factory);
    app.with_feature_access(crate::extensions::uniform_state(FeatureGate::Available));
    app.handle(crate::wiring::Input::Start).result.unwrap();
    let target = WindowId::new(1);
    let saved = SavedSession {
        version: SESSION_FORMAT_VERSION,
        name: SessionName::new("desk").unwrap(),
        saved_at_unix: 1,
        entries: vec![SessionEntry {
            app: AppKey {
                field: IdentityField::WmClass,
                value: "XTerm".into(),
            },
            title_pattern: None,
            output: OutputKey::new("port-b"),
            workspace: None,
            slot: SlotPlacement::Floating { frame: None },
            state: WindowStateFlags::default(),
        }],
    };
    app.start_restore(saved, Rc::new(FakeLauncher::default()), false)
        .unwrap();
    app.moved_during_restore(target);
    app.advance_restore().unwrap();
    assert!(!app.restore_in_progress());
    assert_eq!(
        app.last_restore_report().unwrap().outcomes,
        [RestoreOutcome::MovedByUser]
    );
}
