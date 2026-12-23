// SPDX-License-Identifier: GPL-3.0-or-later
//! The compositor-side component some backends need (a shell extension, a script), as the
//! composition root and the user commands see it: where it lives, whether it is current, and
//! how it is installed and removed once the user agreed.
//!
//! The traits name no protocol constant and no file layout: each backend implements them for its
//! own component, so the application never learns an extension uuid or a script path.

use std::path::PathBuf;

use crate::IntegrationKind;

/// What the installed component holds relative to the copy this build ships.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IntegrationState {
    /// Nothing installed.
    Absent,
    /// Byte-identical to what this build ships.
    Current,
    /// Installed, but not what this build ships (edited, or left by another version).
    Drifted,
    /// Installed but unreadable; the string is the technical cause.
    Unreadable(String),
}

/// What an install did beyond writing the files.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InstallReport {
    /// The desktop accepted activation in this session.
    Enabled,
    /// Activation is saved, but the desktop must reload the new files.
    NextLogin,
    /// The files were written, but activation failed.
    NotEnabled(String),
}

/// What a removal did beyond deleting the files.
#[derive(Debug, Eq, PartialEq)]
pub struct RemoveReport {
    /// The compositor-side cleanup steps that did not complete.
    pub cleanup_failures: Vec<String>,
}

/// Read-only view of the installed component.
pub trait IntegrationProbe {
    /// Which kind of component this is.
    fn kind(&self) -> IntegrationKind;
    /// The name the compositor knows the component by (the extension uuid, the script id), for
    /// the instruction shown when the user must enable it by hand.
    fn identifier(&self) -> &'static str;
    /// Where the component is installed.
    fn location(&self) -> PathBuf;
    /// Compares the installed component with the shipped one. Only reads.
    fn state(&self) -> IntegrationState;
}

/// Writes and removes the component. Call it only after the user agreed: normal startup never
/// installs, enables or removes anything.
pub trait IntegrationInstaller: IntegrationProbe {
    /// Writes the shipped component, replacing an earlier copy, and asks the compositor to
    /// enable it where that is a separate step.
    ///
    /// # Errors
    /// The I/O failure that left the files unwritten.
    fn install(&self) -> std::io::Result<InstallReport>;
    /// Removes the component and its compositor-side traces. An absent component is already
    /// removed.
    ///
    /// # Errors
    /// The I/O failure that left the files in place.
    fn remove(&self) -> std::io::Result<RemoveReport>;
}
