// SPDX-License-Identifier: GPL-3.0-or-later
//! Behaviour of the crate's modules through its public API, split out of `src/`.

mod appearance;
#[cfg(windows)]
mod runtime_native;
mod tray_menu;
