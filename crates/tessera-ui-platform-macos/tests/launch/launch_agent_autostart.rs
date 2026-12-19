// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract tests of the macOS LaunchAgent / `SMAppService` autostart provider.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use std::io;
use tessera_ui::autostart::{AutostartError, AutostartProvider, AutostartState};
use tessera_ui_platform_macos::autostart::agent::{
    FilesystemLaunchAgentBackend, MACOS_LAUNCH_AGENT_LABEL as LABEL, MacOsAutostartBackend,
    MacOsLaunchAgentAutostartProvider, SmAppServiceOp, SmAppServiceStatus,
    is_managed_launch_agent_plist, launch_agent_plist_path_for_home, render_launch_agent_plist,
    sm_error_is_settled,
};
use tessera_ui_platform_macos::autostart::service::{Launchctl, LaunchctlOutput};
use tessera_ui_test_support::conformance;

#[path = "../support/mod.rs"]
mod support;
use support::FaultyFs;

// =========================================================================
// 1. macOS LaunchAgent Autostart Provider Contract Tests
// =========================================================================

#[test]
fn macos_launch_agent_enable_disable_cycle_with_real_disk_verification() {
    let temp_home = tempfile::tempdir().expect("creates temp dir");
    let exe = PathBuf::from("/usr/local/bin/tessera");
    let provider =
        MacOsLaunchAgentAutostartProvider::from_home(temp_home.path(), exe, launchd(), UID);

    let plist_path = launch_agent_plist_path_for_home(temp_home.path(), LABEL);
    assert!(!plist_path.exists());

    // Initially disabled.
    assert_eq!(provider.state(), AutostartState::Disabled);
    assert!(!provider.is_enabled().unwrap());

    // Enable writes plist atomically and verifies readback.
    let state = provider.try_enable().expect("enable succeeds");
    assert_eq!(state, AutostartState::Enabled);
    assert_eq!(provider.state(), AutostartState::Enabled);
    assert!(plist_path.exists());

    let contents = fs::read_to_string(&plist_path).expect("plist exists on disk");
    assert!(is_managed_launch_agent_plist(&contents, LABEL));

    // Idempotent enable.
    assert_eq!(provider.try_enable(), Ok(AutostartState::Enabled));

    // Disable removes plist and verifies readback.
    let state = provider.try_disable().expect("disable succeeds");
    assert_eq!(state, AutostartState::Disabled);
    assert_eq!(provider.state(), AutostartState::Disabled);
    assert!(!plist_path.exists());

    // Idempotent disable.
    assert_eq!(provider.try_disable(), Ok(AutostartState::Disabled));
}

#[test]
fn macos_launch_agent_readback_failure_degrades_to_unavailable() {
    let temp_home = tempfile::tempdir().expect("creates temp dir");
    let plist_path = launch_agent_plist_path_for_home(temp_home.path(), LABEL);
    let faulty = Arc::new(FaultyFs::default());
    let backend = FilesystemLaunchAgentBackend::new(&plist_path).with_fs(faulty.clone());
    let provider = MacOsLaunchAgentAutostartProvider::with_backend(
        PathBuf::from("/usr/local/bin/tessera"),
        Arc::new(backend),
        launchd(),
        UID,
    );

    // Corrupt next write simulates atomic failure / disk divergence.
    faulty.corrupt_next_write();
    let result = provider.try_enable();
    assert!(
        matches!(result, Err(AutostartError::VerificationFailed(_))),
        "readback verification failure must be a typed error, got {result:?}"
    );
}

