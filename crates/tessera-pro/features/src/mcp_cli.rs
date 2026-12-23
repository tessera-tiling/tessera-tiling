// SPDX-License-Identifier: Elastic-2.0
//! `tessera mcp`, as the official build contributes it: the stdio bridge between an
//! agent and the daemon's MCP socket.

#[cfg(any(unix, windows))]
pub mod bridge;

use std::io::Write;

use tessera_app::{AppError, CliContribution, message_ids};

/// `tessera mcp`: it takes no argument; the bridge speaks over stdin and stdout.
pub struct McpSubcommand;

impl CliContribution for McpSubcommand {
    fn subcommand(&self) -> &'static str {
        "mcp"
    }

    fn usage(&self, localizer: &tessera_i18n::Localizer) -> String {
        localizer.text(crate::i18n::ids::CLI_HELP_MCP)
    }

    /// The relay writes the process's own stdout, so `_out` stays unused.
    fn run(&self, arguments: &[String], _out: &mut dyn Write) -> Result<(), AppError> {
        if let Some(argument) = arguments.first() {
            return Err(AppError::with_detail(message_ids::USAGE, argument.clone()));
        }
        serve()
    }
}

#[cfg(any(unix, windows))]
fn serve() -> Result<(), AppError> {
    tessera_app::platform::migrate_legacy_config()?;
    bridge::run(
        tessera_app::platform::host_platform(),
        &crate::ProLicense::installed(),
    )
}

/// No local transport is available on this platform.
#[cfg(not(any(unix, windows)))]
fn serve() -> Result<(), AppError> {
    Err(AppError::new(
        tessera_i18n::ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE,
    ))
}
