// SPDX-License-Identifier: GPL-3.0-or-later
//! The commands an active custom layout receives.

use crate::actions::{CustomCommand, MainPaneCommand};

/// A command forwarded to the active custom layout: the closed set of
/// `command1`..`command4` and the native main-pane commands.
///
/// The adapter spells it (`AsRef<str>`) only at the worker boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ForwardedCommand {
    Custom(CustomCommand),
    MainPane(MainPaneCommand),
}

impl From<CustomCommand> for ForwardedCommand {
    fn from(command: CustomCommand) -> Self {
        Self::Custom(command)
    }
}

impl From<MainPaneCommand> for ForwardedCommand {
    fn from(command: MainPaneCommand) -> Self {
        Self::MainPane(command)
    }
}

impl AsRef<str> for ForwardedCommand {
    fn as_ref(&self) -> &str {
        match self {
            Self::Custom(command) => command.as_ref(),
            Self::MainPane(command) => command.as_ref(),
        }
    }
}
