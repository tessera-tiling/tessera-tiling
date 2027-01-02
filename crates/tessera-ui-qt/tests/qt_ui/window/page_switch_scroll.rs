// SPDX-License-Identifier: GPL-3.0-or-later
//! A page switch shows the new page from its top: the settings sections share one panel, and
//! the offset of a page scrolled down does not carry over to the next one.
use crate::support;
use crate::support::fixtures::{ABOUT_VIEW, OpenWindow, Probe, keep_both_schemes};
use tessera_ui::SectionId;
use tessera_ui::toolkit::fold::FoldState;
use tessera_ui::toolkit::layout::page_foot;

crate::support::qt_tests! {
    fn a_settings_page_opened_after_a_scrolled_one_starts_at_its_top() {
        let open = OpenWindow::open();
        assert!(open.root.set_text("preferences", "height", "420"));
        support::settle();
        open.show(SectionId::Application);
        support::settle();
        let scroller = "settings-scroller";
        let bottom = open.number(scroller, "contentHeight") - open.number(scroller, "height");
        assert!(bottom > 0.0, "the Application page is taller than the window");
        assert!(open.root.set_text(scroller, "contentY", &bottom.to_string()));
        support::settle();
        assert!(open.number(scroller, "contentY") > 0.0);

        open.show(SectionId::Mouse);
        support::settle();
        assert_eq!(
            open.number(scroller, "contentY"),
            open.number(scroller, "originY"),
            "the Mouse page opens at its top"
        );
    }

    /// A search answer scrolls a settings page to the row it names: the page lands on one
    /// place for that row, whether the reader had it at its top or at its end.
    fn a_search_answer_scrolls_the_settings_page_to_its_row() {
        let open = OpenWindow::open();
        assert!(open.root.set_text("preferences", "height", "420"));
        support::settle();
        let model = tessera_ui::view_model::UiModel::for_locale("en").preferences;
        let index = tessera_ui::build_search_index(&tessera_i18n::Localizer::with_locale("en"))
            .offered(&model);
        let scroller = "settings-scroller";
        let mut checked = 0;
        for entry in index.entries() {
            let page = open.show(entry.section);
            if open.panel().as_deref() != Some("SettingsPanel") {
                continue;
            }
            let top = open.number(scroller, "originY");
            let bottom = top + open.number(scroller, "contentHeight") - open.number(scroller, "height");
            // A control the panel draws as no row (the switch of the page head) has no row to land
            // on; a row in a closed fold has one once the answer opens the fold.
            let row = format!("settings-row-{}", entry.anchor);
            let tree = open.state.tree(page).expect("a settings page has a tree");
            let folded = FoldState::fold_of_anchor(&tree, &entry.anchor).is_some();
            if bottom <= top || (!folded && open.root.type_of(&row).is_none()) {
                continue;
            }
            let mut landed = Vec::new();
            for start in [top, bottom] {
                assert!(open.root.set_text(scroller, "contentY", &start.to_string()));
                support::settle();
                assert!(open.root.invoke_text("selectSection", &entry.anchor, i32::try_from(page).unwrap()));
                support::settle();
                landed.push(open.number(scroller, "contentY"));
            }
            assert!(open.root.type_of(&row).is_some(), "{:?} {}: the answer draws its row", entry.section, entry.anchor);
            assert_eq!(
                landed[0], landed[1],
                "{:?} {}: the answer leaves the page where the reader had it (from the top, from the end)",
                entry.section, entry.anchor
            );
            checked += 1;
        }
        assert!(checked >= 10, "only {checked} answers on scrolling settings pages were checked");
    }

    /// A reader who moves the page away from a search answer, by the scroll bar too, keeps the
    /// place: the next layout of the page does not go back to the answer.
    fn a_page_scrolled_away_from_a_search_answer_stays_there() {
        let open = OpenWindow::open();
        assert!(open.root.set_text("preferences", "height", "420"));
        support::settle();
        let scroller = "settings-scroller";
        let page = i32::try_from(open.show(SectionId::Application)).unwrap();
        support::settle();
        let top = open.number(scroller, "originY");
        let anchor = tessera_ui::preferences::edit::ControlId::TestNotification.id();
        assert!(open.root.invoke_text("selectSection", anchor, page));
        support::settle();
        assert!(open.number(scroller, "contentY") > top, "the answer is below the first view");

        assert!(open.root.set_text(scroller, "contentY", &top.to_string()));
        support::settle();
        assert!(open.root.set_text("preferences", "height", "440"));
        support::settle();

        assert_eq!(open.number(scroller, "contentY"), top);
    }

    /// The space under the last row of a page is the one the core computes for it, in the narrow
    /// window and in the wide one: the reader scrolls a page to its end and measures it.
    fn the_page_tail_is_the_foot_of_the_core_in_both_forms() {
        for width in ["430", "960"] {
            let open = OpenWindow::open();
            assert!(open.root.set_text("preferences", "fixedWidth", width));
            support::settle();
            assert_eq!(open.text("preferences", "compact"), (width == "430").to_string());

            open.show(SectionId::Application);
            support::settle();
            let scroller = "settings-scroller";
            let end = open.number(scroller, "contentHeight") + open.number(scroller, "bottomMargin")
                - open.number(scroller, "height");
            assert!(open.root.set_text(scroller, "contentY", &end.to_string()));
            support::settle();
            let bottom = |name: &str| open.root.item_rect(name).map(|[_, y, _, height]| y + height);
            // The foot that offers the restore of the page is its last row.
            let last = bottom("undo-setting-foot").expect("the page offers its restore");
            let space = bottom(scroller).expect("the page has its scroller") - last;
            assert!(
                (space - core_foot(&open)).abs() <= 1.0,
                "Application at {width}: {space} px under the last row, the core says {}",
                core_foot(&open)
            );
            keep_both_schemes(open.root, &format!("page-tail-{width}"));

            open.show(SectionId::About);
            assert!(
                support::until(|| open.root.type_of(ABOUT_VIEW).is_some()),
                "the About page never loaded"
            );
            assert_eq!(open.number(ABOUT_VIEW, "bottomMargin"), core_foot(&open), "About at {width}");
        }
    }
}

/// The space the core keeps under the last row of the page shown.
fn core_foot(open: &OpenWindow) -> f64 {
    let app = open.app();
    let controller = app.controller();
    f64::from(page_foot(
        controller.page().expect("a page is shown").tree().root(),
    ))
}
