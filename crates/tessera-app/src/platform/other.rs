// SPDX-License-Identifier: GPL-3.0-or-later
//! Platforms with no native integration: no backend, no UI provider, and the
//! cross-platform defaults for the desktop services.

use std::io::Write;

use tessera_backend::{BackendRegistry, SessionFacts};
use tessera_ui::autostart::AutostartProvider;
use tessera_ui::{Platform, UiRegistry};

use super::NativePlatform;
use crate::{AppError, ServiceCommand};

/// The fallback for platforms with no native module.
pub(super) struct Native;

impl NativePlatform for Native {
    fn compiled_backends() -> BackendRegistry {
        BackendRegistry::new()
    }

    fn serve_integrations_for(
        _facts: SessionFacts<'_>,
        _language: &crate::ProcessLanguage,
    ) -> Result<(), AppError> {
        Ok(())
    }

    fn connect_integrations_for(_facts: SessionFacts<'_>) -> Result<(), AppError> {
        Ok(())
    }

    /// No opt-in integration to install: the preferences show no row.
    fn integration(
        _facts: SessionFacts<'_>,
    ) -> Option<std::sync::Arc<dyn tessera_ui::IntegrationProvider>> {
        None
    }

    fn register_ui(registry: UiRegistry) -> UiRegistry {
        registry
    }

    fn claim_single_instance() -> Result<bool, AppError> {
        Ok(true)
    }

    fn autostart(
        _platform: Option<Platform>,
        _locale: &'static str,
    ) -> Option<Result<Box<dyn AutostartProvider>, AppError>> {
        None
    }

    fn service(
        _command: ServiceCommand,
        _json: bool,
        _out: &mut dyn Write,
    ) -> Option<Result<(), AppError>> {
        None
    }
}
