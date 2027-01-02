// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::Path;

use super::{Client, MODAL_PY, window_script, with_x11_display};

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

    /// [`Self::spawn_modal`] on the Shell's XWayland server, which it finds as `spawn_x11` does.
    pub fn spawn_modal_x11(
        session: &[(&str, String)],
        dir: &Path,
        main: &str,
        dialog: &str,
        plain: &str,
    ) -> Self {
        Self::run(
            &with_x11_display(session),
            dir,
            "modal.py",
            MODAL_PY,
            "x11",
            &[main, dialog, plain],
        )
    }
}
