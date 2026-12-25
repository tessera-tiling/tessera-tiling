// SPDX-License-Identifier: GPL-3.0-or-later
//! Which macOS System Settings pane grants Tessera its access: Accessibility, or App Protection
//! Override from macOS 27.3. Pure data the permission page and the session model both read.

/// The macOS Settings pane that holds the grant Tessera needs. macOS 27.3 split the old
/// Accessibility pane: apps that control other apps now sit in "System & App Protection
/// Override" and the Accessibility pane lists only assistive apps. The composition root
/// injects the macOS version; the choice itself is this pure function.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PermissionPane {
    /// The Accessibility pane (macOS before 27.3, and every host without the split).
    #[default]
    Accessibility,
    /// "System & App Protection Override" (macOS 27.3 and later).
    AppProtectionOverride,
}

impl PermissionPane {
    /// The pane of macOS `major`.`minor`.
    pub const fn for_macos(major: u32, minor: u32) -> Self {
        if major > 27 || (major == 27 && minor >= 3) {
            Self::AppProtectionOverride
        } else {
            Self::Accessibility
        }
    }

    /// The catalog id of the hint shown while the grant is denied.
    pub const fn denied_hint_id(self) -> tessera_i18n::Message {
        match self {
            Self::Accessibility => tessera_i18n::ids::UI_PERMISSION_DENIED_HINT,
            Self::AppProtectionOverride => tessera_i18n::ids::UI_PERMISSION_DENIED_HINT_OVERRIDE,
        }
    }

    /// The catalog id of the line that says where to turn Tessera on, after it was asked for.
    pub const fn turn_on_id(self) -> tessera_i18n::Message {
        match self {
            Self::Accessibility => tessera_i18n::ids::UI_WELCOME_MISSING_ASKED,
            Self::AppProtectionOverride => tessera_i18n::ids::UI_WELCOME_MISSING_ASKED_OVERRIDE,
        }
    }

    /// The catalog id of the second step of the checklist, which names the pane.
    pub const fn step_2_id(self) -> tessera_i18n::Message {
        match self {
            Self::Accessibility => tessera_i18n::ids::UI_PERMISSION_STEP_2,
            Self::AppProtectionOverride => tessera_i18n::ids::UI_PERMISSION_STEP_2_OVERRIDE,
        }
    }

    /// The catalog id of the start-up notice about a transient location, which names the pane.
    pub const fn translocated_id(self) -> tessera_i18n::Message {
        match self {
            Self::Accessibility => tessera_i18n::ids::UI_MACOS_TRANSLOCATED_MESSAGE,
            Self::AppProtectionOverride => {
                tessera_i18n::ids::UI_MACOS_TRANSLOCATED_MESSAGE_OVERRIDE
            }
        }
    }

    /// The catalog id of the header hint shown while no other app's windows can be read.
    pub const fn unreadable_hint_id(self) -> tessera_i18n::Message {
        match self {
            Self::Accessibility => tessera_i18n::ids::UI_HEADER_WINDOW_LISTS_UNREADABLE_HINT,
            Self::AppProtectionOverride => {
                tessera_i18n::ids::UI_HEADER_WINDOW_LISTS_UNREADABLE_HINT_OVERRIDE
            }
        }
    }

    /// The catalog id of the Debug row for a failed window list.
    pub const fn window_list_stage_id(self) -> tessera_i18n::Message {
        match self {
            Self::Accessibility => tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_WINDOW_LIST,
            Self::AppProtectionOverride => {
                tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_WINDOW_LIST_OVERRIDE
            }
        }
    }

    /// The catalog id of the log line for a shortcut pressed without the grant.
    pub const fn shortcut_needs_grant_log_id(self) -> tessera_i18n::Message {
        match self {
            Self::Accessibility => {
                tessera_i18n::ids::LOG_WARNING_EVENTS_SHORTCUT_NEEDS_ACCESSIBILITY
            }
            Self::AppProtectionOverride => {
                tessera_i18n::ids::LOG_WARNING_EVENTS_SHORTCUT_NEEDS_ACCESSIBILITY_OVERRIDE
            }
        }
    }
}
