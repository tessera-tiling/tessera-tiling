// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The adapter's `contract` target: the conformance kit over the production `Xfwm4Session` on the
//! `x11` live session's private display. It runs only inside the live-session harness; elsewhere
//! its test prints `UNRUN` and returns.

mod common;

/// The scripted X server of `src_units`, the single source both targets drive.
#[path = "src_units/scripted_x.rs"]
#[allow(
    unused_imports,
    dead_code,
    reason = "the src_units modules use items this target does not"
)]
mod scripted_x;

#[path = "contract/backend_conformance.rs"]
mod backend_conformance;

#[path = "contract/fake_conformance.rs"]
mod fake_conformance;
