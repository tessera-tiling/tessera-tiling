// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared test support for backend ports and adapters.

pub use pretty_assertions::{assert_eq, assert_ne};

pub mod clock;
pub mod contract;
pub mod fake_backend;
pub mod inspection;
pub mod live_session;
pub mod own_windows;
pub mod pick;
pub mod pointer;
pub mod query_hook;

pub mod runner;

pub use clock::FakeClock;
pub use query_hook::{QueryHook, RoundTripCounter};

use tessera_backend::{WindowFacts, WindowState};
use tessera_core::observed::Observed;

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
