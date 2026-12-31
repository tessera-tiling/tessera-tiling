// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Root, c_char, c_int, c_string, c_void, on_app_thread};

unsafe extern "C" {
    fn tessera_qt_item_rgba(
        root: *mut c_void,
        name: *const c_char,
        width: c_int,
        height: c_int,
        out: *mut u8,
    ) -> c_int;
    fn tessera_qt_set_right_to_left(on: c_int);
    fn tessera_qt_item_scale(root: *mut c_void, name: *const c_char) -> f64;
    fn tessera_qt_swap_sets() -> c_int;
    fn tessera_qt_item_accessible_exposed(root: *mut c_void, name: *const c_char) -> c_int;
}

impl Root {
    /// The prepared comparison frame sets the image provider holds.
    pub fn swap_sets(self) -> usize {
        on_app_thread();
        // SAFETY: the count takes no argument and locks its own table.
        usize::try_from(unsafe { tessera_qt_swap_sets() }).unwrap_or_default()
    }

    pub fn item_accessible_exposed(self, object_name: &str) -> Option<bool> {
        on_app_thread();
        let name = c_string(object_name);
        // SAFETY: the root is live on the GUI thread and the name lives through the call.
        match unsafe { tessera_qt_item_accessible_exposed(self.0, name.as_ptr()) } {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    /// Sets the reading direction of the application, which no shipped language does.
    pub fn set_right_to_left(self, on: bool) {
        on_app_thread();
        // SAFETY: live on the GUI thread; the call takes no pointer.
        unsafe { tessera_qt_set_right_to_left(on.into()) }
    }

    pub fn item_scale(self, object_name: &str) -> f64 {
        on_app_thread();
        let name = c_string(object_name);
        // SAFETY: the root is live on the GUI thread and the name lives through the call.
        unsafe { tessera_qt_item_scale(self.0, name.as_ptr()) }
    }

    pub fn item_rgba(self, object_name: &str, width: u32, height: u32) -> Option<Vec<u8>> {
        on_app_thread();
        let name = c_string(object_name);
        let mut out = vec![
            0;
            (width as usize)
                .checked_mul(height as usize)?
                .checked_mul(4)?
        ];
        // SAFETY: the root is live on the GUI thread and the output has width * height RGBA bytes.
        let drawn = unsafe {
            tessera_qt_item_rgba(
                self.0,
                name.as_ptr(),
                width.try_into().ok()?,
                height.try_into().ok()?,
                out.as_mut_ptr(),
            )
        };
        (drawn != 0).then_some(out)
    }
}
