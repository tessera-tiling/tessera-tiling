// SPDX-License-Identifier: GPL-3.0-or-later
//! The pure part of turning a window-manager notification into a backend event.

use tessera_core::handle::SessionEpoch;
use tessera_core::layout::WindowId;

use crate::events::{BackendEvent, SessionInvalidation};

/// A notification that names its meaning without reading the system or the clock.
///
/// Pattern: none; a closed table of facts the adapter has already decided. Notifications that
/// need a native read (a frame, a show state, the pointer) or adapter state stay with the
/// adapter, which builds the backend event itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShellEvent {
    /// A window entered the inventory: created, shown, or uncloaked.
    Entered(WindowId),
    /// A window left the inventory: destroyed, hidden, or cloaked for another desktop.
    Left(WindowId),
    /// The foreground window changed; `None` when it is not a managed top-level window.
    Foreground(Option<WindowId>),
    /// A title or other classification input changed.
    Retitled(WindowId),
    /// The monitor layout or work area changed.
    DisplayChanged,
    /// The event stream dropped notifications.
    Lost,
}

impl ShellEvent {
    /// The backend event this notification means in `epoch`.
    #[must_use]
    pub const fn into_backend_event(self, epoch: SessionEpoch) -> BackendEvent {
        match self {
            Self::Entered(window) => BackendEvent::WindowAppeared(window),
            Self::Left(window) => BackendEvent::WindowDisappeared(window),
            Self::Foreground(window) => BackendEvent::ActiveWindowChanged(window),
            Self::Retitled(window) => BackendEvent::WindowMetadataChanged(window),
            Self::DisplayChanged => BackendEvent::OutputsChanged,
            Self::Lost => BackendEvent::SessionInvalidated {
                epoch,
                reason: SessionInvalidation::EventLoss,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_notification_maps_to_its_backend_event() {
        let epoch = SessionEpoch::initial();
        let w = WindowId::new(7);
        let table = [
            (ShellEvent::Entered(w), BackendEvent::WindowAppeared(w)),
            (ShellEvent::Left(w), BackendEvent::WindowDisappeared(w)),
            (
                ShellEvent::Foreground(Some(w)),
                BackendEvent::ActiveWindowChanged(Some(w)),
            ),
            (
                ShellEvent::Foreground(None),
                BackendEvent::ActiveWindowChanged(None),
            ),
            (
                ShellEvent::Retitled(w),
                BackendEvent::WindowMetadataChanged(w),
            ),
            (ShellEvent::DisplayChanged, BackendEvent::OutputsChanged),
            (
                ShellEvent::Lost,
                BackendEvent::SessionInvalidated {
                    epoch,
                    reason: SessionInvalidation::EventLoss,
                },
            ),
        ];
        for (input, expected) in table {
            assert_eq!(input.into_backend_event(epoch), expected);
        }
    }
}
