// SPDX-License-Identifier: GPL-3.0-or-later
//! One GLib log writer for the window tests that look at the library's warnings.
//!
//! GTK 4 logs through the structured writer, which `glib::log_set_handler` never sees. The
//! writer records every warning and critical and still forwards it to the default writer. GLib
//! lets a process install a writer once, so each test binary shares this one and filters what
//! it records.

use std::sync::{Mutex, Once};

use gtk4::glib;

/// A warning or critical GLib logged.
#[derive(Clone, Debug)]
pub struct Logged {
    pub domain: String,
    pub message: String,
}

static LOGGED: Mutex<Vec<(glib::LogLevel, Logged)>> = Mutex::new(Vec::new());

fn install() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        glib::log_set_writer_func(|level, fields| {
            if matches!(level, glib::LogLevel::Warning | glib::LogLevel::Critical) {
                let field = |key: &str| {
                    fields
                        .iter()
                        .find(|field| field.key() == key)
                        .and_then(|field| field.value_str())
                        .unwrap_or_default()
                        .to_owned()
                };
                LOGGED.lock().expect("the log list is not poisoned").push((
                    level,
                    Logged {
                        domain: field("GLIB_DOMAIN"),
                        message: field("MESSAGE"),
                    },
                ));
            }
            glib::log_writer_default(level, fields)
        });
    });
}

/// Installs the writer if needed and returns a mark: what is logged from here on is `since(mark)`.
pub fn mark() -> usize {
    install();
    LOGGED.lock().expect("the log list is not poisoned").len()
}

/// The warnings logged after `mark`.
pub fn since(mark: usize) -> Vec<Logged> {
    since_matching(mark, |_| true)
}

/// Select by severity without changing which messages reach the default writer.
pub fn since_matching(mark: usize, include: impl Fn(glib::LogLevel) -> bool) -> Vec<Logged> {
    LOGGED.lock().expect("the log list is not poisoned")[mark..]
        .iter()
        .filter(|(level, _)| include(*level))
        .map(|(_, entry)| entry.clone())
        .collect()
}
