// SPDX-License-Identifier: GPL-3.0-or-later
//! Safe reads of the accessible properties, relations and states GTK stores for a widget.
//!
//! GTK has no public getter for an accessible name. Its test API only compares a stored value
//! with an expected one and, on a mismatch, returns a message that carries the stored value (a
//! string for `Label`/`Description`, `Type<0xADDR>` per target for a relation, the number for
//! `Level`). These wrappers ask with a value nothing can equal and read the answer. They are the
//! only place of the widget tests that touches the `gtk_test_accessible_*` FFI: no test file needs
//! its own `unsafe`.

use std::ffi::{CStr, CString, c_char, c_int};

use gtk4::ffi::{
    GtkAccessible, gtk_test_accessible_check_property, gtk_test_accessible_check_relation,
    gtk_test_accessible_check_state,
};
use gtk4::glib::translate::{IntoGlib, ToGlibPtr};
use gtk4::prelude::*;

/// The `GtkAccessible` of `widget`, borrowed: valid while `widget` is alive.
fn accessible_ptr(widget: &impl IsA<gtk4::Widget>) -> *mut GtkAccessible {
    widget
        .upcast_ref::<gtk4::Widget>()
        .upcast_ref::<gtk4::Accessible>()
        .to_glib_none()
        .0
}

