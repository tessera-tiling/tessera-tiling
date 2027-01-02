// SPDX-License-Identifier: GPL-3.0-or-later
//! The registry `Run` autostart policy, over an in-memory registry: it runs on every host.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tessera_i18n::Localizer;
use tessera_ui::autostart::startup::is_managed_windows_run_value;
use tessera_ui::autostart::{
    AutostartError, AutostartProvider, AutostartState, format_autostart_run_command,
};
#[cfg(not(windows))]
use tessera_ui_platform_windows::NativeWindowsRegistryBackend;
use tessera_ui_platform_windows::{
    WINDOWS_RUN_VALUE_NAME, WindowsRegistryBackend, WindowsRegistryRunAutostartProvider,
    format_windows_run_command,
};
use tessera_ui_test_support::conformance;

/// Simulated registry value for [`InMemoryWindowsRegistryBackend`].
#[derive(Clone, Debug, PartialEq, Eq)]
enum InMemoryRegistryValue {
    /// A valid string (`REG_SZ`) entry.
    String(String),
    /// A foreign / non-string entry (e.g. `REG_DWORD`, `REG_EXPAND_SZ`).
    NonString,
}

/// Deterministic in-memory [`WindowsRegistryBackend`] for cross-platform tests.
#[derive(Clone, Debug, Default)]
struct InMemoryWindowsRegistryBackend {
    value: Arc<Mutex<Option<InMemoryRegistryValue>>>,
    operations: Arc<Mutex<Vec<String>>>,
    access_denied: Arc<Mutex<bool>>,
    corrupt_next_write: Arc<Mutex<bool>>,
}

impl InMemoryWindowsRegistryBackend {
    fn new() -> Self {
        Self::default()
    }

    fn with_initial_value(self, value: impl Into<String>) -> Self {
        *self
            .value
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some(InMemoryRegistryValue::String(value.into()));
        self
    }

    fn with_non_string_value(self) -> Self {
        *self
            .value
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some(InMemoryRegistryValue::NonString);
        self
    }

    fn set_access_denied(&self, denied: bool) {
        *self
            .access_denied
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = denied;
    }

    fn corrupt_next_mutation(&self) {
        *self
            .corrupt_next_write
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
    }

    fn recorded_operations(&self) -> Vec<String> {
        self.operations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn stored_value(&self) -> Option<String> {
        let guard = self
            .value
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match guard.as_ref() {
            Some(InMemoryRegistryValue::String(val)) => Some(val.clone()),
            _ => None,
        }
    }
}

impl WindowsRegistryBackend for InMemoryWindowsRegistryBackend {
    fn read_run_value(&self) -> Result<Option<String>, AutostartError> {
        self.operations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push("read".to_owned());

        if *self
            .access_denied
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            return Err(AutostartError::PermissionDenied(
                "ERROR_ACCESS_DENIED".to_owned(),
            ));
        }

        let guard = self
            .value
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match guard.as_ref() {
            Some(InMemoryRegistryValue::String(val)) => Ok(Some(val.clone())),
            Some(InMemoryRegistryValue::NonString) => Err(AutostartError::VerificationFailed(
                WINDOWS_RUN_VALUE_NAME.to_owned(),
            )),
            None => Ok(None),
        }
    }

    fn write_run_value(&self, value: &str) -> Result<(), AutostartError> {
        self.operations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push("write".to_owned());

        if *self
            .access_denied
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            return Err(AutostartError::PermissionDenied(
                "ERROR_ACCESS_DENIED".to_owned(),
            ));
        }

        let mut corrupt = self
            .corrupt_next_write
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *corrupt {
            *corrupt = false;
            return Ok(());
        }
        drop(corrupt);

        *self
            .value
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some(InMemoryRegistryValue::String(value.to_owned()));
        Ok(())
    }

    fn delete_run_value(&self) -> Result<(), AutostartError> {
        self.operations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push("delete".to_owned());

        if *self
            .access_denied
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            return Err(AutostartError::PermissionDenied(
                "ERROR_ACCESS_DENIED".to_owned(),
            ));
        }

        let mut corrupt = self
            .corrupt_next_write
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *corrupt {
            *corrupt = false;
            return Ok(());
        }
        drop(corrupt);

        *self
            .value
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        Ok(())
    }
}
/// The error id of an autostart write the readback did not confirm.
fn incomplete_observation() -> tessera_i18n::Message {
    AutostartError::VerificationFailed(String::new()).message_id()
}

