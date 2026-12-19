// SPDX-License-Identifier: GPL-3.0-or-later
//! Live Windows Registry `Run` backend for `WindowsRegistryRunAutostartProvider`.

#[cfg(windows)]
use crate::autostart::WINDOWS_RUN_VALUE_NAME;
use crate::autostart::WindowsRegistryBackend;
use tessera_ui::autostart::AutostartError;

/// `Run` subkey relative to `HKEY_CURRENT_USER`, as `lpSubKey` expects (the hive is the parent handle).
const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Maps a failed registry call to the autostart error; a refusal is the only specific case.
fn classify(error: &std::io::Error, detail: String) -> AutostartError {
    if error.kind() == std::io::ErrorKind::PermissionDenied {
        AutostartError::PermissionDenied(detail)
    } else {
        AutostartError::IoFailure(detail)
    }
}

/// Whether a failed registry call only says that the key or the value is not there.
fn is_absent(error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::NotFound
}

/// Treats a missing key or value as success and maps any other registry failure to the autostart error.
fn absent_or_classified(
    err: impl std::fmt::Display + Into<std::io::Error>,
) -> Result<(), AutostartError> {
    let detail = err.to_string();
    let error = err.into();
    if is_absent(&error) {
        Ok(())
    } else {
        Err(classify(&error, detail))
    }
}

/// Opens the `Run` key; `write` adds the access `RegDeleteValueW` needs (`KEY_SET_VALUE`), which
/// `windows_registry::Key::open` alone does not request (read only).
#[cfg(windows)]
fn run_key(write: bool) -> Result<Option<windows_registry::Key>, AutostartError> {
    let mut options = windows_registry::CURRENT_USER.options();
    options.read();
    if write {
        options.write();
    }
    match options.open(RUN_SUBKEY) {
        Ok(key) => Ok(Some(key)),
        Err(err) => absent_or_classified(err).map(|()| None),
    }
}

#[cfg(windows)]
fn create_run_key() -> Result<windows_registry::Key, AutostartError> {
    windows_registry::CURRENT_USER
        .create(RUN_SUBKEY)
        .map_err(|err| {
            let detail = err.to_string();
            classify(&std::io::Error::from(err), detail)
        })
}

/// Live OS Windows Registry backend using [`windows_registry`] on Windows.
#[cfg(windows)]
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeWindowsRegistryBackend;

/// Fallback backend on non-Windows platforms reporting `Unsupported`.
#[cfg(not(windows))]
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeWindowsRegistryBackend;

#[cfg(windows)]
impl WindowsRegistryBackend for NativeWindowsRegistryBackend {
    fn read_run_value(&self) -> Result<Option<String>, AutostartError> {
        let key = match run_key(false)? {
            Some(key) => key,
            None => return Ok(None),
        };
        match key.get_type(WINDOWS_RUN_VALUE_NAME) {
            Ok(windows_registry::Type::String) => {
                let val = key
                    .get_string(WINDOWS_RUN_VALUE_NAME)
                    .map_err(|err| AutostartError::IoFailure(err.to_string()))?;
                Ok(Some(val))
            }
            Ok(_other) => {
                // Non-REG_SZ value is reported as a foreign entry (VerificationFailed), never overwritten.
                Err(AutostartError::VerificationFailed(
                    WINDOWS_RUN_VALUE_NAME.to_owned(),
                ))
            }
            Err(err) => absent_or_classified(err).map(|()| None),
        }
    }

    fn write_run_value(&self, value: &str) -> Result<(), AutostartError> {
        let key = create_run_key()?;
        key.set_string(WINDOWS_RUN_VALUE_NAME, value)
            .map_err(|err| {
                let detail = err.to_string();
                classify(&std::io::Error::from(err), detail)
            })?;
        Ok(())
    }

    fn delete_run_value(&self) -> Result<(), AutostartError> {
        let key = match run_key(true)? {
            Some(key) => key,
            None => return Ok(()),
        };

        match key.remove_value(WINDOWS_RUN_VALUE_NAME) {
            Ok(()) => Ok(()),
            Err(err) => absent_or_classified(err),
        }
    }
}

#[cfg(not(windows))]
impl WindowsRegistryBackend for NativeWindowsRegistryBackend {
    fn read_run_value(&self) -> Result<Option<String>, AutostartError> {
        Err(AutostartError::Unsupported(
            tessera_ui::Platform::Windows.as_str(),
        ))
    }

    fn write_run_value(&self, _value: &str) -> Result<(), AutostartError> {
        Err(AutostartError::Unsupported(
            tessera_ui::Platform::Windows.as_str(),
        ))
    }

    fn delete_run_value(&self) -> Result<(), AutostartError> {
        Err(AutostartError::Unsupported(
            tessera_ui::Platform::Windows.as_str(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_registry_call_is_a_permission_error_and_any_other_is_an_io_failure() {
        let refused = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert_eq!(
            classify(&refused, "refused".to_owned()),
            AutostartError::PermissionDenied("refused".to_owned())
        );
        let other = std::io::Error::other("broken");
        assert_eq!(
            classify(&other, "broken".to_owned()),
            AutostartError::IoFailure("broken".to_owned())
        );
    }

    #[test]
    fn only_a_missing_key_or_value_counts_as_absent() {
        assert!(is_absent(&std::io::Error::from(
            std::io::ErrorKind::NotFound
        )));
        assert!(!is_absent(&std::io::Error::from(
            std::io::ErrorKind::PermissionDenied
        )));
    }

    #[test]
    fn an_absent_registry_error_is_ok_and_any_other_is_classified() {
        assert_eq!(
            absent_or_classified(std::io::Error::from(std::io::ErrorKind::NotFound)),
            Ok(())
        );
        let refused = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let detail = refused.to_string();
        assert_eq!(
            absent_or_classified(refused),
            Err(AutostartError::PermissionDenied(detail))
        );
        assert_eq!(
            absent_or_classified(std::io::Error::other("broken")),
            Err(AutostartError::IoFailure("broken".to_owned()))
        );
    }

    /// The conversion this module relies on: the registry error for a key that does not exist
    /// reaches `std::io::Error` as `NotFound`.
    #[cfg(windows)]
    #[test]
    fn a_missing_registry_key_converts_to_not_found() {
        let missing = format!(r"Software\Tessera-test-absent-{}", std::process::id());
        let error = windows_registry::CURRENT_USER
            .open(&missing)
            .expect_err("the key does not exist");
        assert!(is_absent(&std::io::Error::from(error)));
    }

    /// The live `Run` key: a written value reads back, deletion removes it, and the state the
    /// run found is put back, so the test leaves the user's own value alone.
    #[cfg(windows)]
    #[test]
    fn the_native_backend_removes_the_run_value_it_wrote() {
        let backend = NativeWindowsRegistryBackend;
        let found = backend.read_run_value().expect("the Run key is readable");
        backend
            .write_run_value("\"C:\\probe\\tessera.exe\" --autostart")
            .expect("the value is written");
        assert!(backend.read_run_value().expect("readable").is_some());
        backend.delete_run_value().expect("the value is deleted");
        let after = backend.read_run_value().expect("readable");
        if let Some(value) = found {
            backend
                .write_run_value(&value)
                .expect("the value is restored");
        }
        assert_eq!(after, None, "deleting the value leaves none");
    }
}