#[test]
fn a_corrupt_write_is_rolled_back_with_the_fake_fs() {
    let temp_home = tempfile::tempdir().expect("creates temp dir");
    let plist_path = launch_agent_plist_path_for_home(temp_home.path(), LABEL);
    let faulty = Arc::new(FaultyFs::default());
    let backend = FilesystemLaunchAgentBackend::new(&plist_path).with_fs(faulty.clone());
    let old = render_launch_agent_plist(Path::new("/old/tessera"), LABEL);
    backend
        .write_plist_atomic(&old)
        .expect("previous plist is written");
    let provider = MacOsLaunchAgentAutostartProvider::with_backend(
        PathBuf::from("/new/tessera"),
        Arc::new(backend),
        launchd(),
        UID,
    );

    faulty.corrupt_next_write();
    let result = provider.try_enable();

    assert_eq!(
        result,
        Err(AutostartError::VerificationFailed(format!("{LABEL}.plist")))
    );
    assert_eq!(
        fs::read_to_string(&plist_path).expect("plist is back on disk"),
        old,
        "the old plist is restored, not the corrupt one"
    );
}

#[cfg(unix)]
#[test]
fn macos_launch_agent_failed_write_leaves_previous_plist_intact() {
    use std::os::unix::fs::PermissionsExt;
    let temp_home = tempfile::tempdir().expect("creates temp dir");
    let plist_path = launch_agent_plist_path_for_home(temp_home.path(), LABEL);
    let backend = FilesystemLaunchAgentBackend::new(&plist_path);
    let previous = render_launch_agent_plist(Path::new("/usr/local/bin/tessera"), LABEL);
    backend
        .write_plist_atomic(&previous)
        .expect("initial write succeeds");

    // Read-only parent makes temp-file creation fail before anything touches the target.
    let parent = plist_path.parent().expect("plist has parent");
    fs::set_permissions(parent, fs::Permissions::from_mode(0o555)).expect("chmod parent");
    let is_root = fs::write(parent.join("probe"), b"").is_ok();
    if is_root {
        fs::set_permissions(parent, fs::Permissions::from_mode(0o755)).expect("restore parent");
    }
    assert!(
        !is_root,
        "needs a non-root user: root bypasses directory permissions, so the failure cannot be induced"
    );

    let result = backend
        .write_plist_atomic(render_launch_agent_plist(Path::new("/other/tessera"), LABEL).as_str());
    fs::set_permissions(parent, fs::Permissions::from_mode(0o755)).expect("restore parent");

    assert!(result.is_err(), "write into read-only directory must fail");
    assert_eq!(
        fs::read_to_string(&plist_path).expect("previous plist still readable"),
        previous,
        "failed atomic write must not replace the previous plist"
    );
}

#[test]
fn macos_launch_agent_permission_denial_and_sm_app_service_approval() {
    let temp_home = tempfile::tempdir().expect("creates temp dir");
    let plist_path = launch_agent_plist_path_for_home(temp_home.path(), LABEL);

    // Case A: Filesystem permission denied.
    let denied_backend = Arc::new(
        FilesystemLaunchAgentBackend::new(&plist_path)
            .with_fs(Arc::new(FaultyFs::permission_denied())),
    );
    let provider = MacOsLaunchAgentAutostartProvider::with_backend(
        PathBuf::from("/usr/local/bin/tessera"),
        denied_backend,
        launchd(),
        UID,
    );
    assert!(matches!(
        provider.state(),
        AutostartState::Unavailable { .. }
    ));
    assert!(provider.try_enable().is_err());
    assert!(provider.try_disable().is_err());

    // Case B: SMAppService RequiresApproval (System Settings background item toggle blocked by MDM/user).
    let approval_backend = Arc::new(FakeSmBackend::new(
        SmAppServiceStatus::RequiresApproval,
        FilesystemLaunchAgentBackend::new(&plist_path),
    ));
    let provider_approval = MacOsLaunchAgentAutostartProvider::with_backend(
        PathBuf::from("/usr/local/bin/tessera"),
        approval_backend,
        launchd(),
        UID,
    );
    assert!(matches!(
        provider_approval.state(),
        AutostartState::Unavailable {
            reason: AutostartError::ApprovalRequired
        }
    ));
    let err = provider_approval.try_enable().expect_err("must fail");
    assert_eq!(err, AutostartError::ApprovalRequired);
    assert_eq!(
        err.message_id(),
        tessera_i18n::ids::ERROR_APP_AUTOSTART_REQUIRES_APPROVAL
    );
    // No System Settings route in this backend: the provider says so.
    assert!(matches!(
        provider_approval.open_settings(),
        Err(AutostartError::Unsupported(_))
    ));
}

