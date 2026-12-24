// SPDX-License-Identifier: GPL-3.0-or-later
//! Starting a fresh copy of the process, same arguments: `exec` on Linux, a new
//! LaunchServices instance on macOS, a detached child on Windows.

use std::path::{Path, PathBuf};

use crate::AppError;
#[cfg(all(unix, not(target_os = "macos")))]
use tessera_core::timing::RELAUNCH_SETTLE;

const RELAUNCH_EXEC: tessera_i18n::Message = tessera_i18n::ids::ERROR_APP_RELAUNCH_EXEC;
#[derive(Clone, Debug, Eq, PartialEq)]
enum RelaunchPlan {
    OpenBundle(PathBuf),
    Spawn,
    Exec,
}

fn relaunch_plan(bundle: Option<PathBuf>, os: tessera_ui::Platform) -> RelaunchPlan {
    match os {
        tessera_ui::Platform::Linux => RelaunchPlan::Exec,
        tessera_ui::Platform::MacOs => bundle.map_or(RelaunchPlan::Spawn, RelaunchPlan::OpenBundle),
        tessera_ui::Platform::Windows => RelaunchPlan::Spawn,
        _ => RelaunchPlan::Spawn,
    }
}

/// Marks the child as the relaunch of a previous process; `relaunched` reads it back.
pub(super) const RELAUNCH_ENV: &str = "TESSERA_RELAUNCH";

/// The file name of the Windows executable that owns the windows and the tray.
#[cfg_attr(not(windows), allow(dead_code))]
const GUI_EXECUTABLE: &str = "tessera-gui.exe";

/// The GUI executable in the folder of `current`: what the Start Menu shortcut, the `Run`
/// value and a relaunch start, so none of them opens a console window. Pure, so it holds on
/// any host.
#[cfg_attr(not(windows), allow(dead_code))]
fn gui_executable_beside(current: &Path) -> PathBuf {
    match current.file_stem().and_then(|stem| stem.to_str()) {
        Some(name) if name.to_ascii_lowercase().ends_with("-gui") => current.to_owned(),
        Some(name) => current.with_file_name(format!("{name}-gui.exe")),
        None => current.with_file_name(GUI_EXECUTABLE),
    }
}

/// Whether `image`, the file of a running process, is Tessera as installed with `current`: a
/// restart ends no other program, whatever process id it was told.
#[cfg_attr(not(windows), allow(dead_code))]
pub(super) fn is_tessera(image: &Path, current: &Path) -> bool {
    image == current || image == gui_executable_beside(current)
}

/// What `service restart` does once it asked a running instance to relaunch itself.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Eq, PartialEq)]
pub(super) enum RestartPlan {
    /// The instance with this process id was asked; wait for exactly it to exit.
    AwaitExit(u32),
    StartFresh,
}

