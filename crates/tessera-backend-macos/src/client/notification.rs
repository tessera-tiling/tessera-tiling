// SPDX-License-Identifier: GPL-3.0-or-later
//! The AX notification names the observer registers for and dispatches on,
//! and the run-loop slice policy, decided without AppKit so Linux tests them.

/// An AX notification Tessera registers for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Kind {
    Moved,
    Resized,
    Destroyed,
    Created,
    FocusedWindowChanged,
    TitleChanged,
    Miniaturized,
    Deminiaturized,
}

impl Kind {
    #[cfg(test)]
    pub(super) const ALL: [Self; 8] = [
        Self::Moved,
        Self::Resized,
        Self::Destroyed,
        Self::Created,
        Self::FocusedWindowChanged,
        Self::TitleChanged,
        Self::Miniaturized,
        Self::Deminiaturized,
    ];

    /// The `kAX*Notification` string.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Moved => "AXMoved",
            Self::Resized => "AXResized",
            Self::Destroyed => "AXUIElementDestroyed",
            Self::Created => "AXWindowCreated",
            Self::FocusedWindowChanged => "AXFocusedWindowChanged",
            Self::TitleChanged => "AXTitleChanged",
            Self::Miniaturized => "AXWindowMiniaturized",
            Self::Deminiaturized => "AXWindowDeminiaturized",
        }
    }

    /// `None` for a notification Tessera did not register.
    pub(super) fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "AXMoved" => Self::Moved,
            "AXResized" => Self::Resized,
            "AXUIElementDestroyed" => Self::Destroyed,
            "AXWindowCreated" => Self::Created,
            "AXFocusedWindowChanged" => Self::FocusedWindowChanged,
            "AXTitleChanged" => Self::TitleChanged,
            "AXWindowMiniaturized" => Self::Miniaturized,
            "AXWindowDeminiaturized" => Self::Deminiaturized,
            _ => return None,
        })
    }
}

/// Registered on every managed window element.
pub(super) const WINDOW_NOTIFICATIONS: [Kind; 6] = [
    Kind::Moved,
    Kind::Resized,
    Kind::Destroyed,
    Kind::TitleChanged,
    Kind::Miniaturized,
    Kind::Deminiaturized,
];
/// Registered on every application element.
pub(super) const APP_NOTIFICATIONS: [Kind; 2] = [Kind::Created, Kind::FocusedWindowChanged];

#[cfg(test)]
mod tests {
    use super::{APP_NOTIFICATIONS, Kind, WINDOW_NOTIFICATIONS};

    #[test]
    fn every_registered_notification_has_a_dispatch_arm_and_round_trips() {
        for kind in WINDOW_NOTIFICATIONS.into_iter().chain(APP_NOTIFICATIONS) {
            assert_eq!(Kind::from_name(kind.name()), Some(kind));
        }
    }

    #[test]
    fn every_dispatched_kind_is_registered_on_exactly_one_element_kind() {
        for kind in Kind::ALL {
            let on_window = WINDOW_NOTIFICATIONS.contains(&kind);
            let on_app = APP_NOTIFICATIONS.contains(&kind);
            assert!(on_window ^ on_app, "{kind:?}");
        }
    }

    #[test]
    fn an_unknown_notification_is_ignored() {
        assert_eq!(Kind::from_name("AXValueChanged"), None);
        assert_eq!(Kind::from_name(""), None);
    }
}
