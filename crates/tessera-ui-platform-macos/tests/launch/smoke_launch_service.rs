// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera service enable` / `disable` against the real `launchctl`. Host-only, so
//! `#[ignore]`: run with `--ignored`. The label is the test's own (`...TesseraLive0`), the
//! plist lives under a temp HOME and the job runs `/usr/bin/true`, so the owner's LaunchAgent
//! and `~/Library/LaunchAgents` are never touched. `Drop` boots the job out even on a failed
//! assertion.

#![cfg(target_os = "macos")]
#![deny(unsafe_code)]

// The live cases of this crate share one test program.
mod smoke_login_item;
#[allow(unsafe_code)]
mod smoke_notification;

use std::path::PathBuf;
use std::process::Command;

use tessera_ui_platform_macos::autostart::agent::launch_agent_plist_path_for_home;
use tessera_ui_platform_macos::autostart::service::{
    LaunchAgentService, ServiceAction, ServiceStatus, SystemLaunchctl, bootout_agent,
};

/// Never called with anything but the throwaway label (`guard_label`).
fn launchctl_code(args: &[&str]) -> (Option<i32>, String) {
    let output = Command::new("/bin/launchctl")
        .args(args)
        .output()
        .expect("launchctl runs");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

fn launchctl(args: &[&str]) -> String {
    launchctl_code(args).1
}

/// Fixed, so the owner's override database keeps one entry for every run.
const LABEL: &str = "app.tesseratiling.TesseraLive0";

/// Refuses anything that is not this test's own label, in particular the real app's.
fn guard_label(label: &str) {
    assert_eq!(label, LABEL, "not the throwaway label");
}

/// The `print-disabled` lines that name `label`; other labels are the owner's.
fn override_of(domain: &str, label: &str) -> Vec<String> {
    launchctl(&["print-disabled", domain])
        .lines()
        .filter(|line| line.contains(label))
        .map(|line| line.trim().to_owned())
        .collect()
}

/// Boots the job out and clears the `disable` override when the test ends, pass or fail. It
/// never panics: a second panic during an unwind would abort and hide the first failure.
struct Cleanup {
    target: String,
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        launchctl(&["bootout", &self.target]);
        launchctl(&["enable", &self.target]);
    }
}

#[test]
#[ignore = "host-only: drives the real launchctl for a throwaway label"]
fn enable_and_disable_drive_the_real_launchctl_for_a_throwaway_label() {
    let uid = current_uid();
    let label = LABEL.to_owned();
    let domain = format!("gui/{uid}");
    let target = format!("{domain}/{label}");
    guard_label(&label);
    // A job left by a killed earlier run (Drop does not run on abort) would hold the label.
    launchctl(&["bootout", &target]);
    let home = tempfile::tempdir().unwrap();
    let plist: PathBuf = launch_agent_plist_path_for_home(home.path(), &label);
    let _cleanup = Cleanup {
        target: target.clone(),
    };
    let service =
        LaunchAgentService::new(home.path(), &label, "/usr/bin/true", uid, SystemLaunchctl);
    // `/usr/bin/true` runs at load and exits 0: `active`/`pid` race with the read, so only
    // `installed` and `loaded` are compared.
    let observed = || {
        let ServiceStatus {
            installed, loaded, ..
        } = service.status().unwrap();
        (installed, loaded)
    };

    service.run(ServiceAction::Install).unwrap();
    assert!(plist.exists(), "install writes the plist");
    assert_eq!(observed(), (true, false));

    // The job stays loaded after the exit 0 (`KeepAlive` restarts only a failed exit).
    service.run(ServiceAction::Enable).unwrap();
    assert_eq!(observed(), (true, true));
    assert!(launchctl(&["print", &target]).contains(&label));

    service.run(ServiceAction::Disable).unwrap();
    assert_eq!(observed(), (true, false));
    assert!(
        override_of(&domain, &label)
            .iter()
            .any(|line| line.contains("=> disabled")),
        "disable leaves the override"
    );

    // Enable after disable must lift the override before it loads.
    service.run(ServiceAction::Enable).unwrap();
    assert_eq!(observed(), (true, true));
    assert!(
        override_of(&domain, &label)
            .iter()
            .all(|line| !line.contains("=> disabled")),
        "enable lifts the override"
    );

    service.run(ServiceAction::Uninstall).unwrap();
    assert!(!plist.exists(), "uninstall removes the plist");
    assert_eq!(observed(), (false, false));
    assert_eq!(
        launchctl_code(&["print", &target]).0,
        Some(113),
        "the job is gone from launchd"
    );
}

/// Second throwaway label, for the self-pid case.
const SELF_LABEL: &str = "app.tesseratiling.TesseraLive1";
const HELPER_ENV: &str = "TESSERA_LIVE_BOOTOUT_RESULT";

fn guard_self_label(label: &str) {
    assert_eq!(label, SELF_LABEL, "not the throwaway label");
}

fn current_uid() -> u32 {
    String::from_utf8(Command::new("id").arg("-u").output().unwrap().stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

/// Helper mode: only acts when launchd started this binary with `HELPER_ENV`. Runs inside the
/// job, so `bootout_agent` sees a job whose pid is this process. Records the result, then
/// stays alive (up to 60 s) so the parent can observe the job still running.
#[test]
#[ignore = "helper: runs as the launchd job of `bootout_of_own_pid_leaves_the_job_loaded`"]
fn helper_bootout_own_label() {
    let Some(result) = std::env::var_os(HELPER_ENV) else {
        return;
    };
    guard_self_label(SELF_LABEL);
    let outcome = format!(
        "{:?}",
        bootout_agent(&SystemLaunchctl, current_uid(), SELF_LABEL)
    );
    std::fs::write(&result, outcome).unwrap();
    std::thread::sleep(std::time::Duration::from_secs(60));
}

#[test]
#[ignore = "host-only: drives the real launchctl for a throwaway label"]
fn bootout_of_own_pid_leaves_the_job_loaded() {
    guard_self_label(SELF_LABEL);
    let domain = format!("gui/{}", current_uid());
    let target = format!("{domain}/{SELF_LABEL}");
    launchctl(&["bootout", &target]);
    let _cleanup = Cleanup {
        target: target.clone(),
    };
    let dir = tempfile::tempdir().unwrap();
    let result = dir.path().join("result.txt");
    let plist = dir.path().join(format!("{SELF_LABEL}.plist"));
    let exe = std::env::current_exe().unwrap();
    std::fs::write(
        &plist,
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>{SELF_LABEL}</string>
<key>ProgramArguments</key><array><string>{}</string><string>--exact</string><string>helper_bootout_own_label</string><string>--ignored</string></array>
<key>EnvironmentVariables</key><dict><key>{HELPER_ENV}</key><string>{}</string></dict>
<key>RunAtLoad</key><true/>
</dict></plist>
"#,
            exe.display(),
            result.display()
        ),
    )
    .unwrap();

    let (code, _) = launchctl_code(&["bootstrap", &domain, &plist.to_string_lossy()]);
    assert_eq!(code, Some(0), "bootstrap throwaway job");

    for _ in 0..100 {
        if result.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(
        std::fs::read_to_string(&result).expect("helper wrote its result"),
        "Ok(true)",
        "helper reports the job loaded and leaves it"
    );
    let printed = launchctl(&["print", &target]);
    assert!(
        printed.contains("state = running") && printed.contains("\tpid = "),
        "job still running after bootout of its own pid: {printed}"
    );
}