/// Fake `SMAppService`: register/unregister flip the status; plist ops go to a real temp file.
struct FakeSmBackend {
    status: Mutex<SmAppServiceStatus>,
    plist: FilesystemLaunchAgentBackend,
}

impl FakeSmBackend {
    fn new(status: SmAppServiceStatus, plist: FilesystemLaunchAgentBackend) -> Self {
        Self {
            status: Mutex::new(status),
            plist,
        }
    }
}

impl MacOsAutostartBackend for FakeSmBackend {
    fn sm_app_service_status(&self) -> SmAppServiceStatus {
        *self.status.lock().unwrap()
    }
    fn sm_register(&self) -> Result<(), tessera_ui::autostart::AutostartError> {
        *self.status.lock().unwrap() = SmAppServiceStatus::Enabled;
        Ok(())
    }
    fn sm_unregister(&self) -> Result<(), tessera_ui::autostart::AutostartError> {
        *self.status.lock().unwrap() = SmAppServiceStatus::NotRegistered;
        Ok(())
    }
    fn label(&self) -> &str {
        self.plist.label()
    }
    fn read_plist(&self) -> Result<Option<String>, tessera_ui::autostart::AutostartError> {
        self.plist.read_plist()
    }
    fn write_plist_atomic(&self, c: &str) -> Result<(), tessera_ui::autostart::AutostartError> {
        self.plist.write_plist_atomic(c)
    }
    fn remove_plist(&self) -> Result<(), tessera_ui::autostart::AutostartError> {
        self.plist.remove_plist()
    }
}

const UID: u32 = 501;
/// The launchd domain target of the agent: its label in the user domain.
fn target() -> String {
    format!("gui/{UID}/{LABEL}")
}

fn words(argv: &[&str]) -> Vec<String> {
    argv.iter().map(|word| (*word).to_owned()).collect()
}

/// Records every `launchctl` argv; `print` answers loaded (with `pid`) or not found, the rest
/// succeed.
struct Recorder {
    calls: Mutex<Vec<Vec<String>>>,
    loaded: bool,
    pid: u32,
}

impl Recorder {
    fn new(loaded: bool) -> Self {
        Self::with_pid(loaded, 4242)
    }

    fn with_pid(loaded: bool, pid: u32) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            loaded,
            pid,
        }
    }

    fn argv(&self) -> Vec<Vec<String>> {
        self.calls.lock().unwrap().clone()
    }
}

impl Launchctl for Recorder {
    fn run(&self, args: &[String]) -> io::Result<LaunchctlOutput> {
        self.calls.lock().unwrap().push(args.to_vec());
        if args[0] != "print" {
            return Ok(LaunchctlOutput {
                code: Some(0),
                ..Default::default()
            });
        }
        Ok(if self.loaded {
            LaunchctlOutput {
                code: Some(0),
                stdout: format!(
                    "{} = {{\n\tstate = running\n\tpid = {}\n}}\n",
                    target(),
                    self.pid
                ),
                ..Default::default()
            }
        } else {
            LaunchctlOutput {
                code: Some(113),
                ..Default::default()
            }
        })
    }
}

/// A launchd with nothing loaded, for tests that do not look at it.
fn launchd() -> Arc<Recorder> {
    Arc::new(Recorder::new(false))
}

