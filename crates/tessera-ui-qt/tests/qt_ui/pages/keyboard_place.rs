// SPDX-License-Identifier: GPL-3.0-or-later
//! A reader who works with the keyboard keeps the place in Preferences: after a press that draws
//! the page again, in a list row, in the list of pages, after a search and in the sheet of layouts.

use crate::support;
use crate::support::fixtures::{
    KEY_BACKTAB, KEY_DOWN, KEY_RETURN, KEY_SPACE, KEY_TAB, OpenWindow, Probe, QmlProbe, SHIFT,
};
use tessera_ui::SectionId;
use tessera_ui::preferences::{PreferencesChange, PreferencesModel};
use tessera_ui::view_model::UiModel;

/// Gives `control` the focus and presses it.
fn press_with_focus(open: &OpenWindow, control: &str) {
    assert!(open.root.emit(control, "forceActiveFocus"), "no {control}");
    assert!(support::until(
        || open.text(control, "activeFocus") == "true"
    ));
    open.click(control, "press the control with the focus");
}

/// Leave focus just beyond the page so the return trip starts at its last control.
fn walk_page(open: &OpenWindow, section: SectionId, key: i32, modifiers: i32) {
    let mut stops = 0;
    for _ in 0..128 {
        open.root.press_key("", key, modifiers, "");
        support::settle();
        assert!(open.root.invoke("sampleFocus"));
        match open.text("preferences", "stopResult").as_str() {
            "outside" if stops > 0 => {
                assert!(stops > 1, "{section:?} has only one page stop");
                return;
            }
            "outside" => continue,
            "inside" => stops += 1,
            clipped => panic!("{section:?} key {key} at stop {stops}: {clipped}"),
        }
    }
    panic!("{section:?} key {key} never crossed the page ({stops} stops)");
}

