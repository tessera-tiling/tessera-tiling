// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The KWin backend against the shared conformance kit over a fake script on a private bus. It
//! stays out of `contract`: it claims the well-known bus name and a later suite of the same
//! process hangs waiting for it.

#[path = "support/fake_script.rs"]
mod fake_script;
#[path = "support/origin.rs"]
mod origin;
#[path = "support/test_env.rs"]
mod test_env;

#[path = "backend_conformance.rs"]
mod backend_conformance;
#[path = "backend_id.rs"]
mod backend_id;
