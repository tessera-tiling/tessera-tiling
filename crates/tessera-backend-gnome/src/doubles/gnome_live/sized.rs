// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::Path;

use super::{Client, window_script};

impl Client {
    /// A GTK4 Wayland window with the requested minimum client size.
    pub fn spawn_sized(
        session: &[(&str, String)],
        dir: &Path,
        title: &str,
        minimum: (u32, u32),
    ) -> Self {
        let width = minimum.0.to_string();
        let height = minimum.1.to_string();
        Self::run(
            session,
            dir,
            "window.py",
            &window_script(),
            "wayland",
            &[title, &width, &height],
        )
    }
}
