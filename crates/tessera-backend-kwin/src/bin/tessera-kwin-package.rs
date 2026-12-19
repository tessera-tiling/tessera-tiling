// SPDX-License-Identifier: GPL-3.0-or-later
//! Writes the KWin script package this build ships into the directory given as the one argument:
//! `cargo run -p tessera-backend-kwin --bin tessera-kwin-package -- <package-dir>`.
//! The directory is the caller's choice (KWin reads `$XDG_DATA_HOME/kwin/scripts/<id>`); nothing
//! is enabled, loaded or configured.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use tessera_backend_kwin::package::{MAIN_SCRIPT, main_js, metadata_json};

    let dir = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .expect("the package directory is the first argument");
    let main = dir.join("contents").join(MAIN_SCRIPT);
    std::fs::create_dir_all(main.parent().expect("the main script is inside contents/"))?;
    std::fs::write(main, main_js())?;
    std::fs::write(dir.join("metadata.json"), metadata_json())
}

#[cfg(not(target_os = "linux"))]
fn main() {}
