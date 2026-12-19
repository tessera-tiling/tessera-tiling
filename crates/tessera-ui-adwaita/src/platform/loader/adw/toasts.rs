// SPDX-License-Identifier: GPL-3.0-or-later
//! Toast calls: `AdwToastOverlay`.

use gtk4::glib;
use gtk4::glib::translate::ToGlibPtr;
use gtk4::prelude::*;

use super::{Adw, assert_gtk_main_thread, assert_widget_type};
use crate::error::NativeError;
use crate::platform::loader::AdwLibrary;

impl Adw {
    /// Shows `toast` (an `AdwToast`) in `overlay` (an `AdwToastOverlay`),
    /// `adw_toast_overlay_add_toast`. The overlay keeps the toast until it is
    /// dismissed.
    ///
    /// # Panics
    ///
    /// The library lacks the function or a type getter; `overlay` or `toast`
    /// has the wrong dynamic type; or GTK is not initialized here.
    pub fn add_toast(&self, overlay: &impl IsA<gtk4::Widget>, toast: &glib::Object) {
        assert_gtk_main_thread();
        let overlay_type = self
            .type_from_getter("adw_toast_overlay_get_type")
            .expect("libadwaita lacks adw_toast_overlay_get_type");
        let toast_type = self
            .type_from_getter("adw_toast_get_type")
            .expect("libadwaita lacks adw_toast_get_type");
        assert_widget_type(overlay, overlay_type, "overlay");
        assert!(
            toast.type_().is_a(toast_type),
            "Adw::add_toast requires a {}",
            toast_type.name()
        );
        let overlay: *mut gtk4::ffi::GtkWidget = overlay.as_ref().to_glib_none().0;
        // The overlay takes the reference this adds (`toast` is `(transfer full)`).
        let toast: *mut glib::gobject_ffi::GObject = toast.to_glib_full();
        // SAFETY: `void adw_toast_overlay_add_toast (AdwToastOverlay *, AdwToast *)` in
        // `adw-toast-overlay.h`. GTK's thread and both dynamic GTypes are checked above, the
        // overlay stays alive through the call and the toast's extra reference passes to it.
        unsafe {
            let call = self
                .library
                .get::<unsafe extern "C" fn(*mut gtk4::ffi::GtkWidget, *mut glib::gobject_ffi::GObject)>(
                    b"adw_toast_overlay_add_toast",
                )
                .unwrap_or_else(|error| panic!("adw_toast_overlay_add_toast: {error}"));
            call(overlay, toast);
        }
    }

    /// Dismisses `toast` (an `AdwToast`), `adw_toast_dismiss`: the toast goes whether the
    /// overlay shows it or holds it in its queue, and nothing happens when it already went or
    /// never was added to an overlay.
    ///
    /// # Errors
    ///
    /// [`NativeError::MissingSymbol`]: the library lacks the function or the type getter.
    ///
    /// # Panics
    ///
    /// `toast` has the wrong dynamic type, or GTK is not initialized here.
    pub fn dismiss_toast(&self, toast: &glib::Object) -> Result<(), NativeError> {
        assert_gtk_main_thread();
        let toast_type = self
            .type_from_getter("adw_toast_get_type")
            .ok_or(NativeError::MissingSymbol("adw_toast_get_type"))?;
        assert!(
            toast.type_().is_a(toast_type),
            "Adw::dismiss_toast requires a {}",
            toast_type.name()
        );
        let toast: *mut glib::gobject_ffi::GObject = toast.to_glib_none().0;
        // SAFETY: `void adw_toast_dismiss (AdwToast *)` in `adw-toast.h`. GTK's thread and the
        // toast's dynamic GType are checked above, and the toast stays alive through the call.
        unsafe {
            let call = self
                .library
                .get::<unsafe extern "C" fn(*mut glib::gobject_ffi::GObject)>(b"adw_toast_dismiss")
                .map_err(|_| NativeError::MissingSymbol("adw_toast_dismiss"))?;
            call(toast);
        }
        Ok(())
    }
}
