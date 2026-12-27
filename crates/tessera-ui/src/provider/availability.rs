// SPDX-License-Identifier: GPL-3.0-or-later
//! Provider decisions over facts collected by the native loaders.

use std::path::PathBuf;

use super::{Platform, UiProbe, UiProviderId, UiSessionFacts, UiUnavailableReason};

pub const ADWAITA_LIBRARY: &str = "libadwaita-1.so.0";
pub const ADWAITA_MINIMUM_VERSION: (u32, u32) = (1, 5);

type Version = (u32, u32, u32);

pub enum AdwaitaProbeFailure<E> {
    Load(E),
    Version(String),
    TooOld(Version),
    Contract(Version, String),
}

/// Refuses the first failed stage without probing the later stages.
pub fn adwaita_probe<L, E>(
    load: impl FnOnce() -> Result<L, E>,
    version: impl FnOnce(&L) -> Result<Version, String>,
    contract: impl FnOnce(&L) -> Result<(), String>,
) -> Result<(), AdwaitaProbeFailure<E>> {
    let library = load().map_err(AdwaitaProbeFailure::Load)?;
    let found = version(&library).map_err(AdwaitaProbeFailure::Version)?;
    if (found.0, found.1) < ADWAITA_MINIMUM_VERSION {
        return Err(AdwaitaProbeFailure::TooOld(found));
    }
    contract(&library).map_err(|error| AdwaitaProbeFailure::Contract(found, error))
}

/// Elevated discovery omits `/usr/local/lib` so it loads only distribution-installed libraries.
/// Prefer the distribution directory for this architecture.
pub fn adwaita_system_dirs(arch: &str, hard_float: bool, little_endian: bool) -> Vec<PathBuf> {
    let multiarch = match arch {
        "x86_64" => Some("x86_64-linux-gnu"),
        "x86" => Some("i386-linux-gnu"),
        "aarch64" => Some("aarch64-linux-gnu"),
        "arm" if hard_float => Some("arm-linux-gnueabihf"),
        "arm" => Some("arm-linux-gnueabi"),
        "riscv64" => Some("riscv64-linux-gnu"),
        "powerpc64" if little_endian => Some("powerpc64le-linux-gnu"),
        "loongarch64" => Some("loongarch64-linux-gnu"),
        "s390x" => Some("s390x-linux-gnu"),
        _ => None,
    };
    let mut dirs = Vec::new();
    if let Some(triplet) = multiarch {
        dirs.extend(["/usr/lib", "/lib"].map(|root| PathBuf::from(root).join(triplet)));
    }
    dirs.extend(["/usr/lib64", "/usr/lib", "/lib64", "/lib"].map(PathBuf::from));
    dirs
}

/// Where the loader may search, given the process trust and requested library.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LibraryTarget {
    Soname,
    SystemDirs(Vec<PathBuf>),
    File(PathBuf),
}

pub fn plan_adwaita_library(path: &str, elevated: bool, system_dirs: &[PathBuf]) -> LibraryTarget {
    if path != ADWAITA_LIBRARY {
        LibraryTarget::File(PathBuf::from(path))
    } else if elevated {
        // Under sudo or a saved-ID divergence AT_SECURE can be zero. Never let dlopen
        // search a bare soname there: it would honor LD_LIBRARY_PATH and RUNPATH.
        LibraryTarget::SystemDirs(system_dirs.iter().map(|dir| dir.join(path)).collect())
    } else {
        LibraryTarget::Soname
    }
}

/// Missing candidates yield `Ok(None)`. Other failures are retained until a candidate loads.
pub fn first_loadable<C, T, E>(
    candidates: impl IntoIterator<Item = C>,
    mut load: impl FnMut(C) -> Result<Option<T>, E>,
) -> Result<Option<T>, E> {
    let mut first = None;
    for candidate in candidates {
        match load(candidate) {
            Ok(Some(found)) => return Ok(Some(found)),
            Ok(None) => {}
            Err(error) => {
                first.get_or_insert(error);
            }
        }
    }
    first.map_or(Ok(None), Err)
}

