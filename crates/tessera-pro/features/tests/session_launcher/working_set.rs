// SPDX-License-Identifier: Elastic-2.0
//! Restore on a disposable desktop, with input delivered through the session.
#[cfg(target_os = "linux")]
#[path = "working_set_linux.rs"]
mod desktop;
#[cfg(windows)]
#[path = "working_set_windows.rs"]
mod desktop;

use std::{
    rc::Rc,
    time::{Duration, Instant},
};
use tessera_app::wiring::{App, Input, Reply, StartupEnv, SystemClock};
use tessera_backend::ShortcutAction;
use tessera_backend_test_support::live_session;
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
    use std::fmt::Write;
    let mut yaml = String::from("layouts: [tall]\nsession-shortcuts:\n");
    for (name, key) in SHORTCUTS {
        writeln!(yaml, "  {name}: '<Control><Shift>F{key}'").unwrap();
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

struct Probe {
    real: Rc<dyn Launcher>,
    pending: std::cell::Cell<bool>,
    #[cfg(windows)]
    windows: desktop::Windows,
}
impl Launcher for Probe {
    fn application_id(&self, pid: Option<u32>, exe: &str) -> Option<String> {
        self.real.application_id(pid, exe)
    }
    fn resolve(&self, key: &AppKey) -> Resolution {
        match key.value.as_str() {
            "test.absent" => Resolution::NotFound,
            "test.pending" => Resolution::Launchable(LaunchHandle::Activate(key.value.clone())),
            _ => self.real.resolve(key),
        }
    }
    fn launch(&self, handle: &LaunchHandle) -> Result<(), LaunchError> {
        if matches!(handle,LaunchHandle::Activate(id) if id=="test.pending") {
            self.pending.set(true);
            return Ok(());
        }
        self.real.launch(handle)?;
        #[cfg(windows)]
        self.windows.started(handle);
        Ok(())
    }
}

fn until(app: &mut App, what: &str, ready: impl Fn(&App) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !ready(app) {
        assert!(
            Instant::now() < end,
            "{what}: not within 60 s; restoring: {}, last report: {:?}, shortcuts: {:?}",
            app.restore_in_progress(),
            app.last_restore_report(),
            tessera_app::wiring::preferences_model(app)
                .shortcuts
                .registration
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
        std::thread::park_timeout(wait.min(Duration::from_millis(20)));
        let tick = app.handle(Input::Tick);
        if !tick.feedback.is_empty() {
            println!("{what}: {:?}", tick.feedback);
        }
        tick.result.expect("tick");
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
#[ignore = "requires a disposable desktop session"]
fn working_set_live() {
    run()
}

const TEST: &str = "working_set::working_set_live";

fn press(app: &mut App, key: u8) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        // The main-thread bundle still takes input from its external driver.
        let _ = app;
        println!("Press Ctrl+Shift+F{key}");
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let input = std::thread::spawn(move || desktop::press(key));
        until(app, "the keys are sent", |_| input.is_finished());
        input.join().expect("keyboard worker")
    }
}

pub fn run() {
    #[cfg(not(target_os = "macos"))]
    {
        if !live_session::require_profile(TEST, desktop::PROFILES) {
            std::process::exit(live_session::EXIT_UNRUN);
        }
        live_session::needs_disposable_desktop(TEST);
        let _ = tessera_app::init_logging(true);
    }
    // exit_unrun terminates without unwinding, so release fixtures first.
    if let Err(reason) = scenario() {
        live_session::exit_unrun(TEST, "isolated working set fixtures", &reason);
    }
}

/// The applications of the open windows, as a save names them: no panel and no desktop is in it.
fn open_apps(app: &App, dir: &std::path::Path) -> Vec<String> {
    let name = SessionName::new("seen").unwrap();
    app.save_window_session(dir, name.clone(), true, 0)
        .expect("the open windows are saved");
    let mut apps: Vec<_> = tessera_config::read_session(dir, &name)
        .expect("the saved windows read")
        .entries
        .into_iter()
        .map(|entry| entry.app.value)
        .collect();
    apps.sort();
    apps
}

fn scenario() -> Result<(), String> {
    let home = tempfile::tempdir().unwrap();
    #[cfg(target_os = "linux")]
    let (real, [first, second]) = desktop::fixtures(home.path())?;
    #[cfg(windows)]
    let (real, [first, second]) = desktop::fixtures()?;
    #[cfg(target_os = "macos")]
    let (real, [first, second]) = (
        tessera_pro::launcher::session_launcher(),
        [
            std::env::var("TESSERA_WORKING_FIRST").map_err(|_| "first fixture identity missing")?,
            std::env::var("TESSERA_WORKING_SECOND")
                .map_err(|_| "second fixture identity missing")?,
        ],
    );
    if first == second {
        return Err("two distinct fixture identities required".into());
    }
    #[cfg(target_os = "linux")]
    super::window_sessions_live::admit_live_peer();
    let sessions = home.path().join("sessions");
    let config = home.path().join("tessera.yml");
    std::fs::write(&config, configuration()).unwrap();
    tessera_app::platform::use_session_folders();
    tessera_app::platform::serve_integrations(&tessera_app::ProcessLanguage::default())
        .map_err(|e| format!("session integrations unavailable: {e:?}"))?;
    tessera_app::platform::wait_for_integrations();
    let registry =
        tessera_app::platform::backend_registry().map_err(|e| format!("no backend: {e:?}"))?;
    let backend = registry
        .select(None)
        .map_err(|e| format!("no session: {e:?}"))?;
    let snapshot = backend
        .snapshot()
        .map_err(|e| format!("no desktop snapshot: {e:?}"))?;
    if snapshot.outputs.is_empty() {
        return Err("need a connected output".into());
    }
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
    let mut expected = [first.clone(), second.clone()];
    expected.sort();
    let existing = entry(first, 0);
    let missing = entry(second, 1);
    for fixture in [&existing, &missing] {
        if !matches!(real.resolve(&fixture.app), Resolution::Launchable(_)) {
            return Err(format!("cannot resolve {}", fixture.app.value));
        }
    }
    for (name, entries) in [
        ("work", vec![existing.clone(), missing]),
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
    let launcher = Rc::new(Probe {
        #[cfg(windows)]
        windows: desktop::Windows::new(real.clone())?,
        real,
        pending: std::cell::Cell::new(false),
    });
    let (mut app, diagnostics) = App::load_with_registry_and_env(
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
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    app.with_feature_access(tessera_app::uniform_state(
        tessera_app::FeatureGate::Available,
    ));
    let Ok(Reply::Started {
        shortcuts: Ok(collisions),
    }) = app.handle(Input::Start).result
    else {
        panic!("the session starts and registers its shortcuts");
    };
    // On X11 the answer comes some ticks later; the log then names the program that holds a key.
    let taken: Vec<_> = collisions
        .iter()
        .filter(|c| matches!(c.binding.action, ShortcutAction::OpenSession(_)))
        .collect();
    assert!(taken.is_empty(), "another program holds {taken:?}");
    let seen = home.path().join("seen");
    let others = open_apps(&app, &seen);
    if !others.is_empty() {
        return Err(format!("need an empty desktop, but {others:?} are open"));
    }
    let Resolution::Launchable(handle) = launcher.resolve(&existing.app) else {
        return Err(format!("cannot resolve {}", existing.app.value));
    };
    launcher
        .launch(&handle)
        .map_err(|e| format!("cannot start {}: {e:?}", existing.app.value))?;
    until(&mut app, "the first window opens", |a| {
        !open_apps(a, &seen).is_empty()
    });
    press(&mut app, SHORTCUTS[0].1)?;
    until(&mut app, "both windows come back", |a| {
        a.last_restore_report().is_some()
    });
    let result = &app.last_restore_report().unwrap().outcomes;
    assert_eq!(result.len(), 2);
    assert!(matches!(
        result[0],
        RestoreOutcome::Placed | RestoreOutcome::AlreadyPlaced
    ));
    assert_eq!(result[1], RestoreOutcome::LaunchedAndPlaced);
    // The right two came back, not only two.
    assert_eq!(open_apps(&app, &seen), expected);
    press(&mut app, SHORTCUTS[1].1)?;
    until(&mut app, "the absent application is reported", |a| {
        a.last_restore_report()
            .is_some_and(|r| r.outcomes == [RestoreOutcome::NotLaunchable])
    });
    assert_eq!(open_apps(&app, &seen), expected);
    let focus = app
        .backend()
        .snapshot()
        .expect("focus before cancellation")
        .active_window
        .expect("a window has the keyboard focus");
    // On Linux the desktop and the panel are windows too.
    #[cfg(target_os = "linux")]
    {
        let class = app
            .backend()
            .window_metadata(focus)
            .expect("the focused window reads")
            .expect("the focused window is open")
            .class;
        assert!(
            expected
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&class)),
            "{class} has the keyboard focus, not one of {expected:?}"
        );
    }
    press(&mut app, SHORTCUTS[2].1)?;
    until(&mut app, "the pending launch starts", |a| {
        a.restore_in_progress() && launcher.pending.get()
    });
    press(&mut app, SHORTCUTS[2].1)?;
    until(&mut app, "the pending launch is canceled", |a| {
        a.last_restore_report()
            .is_some_and(|r| r.outcomes == [RestoreOutcome::Canceled])
    });
    assert_eq!(
        app.backend()
            .snapshot()
            .expect("focus after cancellation")
            .active_window,
        Some(focus)
    );
    #[cfg(windows)]
    launcher
        .windows
        .close()
        .expect("close the launched windows");
    Ok(())
}
