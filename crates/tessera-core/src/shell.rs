// SPDX-License-Identifier: GPL-3.0-or-later
//! The desktop shell around Tessera: windows the shell itself owns, and where the controller
//! executable is installed, so every backend that has to recognise either names the same ones.

use std::path::{Path, PathBuf};

/// Executables installed for every user, wherever their home is.
pub const SYSTEM_EXECUTABLES: [&str; 2] = ["/usr/bin/tessera", "/usr/local/bin/tessera"];

/// Executables installed under the user's home, relative to it.
pub const HOME_EXECUTABLES: [&str; 2] = [".local/bin/tessera", ".cargo/bin/tessera"];

/// [`HOME_EXECUTABLES`] resolved against `home`.
pub fn home_executables(home: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    HOME_EXECUTABLES.iter().map(|relative| home.join(relative))
}

/// The application id of the card that names a layout, apart from the windows the user works in:
/// a shell that decides what gets the keyboard focus knows the card by it.
pub const CARD_APPLICATION_ID: &str = "app.tesseratiling.Tessera.Card";

/// The application id of the shortcuts panel: a shell that lists windows leaves the panel out by it.
pub const PANEL_APPLICATION_ID: &str = "app.tesseratiling.Tessera.Shortcuts";
/// Width in pixels of the image a shell indicator draws for its icon and for a menu entry.
pub const INDICATOR_IMAGE_WIDTH: usize = 30;
/// Height in pixels of that image.
pub const INDICATOR_IMAGE_HEIGHT: usize = 19;

/// Whether a window belongs to an XFCE panel plugin, not a user application.
pub fn is_panel_plugin_window(class: Option<&str>) -> bool {
    matches!(class, Some("Xfce4-panel"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_executables_are_joined_to_the_home() {
        let all: Vec<PathBuf> = home_executables(Path::new("/home/u")).collect();
        assert_eq!(
            all,
            [
                PathBuf::from("/home/u/.local/bin/tessera"),
                PathBuf::from("/home/u/.cargo/bin/tessera")
            ]
        );
    }
}
