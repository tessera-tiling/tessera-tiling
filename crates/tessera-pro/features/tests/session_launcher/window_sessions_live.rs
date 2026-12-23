// SPDX-License-Identifier: Elastic-2.0
//! A restore on the live session: an application a saved session names is launched
//! through the official build's launcher and its window placed on the saved output.

use std::rc::Rc;

use tessera_app::wiring::{App, Input, StartupEnv, SystemClock};
use tessera_core::model::OutputKey;
use tessera_core::saved_session::{
    AppKey, Launcher, SESSION_FORMAT_VERSION, SavedSession, SessionEntry, SessionName,
    SlotPlacement, WindowStateFlags,
};

/// On a GNOME Shell session the extension serves only listed executables: list this test binary.
#[cfg(target_os = "linux")]
pub(crate) fn admit_live_peer() {
    use tessera_backend_gnome::doubles::gnome_live;
    if gnome_live::shell_answers() {
        gnome_live::admit_once();
    }
}

#[cfg(not(target_os = "linux"))]
fn admit_live_peer() {}

/// The launcher and the application the restore launches: a desktop entry for `xterm`
/// on Linux (a standalone Text Editor on GNOME Shell, whose test session exports no X
/// display), Activity Monitor on macOS (a resizable window
/// the restore can tile). `None` when the application is not installed.
#[cfg(target_os = "linux")]
fn launcher_and_app_value(dir: &std::path::Path) -> Option<(Rc<dyn Launcher>, &'static str)> {
    let apps = dir.join("applications");
    std::fs::create_dir_all(&apps).expect("applications folder");
    let (name, exec, value) = if tessera_backend_gnome::doubles::gnome_live::shell_answers() {
        (
            "editor",
            "gnome-text-editor --standalone",
            "org.gnome.TextEditor",
        )
    } else {
        ("xterm", "xterm", "XTerm")
    };
    std::fs::write(
        apps.join(format!("{name}.desktop")),
        format!(
            "[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\nStartupWMClass={value}\n"
        ),
    )
    .expect("desktop entry");
    let path: Vec<std::path::PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    let program = exec.split(' ').next().unwrap_or_default();
    if !path.iter().any(|dir| dir.join(program).is_file()) {
        tessera_backend_test_support::live_session::skip(
            "window_sessions_live_launches_the_saved_application_and_places_its_window",
            &format!("the restore launches {program}, which is not installed"),
        );
        return None;
    }
    Some((
        Rc::new(tessera_pro::launcher::DesktopEntryLauncher::new(
            vec![apps],
            path,
        )),
        value,
    ))
}

/// Sleeps on the backend's wake descriptor for at most `wait`.
#[cfg(not(target_os = "macos"))]
pub(crate) fn wait_for_session(app: &App, wait: std::time::Duration) {
    let timeout = rustix::event::Timespec::try_from(wait).expect("timeout");
    match app.wake_fd() {
        Some(fd) => {
            let _ = rustix::event::poll(
                &mut [rustix::event::PollFd::new(
                    &fd,
                    rustix::event::PollFlags::IN,
                )],
                Some(&timeout),
            );
        }
        None => {
            let _ = rustix::event::poll(&mut [], Some(&timeout));
        }
    }
}

/// Runs the main run loop, as the daemon's AppKit loop does: `NSWorkspace` posts the launch
/// that makes the backend observe the new application there. The daemon ticks at least
/// every heartbeat.
#[cfg(target_os = "macos")]
fn wait_for_session(_app: &App, wait: std::time::Duration) {
    use objc2_core_foundation::{CFRunLoop, kCFRunLoopDefaultMode};
    // SAFETY: reading an immutable CF constant.
    let mode = unsafe { kCFRunLoopDefaultMode };
    let slice = wait.min(tessera_core::timing::HEARTBEAT).as_secs_f64();
    let _ = CFRunLoop::run_in_mode(mode, slice, false);
}

