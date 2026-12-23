// SPDX-License-Identifier: Elastic-2.0
//! A private desktop and two installed test applications. The desktop driver
//! sends the chords when the test announces each step.
use std::{
    rc::Rc,
    time::{Duration, Instant},
};
use tessera_app::wiring::{App, Input, StartupEnv, SystemClock};
use tessera_core::{
    model::{IdentityField, OutputKey},
    saved_session::{
        AppKey, LaunchError, LaunchHandle, Launcher, Resolution, RestoreOutcome,
        SESSION_FORMAT_VERSION, SavedSession, SessionEntry, SessionName, SlotPlacement,
        WindowStateFlags,
    },
};

const SHORTCUTS: [(&str, u8); 3] = [("work", 7), ("absent", 8), ("pending", 9)];

fn configuration() -> String {
    let mut yaml = String::from("layouts: [tall]\nsession-shortcuts:\n");
    for (name, key) in SHORTCUTS {
        yaml.push_str(&format!("  {name}: '<Control><Shift>F{key}'\n"));
    }
    yaml
}

#[cfg(not(target_os = "macos"))]
#[test]
fn working_set_keys_are_free_in_the_default_configuration() {
    use tessera_core::actions::chord::PrimaryModifier;
    for primary in [PrimaryModifier::Control, PrimaryModifier::Command] {
        let mut config = tessera_config::AppConfig::default();
        for (name, key) in SHORTCUTS {
            config
                .set_session_shortcut(name, &format!("<Control><Shift>F{key}"), primary)
                .unwrap();
        }
    }
}

struct Probe(Rc<dyn Launcher>, std::cell::Cell<bool>);
impl Launcher for Probe {
    fn application_id(&self, pid: Option<u32>, exe: &str) -> Option<String> {
        self.0.application_id(pid, exe)
    }
    fn resolve(&self, key: &AppKey) -> Resolution {
        match key.value.as_str() {
            "test.absent" => Resolution::NotFound,
            "test.pending" => Resolution::Launchable(LaunchHandle::Activate(key.value.clone())),
            _ => self.0.resolve(key),
        }
    }
    fn launch(&self, handle: &LaunchHandle) -> Result<(), LaunchError> {
        if matches!(handle,LaunchHandle::Activate(id) if id=="test.pending") {
            self.1.set(true);
            return Ok(());
        }
        self.0.launch(handle)
    }
}

fn until(app: &mut App, ready: impl Fn(&App) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !ready(app) {
        assert!(
            Instant::now() < end,
            "desktop driver or application did not respond"
        );
        let now = Instant::now();
        let wait = app
            .next_deadline()
            .unwrap_or(end)
            .min(end)
            .saturating_duration_since(now)
            .min(tessera_core::timing::HEARTBEAT);
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        super::window_sessions_live::wait_for_session(app, wait);
        #[cfg(windows)]
        std::thread::park_timeout(wait);
        app.handle(Input::Tick).result.expect("tick");
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
#[ignore = "requires an isolated desktop and a keyboard driver"]
fn working_set_live() {
    run()
}

pub fn run() {
    let first =
        std::env::var("TESSERA_WORKING_FIRST").expect("UNRUN: first fixture identity missing");
    let second =
        std::env::var("TESSERA_WORKING_SECOND").expect("UNRUN: second fixture identity missing");
    assert_ne!(first, second);
    #[cfg(target_os = "linux")]
    super::window_sessions_live::admit_live_peer();
    let home = tempfile::tempdir().unwrap();
    let sessions = home.path().join("sessions");
    let config = home.path().join("tessera.yml");
    std::fs::write(&config, configuration()).unwrap();
    tessera_app::platform::serve_integrations(&tessera_app::ProcessLanguage::default()).unwrap();
    let registry = tessera_app::platform::backend_registry().unwrap();
    let backend = registry.select(None).unwrap();
    let snapshot = backend.snapshot().unwrap();
    assert!(
        snapshot.windows.is_empty(),
        "UNRUN: the test desktop must be empty"
    );
    let handles: Vec<_> = snapshot
        .outputs
        .iter()
        .map(|output| (output, backend.output_handle(output)))
        .collect();
    let output = tessera_backend::output_storage_keys(&handles)
        .swap_remove(0)
        .key;
    let field = if cfg!(windows) {
        IdentityField::AppUserModelId
    } else {
        backend.primary_identity_field()
    };
    drop(backend);
    let entry = |value: String, order| SessionEntry {
        app: AppKey { field, value },
        title_pattern: None,
        output: OutputKey::new(output.clone()),
        workspace: None,
        slot: SlotPlacement::Tiled { order },
        state: WindowStateFlags::default(),
    };
    let existing = entry(first, 0);
    for (name, entries) in [
        ("work", vec![existing.clone(), entry(second, 1)]),
        ("absent", vec![entry("test.absent".into(), 0)]),
        ("pending", vec![entry("test.pending".into(), 0)]),
    ] {
        tessera_config::write_session(
            &sessions,
            &SavedSession {
                version: SESSION_FORMAT_VERSION,
                name: SessionName::new(name).unwrap(),
                saved_at_unix: 1,
                entries,
            },
        )
        .unwrap();
    }
    let launcher = Rc::new(Probe(
        tessera_pro::launcher::session_launcher(),
        std::cell::Cell::new(false),
    ));
    let (mut app, _) = App::load_with_registry_and_env(
        config,
        "en",
        &registry,
        Box::new(SystemClock),
        StartupEnv {
            sessions_dir: Some(sessions),
            launcher: launcher.clone(),
            ..StartupEnv::hermetic()
        },
    )
    .unwrap();
    app.with_feature_access(tessera_app::uniform_state(
        tessera_app::FeatureGate::Available,
    ));
    app.handle(Input::Start).result.unwrap();
    let Resolution::Launchable(handle) = launcher.resolve(&existing.app) else {
        panic!("UNRUN: fixture not installed")
    };
    launcher.launch(&handle).unwrap();
    until(&mut app, |a| !a.state().windows.is_empty());
    println!("Press Ctrl+Shift+F7 (open both fixtures)");
    until(&mut app, |a| a.last_restore_report().is_some());
    let result = &app.last_restore_report().unwrap().outcomes;
    assert_eq!(result.len(), 2);
    assert!(matches!(
        result[0],
        RestoreOutcome::Placed | RestoreOutcome::AlreadyPlaced
    ));
    assert_eq!(result[1], RestoreOutcome::LaunchedAndPlaced);
    println!("Press Ctrl+Shift+F8");
    until(&mut app, |a| {
        a.last_restore_report()
            .is_some_and(|r| r.outcomes == [RestoreOutcome::NotLaunchable])
    });
    let focus = app.state().active_window().expect("a fixture has focus");
    println!("Press Ctrl+Shift+F9");
    until(&mut app, |a| a.restore_in_progress() && launcher.1.get());
    println!("Press Ctrl+Shift+F9 again");
    until(&mut app, |a| {
        a.last_restore_report()
            .is_some_and(|r| r.outcomes == [RestoreOutcome::Canceled])
    });
    assert_eq!(app.state().active_window(), Some(focus));
}
