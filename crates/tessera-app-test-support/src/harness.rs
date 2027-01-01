// SPDX-License-Identifier: GPL-3.0-or-later
//! The session harness the `tessera-app` integration tests share: the fake window-manager
//! backend, its factories, a session fixture and the helpers that read what the fake saw.
//! Helpers that name Unix types live in [`unix`], re-exported here on Unix hosts.

pub mod cli;
pub mod driver_decorators;
pub mod imports;
pub mod log_capture;
pub mod mouse;
pub mod notification;
pub mod running;
pub mod session;

pub use crate::test_env;
pub use log_capture::{LogCapture, capture_logs};
pub use notification::{Recorder, Silent};

#[cfg(unix)]
pub mod unix;
#[cfg(unix)]
pub use unix::*;

mod builders;
mod clock;
mod decorated;
mod driver;
mod factory;
mod faults;
mod fixture;
mod geometry_helpers;
mod hud_surface;
mod ids;
mod shared;
mod static_driver;
mod ui_runtime;

pub use builders::*;
pub use clock::*;
pub use decorated::*;
pub use driver::*;
pub use factory::*;
pub use faults::*;
pub use fixture::*;
pub use geometry_helpers::*;
pub use hud_surface::*;
pub use ids::*;
pub use shared::*;
pub use static_driver::*;
pub use ui_runtime::*;

pub use crate::forward_session;
pub use tessera_app::wiring::{Handled, Input, Reply};

/// Makes the next save fail: a directory sits where the file was.
pub fn block_saves(config: &std::path::Path) {
    std::fs::remove_file(config).unwrap();
    std::fs::create_dir(config).unwrap();
}

/// An environment made of `variables`, as `std::env::var` would answer.
pub fn env(variables: &[(&str, &str)]) -> tessera_i18n::LocaleEnv {
    tessera_i18n::LocaleEnv::from_vars(|name| {
        variables
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| (*value).to_owned())
    })
}