/// `asked` is the control port's `(ok, pid)`, `None` when no instance answered.
#[cfg_attr(not(windows), allow(dead_code))]
pub(super) fn restart_plan(asked: Option<(bool, Option<u32>)>) -> RestartPlan {
    match asked {
        Some((true, Some(pid))) => RestartPlan::AwaitExit(pid),
        _ => RestartPlan::StartFresh,
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
const RESTART_POLLS: u32 = 50;

#[cfg_attr(not(windows), allow(dead_code))]
pub(super) fn finish_restart(
    asked: Option<(bool, Option<u32>)>,
    alive: impl Fn(u32) -> bool,
    mut pause: impl FnMut(),
    terminate: impl FnOnce(u32) -> bool,
    start: impl FnOnce() -> Result<u32, AppError>,
    occupied: impl FnOnce() -> bool,
    mut responding: impl FnMut() -> Option<u32>,
) -> Result<(), AppError> {
    let still_running = || {
        AppError::with_detail(
            crate::message_ids::SERVICE_COMMAND_ERROR,
            "the running Tessera does not end".to_owned(),
        )
    };
    let previous = asked.and_then(|(_, pid)| pid);
    let needs_start = match restart_plan(asked) {
        RestartPlan::AwaitExit(pid) => {
            let mut stays = false;
            let forced = await_exit_or_terminate(
                RESTART_POLLS,
                || alive(pid),
                &mut pause,
                || stays = !terminate(pid) && alive(pid),
            );
            if stays {
                return Err(still_running());
            }
            forced
        }
        RestartPlan::StartFresh if occupied() => return Err(still_running()),
        RestartPlan::StartFresh => true,
    };
    // A self-relaunch chooses its own child. When we spawn, only our child counts.
    let child = needs_start.then(start).transpose()?;
    // A control read can itself block. Count that time against the startup wait.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    for _ in 0..RESTART_POLLS {
        if std::time::Instant::now() >= deadline || child.is_some_and(|pid| !alive(pid)) {
            break;
        }
        if let Some(pid) = responding()
            && Some(pid) != previous
            && child.is_none_or(|expected| expected == pid)
            && alive(pid)
        {
            return Ok(());
        }
        pause();
    }
    Err(AppError::new(crate::message_ids::SERVICE_COMMAND_ERROR))
}

/// Polls `alive` up to `polls` times, `pause` between; if the process never exits it is
/// `terminate`d. True when the force was needed.
#[cfg_attr(not(windows), allow(dead_code))]
pub(super) fn await_exit_or_terminate(
    polls: u32,
    mut alive: impl FnMut() -> bool,
    mut pause: impl FnMut(),
    terminate: impl FnOnce(),
) -> bool {
    for _ in 0..polls {
        if !alive() {
            return false;
        }
        pause();
    }
    if !alive() {
        return false;
    }
    terminate();
    true
}

/// The executable a relaunch starts: Windows has a console `tessera.exe` beside the GUI one,
/// and a relaunch always lands in the GUI one.
#[cfg(windows)]
pub fn relaunch_target(current: PathBuf) -> PathBuf {
    gui_executable_beside(&current)
}

/// The executable a relaunch starts: outside Windows there is one executable.
#[cfg(not(windows))]
pub fn relaunch_target(current: PathBuf) -> PathBuf {
    current
}

/// Replaces the process with a fresh copy of itself, same arguments.
///
/// On unix `exec` only returns on failure; a successful relaunch keeps the PID, so a
/// service manager sees one uninterrupted service.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn relaunch_marked(executable: &Path, lost: bool) -> Result<(), AppError> {
    use std::os::unix::process::CommandExt;

    match relaunch_plan(None, tessera_ui::Platform::Linux) {
        RelaunchPlan::Exec => {
            // Give the D-Bus daemon a moment to process disconnection of the previous GApplication.
            std::thread::sleep(RELAUNCH_SETTLE);

            let error = marked_copy(executable, lost).exec();

            // io::Error (exec failure) has no Tessera variant to map; its text is the technical detail.
            Err(AppError::with_detail(RELAUNCH_EXEC, error.to_string()))
        }
        RelaunchPlan::Spawn | RelaunchPlan::OpenBundle(_) => marked_copy(executable, lost)
            .spawn()
            .map(|_| ())
            .map_err(|error| AppError::with_detail(RELAUNCH_EXEC, error.to_string())),
    }
}

/// macOS cannot `exec`: the replaced image keeps a pid LaunchServices and the WindowServer
/// already registered, so the status item and the Accessibility server never came back.
/// The bundle is launched as a new process through `open -n` and this one
/// returns through its normal exit path, which releases the instance lock; an unbundled
/// binary is spawned.
#[cfg(target_os = "macos")]
pub fn relaunch_marked(executable: &Path, lost: bool) -> Result<(), AppError> {
    let failed = |error: std::io::Error| AppError::with_detail(RELAUNCH_EXEC, error.to_string());
    match relaunch_plan(
        tessera_ui_macos::bundle_of(executable),
        tessera_ui::Platform::MacOs,
    ) {
        RelaunchPlan::OpenBundle(bundle) => {
            let status = std::process::Command::new("/usr/bin/open")
                .args(open_arguments(
                    &bundle,
                    std::env::args_os().skip(1),
                    std::env::vars_os().chain([(RELAUNCH_ENV.into(), marker(lost).into())]),
                ))
                .status()
                .map_err(failed)?;
            status
                .success()
                .then_some(())
                .ok_or_else(|| AppError::with_detail(RELAUNCH_EXEC, status.to_string()))
        }
        RelaunchPlan::Spawn | RelaunchPlan::Exec => marked_copy(executable, lost)
            .spawn()
            .map(|_| ())
            .map_err(failed),
    }
}

