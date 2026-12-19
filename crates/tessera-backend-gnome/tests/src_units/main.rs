// SPDX-License-Identifier: GPL-3.0-or-later
//! Behaviour of the crate's modules through its public API, split out of `src/`.
#![cfg(target_os = "linux")]

mod hotkey_registration;
mod protocol;
