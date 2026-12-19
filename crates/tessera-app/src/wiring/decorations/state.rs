// SPDX-License-Identifier: GPL-3.0-or-later
//! What the policy knows of one window.

use super::*;

/// What Tessera knows about the decorations of one window.
///
/// State is represented as an enum without trait objects.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum DecorationState {
    /// Restored, or never hidden: Tessera keeps nothing hidden.
    Shown,
    /// Tessera hid the decorations.
    Hidden {
        /// When the latest hide was sent.
        sent: Instant,
        /// Whether an inventory showed the frame bare since.
        confirmed: bool,
        /// Hides sent again because the client decorated itself.
        rehides: u32,
    },
    /// The adapter refused to hide them, and nothing was written. A
    /// permanent reason is never asked again; a transient one after
    /// `retry_at`.
    Refused {
        reason: DecorationRefusal,
        attempts: u32,
        retry_at: Option<Instant>,
    },
    /// The adapter wrote the restore but has not seen the frame back yet;
    /// the memento stays. It is asked again no earlier than the inventory
    /// showing the frame, or `since` plus the backoff.
    Restoring {
        since: Instant,
        attempts: u32,
        /// The frame to keep once the decorations are back, if the policy
        /// held one when it asked first.
        frame: Option<Rect>,
    },
    /// The latest change failed; it is asked again no earlier than
    /// `retry_at`.
    Failed {
        wanted: Decorations,
        attempts: u32,
        retry_at: Instant,
    },
}
