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

/// Entering requires the new style and frame. Leaving confirms only the restored style.
pub fn fullscreen_write_reached<R: PartialEq>(
    style_matches: bool,
    target: Option<R>,
    observed: R,
) -> bool {
    style_matches && target.is_none_or(|target| target == observed)
}

/// A maximized window still has decorations, so covering a monitor alone is not fullscreen.
pub const fn observed_fullscreen(has_decorations: bool, covers_monitor: bool) -> bool {
    !has_decorations && covers_monitor
}

/// A non-normal window can ignore the frame write until it is restored.
pub const fn restore_before_fullscreen(is_normal: bool) -> bool {
    !is_normal
}

/// A track limit at or above the system default, or nonpositive, does not limit that axis.
pub fn declared_track_maximum(
    track: (i32, i32),
    frame: (i64, i64),
    system_default: (i32, i32),
) -> Option<super::MaximumClientSize> {
    let axis = |track: i32, frame: i64, default: i32| {
        if track <= 0 || track >= default {
            return 0;
        }
        u32::try_from(i64::from(track) - frame).unwrap_or(0)
    };
    let width = axis(track.0, frame.0, system_default.0);
    let height = axis(track.1, frame.1, system_default.1);
    (width != 0 || height != 0).then_some(super::MaximumClientSize { width, height })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_enter_and_leave_use_different_evidence() {
        assert!(fullscreen_write_reached(true, Some(100), 100));
        assert!(!fullscreen_write_reached(true, Some(100), 99));
        assert!(!fullscreen_write_reached(false, Some(100), 100));
        assert!(fullscreen_write_reached(true, None, 99));
        assert!(!fullscreen_write_reached(false, None, 99));
        assert!(observed_fullscreen(false, true));
        assert!(!observed_fullscreen(true, true));
        assert!(!observed_fullscreen(false, false));
        assert!(restore_before_fullscreen(false));
        assert!(!restore_before_fullscreen(true));
    }
}
