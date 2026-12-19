// SPDX-License-Identifier: GPL-3.0-or-later
//! The policy of the login autostart on desktops that start sessions from desktop entries and
//! user units: who owns a command line, what the state is when the entry may be hidden, which
//! edit the entry gets. Adapters read the files and run the returned [`Plan`].

use super::{AUTOSTART_ARG, AutostartState, CONTROLLER_PROGRAM};

/// Program name launched by a controller command line ending in [`AUTOSTART_ARG`].
///
/// Both a desktop entry `Exec=` value and a unit `ExecStart=` value end with the
/// same argument, so ownership is decided by the program that runs instead of
/// by matching rendered bytes.
pub fn controller_program(command: &str) -> Option<&str> {
    let command = command.trim().strip_suffix(AUTOSTART_ARG)?.trim_end();
    command
        .rsplit('/')
        .next()
        .map(|name| {
            name.trim_matches(|character: char| character == '"' || character.is_whitespace())
        })
        .filter(|name| !name.is_empty())
}

/// Whether `command` starts the Tessera controller at login.
pub fn is_controller_command(command: &str) -> bool {
    controller_program(command) == Some(CONTROLLER_PROGRAM)
}

/// The state of a unit the manager reports `unit_enabled`: a session skips an
/// entry that carries `Hidden=true`, whatever the manager says.
pub fn effective_state(unit_enabled: bool, entry_hidden: bool) -> AutostartState {
    if unit_enabled && !entry_hidden {
        AutostartState::Enabled
    } else {
        AutostartState::Disabled
    }
}

/// The edit the autostart entry gets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Plan {
    /// Write the rendered entry.
    Install,
    /// Replace the stale `Exec=` and clear `Hidden`, keeping every other line.
    Migrate,
    /// Set `Hidden=true`: a system-wide entry would otherwise keep starting Tessera.
    Hide,
    /// Delete the entry.
    Remove,
    /// Nothing to write.
    Leave,
}

/// Plans the entry edit. `existing` is the user's entry, `None` when absent, and `rendered` the
/// entry Tessera writes; `shipped` says a system directory ships an entry of the same name
/// (autostart spec, "Implementation Notes").
pub fn plan_autostart(enable: bool, existing: Option<&str>, shipped: bool, rendered: &str) -> Plan {
    match (enable, existing.map(|current| current == rendered), shipped) {
        (true, None, _) => Plan::Install,
        (true, Some(true), _) => Plan::Leave,
        (true, Some(false), _) => Plan::Migrate,
        (false, _, true) => Plan::Hide,
        (false, Some(_), false) => Plan::Remove,
        (false, None, false) => Plan::Leave,
    }
}
