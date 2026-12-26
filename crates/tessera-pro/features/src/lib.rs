// SPDX-License-Identifier: Elastic-2.0
//! Tessera Pro: the paid extension of the Tessera core.

pub mod access;
pub mod custom_layout;
pub mod i18n;
pub mod launcher;
pub mod layout_cli;
pub mod license;
pub mod license_cli;
pub mod license_file;
pub mod mcp;
pub mod mcp_cli;
pub mod preferences;
pub mod presets;
pub mod profile_cli;
pub mod profiles;
mod renewal;
pub mod seat;
mod seat_platform;
pub mod session_cli;
pub mod sync_cli;
pub mod sync_folder;

use tessera_app::Extensions;

pub use license::{
    LicenseSource, PRO_REQUIRED_EXIT, ProLicense, activate, deactivate, license_report, read_on,
    remove, require, resolve,
};
pub use seat_platform::use_platform_credential_store;

/// The notice for every official build, including previews and unactivated installations.
pub const PROGRAM_LICENSE: tessera_ui::preferences::ProgramLicense =
    tessera_ui::preferences::ProgramLicense {
        name: "Tessera EULA",
        summary: i18n::ids::UI_PRO_ABOUT_LICENSE_SUMMARY,
    };

/// The extensions the official build adds to the core.
pub fn extensions() -> Extensions {
    i18n::register();
    Extensions::none()
        .with_program_license(PROGRAM_LICENSE)
        .with_license(ProLicense::installed())
        .with_handler(presets::PresetHandler)
        .with_subcommand(license_cli::LicenseSubcommand)
        .with_subcommand(layout_cli::LayoutSubcommand)
        .with_subcommand(mcp_cli::McpSubcommand)
        .with_subcommand(profile_cli::ProfileSubcommand)
        .with_subcommand(session_cli::SessionSubcommand)
        .with_subcommand(sync_cli::SyncSubcommand)
        .with_mcp_listener(mcp::listener)
        .with_context_profiles(profiles::follower)
        .with_session_launcher(launcher::session_launcher)
        .with_sync_folder(sync_folder::open)
        .with_mcp_tools(mcp::tool_rows())
        .with_sections(&preferences::SECTIONS, preferences::pages())
        .with_pages(preferences::pages::ProPages)
        .with_icons(preferences::ICONS)
        .with_tray(preferences::window_sessions_tray::WindowSessionsTray)
        .with_custom_layouts(|| {
            Box::new(custom_layout::CustomLayoutHost::new(
                custom_layout::default_evaluator(),
                None,
            ))
        })
}
