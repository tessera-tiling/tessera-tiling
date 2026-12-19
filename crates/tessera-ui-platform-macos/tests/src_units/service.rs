// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera service` against a fake `launchctl`, through the public API.

use std::cell::RefCell;
use std::io;
use std::path::Path;
#[cfg(target_os = "macos")]
use std::process::Command;

use tessera_ui_platform_macos::autostart::agent::{
    MACOS_LAUNCH_AGENT_LABEL, render_launch_agent_plist,
};
use tessera_ui_platform_macos::autostart::service::*;

/// `launchctl print` exit code for a service that is not loaded.
const SERVICE_NOT_FOUND: i32 = 113;

/// Records every argv; `loaded` answers `print`, every other verb succeeds unless
/// `refuse` names its first argument.
struct Fake {
    calls: RefCell<Vec<Vec<String>>>,
    loaded: bool,
    refuse: Option<&'static str>,
    pid: u32,
}

impl Fake {
    fn new(loaded: bool) -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            loaded,
            refuse: None,
            pid: 4242,
        }
    }
}

impl Launchctl for &Fake {
    fn run(&self, args: &[String]) -> io::Result<LaunchctlOutput> {
        self.calls.borrow_mut().push(args.to_vec());
        let verb = args[0].as_str();
        Ok(match verb {
            "print" if self.loaded => LaunchctlOutput {
                code: Some(0),
                stdout: format!(
                    "gui/501/app.tesseratiling.Tessera = {{\n\tstate = running\n\
                     \tendpoints = {{\n\t\tstate = idle\n\t}}\n\tpid = {}\n}}\n",
                    self.pid
                ),
                ..Default::default()
            },
            "print" => LaunchctlOutput {
                code: Some(SERVICE_NOT_FOUND),
                stderr: "Could not find service".to_owned(),
                ..Default::default()
            },
            _ if self.refuse == Some(verb) => LaunchctlOutput {
                code: Some(5),
                stderr: "Bootstrap failed: 5: Input/output error".to_owned(),
                ..Default::default()
            },
            _ => LaunchctlOutput {
                code: Some(0),
                ..Default::default()
            },
        })
    }
}

const EXE: &str = "/Applications/Tessera.app/Contents/MacOS/tessera";
const TARGET: &str = "gui/501/app.tesseratiling.Tessera";

fn service<'a>(home: &Path, fake: &'a Fake) -> LaunchAgentService<&'a Fake> {
    LaunchAgentService::new(home, MACOS_LAUNCH_AGENT_LABEL, EXE, 501, fake)
}

fn installed(home: &Path) {
    let fake = Fake::new(false);
    service(home, &fake).run(ServiceAction::Install).unwrap();
}

fn plist_path(home: &Path) -> String {
    tessera_ui_platform_macos::autostart::agent::launch_agent_plist_path_for_home(
        home,
        MACOS_LAUNCH_AGENT_LABEL,
    )
    .to_string_lossy()
    .into_owned()
}

fn argv(fake: &Fake) -> Vec<Vec<String>> {
    fake.calls.borrow().clone()
}

fn words(argv: &[&str]) -> Vec<String> {
    argv.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn install_writes_the_keep_alive_plist_and_never_calls_launchctl() {
    let home = tempfile::tempdir().unwrap();
    let fake = Fake::new(false);
    service(home.path(), &fake)
        .run(ServiceAction::Install)
        .unwrap();

    let written = std::fs::read_to_string(plist_path(home.path())).unwrap();
    assert_eq!(
        written,
        render_launch_agent_plist(Path::new(EXE), MACOS_LAUNCH_AGENT_LABEL)
    );
    assert!(written.contains("<key>KeepAlive</key>"), "{written}");
    assert!(written.contains("<key>SuccessfulExit</key>"), "{written}");
    assert!(argv(&fake).is_empty());
}

#[test]
fn install_refuses_a_foreign_plist_and_leaves_it() {
    let home = tempfile::tempdir().unwrap();
    let path = plist_path(home.path());
    std::fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
    std::fs::write(&path, "<plist><dict/></plist>").unwrap();

    let fake = Fake::new(false);
    let error = service(home.path(), &fake)
        .run(ServiceAction::Install)
        .unwrap_err();
    assert!(matches!(error, ServiceError::Foreign(_)), "{error}");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "<plist><dict/></plist>"
    );
}

