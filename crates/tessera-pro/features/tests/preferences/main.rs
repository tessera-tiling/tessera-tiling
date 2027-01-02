// SPDX-License-Identifier: Elastic-2.0
//! The Preferences sections Pro contributes to the core window.

mod agent_levels;
mod agents;
mod licence_row;
mod pro;
mod pro_navigation;
mod pro_routes;
mod pro_visibility;
mod pro_window;
mod profiles;
mod sync;
mod sync_folder;
mod window_sessions;
mod window_sessions_tray;

/// Registers the Pro sections in this process, as the official build does at start.
fn registered() {
    // Nextest runs each test in its own process; a second call in one process is refused.
    let _ = tessera_ui::register_sections(&tessera_pro::preferences::SECTIONS);
    let _ = tessera_ui::extension::register_icons(tessera_pro::preferences::ICONS);
}

mod every_control;
