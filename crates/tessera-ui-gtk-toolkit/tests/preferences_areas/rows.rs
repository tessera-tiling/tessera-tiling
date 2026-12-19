// SPDX-License-Identifier: GPL-3.0-or-later
use super::fixture::*;
use crate::support;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_filter_sits_under_the_list_heading_without_a_visible_label() {
    // "Windows in …", then the field; the field is named, not captioned.
    gtk4::test_synced(|| {
        let (window, _) = present("filter-order", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let en = Localizer::with_locale("en");
        let search = support::named::<gtk4::Entry>(root, "session.window-search");
        let title = label_showing(root, "Windows in Workspace 1").expect("the list heading");
        let place = |widget: &gtk4::Widget| widget.ancestor(gtk4::FlowBoxChild::static_type());
        assert_eq!(
            place(title.upcast_ref()).and_then(|title| title.next_sibling()),
            place(search.upcast_ref()),
            "the field follows the heading"
        );
        assert!(
            support::accessible_label_is(&search, &en.text("ui-areas-search")),
            "the field is named by a Label property"
        );
        // The placeholder of the field is a label inside it; a caption would sit outside.
        assert!(
            label_showing(root, &en.text("ui-areas-search"))
                .is_none_or(|label| label.is_ancestor(&search)),
            "no visible caption over the field"
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_filter_chips_report_a_press_and_the_tree_decides_which_is_chosen() {
    gtk4::test_synced(|| {
        let (window, _) = present("chips", windows(), &[]);
        let page = support::named::<gtk4::Widget>(
            window.upcast_ref(),
            tessera_ui_gtk_toolkit::preferences::AREAS_ROOT_NAME,
        );
        let root = &page;
        let cards = || board_cards(root);
        let chosen = || {
            cards()
                .iter()
                .filter(|card| card.has_css_class("tessera-area-current"))
                .count()
        };
        let all = cards();
        assert_eq!(all.len(), 3, "one card per area");
        assert_eq!(chosen(), 1, "one card is chosen at the start");
        let other = all
            .iter()
            .find(|card| !card.has_css_class("tessera-area-current"))
            .expect("another card");
        press_card(other);
        assert!(
            other.has_css_class("tessera-area-current"),
            "the pressed card is the chosen one"
        );
        assert_eq!(chosen(), 1, "the cards are exclusive: the tree decides");
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_row_holds_the_select_switch_the_state_the_move_and_the_rule_button() {
    // The controls of a row are the ones the tree declares: a switch that
    // selects the window, its state, the pop-up that moves it and the button that asks for a rule.
    gtk4::test_synced(|| {
        let (window, _) = present("row-shape", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let en = Localizer::with_locale("en");
        let list = support::named::<gtk4::Widget>(root, "session.windows");
        let select = row_select(root, "1");
        let move_to = row_control::<gtk4::DropDown>(root, "1");
        let rule = row_control::<gtk4::Button>(root, "1");
        for control in [
            select.upcast_ref::<gtk4::Widget>(),
            move_to.upcast_ref(),
            rule.upcast_ref(),
        ] {
            assert!(control.is_ancestor(&list));
        }
        assert_eq!(
            select.ancestor(gtk4::ListBoxRow::static_type()),
            move_to.ancestor(gtk4::ListBoxRow::static_type()),
            "the controls belong to the same row"
        );
        assert_eq!(
            rule.ancestor(gtk4::ListBoxRow::static_type()),
            move_to.ancestor(gtk4::ListBoxRow::static_type()),
            "the move pop-up and rule button belong to the same row"
        );
        assert!(
            label_showing(&list, &en.text("ui-areas-mode-organized")).is_some()
                || texts(&list).iter().any(|text| text == "Arranged"),
            "the row says the window is organized: {:?}",
            texts(&list)
        );
        assert!(
            support::accessible_label_is(&rule, "Create rule for Firefox")
                || rule.label().as_deref() == Some("Create rule for Firefox"),
            "the rule button is named after the application"
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_empty_list_says_what_it_lacks_and_how_to_undo_the_search() {
    // The title and the hint are the two lines of the empty state.
    gtk4::test_synced(|| {
        let (window, _) = present("empty-center", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        press_card(&card(root, 2));
        let en = Localizer::with_locale("en");
        let title = label_showing(root, &en.text("ui-areas-empty-area")).expect("the title");
        let hint = label_showing(root, &en.text("ui-areas-empty-hint")).expect("the hint");
        assert_eq!(title.parent(), hint.parent(), "one group holds both lines");
        // The block keeps the core's padding inside the card of the list.
        support::assert_empty_list_card(root, "session.windows", None, "areas");
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_where_to_use_table_lists_the_model_output_names() {
    fn per_monitor() -> PreferencesModel {
        let mut model = model();
        model.arrangement = tessera_ui::preferences::ArrangementChoice::IndependentPerOutput;
        model
    }
    gtk4::test_synced(|| {
        let (window, _changes) = present_with("monitors", per_monitor, windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        support::section_stack(root).set_visible_child_name("layouts");
        support::settle();
        assert!(
            support::find_present(root, "session.output").is_none(),
            "the page has no monitor selector"
        );
        let table = find_named(root, "layouts.table").expect("the where-to-use table");
        let heads = texts(&table);
        for output in ["DP-1", "HDMI-1"] {
            assert!(
                heads.iter().any(|text| text == output),
                "{output} heads a column, got {heads:?}"
            );
        }
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn create_rule_opens_the_rules_editor_on_the_row_application() {
    gtk4::test_synced(|| {
        let (window, _) = present("rule", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        press_card(&card(root, 1));
        row_control::<gtk4::Button>(root, "3").emit_clicked();

        let dialog = support::find_named_or_in_dialogs(root, "rules.editor")
            .filter(|sheet| sheet.is_mapped())
            .expect("the Rules editor opens as a dialog over the window");
        let app = support::named::<gtk4::Entry>(&dialog, "rules.editor.app");
        assert_eq!(app.text(), "Calc");
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_filter_is_one_line_and_a_window_row_is_not_double_padded() {
    // A width measure never becomes a height; the row's least height is cut by the pad in use.
    gtk4::test_synced(|| {
        let (window, _) = present("filter-height", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let search = support::named::<gtk4::Entry>(root, "session.window-search");
        let field = search
            .ancestor(gtk4::FlowBoxChild::static_type())
            .unwrap_or(search.clone().upcast());
        assert!(field.height() < 60, "filter is {}px tall", field.height());
        let row = row_select(root, "1")
            .ancestor(gtk4::ListBoxRow::static_type())
            .expect("a window row");
        // The declared least height is 50: the pad stands inside it, not on top (it was 69).
        assert!(row.height() < 60, "a window row is {}px tall", row.height());
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_here_pill_stays_on_one_line() {
    gtk4::test_synced(|| {
        let (window, _) = present("pill-line", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let here = Localizer::with_locale("en").text("ui-areas-here");
        let label = label_showing(root, &here).expect("the pill");
        assert_eq!(
            label.layout().line_count(),
            1,
            "the pill breaks onto a second line"
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_mode_tags_of_the_window_rows_stay_on_one_line() {
    gtk4::test_synced(|| {
        let (window, _) = present("tag-lines", windows(), &[]);
        let list = support::named::<gtk4::Widget>(window.upcast_ref(), "session.windows");
        let en = Localizer::with_locale("en");
        let mut seen = 0;
        for key in [
            "ui-areas-organized",
            "ui-areas-main-pane",
            "ui-areas-floating",
        ] {
            if let Some(label) = label_showing(&list, &en.text(key)) {
                seen += 1;
                assert_eq!(
                    label.layout().line_count(),
                    1,
                    "{key} breaks onto a second line"
                );
            }
        }
        assert!(seen > 0, "the rows show a mode tag");
        window.close();
    });
}
