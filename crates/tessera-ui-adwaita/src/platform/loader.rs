// SPDX-License-Identifier: GPL-3.0-or-later
//! Loading libadwaita at run time: the one module of the workspace with
//! `unsafe` code.
//!
//! The binary does not link libadwaita, so its functions are found by name in
//! the library `dlopen` returns. Every call through such a pointer is
//! `unsafe`: the compiler cannot check that the symbol has the signature this
//! module declares. Every `AddFunction` is called as
//! `fn(*mut GtkWidget, *mut GtkWidget)`; [`AddFunction`] lists them.

#![allow(unsafe_code)]

mod adw;
mod privilege;
#[cfg(test)]
mod tests;

pub use adw::{AddFunction, Adw};
pub use privilege::verify;
pub use tessera_ui::provider::availability::{LibraryTarget, plan_adwaita_library as plan_library};
pub use tessera_ui::trust::{FileFacts, FileKind, ProcessTrust, TrustError, Verified, judge};

use gtk4::glib;
use tessera_ui::provider::UiUnavailableReason;

/// The system directories for this build's architecture, in loader order.
#[must_use]
pub fn system_library_dirs() -> Vec<std::path::PathBuf> {
    tessera_ui::provider::availability::adwaita_system_dirs(
        std::env::consts::ARCH,
        cfg!(target_abi = "eabihf"),
        cfg!(target_endian = "little"),
    )
}

/// What the probe asks of a loaded libadwaita.
///
/// Pattern: Protected Variations, §4 — the probe sees this, never the
/// dynamic loader, so the tests give it a library without one.
pub trait AdwLibrary {
    /// The `major.minor.micro` the library reports.
    fn version(&self) -> Result<(u32, u32, u32), VersionError>;
    /// The type the function `getter` (an `adw_*_get_type`) registers and
    /// returns, if the library exports it.
    fn type_from_getter(&self, getter: &str) -> Option<glib::Type>;
    /// Whether the library exports the function `name`.
    fn has_symbol(&self, name: &str) -> bool;
}

/// Opens a libadwaita by path or soname.
///
/// Pattern: Protected Variations, §4 — injectable, so the probe is tested
/// with a library that is missing, too old, or incomplete.
pub trait LibraryLoader {
    /// The library at `path`, or why it does not load; `trust` is the privilege of the
    /// process, which the composition root read.
    fn load(&self, path: &str, trust: &ProcessTrust<'_>) -> Result<Box<dyn AdwLibrary>, LoadError>;
}

/// The system's dynamic loader (`dlopen`).
///
/// Pattern: Adapter, §4 — `libloading` behind [`LibraryLoader`].
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemLoader;

impl LibraryLoader for SystemLoader {
    fn load(&self, path: &str, trust: &ProcessTrust<'_>) -> Result<Box<dyn AdwLibrary>, LoadError> {
        Ok(Box::new(Adw::open(path, trust)?))
    }
}

/// A version function the library cannot give.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct VersionError(pub String);

/// Why a libadwaita could not be loaded. Typed so each surface maps the refusal of
/// its own kind: a refused location is not a file that is missing.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// An elevated process found no candidate of `soname` in the system directories.
    #[error("libadwaita {soname} is not in the system library directories")]
    NotInSystemDirs { soname: String },
    /// A file, or a directory it is reached through, was refused or cannot be opened.
    #[error(transparent)]
    Trust(#[from] TrustError),
    /// The dynamic loader refused the verified file.
    #[error("cannot load {path}: {message}")]
    Dlopen { path: String, message: String },
}

impl From<LoadError> for UiUnavailableReason {
    fn from(error: LoadError) -> Self {
        match error {
            LoadError::NotInSystemDirs { soname } => {
                crate::error::reason::not_in_system_dirs(soname)
            }
            LoadError::Trust(TrustError::Unsafe { path, fault }) => {
                crate::error::reason::unsafe_location(path, fault)
            }
            LoadError::Trust(TrustError::Missing { path, error })
            | LoadError::Trust(TrustError::CannotOpen { path, error }) => {
                crate::error::reason::cannot_load(path, error)
            }
            LoadError::Dlopen { path, message } => crate::error::reason::cannot_load(path, message),
        }
    }
}