/// Windows has no `exec`: the copy is spawned and this process returns through
/// its normal exit path, so every `Drop` on the stack runs (signal source,
/// session, notifier) before the PID changes. The caller already dropped the
/// application handle and shut the tray down, which releases the single-instance
/// bus name; the child's `TESSERA_RELAUNCH` wait covers the race. On Windows the child is
/// detached from this process's console and process group, so closing the terminal that
/// started `tessera.exe` does not close the relaunched controller.
/// shortcut: no process-replacement guarantee, a Windows service wrapper needs its own restart policy.
#[cfg(not(unix))]
pub fn relaunch_marked(executable: &Path, lost: bool) -> Result<(), AppError> {
    match relaunch_plan(None, tessera_ui::Platform::Windows) {
        RelaunchPlan::Spawn => {}
        RelaunchPlan::OpenBundle(_) | RelaunchPlan::Exec => {
            unreachable!("Windows relaunch plan must spawn")
        }
    }

    let mut command = marked_copy(executable, lost);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| AppError::with_detail(RELAUNCH_EXEC, error.to_string()))
}

/// The arguments of `open` that start a new instance of `bundle` with `args` and `env`.
///
/// `-n` makes LaunchServices register a new process of the bundle; the old one is
/// still alive, and the child's `TESSERA_RELAUNCH` wait covers the instance lock it holds.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn open_arguments(
    bundle: &Path,
    args: impl IntoIterator<Item = std::ffi::OsString>,
    env: impl IntoIterator<Item = (std::ffi::OsString, std::ffi::OsString)>,
) -> Vec<std::ffi::OsString> {
    let mut arguments = vec!["-n".into(), bundle.into()];
    for (key, value) in env {
        // launchd owns the XPC_* and `__*` variables of the running process; the new
        // launch gets its own.
        let owned = key
            .to_str()
            .is_none_or(|key| key.starts_with("XPC_") || key.starts_with("__"));
        if !owned {
            let mut pair = key;
            pair.push("=");
            pair.push(value);
            arguments.extend(["--env".into(), pair]);
        }
    }
    arguments.push("--args".into());
    arguments.extend(args);
    arguments
}

#[cfg(test)]
mod tests;

/// `executable` with the arguments of this process and the marker the copy reads back.
fn marked_copy(executable: &Path, lost: bool) -> std::process::Command {
    let mut command = std::process::Command::new(executable);
    command
        .args(std::env::args_os().skip(1))
        .env(RELAUNCH_ENV, marker(lost));
    command
}

fn marker(lost: bool) -> &'static str {
    if lost { "window-system" } else { "1" }
}
/// Restarts the controller from an ordinary user request.
pub fn relaunch(executable: &Path) -> Result<(), AppError> {
    relaunch_marked(executable, false)
}
/// Whether the user chose to restart after a lost display connection.
pub fn restarted_after_loss() -> bool {
    std::env::var(RELAUNCH_ENV).as_deref() == Ok(marker(true))
}
#[test]
fn a_restart_after_loss_has_its_own_marker() {
    assert_ne!(marker(true), marker(false));
    for lost in [true, false] {
        let copy = marked_copy(Path::new("tessera"), lost);
        let mut environment = copy.get_envs();
        assert_eq!(
            environment.next(),
            Some((RELAUNCH_ENV.as_ref(), Some(marker(lost).as_ref())))
        );
    }
}
