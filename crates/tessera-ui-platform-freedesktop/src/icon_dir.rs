// SPDX-License-Identifier: GPL-3.0-or-later
//! The icons an extension registered, as loose SVG files that a toolkit loads by name from an
//! icon search path.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use tessera_ui::extension::{IconBundle, registered_icons};

/// Where under an icon root the icons sit: the hicolor theme's scalable application icons, a
/// directory every icon loader reads as a theme directory and as loose files alike.
pub const APPS: &str = "hicolor/scalable/apps";

/// Writes one `APPS/<name>.svg` per icon of `bundle` under the icon root `root`.
///
/// # Errors
///
/// A directory or file could not be written.
pub fn write_icon_dir(bundle: IconBundle, root: &Path) -> std::io::Result<()> {
    let apps = root.join(APPS);
    std::fs::create_dir_all(&apps)?;
    for icon in bundle.icons {
        std::fs::write(apps.join(format!("{}.svg", icon.name)), icon.svg)?;
    }
    Ok(())
}

/// The icon root of the icons registered in this process, written on the first call; `None`
/// when no icon is registered or the files could not be written.
pub fn registered_icon_dir() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        let bundle = registered_icons();
        if bundle.icons.is_empty() {
            return None;
        }
        let dir = tessera_core::process_folders::create("tessera-icons-")
            .and_then(|dir| write_icon_dir(bundle, &dir).map(|()| dir));
        dir.inspect_err(|error| tracing::warn!(%error, "contributed icons not written"))
            .ok()
    })
    .as_deref()
}

/// The file of the registered icon `name`; `None` when no extension registered that name.
#[must_use]
pub fn registered_icon_file(name: &str) -> Option<PathBuf> {
    let file = registered_icon_dir()?
        .join(APPS)
        .join(format!("{name}.svg"));
    file.is_file().then_some(file)
}
