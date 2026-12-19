// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The runtime loading of `libadwaita-1.so.0`: the library that is absent, the library that is
//! not trusted and the soname an elevated process resolves. `elevated_soname` is its own test
//! binary, because it re-executes itself as a child selected by `--exact`.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test loader -- --test-threads=1`.

#[path = "../support/loader.rs"]
mod support;

mod absent_library;
mod library_probe;
mod trust;
