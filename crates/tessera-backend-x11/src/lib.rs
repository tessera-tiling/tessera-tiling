// SPDX-License-Identifier: GPL-3.0-or-later
//! Xfwm4 adapter over EWMH, ICCCM, RandR, and XKB through `x11rb`.
//!
//! This crate is the only place where X11 protocol types are allowed.

#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![cfg_attr(not(test), deny(clippy::disallowed_macros))]

mod adapter;
pub mod client;
mod contracts;
pub mod error;
mod hotkeys;
mod session;
pub mod xfwm4;

#[cfg(feature = "test-doubles")]
pub mod scripted_x;

pub use adapter::{XFWM4_SLUG, Xfwm4BackendFactory, registry};
pub use hotkeys::{
    ShortcutInventory, ShortcutWorkerSpawner, ThreadWorkerSpawner, XfconfQueryInventory,
};
pub use session::inventory::{inventory_events, select_client_list};
pub use session::{
    SessionOptions, TracedSession, X11Observer, open_session_with_options, open_traced_session,
};

/// The session internals the scripted-server tests of `tests/src_units` drive. Not part of the
/// adapter's API.
#[doc(hidden)]
pub mod session_internals {
    pub use crate::contracts::outputs::{
        changes_outputs, read_cached_monitors, read_cached_rotations,
    };
    pub use crate::contracts::picker::ActivePick;
    pub use crate::hotkeys::{
        ShortcutInventory, ShortcutWorker, XfconfQueryInventory, read_with_deadline,
    };
    pub use crate::session::drain::EventDrain;
    pub use crate::session::driver::SETTLE_DEADLINE;
    pub use crate::session::{SessionInner, Xfwm4Session};
}

#[cfg(test)]
extern crate self as tessera_backend_x11;

/// The guard and helpers of the live X tests, shared with `tests/` by path.
#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;
