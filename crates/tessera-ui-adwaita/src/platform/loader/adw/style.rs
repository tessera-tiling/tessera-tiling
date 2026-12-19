// SPDX-License-Identifier: GPL-3.0-or-later
//! Style calls: `AdwStyleManager`.

use gtk4::glib;
use gtk4::glib::translate::from_glib_none;

use super::Adw;
use crate::error::NativeError;

impl Adw {
    /// The style manager of the default display (`adw_style_manager_get_default`).
    ///
    /// # Errors
    ///
    /// The library lacks the function or GTK is not initialized on this thread.
    pub fn style_manager(&self) -> Result<glib::Object, NativeError> {
        if !gtk4::is_initialized_main_thread() {
            return Err(NativeError::GtkNotInitialized);
        }
        // SAFETY: header declares `AdwStyleManager *adw_style_manager_get_default
        // (void)` with transfer-none; `from_glib_none` acquires an object ref.
        unsafe {
            let function = self
                .library
                .get::<unsafe extern "C" fn() -> *mut glib::gobject_ffi::GObject>(
                    b"adw_style_manager_get_default",
                )
                .map_err(|_| NativeError::MissingSymbol("adw_style_manager_get_default"))?;
            let object = function();
            if object.is_null() {
                return Err(NativeError::StyleManagerNull);
            }
            Ok(from_glib_none(object))
        }
    }
}
