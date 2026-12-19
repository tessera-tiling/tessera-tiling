// SPDX-License-Identifier: GPL-3.0-or-later
//! Where a libadwaita is looked for: the fixed system directories and how a path is loaded.

use std::path::PathBuf;

/// The multiarch directory name of this build's architecture (Debian's
/// `<cpu>-linux-gnu` triplet), or `None` for an architecture the table lacks.
#[must_use]
fn host_multiarch() -> Option<&'static str> {
    Some(match std::env::consts::ARCH {
        "x86_64" => "x86_64-linux-gnu",
        "x86" => "i386-linux-gnu",
        "aarch64" => "aarch64-linux-gnu",
        "arm" if cfg!(target_abi = "eabihf") => "arm-linux-gnueabihf",
        "arm" => "arm-linux-gnueabi",
        "riscv64" => "riscv64-linux-gnu",
        "powerpc64" if cfg!(target_endian = "little") => "powerpc64le-linux-gnu",
        "loongarch64" => "loongarch64-linux-gnu",
        "s390x" => "s390x-linux-gnu",
        _ => return None,
    })
}

/// The fixed system directories an elevated process resolves the default soname
/// against, in search order: this architecture's multiarch directories, then `lib64`
/// before `lib`. A multilib system can keep a 32-bit libadwaita in `lib` beside the
/// 64-bit one in `lib64`; the loader skips a candidate it cannot map and takes the
/// next, so the order decides only between two loadable copies.
///
/// `/usr/local/lib` is deliberately absent: an elevated process loads what the
/// distribution installs. A copy installed by hand there is refused with
/// [`LoadError::NotInSystemDirs`](super::LoadError::NotInSystemDirs); the unelevated session loads it.
#[must_use]
pub fn system_library_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(triplet) = host_multiarch() {
        dirs.push(PathBuf::from("/usr/lib").join(triplet));
        dirs.push(PathBuf::from("/lib").join(triplet));
    }
    dirs.extend(["/usr/lib64", "/usr/lib", "/lib64", "/lib"].map(PathBuf::from));
    dirs
}

/// How [`Adw::open_checked`](super::Adw::open_checked) reaches the library `path` names.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LibraryTarget {
    /// `dlopen` by soname: the process is not elevated.
    Soname,
    /// The default soname of an elevated process: each candidate is verified and
    /// loaded in order, and the first that loads wins.
    SystemDirs(Vec<PathBuf>),
    /// A file to verify and load through its descriptor.
    File(PathBuf),
}

/// Decides how to load `path`. The default soname is left to `dlopen` only when the
/// process is not elevated: under `sudo` or a saved-id divergence `AT_SECURE` can be 0,
/// and the dynamic loader then honours `LD_LIBRARY_PATH` and `RUNPATH`, so an elevated
/// process resolves the soname in `system_dirs` alone. Any other `path` is a file.
/// Nothing is read here: the candidates are checked when they are opened.
#[must_use]
pub fn plan_library(path: &str, elevated: bool, system_dirs: &[PathBuf]) -> LibraryTarget {
    if path != crate::platform::DEFAULT_LIBRARY {
        return LibraryTarget::File(PathBuf::from(path));
    }
    if !elevated {
        return LibraryTarget::Soname;
    }
    LibraryTarget::SystemDirs(system_dirs.iter().map(|dir| dir.join(path)).collect())
}