#[test]
fn windows_run_autostart_conforms() {
    let provider = WindowsRegistryRunAutostartProvider::with_backend(
        PathBuf::from(r"C:\tessera.exe"),
        Arc::new(InMemoryWindowsRegistryBackend::new()),
    );
    conformance::autostart_round_trip(&provider);
}
#[test]
fn windows_run_command_formatting_and_managed_detection() {
    let exe = PathBuf::from(r"C:\Program Files\Tessera\tessera.exe");
    let cmd = format_windows_run_command(&exe);
    let escaped_exe = exe.to_string_lossy().replace('"', "\\\"");
    assert_eq!(cmd, format_autostart_run_command(&escaped_exe));
    assert!(is_managed_windows_run_value(&cmd));

    let foreign_cmd = r#""C:\OtherApp\app.exe" /background"#;
    assert!(!is_managed_windows_run_value(foreign_cmd));
}

#[test]
fn windows_run_value_detection_ignores_ascii_case_of_the_path() {
    let upper = format_windows_run_command(&PathBuf::from(r"C:\TOOLS\TESSERA.EXE"));
    assert!(is_managed_windows_run_value(&upper));
}

#[test]
fn windows_run_autostart_enable_disable_and_readback_verification() {
    let backend = Arc::new(InMemoryWindowsRegistryBackend::new());
    let exe = PathBuf::from(r"C:\Program Files\Tessera\tessera.exe");
    let provider = WindowsRegistryRunAutostartProvider::with_backend(
        exe,
        Arc::clone(&backend) as Arc<dyn WindowsRegistryBackend>,
    );

    // Initially absent/disabled.
    assert_eq!(provider.state(), AutostartState::Disabled);
    assert!(!provider.is_enabled().unwrap());

    // Enable writes value and verifies via readback.
    let state = provider.try_enable().expect("enable succeeds");
    assert_eq!(state, AutostartState::Enabled);
    assert_eq!(provider.state(), AutostartState::Enabled);
    assert!(provider.is_enabled().unwrap());

    // Verify operations issued.
    let ops = backend.recorded_operations();
    assert!(ops.iter().any(|op| op == "write"));
    assert!(ops.iter().any(|op| op == "read"));
    // Disable removes the value and verifies absence.
    let state = provider.try_disable().expect("disable succeeds");
    assert_eq!(state, AutostartState::Disabled);
    assert_eq!(provider.state(), AutostartState::Disabled);
    assert_eq!(backend.stored_value(), None);
}

#[test]
fn windows_run_autostart_corruption_and_permission_denied_degradation() {
    // Readback verification failure.
    let backend = Arc::new(InMemoryWindowsRegistryBackend::new());
    let provider = WindowsRegistryRunAutostartProvider::with_backend(
        PathBuf::from(r"C:\tessera.exe"),
        Arc::clone(&backend) as Arc<dyn WindowsRegistryBackend>,
    );
    backend.corrupt_next_mutation();
    let result = provider.try_enable();
    assert!(
        matches!(result, Err(AutostartError::VerificationFailed(_))),
        "readback mismatch must be a typed error, got {result:?}"
    );

    // Access denied simulation.
    let denied_backend = Arc::new(InMemoryWindowsRegistryBackend::new());
    denied_backend.set_access_denied(true);
    let denied_provider = WindowsRegistryRunAutostartProvider::with_backend(
        PathBuf::from(r"C:\tessera.exe"),
        denied_backend,
    );
    assert!(matches!(
        denied_provider.state(),
        AutostartState::Unavailable { .. }
    ));
    assert!(denied_provider.try_enable().is_err());
    assert!(denied_provider.try_disable().is_err());
}

#[test]
fn windows_run_autostart_refuses_to_write_a_command_it_would_not_manage() {
    let backend = Arc::new(InMemoryWindowsRegistryBackend::new());
    let provider = WindowsRegistryRunAutostartProvider::with_backend(
        PathBuf::from(r"C:\Portable\app.exe"),
        Arc::clone(&backend) as Arc<dyn WindowsRegistryBackend>,
    );

    let err = provider.try_enable().expect_err("unmanaged command");
    assert_eq!(err.message_id(), incomplete_observation());
    assert_eq!(backend.stored_value(), None);
    assert!(!backend.recorded_operations().contains(&"write".to_owned()));
}