/// Takes ownership of a message GTK allocated for the caller.
fn take_message(message: *mut c_char) -> Option<String> {
    if message.is_null() {
        return None;
    }
    // SAFETY: GTK returns a NUL-terminated string it allocated for the caller.
    let text = unsafe { CStr::from_ptr(message) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: the caller owns `message` and frees it exactly once, here.
    unsafe { gtk4::glib::ffi::g_free(message.cast()) };
    Some(text)
}

/// Whether `widget` stores `property`.
pub fn accessible_has_property(
    widget: &impl IsA<gtk4::Widget>,
    property: gtk4::AccessibleProperty,
) -> bool {
    gtk4::test_accessible_has_property(widget.upcast_ref::<gtk4::Widget>(), property)
}

/// Whether `widget` stores `relation`.
pub fn accessible_has_relation(
    widget: &impl IsA<gtk4::Widget>,
    relation: gtk4::AccessibleRelation,
) -> bool {
    gtk4::test_accessible_has_relation(widget.upcast_ref::<gtk4::Widget>(), relation)
}

/// Whether `widget` stores `state`.
pub fn accessible_has_state(widget: &impl IsA<gtk4::Widget>, state: gtk4::AccessibleState) -> bool {
    gtk4::test_accessible_has_state(widget.upcast_ref::<gtk4::Widget>(), state)
}

/// A string property (`Label`, `Description`) as stored, when the widget has it.
pub fn accessible_property_text(
    widget: &impl IsA<gtk4::Widget>,
    property: gtk4::AccessibleProperty,
) -> Option<String> {
    if !accessible_has_property(widget, property) {
        return None;
    }
    let never = CString::new("\u{1}\u{2}never").expect("no NUL inside");
    // SAFETY: the pointer is the live accessible of `widget`; `never` is NUL-terminated and
    // outlives the call.
    let message = unsafe {
        gtk_test_accessible_check_property(
            accessible_ptr(widget),
            property.into_glib(),
            never.as_ptr(),
        )
    };
    // A null result means the stored value equals the sentinel: not possible, but harmless.
    Some(take_message(message).unwrap_or_default())
}

/// Whether the string property `property` of `widget` is stored and equals `expected`.
pub fn accessible_property_is(
    widget: &impl IsA<gtk4::Widget>,
    property: gtk4::AccessibleProperty,
    expected: &str,
) -> bool {
    accessible_property_text(widget, property).is_some_and(|stored| stored == expected)
}

/// Whether `widget` stores the `Level` property and it equals `level`.
pub fn accessible_level_is(widget: &impl IsA<gtk4::Widget>, level: i32) -> bool {
    if !accessible_has_property(widget, gtk4::AccessibleProperty::Level) {
        return false;
    }
    // SAFETY: the pointer is the live accessible of `widget`; the varargs carry one C int, the
    // type GTK expects for the `Level` property.
    let mismatch = unsafe {
        gtk_test_accessible_check_property(
            accessible_ptr(widget),
            gtk4::AccessibleProperty::Level.into_glib(),
            level,
        )
    };
    take_message(mismatch).is_none()
}

/// The heading level (1 to 6) the widget stores, or `None` when it has no `Level` in that range.
pub fn accessible_level(widget: &impl IsA<gtk4::Widget>) -> Option<i32> {
    (1..=6).find(|&level| accessible_level_is(widget, level))
}

/// The current value of a range as stored, or `None` for a widget that is no range.
pub fn accessible_number(widget: &impl IsA<gtk4::Widget>) -> Option<f64> {
    let property = gtk4::AccessibleProperty::ValueNow;
    if !accessible_has_property(widget, property) {
        return None;
    }
    // SAFETY: the pointer is the live accessible of `widget`; the varargs carry one C double, the
    // type GTK expects for `ValueNow`. No number equals NaN, so the stored one comes back.
    let message = unsafe {
        gtk_test_accessible_check_property(accessible_ptr(widget), property.into_glib(), f64::NAN)
    };
    take_message(message)?.parse().ok()
}

/// Whether the boolean state `state` of `widget` is stored and equals `expected`.
pub fn accessible_state_is(
    widget: &impl IsA<gtk4::Widget>,
    state: gtk4::AccessibleState,
    expected: bool,
) -> bool {
    if !accessible_has_state(widget, state) {
        return false;
    }
    // SAFETY: the pointer is the live accessible of `widget`; the state's value is read as a C int
    // boolean.
    let mismatch = unsafe {
        gtk_test_accessible_check_state(
            accessible_ptr(widget),
            state.into_glib(),
            c_int::from(expected),
        )
    };
    take_message(mismatch).is_none()
}

/// The addresses of the targets of `relation`, when the widget stores it. A target's address is
/// the one of its widget (`widget.as_ptr() as usize`).
pub fn accessible_relation_targets(
    widget: &impl IsA<gtk4::Widget>,
    relation: gtk4::AccessibleRelation,
) -> Option<Vec<usize>> {
    if !accessible_has_relation(widget, relation) {
        return None;
    }
    // SAFETY: the pointer is the live accessible of `widget`; the varargs are the NULL list
    // terminator of an empty reference list, which never equals a stored non-empty one.
    let message = unsafe {
        gtk_test_accessible_check_relation(
            accessible_ptr(widget),
            relation.into_glib(),
            std::ptr::null_mut::<GtkAccessible>(),
        )
    };
    let text = take_message(message).unwrap_or_default();
    Some(
        text.split("<0x")
            .skip(1)
            .filter_map(|rest| {
                let hex = rest.split('>').next()?;
                usize::from_str_radix(hex, 16).ok()
            })
            .collect(),
    )
}

/// Whether `relation` of `widget` names exactly `targets`, in order.
pub fn accessible_relation_is(
    widget: &impl IsA<gtk4::Widget>,
    relation: gtk4::AccessibleRelation,
    targets: &[&gtk4::Widget],
) -> bool {
    let expected: Vec<usize> = targets
        .iter()
        .map(|target| target.as_ptr() as usize)
        .collect();
    accessible_relation_targets(widget, relation).is_some_and(|stored| stored == expected)
}

/// Whether the accessible label of `widget` is `expected`, as an assistive technology reads it.
pub fn accessible_label_is(widget: &impl IsA<gtk4::Widget>, expected: &str) -> bool {
    accessible_property_is(widget, gtk4::AccessibleProperty::Label, expected)
}

/// Whether `widget` exposes a `Hidden` state whose value equals `expected`.
pub fn accessible_hidden_is(widget: &impl IsA<gtk4::Widget>, expected: bool) -> bool {
    accessible_state_is(widget, gtk4::AccessibleState::Hidden, expected)
}
