// SPDX-License-Identifier: GPL-3.0-or-later
//! Build-time helpers of `tessera-app`: code its build script runs and its tests exercise, kept in
//! one crate so neither includes the other's source by path.

pub mod cli_assets;
pub mod windows_resources;
pub mod winui_runtime;
