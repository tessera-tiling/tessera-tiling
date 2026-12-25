// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared test support for backend ports and adapters.

pub use pretty_assertions::{assert_eq, assert_ne};

pub mod clock;
pub mod contract;
pub mod fake_backend;
pub mod inspection;
#[cfg(target_os = "linux")]
pub mod keyboard;
#[cfg(target_os = "linux")]
pub mod kwin_settings;
pub mod live_session;
pub mod own_windows;
pub mod pick;
pub mod pointer;
pub mod query_hook;

pub mod runner;
#[cfg(windows)]
pub mod windows_live;

pub use clock::FakeClock;
pub use query_hook::{QueryHook, RoundTripCounter};

use tessera_backend::{WindowFacts, WindowState};
use tessera_core::observed::Observed;

/// Adds a field that no build knows to every object of `frame`, as a later release could. A
/// rectangle is four numbers in every release.
pub fn add_unknown_fields(frame: &mut serde_json::Value) {
    match frame {
        serde_json::Value::Object(fields) => {
            fields.values_mut().for_each(add_unknown_fields);
            if !fields.contains_key("width") {
                fields.insert("of_a_later_release".to_owned(), true.into());
            }
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(add_unknown_fields),
        _ => {}
    }
}

/// An ordinary window: every state fact read and false.
pub const fn ordinary() -> WindowState {
    WindowState::observed(WindowFacts {
        iconic: Observed::Known(false),
        fullscreen: Observed::Known(false),
        maximized: Observed::Known(false),
        modal: Observed::Known(false),
        sticky: Observed::Known(false),
        off_space: Observed::Known(false),
        fixed_size: Observed::Known(false),
    })
}
