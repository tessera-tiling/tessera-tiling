// SPDX-License-Identifier: GPL-3.0-or-later
//! The port that starts a saved application whose window is not open.

use super::AppKey;

/// How a resolved application is started; the platform mechanism chose it.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum LaunchHandle {
    /// Run this program with these arguments, directly, without a shell.
    Command(Vec<String>),
    /// Ask the platform to activate this application id (a D-Bus name, a bundle id).
    Activate(String),
}

/// The answer to "can this application be started here?".
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Resolution {
    Launchable(LaunchHandle),
    /// No installed application matches the identity.
    NotFound,
    /// This platform cannot launch applications.
    Unsupported,
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum LaunchError {
    #[error("error-session-launch-not-found")]
    NotFound,
    #[error("error-session-launch-unsupported")]
    Unsupported,
    #[error("error-session-launch-failed {0:?}")]
    Failed(std::io::ErrorKind),
}

/// Resolves a saved identity to an installed application and starts it.
///
/// A launcher never resolves an identity that names only a process, and a launch is
/// only a request: the window counts as restored once it is observed.
pub trait Launcher {
    /// A snapshot for the missing applications of one restore, if enumeration is costly.
    fn batch(&self) -> Option<Box<dyn Launcher + '_>> {
        None
    }

    /// Installed application identity where a window class does not identify a program.
    fn application_id(&self, _pid: Option<u32>, _executable: &str) -> Option<String> {
        None
    }
    fn resolve(&self, app: &AppKey) -> Resolution;

    /// # Errors
    /// [`LaunchError`] when the platform refuses or cannot start the application.
    fn launch(&self, handle: &LaunchHandle) -> Result<(), LaunchError>;
}

/// The launcher of a platform that cannot start applications.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnsupportedLauncher;

impl Launcher for UnsupportedLauncher {
    fn resolve(&self, _app: &AppKey) -> Resolution {
        Resolution::Unsupported
    }

    fn launch(&self, _handle: &LaunchHandle) -> Result<(), LaunchError> {
        Err(LaunchError::Unsupported)
    }
}
