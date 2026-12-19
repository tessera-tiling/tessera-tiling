// SPDX-License-Identifier: GPL-3.0-or-later
//! The only place of the crate that reaches native code: the run-time loader of libadwaita, the
//! names it must carry and the system color scheme.

pub mod appearance;
pub mod color_scheme;
pub mod loader;
pub mod requirements;

use tessera_ui::provider::{UiProbe, UiUnavailableReason};

use crate::error::reason;
use loader::{LibraryLoader, ProcessTrust};
use requirements::{Contract, MINIMUM_VERSION};

/// The soname loaded when [`LIBRARY_PATH_VARIABLE`] is unset.
pub const DEFAULT_LIBRARY: &str = "libadwaita-1.so.0";

/// The environment variable that names another libadwaita to load.
pub const LIBRARY_PATH_VARIABLE: &str = "TESSERA_LIBADWAITA_PATH";

/// The library to load: `override_path` when it names one, else
/// [`DEFAULT_LIBRARY`].
pub fn library_path(override_path: Option<&str>) -> &str {
    override_path
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .unwrap_or(DEFAULT_LIBRARY)
}

/// Loads `path` with `loader` and checks its version and `contract`.
///
/// Available when the library passes every check; unavailable with the first reason: the
/// library does not load, has no version, is older than [`MINIMUM_VERSION`](requirements::MINIMUM_VERSION),
/// or misses a name of the contract. `trust` is the privilege the library is loaded with.
pub fn probe_with(
    loader: &dyn LibraryLoader,
    path: &str,
    trust: &ProcessTrust<'_>,
    contract: &Contract,
) -> UiProbe {
    let library = match loader.load(path, trust) {
        Ok(library) => library,
        Err(error) => {
            return UiProbe::Unavailable {
                reason: UiUnavailableReason::from(error),
            };
        }
    };
    let (major, minor, micro) = match library.version() {
        Ok(version) => version,
        Err(error) => {
            return UiProbe::Unavailable {
                reason: reason::no_version(path.to_owned(), error.to_string()),
            };
        }
    };
    let version = format!("{major}.{minor}.{micro}");
    if (major, minor) < MINIMUM_VERSION {
        let (floor_major, floor_minor) = MINIMUM_VERSION;
        return UiProbe::Unavailable {
            reason: reason::too_old(version, format!("{floor_major}.{floor_minor}")),
        };
    }
    if let Err(missing) = contract.check(library.as_ref()) {
        return UiProbe::Unavailable {
            reason: reason::lacks(version, missing.to_string()),
        };
    }
    UiProbe::Available
}

/// `libadwaita 1.6.3`: what the About page names as the toolkit, read from the version
/// functions of the library `loader` finds at `path`; `None` when it does not load or has
/// no version.
pub fn toolkit_with(
    loader: &dyn LibraryLoader,
    path: &str,
    trust: &ProcessTrust<'_>,
) -> Option<String> {
    let (major, minor, micro) = loader.load(path, trust).ok()?.version().ok()?;
    Some(format!("libadwaita {major}.{minor}.{micro}"))
}

#[cfg(test)]
mod tests;
