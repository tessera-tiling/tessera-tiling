// SPDX-License-Identifier: GPL-3.0-or-later
//! Real OS fullscreen: the mode the compositor owns, not a maximized tile.
//!
//! The shared gate the per-OS Real backends implement against: a backend
//! advertises [`BackendOperation::WindowFullscreen`](crate::capabilities::BackendOperation)
//! and serves this facet; the app maps the advertisement to real mode for the
//! `open-fullscreen` window rule while the compositor owns the mode. Without
//! the advertisement the rule names the fallback and the window keeps tiling,
//! never a silent maximize.
//!
//! Per-OS contract: declare `WindowFullscreen` in the probe operations,
//! return this facet from `SessionDriver::window_fullscreen`, send the peer
//! the fullscreen state action, and confirm by re-reading the fullscreen
//! observation (never the request itself).

use tessera_core::layout::WindowId;

use crate::operation::OperationResult;
use crate::registry::BackendError;

use super::WindowStateOutcome;

/// Places a window in (or out of) the real OS fullscreen mode.
pub trait WindowFullscreen {
    /// Asks the window manager for the real fullscreen mode (`fullscreen`)
    /// or back out of it. The result distinguishes an executed request from
    /// an observation that already satisfied the target; absence answers
    /// `Unsupported`.
    fn set_fullscreen(
        &self,
        window: WindowId,
        fullscreen: bool,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError>;
}
