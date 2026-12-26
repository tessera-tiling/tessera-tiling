// SPDX-License-Identifier: GPL-3.0-or-later
//! Where each package format puts `THIRD_PARTY_LICENSES.txt`, and which copy is opened.

use std::path::{Path, PathBuf};

use tessera_ui::Platform;
use tessera_ui::preferences::third_party_licenses_file;

fn found_in(platform: Platform, exe_dir: &str, present: &[&str]) -> Option<PathBuf> {
    third_party_licenses_file(platform, Path::new(exe_dir), |path| {
        present.iter().any(|p| Path::new(p) == path)
    })
}

#[test]
fn linux_finds_the_copy_of_each_package_format() {
    // deb, rpm, tarball and AppImage run from /usr/bin (or the AppImage's usr/bin); Arch names its
    // folder after the package; Flatpak runs from /app/bin.
    for (exe_dir, notice) in [
        (
            "/usr/bin",
            "/usr/bin/../share/licenses/tessera/THIRD_PARTY_LICENSES.txt",
        ),
        (
            "/usr/bin",
            "/usr/bin/../share/licenses/tessera-tiling/THIRD_PARTY_LICENSES.txt",
        ),
        (
            "/app/bin",
            "/app/bin/../share/licenses/tessera/THIRD_PARTY_LICENSES.txt",
        ),
    ] {
        assert_eq!(
            found_in(Platform::Linux, exe_dir, &[notice]),
            Some(PathBuf::from(notice))
        );
    }
}

#[test]
fn macos_reads_the_bundle_resources() {
    assert_eq!(
        found_in(
            Platform::MacOs,
            "/Applications/Tessera.app/Contents/MacOS",
            &["/Applications/Tessera.app/Contents/MacOS/../Resources/THIRD_PARTY_LICENSES.txt"],
        ),
        Some(PathBuf::from(
            "/Applications/Tessera.app/Contents/MacOS/../Resources/THIRD_PARTY_LICENSES.txt"
        ))
    );
}

#[test]
fn windows_reads_the_file_next_to_the_executable() {
    assert_eq!(
        found_in(
            Platform::Windows,
            "C:/Tessera",
            &["C:/Tessera/THIRD_PARTY_LICENSES.txt"],
        ),
        Some(PathBuf::from("C:/Tessera/THIRD_PARTY_LICENSES.txt"))
    );
}

#[test]
fn an_install_without_the_file_gives_none_so_the_site_page_opens() {
    for platform in [Platform::Linux, Platform::MacOs, Platform::Windows] {
        assert_eq!(found_in(platform, "/opt/x/bin", &[]), None);
    }
}
