// SPDX-License-Identifier: GPL-3.0-or-later
use super::{
    AdwInventory, AdwProfile, DrawnValues, Libadwaita, SectionId, close, realized_at, with_look,
};
use gtk4::prelude::*;
use tessera_ui::toolkit::{
    component::Look,
    layout::{TranslationTable, solve_with_last_lines},
    names::Measure,
};
use tessera_ui_test_support::conformance::{
    LayoutInvariant, PeerInventory, layout_violations, sweep,
};

#[test]
#[ignore = "needs a private display and libadwaita"]
fn shortcut_titles_fit_the_wide_core_column() {
    with_look("shortcut_title_width", |adw, app| {
        let page = sweep::<AdwProfile>(tessera_ui::Platform::Linux)
            .into_iter()
            .find(|page| page.section == SectionId::Shortcuts && !page.viewport.compact)
            .expect("the sweep covers the wide Shortcuts page");
        let realizer = realized_at(
            adw.clone(),
            app,
            &page.tree,
            &DrawnValues::DEFAULT,
            page.viewport,
        );
        let inventory = AdwInventory {
            viewport: page.viewport,
            ..AdwInventory::new(realizer.factory(), &page.tree, DrawnValues::DEFAULT)
        };
        // The core solves the row at the width the column gives it; the title takes what the
        // keys and actions leave beside it and wraps there, as the prototype row's copy does.
        let solved = solve_with_last_lines(
            &page.tree,
            &Libadwaita,
            PeerInventory::viewport(&inventory),
            PeerInventory::direction(&inventory),
            PeerInventory::drawn(&inventory),
            |node, width| PeerInventory::measure(&inventory, node, width),
            &|node, width| PeerInventory::last_line(&inventory, node, width),
        );
        let heights = |command| {
            let row = page
                .tree
                .nodes()
                .find(|node| node.look == Look::ShortcutRow && node.id.key("row") == Some(command))
                .expect("the Shortcuts page contains the command row");
            let frame = solved
                .iter()
                .find(|frame| frame.id == row.id)
                .expect("the core solves the command row");
            let widget = realizer
                .factory()
                .native(&row.id)
                .expect("the shortcut row has a native peer");
            let width = i32::try_from(frame.rect.width).expect("a row width fits in i32");
            (
                widget.measure(gtk4::Orientation::Vertical, width).1,
                i32::try_from(frame.rect.height).expect("a row height fits in i32"),
            )
        };
        let toggle = heights("toggle-tiling");
        let cycle = heights("cycle-layout");
        let violations: Vec<_> =
            layout_violations::<AdwProfile>(&page.tree, &Libadwaita, &inventory)
                .into_iter()
                .filter(|violation| violation.invariant == LayoutInvariant::UniformList)
                .map(|violation| violation.message)
                .collect();
        close(&realizer, &page.tree);
        assert_eq!(
            Libadwaita.metric(Measure::PageColumnMaxWidth),
            solved
                .iter()
                .find(|frame| page
                    .tree
                    .get(&frame.id)
                    .is_some_and(|node| node.look == Look::ShortcutRow))
                .map_or(0, |frame| frame.rect.width),
            "the core solves the wide Shortcuts rows across the page column"
        );
        // The probe's own tolerance: a native row rounds its pads and lines to whole pixels.
        let tolerance = PeerInventory::tolerance(&inventory);
        for (command, (realized, core)) in [("toggle-tiling", toggle), ("cycle-layout", cycle)] {
            assert!(
                realized.abs_diff(core) <= tolerance,
                "{command} row is {realized} px tall at the core-solved width; the core solves {core} px"
            );
        }
        assert!(violations.is_empty(), "{}", violations.join("\n"));
    });
}