crate::support::qt_tests! {
    /// Every page differs from its defaults, so its last control, the restore, is on.
    fn tab_reaches_each_control_of_each_page_in_view() {
        let probe = QmlProbe::write_file(
            "PageFocus.qml",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/PageFocus.qml")),
        );
        let changed = |model: &mut PreferencesModel| {
            model.general.window_margins = true;
            model.general.window_margin_size += 1;
            model.general.screen_padding.top += 4;
            model.mouse.mouse_follows_focus = !model.mouse.mouse_follows_focus;
        };
        let open = OpenWindow::builder().edit(changed).open_at(&probe.url);
        assert!(open.root.invoke("present"));
        support::settle();
        assert_eq!(open.text("preferences", "height"), "780");
        for section in open.state.pages().into_iter().map(|page| page.section) {
            open.show(section);
            for (key, modifiers) in [(KEY_TAB, 0), (KEY_BACKTAB, SHIFT)] {
                assert!(open.root.emit("search", "forceActiveFocus"));
                support::settle();
                assert!(open.root.invoke("startWalk"));
                walk_page(&open, section, key, modifiers);
                assert!(open.root.invoke("listMissed"));
                assert_eq!(open.text("preferences", "missed"), "", "{section:?} key {key}");
            }
            // The walk cannot miss a control that has lost its Tab stop.
            if section == SectionId::Rules {
                let switch = "rules-small-windows-switch";
                assert_eq!(open.text(switch, "activeFocusOnTab"), "true");
                assert_eq!(open.text(switch, "enabled"), "true");
            }
            if [SectionId::Spacing, SectionId::Mouse].contains(&section) {
                assert_eq!(open.text("restore-page", "enabled"), "true", "{section:?}");
            }
        }
    }

    /// A row that stands at an end of the cycle box takes its corners, in its fill and in its
    /// ring; a row away from both ends takes none, and only the row that a key reached has a ring.
    fn the_ring_of_a_cycle_row_follows_the_corners_of_its_box() {
        use tessera_ui::toolkit::focus_ring::{Ringed, WIDTH};

        let open = OpenWindow::open();
        open.show(SectionId::Layouts);
        let cards: Vec<_> = open.held.borrow().layouts.active_cycle.iter()
            .map(|id| format!("layout-card-{}", id.key())).collect();
        assert!(cards.len() > 1, "a cycle with a row under the first one");
        let [first, second] = [&cards[0], &cards[1]];
        let ringed = |row: &str| open.text(&format!("{row}-ring"), "visible") == "true";
        let corner = |row: &str, part: &str, side: &str| open.number(&format!("{row}-{part}"), side);
        assert!(!ringed(first) && !ringed(second), "no key was pressed");

        assert!(open.root.emit(first, "forceActiveFocus"));
        for (key, modifiers, reached, left) in [(KEY_TAB, 0, second, first), (KEY_BACKTAB, SHIFT, first, second)] {
            open.root.press_key("", key, modifiers, "");
            assert!(support::until(|| ringed(reached)), "no ring at {reached}");
            assert!(!ringed(left), "{left} kept its ring");
        }

        let round = corner(first, "ground", "boxRadius");
        assert!(round > 0.0, "the box is round");
        let room = |row: &str, side: &str| open.number(&format!("{row}-ground"), side);
        // The core places the rows from the upper end of the box, and the box is as tall as the
        // column beside the card: the row that adds a layout follows the last row, away from
        // both ends.
        assert_eq!(room(first, "above"), 0.0);
        assert!(
            support::until(|| room("layouts-add", "above") > WIDTH
                && room("layouts-add", "below") > WIDTH),
            "add: above={} below={}; scroll: contentHeight={} height={}",
            room("layouts-add", "above"),
            room("layouts-add", "below"),
            open.number("layouts-cycle-scroll", "contentHeight"),
            open.number("layouts-cycle-scroll", "height"),
        );
        assert_eq!(corner(first, "ground", "topLeftRadius"), round);
        assert_eq!(corner(first, "ring", "radius"), round);
        assert_eq!(corner(first, "ground", "bottomLeftRadius"), 0.0);
        assert_eq!(corner(second, "ground", "topLeftRadius"), 0.0);
        assert_eq!(corner("layouts-add", "ground", "topLeftRadius"), 0.0);
        assert_eq!(corner("layouts-add", "ground", "bottomLeftRadius"), 0.0);
        assert_eq!(
            corner("layouts-add", "ring", "radius"),
            Ringed::ListRow.corner(0.0, open.number("layouts-add", "height"), None),
        );
    }

    fn a_fold_keeps_the_focus_when_it_opens_and_closes() {
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        // The fold's node has no key: its object name ends at the dash.
        for time in ["opened", "closed"] {
            press_with_focus(&open, "settings-box-");
            assert!(
                support::until(|| open.text("settings-box-", "activeFocus") == "true"),
                "the fold lost the focus when it {time}"
            );
        }
    }

    fn a_filter_of_the_shortcuts_keeps_the_focus() {
        let open = OpenWindow::open();
        open.show(SectionId::Shortcuts);
        for filter in ["shortcuts-group-windows", "shortcuts-group-all"] {
            press_with_focus(&open, filter);
            assert_eq!(open.text(filter, "checked"), "true");
            assert!(
                support::until(|| open.text(filter, "activeFocus") == "true"),
                "{filter} lost the focus"
            );
        }
    }

    fn a_list_row_opens_moves_and_chooses_from_the_keyboard() {
        let probe = QmlProbe::write_file(
            "ChoiceKeyboard.qml",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/ChoiceKeyboard.qml")),
        );
        let window = OpenWindow::builder().open_at(&probe.url);
        let key = |key| {
            assert!(window.root.invoke_text("pressKey", "", key));
            support::settle();
        };
        assert!(window.root.emit("before", "forceActiveFocus"));
        support::settle();
        key(KEY_TAB);
        assert!(window.text("wrapper", "focused").starts_with("list"));
        for wanted in ["1", "2"] {
            key(KEY_SPACE);
            key(KEY_DOWN);
            key(KEY_RETURN);
            assert_eq!(window.text("wrapper", "chosen"), wanted);
        }
        // The row is one stop in both directions.
        key(KEY_TAB);
        assert_eq!(window.text("wrapper", "focused"), "after");
        key(KEY_BACKTAB);
        key(KEY_BACKTAB);
        assert_eq!(window.text("wrapper", "focused"), "before");
    }

    fn the_list_of_pages_starts_at_the_open_page_and_marks_the_row_enter_opens() {
        let open = OpenWindow::open();
        let page = open.page_of(SectionId::Mouse);
        open.choose(SectionId::Mouse);
        assert!(open.root.emit("search", "forceActiveFocus"));
        support::settle();
        // The field can hold a button of its own before the list.
        for _ in 0..3 {
            if open.text("sections", "activeFocus") != "true" {
                open.root.press_key("", KEY_TAB, 0, "");
                support::settle();
            }
        }
        assert_eq!(open.text("sections", "activeFocus"), "true", "Tab never reached the list");
        assert_eq!(open.text("sections", "currentIndex"), page.to_string());

        let next = format!("section-{}-row", page + 1);
        assert_eq!(open.number(&next, "border.width"), 0.0);
        assert!(open.root.press_key("", KEY_DOWN, 0, ""));
        support::settle();
        assert!(open.number(&next, "border.width") > 0.0, "nothing marks the row Enter opens");
        assert!(open.root.press_key("", KEY_RETURN, 0, ""));
        support::settle();
        assert_eq!(open.text("page-title", "text"), open.state.pages()[page + 1].title);
    }

    fn the_answers_close_when_tab_leaves_the_search() {
        let open = OpenWindow::open();
        assert!(open.root.emit("search", "forceActiveFocus"));
        assert!(open.root.set_text("search", "text", "mouse"));
        assert!(support::until(|| open.text("search-popup", "visible") == "true"));
        open.root.press_key("", KEY_TAB, 0, "");
        assert!(
            support::until(|| open.text("search-popup", "visible") == "false"),
            "the answers stay open over the list of pages"
        );
        assert_eq!(open.text("search", "text"), "mouse", "the words stay in the field");
    }

    fn a_layout_is_added_to_the_cycle_from_the_keyboard() {
        let probe = QmlProbe::write_file(
            "LayoutsKeyboard.qml",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/LayoutsKeyboard.qml")),
        );
        let mut model = UiModel::for_locale("en").preferences;
        let ids: Vec<_> = model.layouts.available().iter().map(|entry| entry.id).collect();
        model.layouts.active_cycle = vec![ids[0], ids[1]];
        let window = OpenWindow::builder().model(model).open_at(&probe.url);
        window.click("layouts-add", "open the sheet of the layouts");
        assert!(support::until(|| window.text("layouts-sheet", "visible") == "true"));

        let card = format!("layouts-sheet-card-{}", ids[2].key());
        window.root.invoke_text("tabTo", &card, 0);
        assert_eq!(
            window.text("wrapper", "focused"),
            card,
            "Tab never reached the card: {}",
            window.text("wrapper", "trace")
        );
        assert!(window.root.invoke("keySpace"));
        support::settle();
        assert_eq!(
            window.sent(),
            [PreferencesChange::SetLayoutCycle(vec![ids[0], ids[1], ids[2]])]
        );
    }
}
