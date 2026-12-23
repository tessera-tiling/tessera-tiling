// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::extensions::PageHost;
use crate::wiring::session_helpers::session_with_config;
use tessera_app_test_support::launcher::FakeLauncher;
use tessera_core::{
    model::{IdentityField, OutputKey},
    saved_session::{
        AppKey, LaunchHandle, SESSION_FORMAT_VERSION, SessionEntry, SlotPlacement, WindowStateFlags,
    },
};
use tessera_ui::extension::FeatureGate;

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
    assert!(keys.is_empty());
    app.press_session(0);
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
        assert_eq!(
            run.entries()[0].workspace.is_some(),
            platform == Platform::Linux
        );
    }
}
