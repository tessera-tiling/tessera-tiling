// SPDX-License-Identifier: GPL-3.0-or-later
//! GNOME Shell mechanism: the opt-in extension on disk and the Shell tools that enable it.
//!
//! The extension mechanism itself lives in `tessera-backend-gnome`, behind the
//! `IntegrationInstaller` contract of `tessera-backend`; [`DesktopIntegration`] binds that
//! trait to `tessera_ui::IntegrationProvider`. The extension's indicator channel is
//! offered to the UI service that draws through it: `tessera-backend-gnome` carries the
//! payload as bytes and `tessera-ui-platform-freedesktop` composes it; only the
//! composition root names both, so [`GnomeShellIndicator`] joins them here.

use std::sync::{Arc, Mutex};

use tessera_backend::integration::{IntegrationInstaller, IntegrationState as Installed};
use tessera_backend_gnome::GnomeIpcClient;
use tessera_backend_gnome::indicator::{GnomeIndicatorChannel, IndicatorChannelError};
use tessera_ui::tray::{ActivationSink, IndicatorLimits, ShellChannelError, ShellIndicatorChannel};
use tessera_ui::{
    Confirmed, IntegrationAction, IntegrationError, IntegrationFault, IntegrationKind,
    IntegrationOutcome, IntegrationProvider, IntegrationState, IntegrationStatus,
};

/// The indicator of the extension a GNOME session is connected to, as the UI port.
pub struct GnomeShellIndicator(GnomeIndicatorChannel);

impl GnomeShellIndicator {
    pub fn new(client: Arc<Mutex<GnomeIpcClient>>) -> Self {
        Self(GnomeIndicatorChannel::new(client))
    }
}

fn shell_error(error: IndicatorChannelError) -> ShellChannelError {
    match error {
        IndicatorChannelError::Unsupported => ShellChannelError::Unsupported,
        IndicatorChannelError::Malformed => ShellChannelError::Malformed,
        IndicatorChannelError::Refused(reason) => ShellChannelError::Refused(reason),
        IndicatorChannelError::Unconfirmed => ShellChannelError::Unconfirmed,
        IndicatorChannelError::Connection(error) => {
            ShellChannelError::Connection(error.to_string())
        }
    }
}

impl ShellIndicatorChannel for GnomeShellIndicator {
    fn available(&self) -> bool {
        self.0.available()
    }
    fn limits(&self) -> IndicatorLimits {
        IndicatorLimits {
            max_items: tessera_backend::limits::MAX_INDICATOR_ITEMS,
            max_depth: tessera_backend::limits::MAX_INDICATOR_DEPTH,
            max_text: tessera_backend::limits::MAX_INDICATOR_TEXT,
            image_width: tessera_core::shell::INDICATOR_IMAGE_WIDTH,
            image_height: tessera_core::shell::INDICATOR_IMAGE_HEIGHT,
        }
    }
    fn set_sink(&self, sink: ActivationSink) {
        self.0.set_sink(sink);
    }
    fn clear_sink(&self) {
        self.0.clear_sink();
    }
    fn publish(&self, payload: &[u8]) -> Result<(), ShellChannelError> {
        self.0.publish(payload).map_err(shell_error)
    }
    fn remove(&self) -> Result<(), ShellChannelError> {
        self.0.remove().map_err(shell_error)
    }
}

/// The desktop installer and its connection to this process.
pub struct DesktopIntegration {
    installer: Box<dyn IntegrationInstaller + Send + Sync>,
    connected: Box<dyn Fn() -> bool + Send + Sync>,
}

impl DesktopIntegration {
    pub fn new(
        installer: Box<dyn IntegrationInstaller + Send + Sync>,
        connected: Box<dyn Fn() -> bool + Send + Sync>,
    ) -> Self {
        Self {
            installer,
            connected,
        }
    }
}

impl IntegrationProvider for DesktopIntegration {
    fn status(&self) -> IntegrationStatus {
        let state = match self.installer.state() {
            Installed::Absent => IntegrationState::Absent,
            Installed::Current if (self.connected)() => IntegrationState::Connected,
            Installed::Current if self.installer.awaits_login() => IntegrationState::NextLogin,
            Installed::Current | Installed::Drifted if super::native::waiting() => {
                IntegrationState::Waiting
            }
            Installed::Current => IntegrationState::Installed,
            Installed::Drifted => IntegrationState::Outdated,
            Installed::Unreadable(cause) => IntegrationState::Unreadable(cause),
        };
        IntegrationStatus {
            kind: if self.installer.kind() == tessera_backend::IntegrationKind::CompositorScript {
                IntegrationKind::script()
            } else {
                IntegrationKind::new(
                    tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
                    tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
                    tessera_i18n::ids::UI_SECTION_INTEGRATION,
                )
            },
            state,
            location: self.installer.location().display().to_string(),
        }
    }

    fn apply(&self, confirmed: Confirmed) -> Result<IntegrationOutcome, IntegrationError> {
        let files = |error: std::io::Error| IntegrationError {
            fault: IntegrationFault::Files,
            detail: error.to_string(),
        };
        match confirmed.action() {
            IntegrationAction::Install => {
                let script =
                    self.installer.kind() == tessera_backend::IntegrationKind::CompositorScript;
                if script {
                    super::native::reset_refusal();
                }
                let report = self.installer.install().map_err(files)?;
                use tessera_backend::integration::InstallReport;
                Ok(match report {
                    InstallReport::Enabled => {
                        super::native::begin_wait(script);
                        IntegrationOutcome::Enabled
                    }
                    InstallReport::NextLogin => IntegrationOutcome::NextLogin,
                    InstallReport::NotEnabled(reason) => IntegrationOutcome::NotEnabled(reason),
                    InstallReport::AllOff => IntegrationOutcome::AllOff,
                })
            }
            IntegrationAction::Remove => {
                let report = self.installer.remove().map_err(files)?;
                Ok(IntegrationOutcome::Removed {
                    cleanup_failures: report.cleanup_failures,
                })
            }
        }
    }
}
