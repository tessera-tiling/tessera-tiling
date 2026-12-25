// SPDX-License-Identifier: GPL-3.0-or-later
//! The part of a window that takes the mouse.

use std::ffi::{c_int, c_void};

use tessera_core::geometry::Rect;

use super::Root;

/// Whether the display blends a clear part of a window.
pub fn composited() -> bool {
    // SAFETY: no argument; the call reads the running application.
    unsafe { tessera_qt_composited() != 0 }
}

unsafe extern "C" {
    fn tessera_qt_composited() -> c_int;
    fn tessera_qt_set_input_area(
        window: *mut c_void,
        x: c_int,
        y: c_int,
        width: c_int,
        height: c_int,
    );
}

impl Root {
    /// Only `area`, in the window's logical pixels, takes the mouse: a click on the rest of the
    /// window reaches the one below. Nothing drawn changes.
    pub fn set_input_area(self, area: Rect) {
        let size = |side: u32| c_int::try_from(side).unwrap_or(c_int::MAX);
        // SAFETY: the root outlives the call, which reads plain integers.
        unsafe {
            tessera_qt_set_input_area(
                self.0,
                area.x(),
                area.y(),
                size(area.width()),
                size(area.height()),
            );
        }
    }
}