#[cfg(target_os = "macos")]
fn launcher_and_app_value(_dir: &std::path::Path) -> Option<(Rc<dyn Launcher>, &'static str)> {
    Some((
        tessera_pro::launcher::session_launcher(),
        "com.apple.ActivityMonitor",
    ))
}

#[cfg(not(target_os = "macos"))]
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn window_sessions_live_launches_the_saved_application_and_places_its_window() {
    restore_launches_the_saved_application_and_places_its_window();
}

pub fn restore_launches_the_saved_application_and_places_its_window() {
    let dir = tempfile::tempdir().expect("temporary directory");
    admit_live_peer();
    tessera_app::platform::serve_integrations(&tessera_app::ProcessLanguage::default())
        .expect("the session integrations");
    let registry = tessera_app::platform::backend_registry().expect("a backend for this session");
    let probe = registry.select(None).expect("the session backend opens");
    // A saved session names an output by its storage key, as a save writes it (macOS: the display UUID).
    let first = probe.snapshot().expect("the session reads").outputs[0].clone();
    let output = probe
        .output_storage_key(first.output)
        .map_or(first.name, |storage| storage.key);
    let field = probe.primary_identity_field();
    drop(probe);
    let Some((launcher, value)) = launcher_and_app_value(dir.path()) else {
        return;
    };
    let sessions = dir.path().join("sessions");
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, "layouts:\n  - tall\n").expect("config");
    let (mut app, _) = App::load_with_registry_and_env(
        config,
        "en",
        &registry,
        Box::new(SystemClock),
        StartupEnv {
            sessions_dir: Some(sessions.clone()),
            launcher: Rc::clone(&launcher),
            ..StartupEnv::hermetic()
        },
    )
    .expect("the session loads");
    app.with_feature_access(tessera_app::uniform_state(
        tessera_ui::extension::FeatureGate::Available,
    ));
    let name = SessionName::new("live").expect("a session name");
    tessera_config::write_session(
        &sessions,
        &SavedSession {
            version: SESSION_FORMAT_VERSION,
            name: name.clone(),
            saved_at_unix: 1,
            entries: vec![SessionEntry {
                app: AppKey {
                    field,
                    value: value.into(),
                },
                title_pattern: None,
                output: OutputKey::new(output),
                workspace: None,
                slot: SlotPlacement::Tiled { order: 0 },
                state: WindowStateFlags::default(),
            }],
        },
    )
    .expect("the session file");
    app.handle(Input::Start).result.expect("the session starts");
    app.restore_window_session(&sessions, &name, &*launcher, true)
        .expect("the restore starts");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while app.restore_in_progress() && std::time::Instant::now() < deadline {
        // Wait as the daemon loop does: on the backend's wake descriptor, until the next deadline.
        let now = std::time::Instant::now();
        let wait = app
            .next_deadline()
            .map_or(std::time::Duration::from_millis(200), |at| {
                at.saturating_duration_since(now)
            })
            .min(deadline.saturating_duration_since(now));
        wait_for_session(&app, wait);
        app.handle(Input::Tick).result.expect("a tick");
    }
    let report = app.last_restore_report().expect("the restore ended");
    println!("{report:?}");
    assert!(report.is_complete(), "{report:?}");
    let saved_name = SessionName::new("saved").expect("a session name");
    app.save_window_session(&sessions, saved_name.clone(), false, 0)
        .expect("the session is saved");
    let saved: Vec<String> = tessera_config::read_session(&sessions, &saved_name)
        .expect("the saved session reads")
        .entries
        .into_iter()
        .map(|entry| entry.app.value.to_lowercase())
        .collect();
    println!("{saved:?}");
    assert!(saved.contains(&value.to_lowercase()), "{saved:?}");
    for part in DESKTOP_PARTS {
        assert!(!saved.iter().any(|app| app == part), "{part} in {saved:?}");
    }
}

/// The panels, docks and desktops that the test sessions show, by the name each would be saved as.
const DESKTOP_PARTS: [&str; 7] = [
    "xfce4-panel",
    "xfdesktop",
    "plank",
    "plasmashell",
    "org.kde.plasmashell",
    "gnome-shell",
    "com.apple.dock",
];
