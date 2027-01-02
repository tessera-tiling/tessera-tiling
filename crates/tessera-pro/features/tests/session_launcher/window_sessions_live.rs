// SPDX-License-Identifier: Elastic-2.0
//! A restore on the live session: an application a saved session names is launched
//! through the official build's launcher and its window placed on the saved output. Then an open
//! window goes to a floating frame it takes, and fails at one it refuses.

use std::rc::Rc;

use super::desktop_parts::read_without_desktop_parts;
use tessera_app::wiring::{App, Input, StartupEnv, SystemClock};
use tessera_core::model::OutputKey;
use tessera_core::saved_session::{
    AppKey, Launcher, RESTORE_TIMEOUT, RelativeRect, RestoreOutcome, SESSION_FORMAT_VERSION,
    SavedSession, SessionEntry, SessionName, SlotPlacement, WindowStateFlags,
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
pub(crate) fn admit_live_peer() {}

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

#[cfg(target_os = "macos")]
fn launcher_and_app_value(_dir: &std::path::Path) -> Option<(Rc<dyn Launcher>, &'static str)> {
    Some((
        tessera_pro::launcher::session_launcher(),
        "com.apple.ActivityMonitor",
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
pub(crate) fn wait_for_session(_app: &App, wait: std::time::Duration) {
    use objc2_core_foundation::{CFRunLoop, kCFRunLoopDefaultMode};
    // SAFETY: reading an immutable CF constant.
    let mode = unsafe { kCFRunLoopDefaultMode };
    let slice = wait.min(tessera_core::timing::HEARTBEAT).as_secs_f64();
    let _ = CFRunLoop::run_in_mode(mode, slice, false);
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
    tessera_app::platform::use_session_folders();
    tessera_app::platform::serve_integrations(&tessera_app::ProcessLanguage::default())
        .expect("the session integrations");
    tessera_app::platform::wait_for_integrations();
    let registry = tessera_app::platform::backend_registry().expect("a backend for this session");
    let probe = registry.select(None).expect("the session backend opens");
    // A saved session names an output by its storage key, as a save writes it .
    let outputs = probe.snapshot().expect("the session reads").outputs;
    let handles: Vec<_> = outputs
        .iter()
        .map(|output| (output, probe.output_handle(output)))
        .collect();
    let output = tessera_backend::output_storage_keys(&handles)
        .swap_remove(0)
        .key;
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
        tessera_app::FeatureGate::Available,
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
    app.restore_window_session(&sessions, &name, launcher.clone(), true)
        .expect("the restore starts");
    run_restore(&mut app);
    let report = app.last_restore_report().expect("the restore ended");
    println!("{report:?}");
    assert!(report.is_complete(), "{report:?}");
    let saved_name = SessionName::new("saved").expect("a session name");
    app.save_window_session(&sessions, saved_name.clone(), false, 0)
        .expect("the session is saved");
    let saved: Vec<String> = read_without_desktop_parts(&sessions, &saved_name)
        .entries
        .into_iter()
        .map(|entry| entry.app.value.to_lowercase())
        .collect();
    println!("{saved:?}");
    assert!(saved.contains(&value.to_lowercase()), "{saved:?}");
    place_a_floating_window(&mut app, dir.path(), &sessions, &saved);
}

/// Ticks until the restore ended.
fn run_restore(app: &mut App) {
    let deadline = std::time::Instant::now() + RESTORE_TIMEOUT;
    while app.restore_in_progress() && std::time::Instant::now() < deadline {
        turn(app, deadline);
    }
}

/// Waits as the daemon loop does: on the backend's wake descriptor, until the next deadline.
fn turn(app: &mut App, deadline: std::time::Instant) {
    let now = std::time::Instant::now();
    let wait = app
        .next_deadline()
        .map_or(std::time::Duration::from_millis(200), |at| {
            at.saturating_duration_since(now)
        })
        .min(deadline.saturating_duration_since(now));
    wait_for_session(app, wait);
    app.handle(Input::Tick).result.expect("a tick");
}

/// The window of the test that no application in `open` has takes a frame above its minimum size
/// and refuses one below it.
fn place_a_floating_window(
    app: &mut App,
    dir: &std::path::Path,
    sessions: &std::path::Path,
    open: &[String],
) {
    #[cfg(target_os = "linux")]
    if !std::process::Command::new("python3")
        .args(["-c", "import gi"])
        .status()
        .is_ok_and(|status| status.success())
    {
        tessera_backend_test_support::live_session::skip(
            "window_sessions_live_launches_the_saved_application_and_places_its_window",
            "the window with a minimum size needs the GTK bindings of python3",
        );
        return;
    }
    let _window =
        tessera_app_test_support::live_client::open(dir, &["tessera-restore-minimum\t400\t300"])
            .expect("the window of the test");
    let name = SessionName::new("floating").expect("a session name");
    let deadline = std::time::Instant::now() + RESTORE_TIMEOUT;
    let entry = loop {
        app.save_window_session(sessions, name.clone(), true, 0)
            .expect("the session is saved");
        let opened = read_without_desktop_parts(sessions, &name)
            .entries
            .into_iter()
            .find(|entry| !open.contains(&entry.app.value.to_lowercase()));
        if let Some(entry) = opened {
            break entry;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the window of the test did not open"
        );
        turn(app, deadline);
    };
    for (what, size) in [("above its minimum", 6000), ("below its minimum", 1000)] {
        let mut session =
            tessera_config::read_session(sessions, &name).expect("the saved session reads");
        session.entries = vec![SessionEntry {
            slot: SlotPlacement::Floating {
                frame: Some(RelativeRect {
                    x: 1000,
                    y: 1000,
                    width: size,
                    height: size,
                }),
            },
            ..entry.clone()
        }];
        let started = std::time::Instant::now();
        app.start_restore(session, app.session_launcher(), false)
            .expect("the restore starts");
        run_restore(app);
        let outcomes = &app
            .last_restore_report()
            .expect("the restore ended")
            .outcomes;
        println!("a floating frame {what}: {outcomes:?}");
        if size == 6000 {
            assert_eq!(*outcomes, [RestoreOutcome::Placed]);
        } else {
            assert!(
                matches!(outcomes[..], [RestoreOutcome::Failed { .. }]),
                "{outcomes:?}"
            );
            assert!(
                started.elapsed() < RESTORE_TIMEOUT / 2,
                "the refusal ended only after {:?}",
                started.elapsed()
            );
        }
    }
}
