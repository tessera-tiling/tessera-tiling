// SPDX-License-Identifier: GPL-3.0-or-later
//! Waiting for a value the event loop produces (`runtime` and `qt_ui`; `x11` polls with `until`).

use super::until;

/// Runs the event loop until `read` yields a value, for at most ten seconds; panics naming
/// `what` when it never does.
pub fn wait_for<T>(what: &str, read: impl Fn() -> Option<T>) -> T {
    let found = std::cell::RefCell::new(None);
    until(|| {
        *found.borrow_mut() = read();
        found.borrow().is_some()
    });
    found
        .into_inner()
        .unwrap_or_else(|| panic!("{what} did not appear within 10 s"))
}
