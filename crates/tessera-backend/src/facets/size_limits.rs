// SPDX-License-Identifier: GPL-3.0-or-later
//! The window size-limits facet.

use crate::WindowId;
use crate::registry::BackendError;

use super::{MaximumClientSize, MinimumClientSize};

/// The size limits a window's platform reports, in client-area pixels.
///
/// A `None` bound is a bound the window does not have; the facet is how the core tells that
/// apart from an adapter that cannot read limits at all.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WindowSizeLimits {
    pub minimum: Option<MinimumClientSize>,
    pub maximum: Option<MaximumClientSize>,
}

/// Reads the size limits of a window from the platform that owns them.
///
/// An adapter that offers the facet is the authority on its windows' limits: the core learns no
/// ceiling from a clamp on such a backend. An adapter that cannot read them (macOS exposes no
/// limit through Accessibility) leaves the facet absent, and the core falls back to limits
/// learned from clamps. The values are the ones the inventory reports in
/// [`crate::WindowMetadata::minimum_size`] and `maximum_size`.
pub trait WindowSizeLimitsRead {
    /// The limits of `window` now.
    fn size_limits(&self, window: WindowId) -> Result<WindowSizeLimits, BackendError>;
}
