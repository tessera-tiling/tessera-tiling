// SPDX-License-Identifier: Elastic-2.0
//! What a saved session never holds: the parts of the desktop itself.

use tessera_core::saved_session::{SavedSession, SessionName};

/// The panels, docks and desktops that the test sessions show, by the name each would be saved as
/// (on Windows the class of the window).
const DESKTOP_PARTS: [&str; 10] = [
    "xfce4-panel",
    "xfdesktop",
    "plank",
    "plasmashell",
    "org.kde.plasmashell",
    "gnome-shell",
    "com.apple.dock",
    "shell_traywnd",
    "progman",
    "workerw",
];

/// The session `name` as its file holds it, once no part of the desktop is in it.
pub fn read_without_desktop_parts(dir: &std::path::Path, name: &SessionName) -> SavedSession {
    let saved = tessera_config::read_session(dir, name).expect("the saved session reads");
    for entry in &saved.entries {
        let app = entry.app.value.to_lowercase();
        assert!(
            !DESKTOP_PARTS.contains(&app.as_str()),
            "{app} in {:?}",
            saved.entries
        );
    }
    saved
}
