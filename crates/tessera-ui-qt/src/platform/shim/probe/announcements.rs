// SPDX-License-Identifier: GPL-3.0-or-later
//! What a reader is given, read by the Qt test driver: the announcements and the tree of a screen
//! reader, and the texts that do not fit.

use std::ffi::{c_char, c_int, c_void};

use super::{Root, copy_text, on_app_thread};

unsafe extern "C" {
    fn tessera_qt_record_announcements(on: c_int);
    fn tessera_qt_take_announcements(out: *mut c_char, capacity: c_int) -> c_int;
    fn tessera_qt_overflowing_texts(root: *mut c_void, out: *mut c_char, capacity: c_int) -> c_int;
    fn tessera_qt_accessible_dump(root: *mut c_void, out: *mut c_char, capacity: c_int) -> c_int;
}

/// One part of a window as its accessible interface tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exposed {
    pub depth: usize,
    /// The `objectName` of the item, empty when it has none.
    pub object: String,
    /// The `QAccessible::Role`.
    pub role: i32,
    pub disabled: bool,
    /// `None` when the part is neither on nor off.
    pub checked: Option<bool>,
    pub value: String,
    pub name: String,
    pub description: String,
}

impl Root {
    /// The texts of the window with a line wider than their room, one line each.
    pub fn overflowing_texts(self) -> Vec<String> {
        on_app_thread();
        // SAFETY: the live root is on the GUI thread; `out` has `capacity` bytes.
        copy_text(|out, capacity| unsafe { tessera_qt_overflowing_texts(self.0, out, capacity) })
            .expect("the root is a window")
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// The visible parts of the window a screen reader walks, depth first.
    pub fn exposed(self) -> Vec<Exposed> {
        on_app_thread();
        // SAFETY: the live root is on the GUI thread; `out` has `capacity` bytes.
        copy_text(|out, capacity| unsafe { tessera_qt_accessible_dump(self.0, out, capacity) })
            .expect("the window has an accessible interface")
            .lines()
            .map(|line| {
                let fields: Vec<&str> = line.split('\t').collect();
                let [
                    depth,
                    object,
                    role,
                    disabled,
                    checked,
                    value,
                    name,
                    description,
                ] = fields[..]
                else {
                    panic!("eight fields: {line:?}");
                };
                Exposed {
                    depth: depth.parse().expect("a depth"),
                    object: object.to_owned(),
                    role: role.parse().expect("a role"),
                    disabled: disabled == "1",
                    checked: (!checked.is_empty()).then_some(checked == "1"),
                    value: value.to_owned(),
                    name: name.to_owned(),
                    description: description.to_owned(),
                }
            })
            .collect()
    }
}

/// How insistently a screen reader speaks an announcement (`QAccessible::AnnouncementPoliteness`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Politeness {
    /// Spoken once the reader is done with what it says now.
    Polite,
    /// Spoken at once, over what the reader says now.
    Assertive,
}

/// Starts (`true`) or stops recording what the application announces to the screen reader,
/// dropping what was recorded. While it records, the platform bridge hears no update.
pub fn record_announcements(on: bool) {
    on_app_thread();
    // SAFETY: the application exists and this is its thread.
    unsafe { tessera_qt_record_announcements(c_int::from(on)) }
}

/// The announcements recorded since the last call, oldest first, and empties the record.
pub fn take_announcements() -> Vec<(Politeness, String)> {
    on_app_thread();
    // SAFETY: `out` has `capacity` bytes.
    let lines = copy_text(|out, capacity| unsafe { tessera_qt_take_announcements(out, capacity) })
        .unwrap_or_default();
    lines
        .lines()
        .filter_map(|line| {
            let (politeness, message) = line.split_once('\t')?;
            let politeness = if politeness == "1" {
                Politeness::Assertive
            } else {
                Politeness::Polite
            };
            Some((politeness, message.to_owned()))
        })
        .collect()
}
