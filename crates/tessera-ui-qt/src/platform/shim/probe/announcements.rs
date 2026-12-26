// SPDX-License-Identifier: GPL-3.0-or-later
//! Screen-reader announcements captured by the Qt test driver.

use std::ffi::{c_char, c_int};

use super::{copy_text, on_app_thread};

unsafe extern "C" {
    fn tessera_qt_record_announcements(on: c_int);
    fn tessera_qt_take_announcements(out: *mut c_char, capacity: c_int) -> c_int;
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
