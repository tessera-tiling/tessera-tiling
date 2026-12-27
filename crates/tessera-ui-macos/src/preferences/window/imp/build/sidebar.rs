// SPDX-License-Identifier: GPL-3.0-or-later
//! The sidebar of the window: its width, the selected row and the column it sizes.

use super::*;

/// Weight of the face the source list wears on the name of the selected row (AppKit's
/// semibold): the column is measured in it, or the longest name wraps and its row grows past
/// `Measure::NavRowHeight` the moment the reader picks it.
pub(super) const SELECTED_NAME_WEIGHT: layout::Weight = layout::Weight::Semibold;

/// Width of the sidebar: the core's rule over the widest page name and group header, each
/// measured as one line.
pub(super) fn sidebar_width(mtm: MainThreadMarker, rows: &[SidebarRow]) -> f64 {
    let (mut page, mut header) = (0.0_f64, 0.0_f64);
    for row in rows {
        match row {
            SidebarRow::Page { title, .. } => {
                let body = tessera_ui_tables::macos::font_size(Text::Body);
                let name = line_label(mtm, title, body);
                name.setFont(Some(&crate::preferences::widgets::weighted_font(
                    body,
                    SELECTED_NAME_WEIGHT.css().into(),
                )));
                page = page.max(name.fittingSize().width.ceil());
            }
            SidebarRow::Group(title) => {
                header = header.max(sidebar_header_width(mtm, title));
            }
            SidebarRow::Separator => {}
        }
    }
    f64::from(layout::sidebar_width(
        &LayoutSpec::of(NodeKind::Window),
        &AppKitTable,
        label_points(page),
        label_points(header),
    ))
}

/// What a measured label needs in the table: its width plus the 2 pt AppKit trims off a label
/// cell (a platform fact the core's table cannot know), in whole points.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a label is a few hundred points
pub(super) fn label_points(width: f64) -> u32 {
    (width + AppKitTable.label_inset()).ceil() as u32
}

/// Puts the sidebar column of `window` at the width `rows` need, measured the way the first
/// build measures it. The window words its rows again when the language changes, and the new
/// names can be wider: a column that keeps the old width wraps them into two lines. The compact
/// window has no sidebar item and keeps its width.
pub(in crate::preferences::window::imp) fn size_sidebar_column(
    window: &Window,
    sidebar: &Sidebar,
    rows: &[SidebarRow],
) {
    sidebar.fit_column(sidebar_width(window.native().mtm(), rows));
}

/// Shows the selected page's title, and in the compact window lists the pages in the pop-up
/// and selects the shown one.
pub(super) fn show_selected(
    picker: Option<&Popup>,
    head_title: &Retained<NSTextField>,
    heads: &[String],
    titles: &[String],
    selected: usize,
) {
    if let Some(title) = heads.get(selected) {
        set_text(head_title, title);
    }
    if let Some(picker) = picker {
        for title in titles {
            crate::preferences::widgets::add_item(picker.view(), title);
        }
        if let Ok(index) = NSInteger::try_from(selected) {
            picker.view().selectItemAtIndex(index);
        }
    }
}

/// The sidebar with the search box above its rows, and the width it needs.
pub(super) fn sidebar_of(
    mtm: MainThreadMarker,
    localizer: &Localizer,
    search: &SearchBox,
    rows: Vec<SidebarRow>,
    selected: usize,
    drawn: DrawnValues,
) -> (Sidebar, f64) {
    let sidebar_width = sidebar_width(mtm, &rows);
    let sidebar = Sidebar::new(
        mtm,
        &localizer.text("ui-preferences-title"),
        Some(search.view()),
        rows,
        selected,
        drawn,
        // A programmatic selection already moved what the window shows: only a click differs.
        super::super::pick,
    );
    (sidebar, sidebar_width)
}
