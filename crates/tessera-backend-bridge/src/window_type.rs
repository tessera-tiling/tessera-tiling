// SPDX-License-Identifier: GPL-3.0-or-later
//! The window type as it crosses a compositor bridge.
//!
//! Both compositors name a window's type with the same snake-case words, so one enum holds the
//! table and its mapping to the shared core. A type a compositor sends that this build does not
//! know is [`WireWindowType::Other`], never a decoding failure. Whether a window of a type is
//! tiled stays in `tessera-core`.

use serde::{Deserialize, Serialize};
use tessera_core::model::WindowRole;
use tessera_core::rules::WindowType;

/// The type of a compositor window.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WireWindowType {
    Normal,
    Dialog,
    ModalDialog,
    Desktop,
    Dock,
    Toolbar,
    Menu,
    Utility,
    Splash,
    DropdownMenu,
    PopupMenu,
    Tooltip,
    Notification,
    Combo,
    Dnd,
    /// A surface of the compositor itself.
    System,
    /// A type this adapter does not know.
    #[serde(other)]
    Other,
}

impl WireWindowType {
    /// The core role this type stands for, when it is one the tiler places or floats.
    #[must_use]
    pub const fn core_role(self) -> Option<WindowRole> {
        Some(match self {
            Self::Normal => WindowRole::Normal,
            Self::Dialog => WindowRole::Dialog,
            Self::ModalDialog => WindowRole::Modal,
            Self::Desktop => WindowRole::Desktop,
            Self::Dock => WindowRole::Dock,
            Self::Splash => WindowRole::Splash,
            Self::Toolbar
            | Self::Menu
            | Self::Utility
            | Self::DropdownMenu
            | Self::PopupMenu
            | Self::Tooltip
            | Self::Notification
            | Self::Combo
            | Self::Dnd
            | Self::System
            | Self::Other => return None,
        })
    }

    /// The type of the role `role`.
    #[must_use]
    pub const fn from_core_role(role: WindowRole) -> Self {
        match role {
            WindowRole::Normal => Self::Normal,
            WindowRole::Dialog => Self::Dialog,
            WindowRole::Modal => Self::ModalDialog,
            WindowRole::Desktop => Self::Desktop,
            WindowRole::Dock => Self::Dock,
            WindowRole::Splash => Self::Splash,
        }
    }

    /// The window type the shared window verdict reads.
    #[must_use]
    pub const fn window_type(self) -> WindowType {
        match self {
            Self::Normal => WindowType::Normal,
            Self::Dialog | Self::ModalDialog => WindowType::Dialog,
            Self::Utility => WindowType::Utility,
            Self::Toolbar => WindowType::Toolbar,
            Self::Splash => WindowType::Splash,
            Self::Notification => WindowType::Notification,
            Self::PopupMenu => WindowType::PopupMenu,
            Self::DropdownMenu | Self::Combo => WindowType::DropdownMenu,
            Self::Menu => WindowType::Menu,
            Self::Tooltip => WindowType::Tooltip,
            Self::Dock => WindowType::Dock,
            Self::Desktop => WindowType::Desktop,
            Self::Dnd | Self::System | Self::Other => WindowType::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_type_is_other_not_a_decoding_failure() {
        let kind: WireWindowType = serde_json::from_str(r#""something_new""#).unwrap();
        assert_eq!(kind, WireWindowType::Other);
        let kind: WireWindowType = serde_json::from_str(r#""modal_dialog""#).unwrap();
        assert_eq!(kind, WireWindowType::ModalDialog);
    }

    #[test]
    fn every_core_role_round_trips_through_its_type() {
        for role in WindowRole::ALL {
            assert_eq!(WireWindowType::from_core_role(role).core_role(), Some(role));
        }
    }

    #[test]
    fn a_compositor_surface_is_neither_a_role_nor_a_known_window_type() {
        assert_eq!(WireWindowType::System.core_role(), None);
        assert_eq!(WireWindowType::System.window_type(), WindowType::Unknown);
        assert_eq!(
            WireWindowType::ModalDialog.window_type(),
            WindowType::Dialog
        );
    }
}
