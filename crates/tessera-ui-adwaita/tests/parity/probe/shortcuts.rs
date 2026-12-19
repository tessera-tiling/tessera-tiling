use super::{
    AdwInventory, AdwProfile, DrawnValues, Libadwaita, SectionId, close, realized_at, with_look,
};
use gtk4::prelude::*;
use tessera_ui::toolkit::{component::Look, layout::TranslationTable, names::Measure};
use tessera_ui_test_support::conformance::{LayoutInvariant, layout_violations, sweep};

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
        // Measure at the core's limit even on a provider baseline without the page clamp.
        let column = Libadwaita.metric(Measure::PageColumnMaxWidth) as i32;
        let row_height = |command| {
            let row = page
                .tree
                .nodes()
                .find(|node| node.look == Look::ShortcutRow && node.id.key("row") == Some(command))
                .expect("the Shortcuts page contains the command row");
            let widget = realizer
                .factory()
                .native(&row.id)
                .expect("the shortcut row has a native peer");
            widget.measure(gtk4::Orientation::Vertical, column).1
        };
        let toggle_height = row_height("toggle-tiling");
        let cycle_height = row_height("cycle-layout");
        let violations: Vec<_> =
            layout_violations::<AdwProfile>(&page.tree, &Libadwaita, &inventory)
                .into_iter()
                .filter(|violation| violation.invariant == LayoutInvariant::UniformList)
                .map(|violation| violation.message)
                .collect();
        close(&realizer, &page.tree);
        assert_eq!(
            toggle_height, cycle_height,
            "shortcut row height at {column}px"
        );
        assert!(violations.is_empty(), "{}", violations.join("\n"));
    });
}
