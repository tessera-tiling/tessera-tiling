// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera` — thin wrapper over the composition root: the core build with
//! today's Pro wiring as its one extension.

#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
use std::process::ExitCode;

fn main() -> ExitCode {
    tessera_app::run(tessera_app::Extensions::none())
}
