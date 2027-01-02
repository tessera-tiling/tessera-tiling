// SPDX-License-Identifier: GPL-3.0-or-later
//! The desktop's default handlers for folders and web addresses: the mechanism behind the
//! [`tessera_ui::Opener`] port the UI providers send requests through.

use tessera_ui::{OpenError, OpenRequest, OpenTarget, Opener};

/// Opens through the `open` crate (`xdg-open`, `open`, `ShellExecute`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SystemOpener;

impl Opener for SystemOpener {
    fn open(&self, request: OpenRequest) -> Result<(), OpenError> {
        match request.target {
            OpenTarget::Url(url) => Ok(open::that_detached(url)?),
            OpenTarget::File(path) => Ok(open::that_detached(path)?),
            OpenTarget::Folder(path) => {
                if !std::fs::metadata(&path)?.is_dir() {
                    return Err(OpenError::NotDirectory);
                }
                Ok(open::that_detached(path)?)
            }
            OpenTarget::ThirdPartyLicenses => match installed_notices() {
                Some(file) => Ok(open::that_detached(file)?),
                None => Ok(open::that_detached(tessera_ui::preferences::LICENSE_URL)?),
            },
        }
    }
}

/// The third-party notices this install ships next to the executable, `None` when it has none
/// (a build run from the source tree).
fn installed_notices() -> Option<std::path::PathBuf> {
    let platform = tessera_ui::Platform::from_os(std::env::consts::OS)?;
    let exe = std::env::current_exe().ok()?;
    tessera_ui::preferences::third_party_licenses_file(platform, exe.parent()?, |path| {
        path.is_file()
    })
}

#[cfg(test)]
mod tests {
    use super::{SystemOpener, installed_notices};
    use tessera_ui::{OpenError, OpenRequest, OpenTarget, Opener as _};

    #[test]
    fn open_folder_rejects_missing_paths_and_files_before_any_launch() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("layout.js");
        std::fs::write(&file, "").unwrap();

        assert!(matches!(
            SystemOpener.open(OpenRequest {
                target: OpenTarget::Folder(file),
            }),
            Err(OpenError::NotDirectory)
        ));
        let missing = SystemOpener
            .open(OpenRequest {
                target: OpenTarget::Folder(dir.path().join("absent")),
            })
            .unwrap_err();
        assert!(matches!(missing, OpenError::Io(_)));
        assert!(missing.to_string().contains("os error 2"), "{missing}");
    }

    #[test]
    fn a_source_tree_run_has_no_installed_notices() {
        assert_eq!(installed_notices(), None);
    }
}
