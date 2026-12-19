// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support::fixtures::{OpenWindow, OpenWindowBuilder};

/// A window over a model whose About page names the Qt provider on X11.
pub(super) fn builder() -> OpenWindowBuilder {
    OpenWindow::builder().edit(|model| {
        model.about = tessera_ui::preferences::AboutPaneModel {
            ui_provider: "qt".to_owned(),
            toolkit_version: String::new(),
            session: tessera_ui::preferences::SessionKind::desktop(None, Some("x11")),
            window_manager: tessera_ui::preferences::WindowManagerId::Named("xfwm4".into()),
            language: "English".to_owned(),
        };
    })
}

pub(super) fn open() -> OpenWindow {
    builder().open()
}
