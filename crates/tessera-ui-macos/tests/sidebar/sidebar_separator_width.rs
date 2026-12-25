// SPDX-License-Identifier: GPL-3.0-or-later
//! The line before the last group of the sidebar runs across the row, between the insets
//! the core declares. The list is laid out on its own: this case opens no window.

#[cfg(target_os = "macos")]
mod native {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSBox, NSTableView};
    use objc2_foundation::NSSize;
    use tessera_ui::provider::Design;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui_macos::preferences::widgets::{Sidebar, SidebarRow};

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
        let row = table
            .rowViewAtRow_makeIfNecessary(0, true)
            .expect("separator row");
        let drawn =
            row.convertRect_fromView(line.alignmentRectForFrame(line.bounds()), Some(&line));
        let bounds = row.bounds();
        let inset = f64::from(
            DrawnValues::for_design(Design::MacOs)
                .sidebar_separator
                .inset,
        );
        let left = drawn.origin.x - bounds.origin.x;
        let right = bounds.size.width - left - drawn.size.width;
        for gap in [left, right] {
            assert!(
                (gap - inset).abs() <= 0.5,
                "divider inset {gap} pt, expected {inset} pt"
            );
        }
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
