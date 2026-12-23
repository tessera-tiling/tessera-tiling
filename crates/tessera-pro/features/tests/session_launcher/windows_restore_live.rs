// SPDX-License-Identifier: Elastic-2.0
//! A save and a restore on the live Windows desktop. Tessera starts no application there, so the
//! test restores a window that is open: its own, of another program, because Tessera never saves
//! a window of its own executable.
#![allow(unsafe_code)]

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use super::desktop_parts::read_without_desktop_parts;
use tessera_app::wiring::{App, Input, StartupEnv, SystemClock};
use tessera_backend_test_support::live_session::{require_profile, unrun};
use tessera_backend_test_support::own_windows::{OwnWindows, tiles_only};
use tessera_core::saved_session::{
    RestoreOutcome, SessionEntry, SessionName, SlotPlacement, UnsupportedLauncher,
};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetClassNameW, GetWindowRect, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
};
use windows::core::{HSTRING, PCWSTR, w};

const TEST: &str = "window_sessions_live_puts_an_open_window_back";
const WAIT: Duration = Duration::from_secs(60);
/// Tessera places windows in whole 96-dpi lengths: above 100% an odd pixel can come back as its
/// neighbour.
const ROUNDING: i32 = 1;

/// A form in a process of its own, titled with its first argument.
pub(crate) const FORM: &str = "param($Title)
Add-Type -AssemblyName System.Windows.Forms
$form = New-Object System.Windows.Forms.Form
$form.Text = $Title
$form.StartPosition = 'Manual'
$form.SetBounds(120, 120, 640, 420)
[System.Windows.Forms.Application]::Run($form)
";

fn class_of(window: HWND) -> String {
    let mut name = [0; 256];
    // SAFETY: any handle value is sound; the slice carries its own length.
    let length = unsafe { GetClassNameW(window, &mut name) };
    String::from_utf16_lossy(&name[..usize::try_from(length).expect("a length")])
}

fn frame_of(window: HWND) -> RECT {
    let mut frame = RECT::default();
    // SAFETY: any handle value is sound; `frame` is a valid out-pointer.
    unsafe { GetWindowRect(window, &raw mut frame) }.expect("Windows reports the frame");
    frame
}

fn near(a: RECT, b: RECT) -> bool {
    [
        a.left - b.left,
        a.top - b.top,
        a.right - b.right,
        a.bottom - b.bottom,
    ]
    .iter()
    .all(|difference| difference.abs() <= ROUNDING)
}

/// Asks `answer` until it gives a value; the test fails with `what` when none comes.
fn wait_until<T>(what: &str, mut answer: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(value) = answer() {
            return value;
        }
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Lets the app read what changed, saves the session and gives the entry of `class` with its place
/// in the file.
fn save(
    app: &mut App,
    dir: &Path,
    name: &SessionName,
    class: &str,
) -> Option<(usize, SessionEntry)> {
    app.handle(Input::Tick).result.expect("a tick");
    app.save_window_session(dir, name.clone(), true, 0)
        .expect("the session is saved");
    let mut own = read_without_desktop_parts(dir, name)
        .entries
        .into_iter()
        .enumerate()
        .filter(|(_, entry)| entry.app.value == class);
    let entry = own.next()?;
    assert!(own.next().is_none(), "another window has the class {class}");
    Some(entry)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn window_sessions_live_puts_an_open_window_back() {
    if !require_profile(TEST, &["windows"]) {
        return;
    }
    // SAFETY: both names are static strings that end with a null.
    let shell = [w!("Shell_TrayWnd"), w!("Progman")]
        .map(|class| unsafe { FindWindowW(class, PCWSTR::null()) });
    let [Ok(taskbar), Ok(desktop)] = shell else {
        unrun(
            TEST,
            "explorer.exe",
            "no taskbar and desktop on this session",
        );
        return;
    };
    let shell_frames = || [frame_of(taskbar), frame_of(desktop)];
    let shell_before = shell_frames();

    let dir = tempfile::tempdir().expect("temporary directory");
    let script = dir.path().join("form.ps1");
    std::fs::write(&script, FORM).expect("the script of the form");
    let title = format!("tessera-restore-{}", std::process::id());
    let mut own = OwnWindows::default();
    own.start(
        Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&script)
            .arg(&title),
    );
    let title = HSTRING::from(title);
    let window = wait_until("the form opens", || {
        // SAFETY: `title` lives through the call.
        unsafe { FindWindowW(PCWSTR::null(), &title) }.ok()
    });
    let class = class_of(window);

    let sessions = dir.path().join("sessions");
    let config = dir.path().join("tessera.yml");
    // Every window floats: Tessera tiles none of them.
    std::fs::write(&config, tiles_only("tessera-no-window")).expect("config");
    let registry = tessera_app::platform::backend_registry().expect("a backend for this session");
    let (mut app, _) = App::load_with_registry_and_env(
        config,
        "en",
        &registry,
        Box::new(SystemClock),
        StartupEnv {
            sessions_dir: Some(sessions.clone()),
            ..StartupEnv::hermetic()
        },
    )
    .expect("the session loads");
    app.with_feature_access(tessera_app::uniform_state(
        tessera_app::FeatureGate::Available,
    ));
    app.handle(Input::Start).result.expect("the session starts");

    let name = SessionName::new("live").expect("a session name");
    let (index, saved) = wait_until("the saved session holds the form", || {
        save(&mut app, &sessions, &name, &class)
    });
    assert!(
        matches!(saved.slot, SlotPlacement::Floating { frame: Some(_) }),
        "{saved:?}"
    );
    let before = frame_of(window);

    // SAFETY: any handle value is sound; the rest is plain data.
    unsafe {
        SetWindowPos(
            window,
            None,
            before.left + 160,
            before.top + 120,
            before.right - before.left - 80,
            before.bottom - before.top - 60,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
    }
    .expect("the form moves");
    assert!(!near(frame_of(window), before), "the form is elsewhere now");
    let probe = SessionName::new("probe").expect("a session name");
    wait_until("Tessera reads the new place", || {
        save(&mut app, &sessions, &probe, &class).filter(|(_, entry)| entry.slot != saved.slot)
    });

    // The file holds every open window: only the form may move.
    let mut session =
        tessera_config::read_session(&sessions, &name).expect("the saved session reads");
    session.entries = vec![session.entries.swap_remove(index)];
    tessera_config::write_session(&sessions, &session).expect("the session of the form");

    app.restore_window_session(
        &sessions,
        &name,
        std::rc::Rc::new(UnsupportedLauncher),
        false,
    )
    .expect("the restore starts");
    wait_until("the restore ends", || {
        app.handle(Input::Tick).result.expect("a tick");
        (!app.restore_in_progress()).then_some(())
    });
    let outcomes = &app
        .last_restore_report()
        .expect("the restore reports")
        .outcomes;
    let after = frame_of(window);
    println!("saved {before:?}, restored {after:?}, {outcomes:?}");
    assert_eq!(*outcomes, [RestoreOutcome::Placed]);
    assert!(near(after, before), "saved {before:?}, restored {after:?}");
    assert_eq!(shell_frames(), shell_before, "the taskbar and the desktop");
}
