// SPDX-License-Identifier: GPL-3.0-or-later
//! The line before the last group of the sidebar runs across the row, between the insets the
//! names keep. The list is laid out on its own: this case opens no window.

#[cfg(target_os = "macos")]
mod native {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSBox, NSTableView};
    use objc2_foundation::NSSize;
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Spacing;
    use tessera_ui_macos::preferences::widgets::{Sidebar, SidebarRow};
    use tessera_ui_tables::macos::AppKitTable;

    use crate::common::first_of;

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let rows = vec![
            SidebarRow::Separator,
            SidebarRow::Page {
                title: "About".to_owned(),
                symbol: "info.circle",
                page: 0,
                badge: None,
                accessible: None,
            },
        ];
        let sidebar = Sidebar::new(mtm, "Sections", None, rows, 0, |_| {});
        let side = sidebar.controller().view();
        side.setFrameSize(NSSize::new(220.0, 400.0));
        side.layoutSubtreeIfNeeded();
        let table = first_of::<NSTableView>(&side).expect("the sidebar has its table");
        let cell = table
            .viewAtColumn_row_makeIfNecessary(0, 0, true)
            .expect("the separator has a cell");
        side.layoutSubtreeIfNeeded();
        let line = first_of::<NSBox>(&cell).expect("the cell holds the line");
        let drawn = line.alignmentRectForFrame(line.frame()).size.width;
        let room = table.frameOfCellAtColumn_row(0, 0).size.width
            - 2.0 * f64::from(AppKitTable.spacing(Spacing::HeadingIndent));
        assert!(
            (drawn - room).abs() <= 0.5,
            "the separator is {drawn} pt wide in a row with room for {room} pt"
        );
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