#[test]
fn each_verb_maps_to_its_launchctl_argv() {
    let home = tempfile::tempdir().unwrap();
    installed(home.path());
    let plist = plist_path(home.path());

    // (verb, agent already loaded, expected argv in order)
    let cases: Vec<(ServiceAction, bool, Vec<Vec<String>>)> = vec![
        (
            ServiceAction::Enable,
            false,
            vec![
                words(&["enable", TARGET]),
                words(&["print", TARGET]),
                words(&["bootstrap", "gui/501", &plist]),
            ],
        ),
        (
            ServiceAction::Enable,
            true,
            vec![words(&["enable", TARGET]), words(&["print", TARGET])],
        ),
        (
            ServiceAction::Disable,
            true,
            vec![
                words(&["print", TARGET]),
                words(&["bootout", TARGET]),
                words(&["disable", TARGET]),
            ],
        ),
        (
            ServiceAction::Disable,
            false,
            vec![words(&["print", TARGET]), words(&["disable", TARGET])],
        ),
        (
            ServiceAction::Start,
            false,
            vec![
                words(&["print", TARGET]),
                words(&["bootstrap", "gui/501", &plist]),
                words(&["kickstart", TARGET]),
            ],
        ),
        (
            ServiceAction::Start,
            true,
            vec![words(&["print", TARGET]), words(&["kickstart", TARGET])],
        ),
        (
            ServiceAction::Stop,
            true,
            vec![words(&["print", TARGET]), words(&["bootout", TARGET])],
        ),
        (ServiceAction::Stop, false, vec![words(&["print", TARGET])]),
        (
            ServiceAction::Restart,
            true,
            vec![
                words(&["print", TARGET]),
                words(&["kickstart", "-k", TARGET]),
            ],
        ),
        (
            ServiceAction::Restart,
            false,
            vec![
                words(&["print", TARGET]),
                words(&["bootstrap", "gui/501", &plist]),
                words(&["kickstart", "-k", TARGET]),
            ],
        ),
    ];
    for (action, loaded, expected) in cases {
        let fake = Fake::new(loaded);
        service(home.path(), &fake).run(action).unwrap();
        assert_eq!(argv(&fake), expected, "{action:?}, loaded={loaded}");
    }
}

#[test]
fn uninstall_unloads_then_removes_only_a_managed_plist() {
    let home = tempfile::tempdir().unwrap();
    installed(home.path());
    let fake = Fake::new(true);
    service(home.path(), &fake)
        .run(ServiceAction::Uninstall)
        .unwrap();
    assert_eq!(
        argv(&fake),
        vec![words(&["print", TARGET]), words(&["bootout", TARGET])]
    );
    assert!(!Path::new(&plist_path(home.path())).exists());
}

#[test]
fn uninstall_still_unloads_an_agent_whose_plist_autostart_already_deleted() {
    let home = tempfile::tempdir().unwrap();
    let fake = Fake::new(true);
    service(home.path(), &fake)
        .run(ServiceAction::Uninstall)
        .unwrap();
    assert_eq!(
        argv(&fake),
        vec![words(&["print", TARGET]), words(&["bootout", TARGET])]
    );
}

#[test]
fn uninstall_without_plist_or_loaded_job_is_not_installed() {
    let home = tempfile::tempdir().unwrap();
    let fake = Fake::new(false);
    let error = service(home.path(), &fake)
        .run(ServiceAction::Uninstall)
        .unwrap_err();
    assert!(matches!(error, ServiceError::NotInstalled(_)), "{error}");
    assert_eq!(argv(&fake), vec![words(&["print", TARGET])]);
}

#[test]
fn bootout_never_stops_the_process_that_is_the_job() {
    let home = tempfile::tempdir().unwrap();
    installed(home.path());
    let mut fake = Fake::new(true);
    fake.pid = std::process::id();
    service(home.path(), &fake)
        .run(ServiceAction::Uninstall)
        .unwrap();
    assert_eq!(argv(&fake), vec![words(&["print", TARGET])]);
    assert!(!Path::new(&plist_path(home.path())).exists());
}

