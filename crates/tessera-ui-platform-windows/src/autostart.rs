// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows Registry `Run` autostart provider.

mod registry;

pub use registry::NativeWindowsRegistryBackend;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tessera_ui::autostart::startup::{verify_windows_run, windows_run_enabled};
use tessera_ui::autostart::{
    AutostartError, AutostartProvider, AutostartState, format_autostart_run_command,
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
        match self
            .backend
            .read_run_value()
            .and_then(|value| windows_run_enabled(value.as_deref(), WINDOWS_RUN_VALUE_NAME))
        {
            Ok(true) => AutostartState::Enabled,
            Ok(false) => AutostartState::Disabled,
            Err(reason) => AutostartState::Unavailable { reason },
        }
    }

    fn try_enable(&self) -> Result<AutostartState, AutostartError> {
        windows_run_enabled(
            self.backend.read_run_value()?.as_deref(),
            WINDOWS_RUN_VALUE_NAME,
        )?;

        let command = self.formatted_command();
        windows_run_enabled(Some(&command), WINDOWS_RUN_VALUE_NAME)?;
        self.backend.write_run_value(&command)?;

        verify_windows_run(
            Some(&command),
            self.backend.read_run_value()?.as_deref(),
            WINDOWS_RUN_VALUE_NAME,
        )
    }

    fn try_disable(&self) -> Result<AutostartState, AutostartError> {
        if !windows_run_enabled(
            self.backend.read_run_value()?.as_deref(),
            WINDOWS_RUN_VALUE_NAME,
        )? {
            return Ok(AutostartState::Disabled);
        }

        self.backend.delete_run_value()?;

        verify_windows_run(
            None,
            self.backend.read_run_value()?.as_deref(),
            WINDOWS_RUN_VALUE_NAME,
        )
    }
}
