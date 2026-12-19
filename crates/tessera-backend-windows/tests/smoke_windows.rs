// SPDX-License-Identifier: GPL-3.0-or-later
//! Tier 4: native scenarios on a real Windows desktop (interactive session; Windows only).
//!
//! Run with `cargo nextest run --profile tier4 --run-ignored only -p tessera-backend-windows --test smoke_windows`
//! and `--test-threads=1`: the scenarios share the cursor and the client's window class.

#[path = "smoke_windows/windows_native.rs"]
mod windows_native;
#[path = "smoke_windows/windows_pointer.rs"]
mod windows_pointer;
