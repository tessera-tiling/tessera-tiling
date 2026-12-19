// SPDX-License-Identifier: GPL-3.0-or-later
//! The pointer-position facet: CoreGraphics' pointer location.

use super::*;

impl<C: AxClient> PointerPosition for MacOsAxSession<C> {
    /// The location comes in the global top-left space of `CGDisplayBounds`, the space the
    /// output frames use, so it needs no conversion; a display left of or above the primary
    /// one gives negative coordinates.
    fn pointer(&self) -> Result<Point, BackendError> {
        self.client
            .pointer_location()
            .map(|(x, y)| Point::new(x, y))
            .ok_or_else(|| {
                map_ax_error_to_backend_error(
                    AxError::NoValue,
                    BackendOperation::PointerRead,
                    "pointer location",
                )
            })
    }
}
