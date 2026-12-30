// SPDX-License-Identifier: GPL-3.0-or-later
//! The icons an extension registered, as loose SVG files that a toolkit loads by name from an
//! icon search path.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use tessera_ui::extension::{IconBundle, registered_icons};

/// Where under an icon root the icons sit: the hicolor theme's scalable application icons, a
/// directory every icon loader reads as a theme directory and as loose files alike.
pub const APPS: &str = "hicolor/scalable/apps";

/// Writes one `APPS/<name>.svg` per icon of `bundle` under the icon root `root`, and the icon
/// cache of its hicolor directory.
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
    // Last: a reader ignores a cache older than the directories it lists.
    let cache = root.join("hicolor/icon-theme.cache");
    if let Err(error) = std::fs::write(&cache, icon_cache(bundle)) {
        // The icons resolve without it, slowly; a part of a cache could hide them.
        let _ = std::fs::remove_file(&cache);
        tracing::warn!(%error, "contributed icons left without an icon cache");
    }
    Ok(())
}

/// The `icon-theme.cache` of the hicolor directory, in GTK's format, which Qt reads too.
/// Without it Qt asks the file system for a name in every directory the hicolor index lists,
/// on each icon lookup, found or not: hundreds of milliseconds of the thread that builds a page.
fn icon_cache(bundle: IconBundle) -> Vec<u8> {
    const END: u32 = u32::MAX;
    const HAS_SVG: u16 = 2;
    fn put(cache: &mut Vec<u8>, word: u32) {
        cache.extend(word.to_be_bytes());
    }
    fn put_name(cache: &mut Vec<u8>, name: &str) {
        cache.extend(name.as_bytes());
        cache.resize((cache.len() + 1).next_multiple_of(4), 0);
    }
    fn here(cache: &[u8]) -> u32 {
        u32::try_from(cache.len()).expect("an icon cache under 4 GiB")
    }
    // Version 1.0, the hash table at 36, the directory list at 12: one name, at 20.
    let mut cache = vec![0, 1, 0, 0];
    for word in [36, 12, 1, 20] {
        put(&mut cache, word);
    }
    put_name(&mut cache, "scalable/apps");
    // One bucket; its first entry is set below, at 40.
    put(&mut cache, 1);
    put(&mut cache, END);
    let mut first = END;
    for icon in bundle.icons {
        let name = here(&cache);
        put_name(&mut cache, icon.name);
        // One image, in directory 0, without data.
        let images = here(&cache);
        put(&mut cache, 1);
        cache.extend([0, 0]);
        cache.extend(HAS_SVG.to_be_bytes());
        put(&mut cache, 0);
        let entry = here(&cache);
        for word in [first, name, images] {
            put(&mut cache, word);
        }
        first = entry;
    }
    cache[40..44].copy_from_slice(&first.to_be_bytes());
    cache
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
