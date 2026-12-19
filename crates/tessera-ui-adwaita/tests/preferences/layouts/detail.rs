// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// Each card holds a Move menu and a remove button that act on its own layout, named after it;
/// the menu offers only the moves that change its place.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn each_card_moves_and_removes_its_own_layout() {
    each_page(|page| {
        let named = |key: &str, layout: &str| en_with(key, &[("name", layout)]);
        let moves = |menu: &gtk4::MenuButton| menu.menu_model().map_or(0, |model| model.n_items());
        // Wide, the second card.
        let wide = en("ui-layout-wide");
        let (menu, remove) = page.card_controls(1);
        assert!(
            support::accessible_label_is(&menu, &named("ui-label-move-layout", &wide)),
            "the Move menu is named after its layout"
        );
        assert!(
            support::accessible_label_is(&remove, &named("ui-label-remove-layout", &wide)),
            "the remove button is named after its layout"
        );
        assert_eq!(
            moves(&page.card_controls(0).0),
            2,
            "the first moves only later or to the end"
        );
        assert_eq!(
            moves(&page.card_controls(3).0),
            2,
            "the last moves only earlier or to the start"
        );

        // The first move the second card offers after "Move to start" and "Move earlier".
        page.card_controls(1)
            .0
            .activate_action("menu.pick", Some(&2_u32.to_variant()))
            .expect("menu.pick activates");
        settle();
        assert_eq!(
            page.emitted.borrow().last(),
            Some(&PreferencesChange::SetLayoutCycle(vec![
                LayoutId::Tall,
                LayoutId::Maximized,
                LayoutId::Wide,
                LayoutId::Column
            ]))
        );
        page.card_controls(0).1.emit_clicked();
        settle();
        assert_eq!(
            page.emitted.borrow().last(),
            Some(&PreferencesChange::SetLayoutCycle(vec![
                LayoutId::Maximized,
                LayoutId::Wide,
                LayoutId::Column
            ]))
        );
    });
}

/// "Use on {area}" names the area the reader is in, and using the layout reports the choice. The
/// notice that the order did not change is spoken, not drawn: `a11y::announced_outcomes`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_use_button_names_the_current_area() {
    each_page(|page| {
        page.select(2);
        assert_eq!(
            page.use_button()
                .expect("the use button")
                .label()
                .as_deref(),
            Some(
                en_with(
                    "ui-layouts-use-in",
                    &[("place", &en("ui-layouts-all-areas"))]
                )
                .as_str()
            ),
            "without named areas the layout goes to every area"
        );
    });
    each_page_with(two_areas_on_two_monitors, |page| {
        page.select(2);
        assert_eq!(
            page.use_button()
                .expect("the use button")
                .label()
                .as_deref(),
            Some(en_with("ui-layouts-use-in", &[("place", "A")]).as_str())
        );
        page.use_button().expect("the use button").emit_clicked();
        settle();
        assert_eq!(
            page.emitted.borrow().last(),
            Some(&PreferencesChange::SelectLayout(LayoutId::Maximized))
        );
    });
}
