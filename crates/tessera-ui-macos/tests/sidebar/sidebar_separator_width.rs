// SPDX-License-Identifier: GPL-3.0-or-later
//! The sidebar divider reaches both insets declared by the core in a laid-out Preferences
//! window, and keeps them after the window lays out again.

#[cfg(target_os = "macos")]
mod native {
    use objc2_app_kit::{NSBox, NSBoxType, NSTableView};
    use objc2_foundation::NSSize;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::provider::Design;
    use tessera_ui::toolkit::drawn::DrawnValues;

    use crate::common::{first_of, settle};

    pub fn main() {
        let session = crate::new_pages::session();
        let window = crate::new_pages::present(&session, SectionId::About);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let table = first_of::<NSTableView>(&content).expect("the sidebar has its table");
        let inset = f64::from(
            DrawnValues::for_design(Design::MacOs)
                .sidebar_separator
                .inset,
        );
        let measure = |what: &str| {
            settle(&window);
            let (cell, row) = (0..table.numberOfRows())
                .find_map(|index| {
                    let cell = table.viewAtColumn_row_makeIfNecessary(0, index, true)?;
                    if !first_of::<NSBox>(&cell)
                        .is_some_and(|line| line.boxType() == NSBoxType::Separator)
                    {
                        return None;
                    }
                    let row = table.rowViewAtRow_makeIfNecessary(index, true)?;
                    Some((cell, row))
                })
                .expect("the sidebar has a separator row");
            let line = first_of::<NSBox>(&cell).expect("the cell holds the divider");
            let drawn =
                row.convertRect_fromView(line.alignmentRectForFrame(line.bounds()), Some(&line));
            let bounds = row.bounds();
            let left = drawn.origin.x - bounds.origin.x;
            let right = bounds.size.width - left - drawn.size.width;
            for gap in [left, right] {
                assert!(
                    (gap - inset).abs() <= 0.5,
                    "{what}: divider inset {gap} pt, expected {inset} pt; line {:?}, cell {:?}, row {:?}",
                    line.frame(),
                    cell.frame(),
                    row.frame()
                );
            }
        };
        measure("the first layout");
        let size = content.frame().size;
        window.setContentSize(NSSize::new(size.width, size.height + 40.0));
        measure("the layout after the window changed size");
        println!("test sidebar_separator_width ... ok");
        window.close();
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
