// SPDX-License-Identifier: GPL-3.0-or-later
//! Installable compositor-side integration packages (scripts or shell extensions).

use std::path::{Path, PathBuf};

/// Localized catalog metadata describing a compositor integration package.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PackageDescriptor {
    pub title_id: &'static str,
    pub description_id: &'static str,
    pub group_title_id: &'static str,
}

/// Observed installation and connection state of a compositor package.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PackageStatus {
    /// No package files are installed.
    Absent,
    /// Installed files match the shipped copy, but the compositor has not connected yet.
    Installed,
    /// Installed files differ from the shipped copy.
    Outdated,
    /// Installed files exist but cannot be read.
    Unreadable(String),
    /// Installed files match and the compositor integration is connected.
    Connected,
}

/// Outcome of installing or updating a compositor package.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PackageInstallOutcome {
    /// Non-fatal reason when asking the compositor to enable the package failed.
    pub enable_failure: Option<String>,
}

/// Outcome of removing a compositor package.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PackageRemoveOutcome {
    /// Non-fatal cleanup steps that did not complete.
    pub cleanup_failures: Vec<String>,
}

/// Typed failure returned by [`CompositorPackage`].
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PackageError {
    /// Filesystem I/O failure while reading, writing, or deleting package files.
    #[error("package filesystem error: {0}")]
    Files(String),
    /// The package installation tool or compositor rejected the change.
    #[error("package operation failed: {0}")]
    Command(String),
}

/// Contract implemented by backends that ship an installable compositor script or extension.
pub trait CompositorPackage: Send + Sync {
    /// Catalog identifiers for UI presentation.
    fn metadata(&self) -> PackageDescriptor;
    /// Target installation path under `data_home`.
    fn location(&self, data_home: &Path) -> PathBuf;
    /// Compares the installed files under `data_home` against the shipped copy.
    fn inspect(&self, data_home: &Path) -> PackageStatus;
    /// Installs or updates the shipped files under `data_home`.
    fn install(&self, data_home: &Path) -> Result<PackageInstallOutcome, PackageError>;
    /// Disables and removes the installed files under `data_home`.
    fn remove(&self, data_home: &Path) -> Result<PackageRemoveOutcome, PackageError>;
}

impl<T: CompositorPackage + ?Sized> CompositorPackage for &T {
    fn metadata(&self) -> PackageDescriptor {
        (**self).metadata()
    }

    fn location(&self, data_home: &Path) -> PathBuf {
        (**self).location(data_home)
    }

    fn inspect(&self, data_home: &Path) -> PackageStatus {
        (**self).inspect(data_home)
    }

    fn install(&self, data_home: &Path) -> Result<PackageInstallOutcome, PackageError> {
        (**self).install(data_home)
    }

    fn remove(&self, data_home: &Path) -> Result<PackageRemoveOutcome, PackageError> {
        (**self).remove(data_home)
    }
}
