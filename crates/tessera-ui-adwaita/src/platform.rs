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
pub use tessera_ui::provider::availability::ADWAITA_LIBRARY as DEFAULT_LIBRARY;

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
    use tessera_ui::provider::availability::{AdwaitaProbeFailure as Failure, adwaita_probe};

    let failure = match adwaita_probe(
        || loader.load(path, trust),
        |library| library.version().map_err(|error| error.to_string()),
        |library| {
            contract
                .check(library.as_ref())
                .map_err(|error| error.to_string())
        },
    ) {
        Ok(()) => return UiProbe::Available,
        Err(failure) => failure,
    };
    let version = |(major, minor, micro)| format!("{major}.{minor}.{micro}");
    let reason = match failure {
        Failure::Load(error) => UiUnavailableReason::from(error),
        Failure::Version(error) => reason::no_version(path.to_owned(), error),
        Failure::TooOld(found) => {
            let (major, minor) = MINIMUM_VERSION;
            reason::too_old(version(found), format!("{major}.{minor}"))
        }
        Failure::Contract(found, error) => reason::lacks(version(found), error),
    };
    UiProbe::Unavailable { reason }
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
