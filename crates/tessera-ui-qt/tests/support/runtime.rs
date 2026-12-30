// SPDX-License-Identifier: GPL-3.0-or-later
//! What the `runtime` binary uses of the support (see `base` for how it is layered): `base`, and
//! the wait for a value the event loop produces.

#[path = "base.rs"]
mod base;
pub mod diagram;
pub mod picture;
#[path = "rerun.rs"]
pub mod rerun;
#[path = "wait.rs"]
mod wait;

pub use base::*;
pub use wait::wait_for;
