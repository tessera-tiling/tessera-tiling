// SPDX-License-Identifier: GPL-3.0-or-later
#[test]
fn restart_waits_for_the_pid_that_answered_and_starts_one_otherwise() {
    assert_eq!(
        super::restart_plan(Some((true, Some(7)))),
        super::RestartPlan::AwaitExit(7)
    );
    assert_eq!(
        super::restart_plan(Some((true, None))),
        super::RestartPlan::StartFresh
    );
    assert_eq!(
        super::restart_plan(Some((false, Some(7)))),
        super::RestartPlan::StartFresh
    );
    assert_eq!(super::restart_plan(None), super::RestartPlan::StartFresh);
}

#[test]
fn a_process_that_exits_in_time_is_not_terminated_and_a_stuck_one_is() {
    let mut left = 3;
    let mut terminated = false;
    let forced = super::await_exit_or_terminate(
        10,
        || {
            left -= 1;
            left > 0
        },
        || {},
        || terminated = true,
    );
    assert!(!forced && !terminated);
    let forced = super::await_exit_or_terminate(4, || true, || {}, || terminated = true);
    assert!(forced && terminated);
}

use super::*;

#[test]
fn relaunch_plan_selects_the_platform_strategy() {
    let bundle = PathBuf::from("/Applications/Tessera.app");
    assert_eq!(
        relaunch_plan(Some(bundle.clone()), tessera_ui::Platform::MacOs),
        RelaunchPlan::OpenBundle(bundle)
    );
    assert_eq!(
        relaunch_plan(None, tessera_ui::Platform::MacOs),
        RelaunchPlan::Spawn
    );
    assert_eq!(
        relaunch_plan(None, tessera_ui::Platform::Linux),
        RelaunchPlan::Exec
    );
    assert_eq!(
        relaunch_plan(None, tessera_ui::Platform::Windows),
        RelaunchPlan::Spawn
    );
}

#[test]
fn the_gui_executable_is_the_one_beside_the_console_one() {
    assert_eq!(
        gui_executable_beside(Path::new("/Program Files/Tessera/tessera.exe")),
        Path::new("/Program Files/Tessera/tessera-gui.exe")
    );
}

#[test]
fn the_gui_executable_stays_itself() {
    let gui = Path::new("/Program Files/Tessera/tessera-gui.exe");
    assert_eq!(gui_executable_beside(gui), gui);
}

#[test]
fn open_launches_a_new_instance_with_the_arguments_and_the_environment() {
    let env = [
        ("HOME", "/private"),
        ("XPC_SERVICE_NAME", "application.stale"),
        ("__CFBundleIdentifier", "stale"),
        (RELAUNCH_ENV, "1"),
    ]
    .map(|(key, value)| (key.into(), value.into()));
    let arguments = open_arguments(
        std::path::Path::new("/A/Tessera.app"),
        ["--preferences".into()],
        env,
    );
    assert_eq!(
        arguments,
        [
            "-n",
            "/A/Tessera.app",
            "--env",
            "HOME=/private",
            "--env",
            "TESSERA_RELAUNCH=1",
            "--args",
            "--preferences"
        ]
    );
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn relaunch_uses_the_replacement_binary_after_an_update() {
    let current = std::env::current_exe().unwrap();
    // A hard link of the test binary, never a copy: `exec` of a file that any process
    // holds open for writing fails with ETXTBSY, and a copy is written through a
    // descriptor that a parallel test's `fork` inherits until that child execs. A link
    // is never opened for writing. It needs the binary's filesystem, so it is made
    // beside the binary when the temp directory lives elsewhere.
    let mut directory = tempfile::tempdir().unwrap();
    if std::fs::hard_link(&current, directory.path().join("controller")).is_err() {
        directory = tempfile::tempdir_in(current.parent().unwrap()).unwrap();
        std::fs::hard_link(&current, directory.path().join("controller")).unwrap();
    }
    let executable = directory.path().join("controller");
    let marker = directory.path().join("restarted");
    let result = std::process::Command::new(&executable)
        .args([
            "--exact",
            "platform::relaunch::tests::relaunch_after_binary_replacement_child",
            "--ignored",
        ])
        .env("TESSERA_RELAUNCH_MARKER", &marker)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(std::fs::read_to_string(marker).unwrap(), "replacement");
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
#[ignore = "child of relaunch_uses_the_replacement_binary_after_an_update; needs TESSERA_RELAUNCH_MARKER"]
fn relaunch_after_binary_replacement_child() {
    use std::os::unix::fs::PermissionsExt;
    if std::env::var_os("TESSERA_RELAUNCH_MARKER").is_none() {
        return;
    }
    let executable = std::env::current_exe().unwrap();
    let replacement = executable.with_extension("new");
    std::fs::write(
        &replacement,
        "#!/bin/sh\nprintf replacement > \"$TESSERA_RELAUNCH_MARKER\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&replacement, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::rename(replacement, &executable).unwrap();
    super::relaunch(&executable).unwrap();
    panic!("successful exec never returns");
}

#[test]
fn unpackaged_gui_follows_the_console_name() {
    assert_eq!(
        gui_executable_beside(Path::new("build/example.exe")),
        Path::new("build/example-gui.exe")
    );
}

#[test]
fn a_gui_name_in_capitals_is_the_gui() {
    let current = Path::new("build/TESSERA-GUI.EXE");
    assert_eq!(gui_executable_beside(current), current);
}
