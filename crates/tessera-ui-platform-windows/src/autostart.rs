// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows Registry `Run` autostart provider.

mod registry;

pub use registry::NativeWindowsRegistryBackend;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tessera_ui::autostart::{
    AUTOSTART_ARG, AutostartError, AutostartProvider, AutostartState, format_autostart_run_command,
};
/// Windows registry value name for Tessera under the `Run` key.
pub const WINDOWS_RUN_VALUE_NAME: &str = "Tessera";

/// Injectable backend seam for querying and mutating the Windows Registry `Run` entry.
pub trait WindowsRegistryBackend: Send + Sync {
    /// Reads the `Tessera` Run value from the registry.
    ///
    /// Returns:
    /// - `Ok(Some(value))` if present and has type `REG_SZ` (string).
    /// - `Ok(None)` if the Run key or the `Tessera` value does not exist.
    /// - `Err(AutostartError::VerificationFailed(...))` if the value exists with a non-REG_SZ type.
    /// - `Err(AutostartError::PermissionDenied(...))` if access was denied.
    /// - `Err(...)` for other IO / system errors.
    fn read_run_value(&self) -> Result<Option<String>, AutostartError>;

    /// Sets the `Tessera` Run value in the registry to `value`.
    fn write_run_value(&self, value: &str) -> Result<(), AutostartError>;

    /// Deletes the `Tessera` Run value from the registry.
    fn delete_run_value(&self) -> Result<(), AutostartError>;
}

/// Formats the Windows `HKCU\...\Run` command value for `executable`.
pub fn format_windows_run_command(executable: &Path) -> String {
    let exe = executable.to_string_lossy().replace('"', "\\\"");
    format_autostart_run_command(&exe)
}

/// Returns `true` if `value` is a `Run` registry command managed by Tessera.
pub fn is_managed_windows_run_value(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed.ends_with(AUTOSTART_ARG)
        && trimmed.starts_with('"')
        && trimmed
            .as_bytes()
            .windows(WINDOWS_RUN_VALUE_NAME.len())
            .any(|part| part.eq_ignore_ascii_case(WINDOWS_RUN_VALUE_NAME.as_bytes()))
}

/// Windows `AutostartProvider` managing `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (`Tessera`).
pub struct WindowsRegistryRunAutostartProvider {
    executable: PathBuf,
    backend: Arc<dyn WindowsRegistryBackend>,
}

impl WindowsRegistryRunAutostartProvider {
    /// Creates a provider using an injectable [`WindowsRegistryBackend`].
    pub fn with_backend(
        executable: impl Into<PathBuf>,
        backend: Arc<dyn WindowsRegistryBackend>,
    ) -> Self {
        Self {
            executable: executable.into(),
            backend,
        }
    }

    /// Returns the formatted command string written to the `Run` key.
    pub fn formatted_command(&self) -> String {
        format_windows_run_command(&self.executable)
    }
}

impl AutostartProvider for WindowsRegistryRunAutostartProvider {
    fn state(&self) -> AutostartState {
        match self.backend.read_run_value() {
            Ok(Some(value)) => {
                if is_managed_windows_run_value(&value) {
                    AutostartState::Enabled
                } else {
                    AutostartState::Unavailable {
                        reason: AutostartError::VerificationFailed(
                            WINDOWS_RUN_VALUE_NAME.to_owned(),
                        ),
                    }
                }
            }
            Ok(None) => AutostartState::Disabled,
            Err(reason) => AutostartState::Unavailable { reason },
        }
    }

    fn try_enable(&self) -> Result<AutostartState, AutostartError> {
        if let Some(existing) = self.backend.read_run_value()?
            && !is_managed_windows_run_value(&existing)
        {
            return Err(AutostartError::VerificationFailed(
                WINDOWS_RUN_VALUE_NAME.to_owned(),
            ));
        }

        let command = self.formatted_command();
        if !is_managed_windows_run_value(&command) {
            return Err(AutostartError::VerificationFailed(
                WINDOWS_RUN_VALUE_NAME.to_owned(),
            ));
        }
        self.backend.write_run_value(&command)?;

        // Readback verification before reporting Enabled.
        match self.backend.read_run_value()? {
            Some(readback) if readback == command => Ok(AutostartState::Enabled),
            _ => Err(AutostartError::VerificationFailed(
                WINDOWS_RUN_VALUE_NAME.to_owned(),
            )),
        }
    }

    fn try_disable(&self) -> Result<AutostartState, AutostartError> {
        match self.backend.read_run_value()? {
            None => return Ok(AutostartState::Disabled),
            Some(existing) if !is_managed_windows_run_value(&existing) => {
                return Err(AutostartError::VerificationFailed(
                    WINDOWS_RUN_VALUE_NAME.to_owned(),
                ));
            }
            Some(_) => {}
        }

        self.backend.delete_run_value()?;

        // Readback verification before reporting Disabled.
        match self.backend.read_run_value()? {
            None => Ok(AutostartState::Disabled),
            Some(_) => Err(AutostartError::VerificationFailed(
                WINDOWS_RUN_VALUE_NAME.to_owned(),
            )),
        }
    }
}

/// Windows service manager contract (`tessera` uses Registry `Run` rather than SCM).
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsServiceManager;

impl tessera_ui::autostart::service::DesktopServiceManager for WindowsServiceManager {
    fn unit_name(&self) -> &str {
        "Tessera"
    }

    fn status(
        &self,
    ) -> Result<
        tessera_ui::autostart::service::ServiceStatusReport,
        tessera_ui::autostart::service::ServiceUnitError,
    > {
        Err(
            tessera_ui::autostart::service::ServiceUnitError::Unsupported(
                "windows-service-not-supported",
            ),
        )
    }

    fn apply(
        &self,
        _action: tessera_ui::autostart::service::ServiceUnitAction,
    ) -> Result<(), tessera_ui::autostart::service::ServiceUnitError> {
        Err(
            tessera_ui::autostart::service::ServiceUnitError::Unsupported(
                "windows-service-not-supported",
            ),
        )
    }
}
