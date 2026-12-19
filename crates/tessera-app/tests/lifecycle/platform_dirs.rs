// SPDX-License-Identifier: GPL-3.0-or-later
//! The per-user directories: the native folder of each platform, decided from a value,
//! and the one-time move of the macOS configuration.

mod dirs;
mod migration;

/// A temporary folder whose path holds no link: the migration treats a link anywhere on
/// the legacy path as a dotfiles setup, and macOS keeps its temp folder behind `/var`.
fn tempdir() -> tempfile::TempDir {
    tempfile::tempdir_in(std::fs::canonicalize(std::env::temp_dir()).unwrap()).unwrap()
}