#[test]
fn windows_run_autostart_preserves_foreign_run_value() {
    let foreign = r#""C:\OtherApp\other.exe" --start"#;
    let backend = Arc::new(InMemoryWindowsRegistryBackend::new().with_initial_value(foreign));
    let provider = WindowsRegistryRunAutostartProvider::with_backend(
        PathBuf::from(r"C:\Tessera\tessera.exe"),
        Arc::clone(&backend) as Arc<dyn WindowsRegistryBackend>,
    );

    assert!(matches!(
        provider.state(),
        AutostartState::Unavailable { .. }
    ));
    let err = provider.try_enable().expect_err("must not overwrite");
    assert_eq!(err.message_id(), incomplete_observation());
    assert_eq!(backend.stored_value().as_deref(), Some(foreign));
}

#[test]
fn windows_run_autostart_preserves_non_reg_sz_value() {
    let backend = Arc::new(InMemoryWindowsRegistryBackend::new().with_non_string_value());
    let provider = WindowsRegistryRunAutostartProvider::with_backend(
        PathBuf::from(r"C:\Tessera\tessera.exe"),
        backend,
    );
    assert!(matches!(
        provider.state(),
        AutostartState::Unavailable { .. }
    ));
    let err = provider
        .try_enable()
        .expect_err("must not overwrite non-REG_SZ value");
    assert_eq!(err.message_id(), incomplete_observation());
}
/// Applies a user toggle: the state only changes to what the provider read back.
fn toggle(
    enabled: &mut bool,
    provider: &dyn AutostartProvider,
    localizer: &Localizer,
) -> Result<(), String> {
    let result = if *enabled {
        provider.try_disable()
    } else {
        provider.try_enable()
    };
    match result {
        Ok(state @ (AutostartState::Enabled | AutostartState::Disabled)) => {
            *enabled = state.is_enabled();
            Ok(())
        }
        Ok(AutostartState::Unavailable { reason }) => Err(reason.text(localizer)),
        Err(err) => Err(err.text(localizer)),
    }
}

fn assert_toggle_round_trip(provider: &dyn AutostartProvider) {
    let localizer = Localizer::with_locale("en");
    let mut enabled = false;
    toggle(&mut enabled, provider, &localizer).expect("enable verifies");
    assert!(enabled);
    assert_eq!(provider.state(), AutostartState::Enabled);
    toggle(&mut enabled, provider, &localizer).expect("disable verifies");
    assert!(!enabled);
    assert_eq!(provider.state(), AutostartState::Disabled);
}

fn assert_failure_keeps_state(provider: &dyn AutostartProvider) {
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        let mut enabled = false;
        let message = toggle(&mut enabled, provider, &localizer).expect_err("must fail");
        assert!(!message.is_empty(), "{locale}: error must be surfaced");
        assert!(!enabled, "{locale}: failure must not change the state");
    }
    let en = AutostartError::PermissionDenied(String::new()).text(&Localizer::with_locale("en"));
    let pt = AutostartError::PermissionDenied(String::new()).text(&Localizer::with_locale("pt-BR"));
    assert_ne!(en, pt, "permission error must be localized");
}

#[test]
fn windows_autostart_toggle_follows_verified_readback() {
    let backend = Arc::new(InMemoryWindowsRegistryBackend::new());
    let provider = WindowsRegistryRunAutostartProvider::with_backend(
        PathBuf::from(r"C:\Tessera\tessera.exe"),
        backend as Arc<dyn WindowsRegistryBackend>,
    );
    assert_toggle_round_trip(&provider);
}

#[test]
fn windows_autostart_access_denied_keeps_previous_state() {
    let backend = Arc::new(InMemoryWindowsRegistryBackend::new());
    backend.set_access_denied(true);
    let provider = WindowsRegistryRunAutostartProvider::with_backend(
        PathBuf::from(r"C:\Tessera\tessera.exe"),
        backend as Arc<dyn WindowsRegistryBackend>,
    );
    assert_failure_keeps_state(&provider);
}

#[cfg(not(windows))]
#[test]
fn the_native_registry_backend_reports_unsupported_off_windows() {
    let win = WindowsRegistryRunAutostartProvider::with_backend(
        PathBuf::from("/bin/tessera"),
        Arc::new(NativeWindowsRegistryBackend),
    );
    assert!(matches!(win.state(), AutostartState::Unavailable { .. }));
}
