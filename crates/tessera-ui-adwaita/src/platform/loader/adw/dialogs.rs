// SPDX-License-Identifier: GPL-3.0-or-later
//! Dialog calls: `AdwDialog` presentation and `AdwAlertDialog` responses.

use gtk4::glib;
use gtk4::glib::translate::ToGlibPtr;
use gtk4::prelude::*;

use super::{Adw, assert_gtk_main_thread};
use crate::platform::loader::AdwLibrary;

/// How an alert dialog draws a response: `AdwResponseAppearance`, whose values are the enum's.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResponseAppearance {
    /// The plain button.
    Default = 0,
    /// The highlighted answer (`suggested-action`).
    Suggested = 1,
    /// The answer that removes or overwrites something (`destructive-action`).
    Destructive = 2,
}

impl Adw {
    /// Presents `dialog` (an `AdwDialog`) over the window that holds `parent`,
    /// `adw_dialog_present`.
    ///
    /// # Panics
    ///
    /// The library lacks the function or the type getter; `dialog` is not an `AdwDialog`; or
    /// GTK is not initialized here.
    pub fn present_dialog(&self, dialog: &glib::Object, parent: &impl IsA<gtk4::Widget>) {
        self.assert_dialog(dialog, "adw_dialog_get_type");
        let dialog: *mut glib::gobject_ffi::GObject = dialog.to_glib_none().0;
        let parent: *mut gtk4::ffi::GtkWidget = parent.as_ref().to_glib_none().0;
        // SAFETY: `void adw_dialog_present (AdwDialog *, GtkWidget *)` in `adw-dialog.h`. GTK's
        // thread and the dialog's dynamic GType are checked above, and both objects stay alive
        // through the call.
        unsafe {
            let call = self
                .library
                .get::<unsafe extern "C" fn(*mut glib::gobject_ffi::GObject, *mut gtk4::ffi::GtkWidget)>(
                    b"adw_dialog_present",
                )
                .unwrap_or_else(|error| panic!("adw_dialog_present: {error}"));
            call(dialog, parent);
        }
    }

    /// Closes `dialog` (an `AdwDialog`) at once, `adw_dialog_force_close`: it does not wait
    /// for the closing animation, which a window that is hidden never draws, so `closed` is
    /// emitted either way.
    ///
    /// # Panics
    ///
    /// As [`Self::present_dialog`].
    pub fn close_dialog(&self, dialog: &glib::Object) {
        self.assert_dialog(dialog, "adw_dialog_get_type");
        let dialog: *mut glib::gobject_ffi::GObject = dialog.to_glib_none().0;
        // SAFETY: `void adw_dialog_force_close (AdwDialog *)` in `adw-dialog.h`; the dialog's
        // GType and GTK's thread are checked above, and it stays alive through the call.
        unsafe {
            let call = self
                .library
                .get::<unsafe extern "C" fn(*mut glib::gobject_ffi::GObject)>(
                    b"adw_dialog_force_close",
                )
                .unwrap_or_else(|error| panic!("adw_dialog_force_close: {error}"));
            call(dialog);
        }
    }

    /// Adds the response `id`, worded `label`, to `alert` (an `AdwAlertDialog`), with
    /// `adw_alert_dialog_add_response`; `destructive` or `suggested` gives it that appearance.
    ///
    /// # Panics
    ///
    /// As [`Self::present_dialog`], for `adw_alert_dialog_get_type`.
    pub fn add_alert_response(
        &self,
        alert: &glib::Object,
        id: &str,
        label: &str,
        appearance: ResponseAppearance,
    ) {
        self.assert_dialog(alert, "adw_alert_dialog_get_type");
        let id = id.to_glib_none();
        let label = label.to_glib_none();
        let alert: *mut glib::gobject_ffi::GObject = alert.to_glib_none().0;
        // SAFETY: `void adw_alert_dialog_add_response (AdwAlertDialog *, const char *id,
        // const char *label)` and `void adw_alert_dialog_set_response_appearance
        // (AdwAlertDialog *, const char *response, AdwResponseAppearance)` in
        // `adw-alert-dialog.h`; the stashes are NUL-terminated and outlive the calls, the
        // alert's GType and GTK's thread are checked above, and `AdwResponseAppearance` is an
        // enum, passed as the C `int` it is.
        unsafe {
            let add = self
                .library
                .get::<unsafe extern "C" fn(
                    *mut glib::gobject_ffi::GObject,
                    *const std::ffi::c_char,
                    *const std::ffi::c_char,
                )>(b"adw_alert_dialog_add_response")
                .unwrap_or_else(|error| panic!("adw_alert_dialog_add_response: {error}"));
            add(alert, id.0, label.0);
            let set = self
                .library
                .get::<unsafe extern "C" fn(
                    *mut glib::gobject_ffi::GObject,
                    *const std::ffi::c_char,
                    std::ffi::c_int,
                )>(b"adw_alert_dialog_set_response_appearance")
                .unwrap_or_else(|error| {
                    panic!("adw_alert_dialog_set_response_appearance: {error}")
                });
            set(alert, id.0, appearance as std::ffi::c_int);
        }
    }

    fn assert_dialog(&self, dialog: &glib::Object, getter: &str) {
        assert_gtk_main_thread();
        let expected = self
            .type_from_getter(getter)
            .unwrap_or_else(|| panic!("libadwaita lacks {getter}"));
        assert!(
            dialog.type_().is_a(expected),
            "Adw dialog call requires a {}",
            expected.name()
        );
    }
}