pub fn iced_probe(facts: &UiSessionFacts<'_>) -> UiProbe {
    if facts
        .forced
        .is_some_and(|name| name.eq_ignore_ascii_case(UiProviderId::ICED.as_str()))
    {
        UiProbe::Available
    } else {
        UiProbe::Unavailable {
            reason: UiUnavailableReason::NotTheDesktopToolkit {
                desktop: facts.desktop.unwrap_or_default().to_owned(),
            },
        }
    }
}

pub fn iced_requires_display(facts: &UiSessionFacts<'_>) -> bool {
    facts.os == Platform::Linux && facts.display.is_none_or(str::is_empty)
}

/// Keep the GPU result when available; report both failures in priority order otherwise.
pub fn iced_renderer<T, E>(
    gpu: Result<T, E>,
    software: Result<T, E>,
    mut report: impl FnMut(bool, E),
) -> Result<T, UiUnavailableReason> {
    gpu.or_else(|error| {
        report(true, error);
        software.map_err(|error| {
            report(false, error);
            UiUnavailableReason::Provider {
                provider: UiProviderId::ICED,
                reason_id: tessera_i18n::ids::ERROR_UI_PROVIDER_ICED_RENDERERS_FAILED,
                args: Vec::new(),
            }
        })
    })
}

const WINUI_MINIMUM_FRAMEWORK_MAJOR: u16 = 2;

/// Checks the package publisher, family version components and installed package version.
pub fn winui_framework_supported(family: &[u16], package_major: u16) -> bool {
    const PREFIX: &str = "Microsoft.WindowsAppRuntime.";
    const SUFFIX: &str = "_8wekyb3d8bbwe";
    let matches_ascii =
        |value: &[u16], ascii: &str| value.iter().copied().eq(ascii.bytes().map(u16::from));
    if family.len() <= PREFIX.len() + SUFFIX.len()
        || !matches_ascii(&family[..PREFIX.len()], PREFIX)
        || !matches_ascii(&family[family.len() - SUFFIX.len()..], SUFFIX)
    {
        return false;
    }
    let mut versions =
        family[PREFIX.len()..family.len() - SUFFIX.len()].split(|&unit| unit == u16::from(b'.'));
    let Some(family_major) = versions.next().and_then(parse_ascii_u16) else {
        return false;
    };
    family_major >= WINUI_MINIMUM_FRAMEWORK_MAJOR
        && package_major >= WINUI_MINIMUM_FRAMEWORK_MAJOR
        && versions.all(|part| parse_ascii_u16(part).is_some())
}

fn parse_ascii_u16(value: &[u16]) -> Option<u16> {
    if value.is_empty() {
        return None;
    }
    value.iter().try_fold(0u16, |number, unit| {
        let digit = unit.checked_sub(u16::from(b'0'))?;
        if digit > 9 {
            return None;
        }
        number.checked_mul(10)?.checked_add(digit)
    })
}

pub fn winui_shell_available(
    failed: bool,
    runtime_present: impl FnOnce() -> bool,
    interactive: impl FnOnce() -> bool,
) -> bool {
    !failed && runtime_present() && interactive()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum WinUiUnavailable {
    #[error("{}", crate::application::WINUI_RUNTIME_FILES_MISSING)]
    RuntimeFilesMissing,
    #[error("{}", crate::application::WINUI_FRAMEWORK_NOT_INSTALLED)]
    FrameworkNotInstalled,
}

/// Checks the local files for a self-contained build without querying installed packages.
pub fn winui_runtime(
    self_contained: bool,
    runtime_beside_exe: bool,
    framework_installed: impl FnOnce() -> bool,
) -> Result<(), WinUiUnavailable> {
    if self_contained {
        runtime_beside_exe
            .then_some(())
            .ok_or(WinUiUnavailable::RuntimeFilesMissing)
    } else {
        framework_installed()
            .then_some(())
            .ok_or(WinUiUnavailable::FrameworkNotInstalled)
    }
}

#[cfg(test)]
mod tests;
