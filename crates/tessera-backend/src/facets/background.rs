// SPDX-License-Identifier: GPL-3.0-or-later
//! The window-background facet.

use tessera_core::layout::WindowId;

use crate::operation::OperationResult;
use crate::registry::BackendError;

/// What a background request achieved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowBackgroundOutcome {
    /// The peer read the background back and it is the requested colour.
    Executed { window: WindowId, rgb: [u8; 3] },
}

impl WindowBackgroundOutcome {
    #[must_use]
    pub const fn window(&self) -> WindowId {
        match *self {
            Self::Executed { window, .. } => window,
        }
    }
}

impl std::fmt::Display for WindowBackgroundOutcome {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Executed { window, rgb } => {
                write!(formatter, "executed: window {window:?} background {rgb:?}")
            }
        }
    }
}

/// Gives a window of this process an opaque background colour before its first paint.
///
/// A display server that paints nothing into a new window until the client draws shows
/// garbage (often black) for the frames between the map and that first paint. The colour is
/// what the server fills the window with in the meantime.
///
/// The facet is optional: an adapter without it reports the operation as unsupported through
/// the default [`crate::SessionDriver::window_background`], never as a success that changed
/// nothing.
pub trait WindowBackground {
    /// Installs tightly packed, opaque BGRA pixels as the initial image.
    /// An accepted request is unconfirmed on servers without image read-back.
    fn set_background_image(
        &self,
        _window: WindowId,
        _width: u16,
        _height: u16,
        _pixels: &[u8],
    ) -> Result<OperationResult<WindowBackgroundOutcome>, BackendError> {
        Ok(OperationResult::Unsupported {
            reason: crate::DiagnosticCode::CapabilityUnavailable,
        })
    }

    /// Sets the background of `window` to the opaque colour `rgb` (red, green, blue).
    ///
    /// `window` may still be unmapped and unknown to the window manager. A peer that cannot
    /// read the background back (some protocols have no request for it) answers
    /// [`OperationResult::Partial`] with `IncompleteObservation` once the request is
    /// accepted: delivered, not observed. [`OperationResult::Applied`] requires the read-back.
    /// An adapter that cannot do it at all answers [`OperationResult::Unsupported`].
    /// Nothing is retried.
    fn set_opaque_background(
        &self,
        window: WindowId,
        rgb: [u8; 3],
    ) -> Result<OperationResult<WindowBackgroundOutcome>, BackendError>;

    /// The opaque background colour the platform shows for `window`, read independently of
    /// any request: the evidence a delivered request is judged against. `Ok(None)` when the
    /// protocol has no request that returns it.
    fn window_background_rgb(&self, window: WindowId) -> Result<Option<[u8; 3]>, BackendError>;
}