#[test]
fn uninstall_refuses_a_foreign_plist_without_touching_launchd() {
    let home = tempfile::tempdir().unwrap();
    let path = plist_path(home.path());
    std::fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
    std::fs::write(&path, "<plist><dict/></plist>").unwrap();
    let fake = Fake::new(true);
    let error = service(home.path(), &fake)
        .run(ServiceAction::Uninstall)
        .unwrap_err();
    assert!(matches!(error, ServiceError::Foreign(_)), "{error}");
    assert!(argv(&fake).is_empty());
}

#[test]
fn verbs_that_load_the_agent_need_the_plist_first() {
    let home = tempfile::tempdir().unwrap();
    for action in [
        ServiceAction::Enable,
        ServiceAction::Start,
        ServiceAction::Restart,
    ] {
        let fake = Fake::new(false);
        let error = service(home.path(), &fake).run(action).unwrap_err();
        assert!(matches!(error, ServiceError::NotInstalled(_)), "{action:?}");
        assert!(argv(&fake).is_empty(), "{action:?}");
    }
}

#[test]
fn a_refusal_from_launchctl_carries_its_own_message() {
    let home = tempfile::tempdir().unwrap();
    installed(home.path());
    let mut fake = Fake::new(false);
    fake.refuse = Some("bootstrap");
    let error = service(home.path(), &fake)
        .run(ServiceAction::Start)
        .unwrap_err();
    assert!(
        matches!(
            &error,
            ServiceError::Launchctl { code: Some(5), detail }
                if detail == "Bootstrap failed: 5: Input/output error"
        ),
        "{error}"
    );
}

#[test]
fn status_reads_the_service_state_and_not_a_nested_block() {
    let home = tempfile::tempdir().unwrap();
    installed(home.path());
    let loaded = Fake::new(true);
    assert_eq!(
        service(home.path(), &loaded).status().unwrap(),
        ServiceStatus {
            installed: true,
            loaded: true,
            active: true,
            pid: Some(4242),
        }
    );
    let absent = Fake::new(false);
    assert_eq!(
        service(home.path(), &absent).status().unwrap(),
        ServiceStatus {
            installed: true,
            loaded: false,
            active: false,
            pid: None,
        }
    );
    assert_eq!(argv(&absent), vec![words(&["print", TARGET])]);
}

/// A test bundle's label names its own plist and launchd target; the installed app's
/// plist beside it is never read, replaced or removed.
#[test]
fn a_test_bundle_label_installs_and_uninstalls_only_its_own_plist() {
    const SMOKE: &str = "app.tesseratiling.TesseraSmokeF";
    let home = tempfile::tempdir().unwrap();
    installed(home.path());
    let shipped = std::fs::read_to_string(plist_path(home.path())).unwrap();

    let fake = Fake::new(true);
    let smoke = LaunchAgentService::new(home.path(), SMOKE, EXE, 501, &fake);
    assert_eq!(smoke.label(), SMOKE);
    smoke.run(ServiceAction::Install).unwrap();
    let smoke_path = tessera_ui_platform_macos::autostart::agent::launch_agent_plist_path_for_home(
        home.path(),
        SMOKE,
    );
    assert_eq!(
        std::fs::read_to_string(&smoke_path).unwrap(),
        render_launch_agent_plist(Path::new(EXE), SMOKE)
    );
    smoke.run(ServiceAction::Uninstall).unwrap();
    let target = format!("gui/501/{SMOKE}");
    assert_eq!(
        argv(&fake),
        vec![words(&["print", &target]), words(&["bootout", &target])]
    );
    assert!(!smoke_path.exists());
    assert_eq!(
        std::fs::read_to_string(plist_path(home.path())).unwrap(),
        shipped
    );
}

/// Needs a real launchd and only reads: `print` of a label no one loads.
#[test]
#[cfg(target_os = "macos")]
#[ignore = "host-only: runs the real launchctl print"]
fn the_real_launchctl_reports_an_unloaded_label_as_not_found() {
    let uid = String::from_utf8(Command::new("id").arg("-u").output().unwrap().stdout).unwrap();
    let output = SystemLaunchctl
        .run(&words(&[
            "print",
            &format!("gui/{}/app.tesseratiling.NotLoaded", uid.trim()),
        ]))
        .unwrap();
    assert_eq!(output.code, Some(SERVICE_NOT_FOUND), "{output:?}");
}
