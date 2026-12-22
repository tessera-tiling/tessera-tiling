// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page: the picture of one layout as QML draws it.

use crate::platform::bridge;
use cxx_qt_lib::QString;
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::{LAYOUT_ENTRIES, LayoutsGallery};
use tessera_ui::preview::SAMPLE_WINDOWS;

/// The picture of the layout `key` drawn with the session's model: drawn content, not the
/// structure of the page. `big` draws the sample windows and the main pane the card shows.
pub(crate) fn picture(
    key: &QString,
    dark: bool,
    big: bool,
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
            // Only the big picture names its number of windows.
            let frame = app.controller().page().filter(|_| big).and_then(|page| {
                page.tree()
                    .nodes()
                    .filter_map(|node| node.preview.clone())
                    .find(|frame| frame.windows.is_some())
            });
            if let Some(options) = frame.as_ref().and_then(|frame| frame.options) {
                model.main_pane_count = u32::try_from(options.main_pane_count).ok()?;
                model.main_pane_ratio_percent = (options.main_pane_ratio * 100.0).round() as u32;
            }
            let windows = frame
                .and_then(|frame| frame.windows)
                .map_or(SAMPLE_WINDOWS, u64::from);
            let gallery = LayoutsGallery::new(&model, &app.localizer());
            Some(url(&gallery, layout, windows, dark))
        })
        .unwrap_or_default();
    QString::from(url.as_str())
}
