// SPDX-License-Identifier: GPL-3.0-or-later
//! The default backend for platforms without a native tray.

use super::{NativeTrayBackend, TrayActionCallback, TrayAvailability, TrayError, TrayIcon};
use crate::toolkit::component::Tree;
use tessera_i18n::Localizer;

/// Backend of a platform whose native tray API is not wired in: it reports
/// itself unavailable and every update fails with [`TrayError::Unsupported`],
/// never a tray nobody can see. This is what `Default` of the native
/// tray provider uses.
#[derive(Clone, Copy, Debug)]
pub struct UnsupportedTrayBackend {
    platform: &'static str,
}

impl UnsupportedTrayBackend {
    /// The backend of `platform`, the name its failures carry.
    pub const fn new(platform: &'static str) -> Self {
        Self { platform }
    }

    fn error(&self) -> TrayError {
        TrayError::Unsupported(self.platform)
    }
}

/// Names no host: whoever builds the backend for a platform uses [`UnsupportedTrayBackend::new`].
impl Default for UnsupportedTrayBackend {
    fn default() -> Self {
        Self::new("unknown")
    }
}

impl NativeTrayBackend for UnsupportedTrayBackend {
    fn availability(&self) -> TrayAvailability {
        TrayAvailability::Unavailable {
            reason: self.error(),
        }
    }

    /// Never spawns, so no sink is ever invoked.
    fn set_action_sink(&self, _on_action: TrayActionCallback) {}

    fn publish(&self, _: TrayIcon, _: &Tree, _: &Localizer) -> Result<(), TrayError> {
        Err(self.error())
    }

    fn remove(&self) -> Result<(), TrayError> {
        Err(self.error())
    }
}