#[test]
fn macos_launch_agent_disable_unloads_the_agent_after_removing_its_plist() {
    let home = tempfile::tempdir().expect("creates temp dir");
    let launchctl = Arc::new(Recorder::new(true));
    let provider = MacOsLaunchAgentAutostartProvider::from_home(
        home.path(),
        PathBuf::from("/usr/local/bin/tessera"),
        launchctl.clone(),
        UID,
    );
    provider.try_enable().expect("enable succeeds");
    assert!(launchctl.argv().is_empty(), "enable never touches launchd");

    assert_eq!(provider.try_disable(), Ok(AutostartState::Disabled));
    assert!(!launch_agent_plist_path_for_home(home.path(), LABEL).exists());
    assert_eq!(
        launchctl.argv(),
        vec![words(&["print", &target()]), words(&["bootout", &target()])]
    );
}

#[test]
fn macos_launch_agent_disable_never_boots_out_the_running_process_itself() {
    let home = tempfile::tempdir().expect("creates temp dir");
    let launchctl = Arc::new(Recorder::with_pid(true, std::process::id()));
    let provider = MacOsLaunchAgentAutostartProvider::from_home(
        home.path(),
        PathBuf::from("/usr/local/bin/tessera"),
        launchctl.clone(),
        UID,
    );
    provider.try_enable().expect("enable succeeds");

    assert_eq!(provider.try_disable(), Ok(AutostartState::Disabled));
    assert!(!launch_agent_plist_path_for_home(home.path(), LABEL).exists());
    assert_eq!(launchctl.argv(), vec![words(&["print", &target()])]);
}

#[test]
fn macos_launch_agent_disable_leaves_a_foreign_plist_and_launchd_alone() {
    let home = tempfile::tempdir().expect("creates temp dir");
    let plist_path = launch_agent_plist_path_for_home(home.path(), LABEL);
    fs::create_dir_all(plist_path.parent().unwrap()).unwrap();
    fs::write(&plist_path, "<plist><dict/></plist>").unwrap();
    let launchctl = Arc::new(Recorder::new(true));
    let provider = MacOsLaunchAgentAutostartProvider::from_home(
        home.path(),
        PathBuf::from("/usr/local/bin/tessera"),
        launchctl.clone(),
        UID,
    );
    assert!(provider.try_disable().is_err());
    assert!(launchctl.argv().is_empty());
    assert!(plist_path.exists());
}

#[test]
fn macos_sm_app_service_registers_and_drops_stale_managed_plist() {
    let home = tempfile::tempdir().expect("creates temp dir");
    let plist_path = launch_agent_plist_path_for_home(home.path(), LABEL);
    let exe = PathBuf::from("/usr/local/bin/tessera");
    fs::create_dir_all(plist_path.parent().unwrap()).unwrap();
    fs::write(&plist_path, render_launch_agent_plist(&exe, LABEL)).unwrap();

    let launchctl = Arc::new(Recorder::new(true));
    let provider = MacOsLaunchAgentAutostartProvider::with_backend(
        exe,
        Arc::new(FakeSmBackend::new(
            SmAppServiceStatus::NotRegistered,
            FilesystemLaunchAgentBackend::new(&plist_path),
        )),
        launchctl.clone(),
        UID,
    );
    assert_eq!(provider.state(), AutostartState::Disabled);
    assert_eq!(provider.try_enable().unwrap(), AutostartState::Enabled);
    assert!(!plist_path.exists(), "managed plist must not double-launch");
    assert_eq!(
        launchctl.argv(),
        vec![words(&["print", &target()]), words(&["bootout", &target()])],
        "the legacy plist's loaded job must be unloaded too"
    );
    assert_eq!(provider.try_disable().unwrap(), AutostartState::Disabled);
    assert_eq!(provider.state(), AutostartState::Disabled);
}

