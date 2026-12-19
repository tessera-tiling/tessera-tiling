// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page: the picture of one layout as QML draws it.

use crate::platform::bridge;
use cxx_qt_lib::QString;
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::{LAYOUT_ENTRIES, LayoutsGallery};
use tessera_ui::preview::SAMPLE_WINDOWS;

/// The picture of the layout `key` drawn with the session's model: drawn content, not the
/// structure of the page.
pub(crate) fn picture(
    key: &QString,
    dark: bool,
    url: fn(&LayoutsGallery, LayoutId, u64, bool) -> String,
) -> QString {
    let key = key.to_string();
    let url = bridge::app()
        .and_then(|app| {
            let layout = LAYOUT_ENTRIES
                .iter()
                .find(|entry| entry.id.key() == key)?
                .id;
            // The picture paints the accent in force, as the window's pages do.
            let mut model = app.model();
            model.drawn = model.drawn.with_accent_in_force();
            let gallery = LayoutsGallery::new(&model, &app.localizer());
            Some(url(&gallery, layout, SAMPLE_WINDOWS, dark))
        })
        .unwrap_or_default();
    QString::from(url.as_str())
}