#[test]
fn macos_sm_app_service_repeat_idempotence_and_approval_disabling() {
    let home = tempfile::tempdir().expect("creates temp dir");
    let plist_path = launch_agent_plist_path_for_home(home.path(), LABEL);
    let exe = PathBuf::from("/usr/local/bin/tessera");

    let backend = Arc::new(FakeSmBackend::new(
        SmAppServiceStatus::NotRegistered,
        FilesystemLaunchAgentBackend::new(&plist_path),
    ));

    let provider = MacOsLaunchAgentAutostartProvider::with_backend(
        exe.clone(),
        backend.clone(),
        launchd(),
        UID,
    );

    // Full conformance round-trip covers repeated enable and repeated disable
    tessera_ui_test_support::conformance::autostart_round_trip(&provider);

    // M3: When the service is in RequiresApproval status:
    // 1) state() still reports Unavailable(PermissionDenied) because it is not enabled
    // 2) try_disable succeeds and unregisters the service
    // 3) try_toggle routes RequiresApproval to try_disable instead of failing
    *backend.status.lock().unwrap() = SmAppServiceStatus::RequiresApproval;
    assert!(matches!(
        provider.state(),
        AutostartState::Unavailable { .. }
    ));

    // Toggling while in RequiresApproval disables and unregisters:
    assert_eq!(provider.try_toggle(), Ok(AutostartState::Disabled));
    assert_eq!(
        *backend.status.lock().unwrap(),
        SmAppServiceStatus::NotRegistered
    );

    // Direct try_disable while in RequiresApproval also succeeds:
    *backend.status.lock().unwrap() = SmAppServiceStatus::RequiresApproval;
    assert_eq!(provider.try_disable(), Ok(AutostartState::Disabled));
    assert_eq!(
        *backend.status.lock().unwrap(),
        SmAppServiceStatus::NotRegistered
    );
}

/// The native backend maps these `SMAppService` codes to success through
/// `sm_error_is_settled`; the numbers are those of `objc2-service-management` 0.3.2
/// `SMErrors.rs` (JobNotFound=6, LaunchDeniedByUser=11, AlreadyRegistered=12).
#[test]
fn sm_app_service_error_codes_settle_only_the_matching_operation() {
    assert!(sm_error_is_settled(SmAppServiceOp::Register, 12));
    assert!(sm_error_is_settled(SmAppServiceOp::Unregister, 6));
    assert!(!sm_error_is_settled(SmAppServiceOp::Register, 6));
    assert!(!sm_error_is_settled(SmAppServiceOp::Unregister, 12));
    // LaunchDeniedByUser and the unrelated codes are real failures.
    for op in [SmAppServiceOp::Register, SmAppServiceOp::Unregister] {
        for code in [0, 1, 2, 5, 11, 13, -1] {
            assert!(!sm_error_is_settled(op, code), "{op:?} {code}");
        }
    }
}
#[test]
fn macos_launch_agent_preserves_foreign_plist_without_clobbering() {
    let temp_home = tempfile::tempdir().expect("creates temp dir");
    let plist_path = launch_agent_plist_path_for_home(temp_home.path(), LABEL);
    fs::create_dir_all(plist_path.parent().unwrap()).unwrap();

    let foreign_content = "<plist><dict><key>Foreign</key><true/></dict></plist>";
    fs::write(&plist_path, foreign_content).unwrap();

    let provider = MacOsLaunchAgentAutostartProvider::from_home(
        temp_home.path(),
        PathBuf::from("/usr/local/bin/tessera"),
        launchd(),
        UID,
    );

    // Foreign file should not be reported as Enabled; it is marked Unavailable to preserve it.
    assert!(matches!(
        provider.state(),
        AutostartState::Unavailable { .. }
    ));
    let err = provider.try_enable().expect_err("must not overwrite");
    assert_eq!(
        err.message_id(),
        tessera_i18n::ids::ERROR_APP_OPERATION_INCOMPLETE_OBSERVATION
    );

    // Foreign contents still untouched on disk.
    assert_eq!(fs::read_to_string(&plist_path).unwrap(), foreign_content);
}

#[test]
fn macos_launch_agent_autostart_conforms() {
    let home = tempfile::tempdir().unwrap();
    let provider = MacOsLaunchAgentAutostartProvider::from_home(
        home.path(),
        PathBuf::from("/usr/local/bin/tessera"),
        launchd(),
        UID,
    );
    conformance::autostart_round_trip(&provider);
}
