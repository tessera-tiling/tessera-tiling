// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::preferences::navigation::{NavigationSearch, navigation_result_label};
use tessera_ui_qt::platform::shim::{self, Politeness};

use crate::support;
use crate::support::fixtures::{
    KEY_DOWN, KEY_ESCAPE, KEY_RETURN, KEY_SPACE, KEY_UP, OpenWindow, Probe,
};

use super::navigation_common::open;

crate::support::qt_tests! {
    /// Root cause of the sidebar width that moved with every page: the sidebar only asks for a
    /// preferred width and the `RowLayout` shrinks it by the width the open page asks for.
    fn the_sidebar_keeps_one_width_on_every_page() {
        let widths = crate::qml_diagnostics::without_qml_diagnostics(
            &[("QML PanelLayout:", "Binding loop detected")],
            || {
                let open = open();
                open.state.pages().iter().map(|page| {
                    open.choose(page.section);
                    let width: f64 = open.text("sidebar", "width").parse().unwrap();
                    (page.section, width)
                }).collect::<Vec<_>>()
            },
        );
        let first = widths[0].1;
        for (section, width) in &widths {
            assert!(
                (width - first).abs() < 0.5,
                "the sidebar is {width}px on {section:?} and {first}px on the first page: {widths:?}"
            );
        }
    }

    /// The window has the size `WindowSpec::fit` gives for its work area (the one width of
    /// `tessera_ui::preferences`, capped by a narrower work area), which the reader cannot
    /// change (minimum == maximum); the height opens at the fitted height of the window spec and
    /// the reader may shrink it to its least height (`WindowSpec::fit_min_height`). A very long
    /// title, heading and description wrap or elide: the window does not grow.
    fn the_window_has_a_fixed_width_and_a_free_height() {
        use tessera_ui::toolkit::layout::{Size, WindowSpec};
        let spec = WindowSpec::PREFERENCES;
        let open = open();
        let number = |property: &str| -> u32 {
            let text = open.text("preferences", property);
            text.parse()
                .unwrap_or_else(|_| panic!("{property} is {text:?}, not a whole number"))
        };
        let work_area = Size {
            width: number("workAreaWidth"),
            height: number("workAreaHeight"),
        };
        let fit = spec.fit(work_area);
        let width = fit.width;
        if support::on_private_x11() {
            assert_eq!(
                width,
                spec.width(),
                "the private display is narrower than the window"
            );
        }
        assert_eq!(number("width"), width, "on a {work_area:?} work area");
        assert_eq!(
            number("minimumWidth"),
            width,
            "the reader can narrow the window"
        );
        assert_eq!(
            number("maximumWidth"),
            width,
            "the reader can widen the window"
        );
        assert_eq!(number("height"), fit.height);
        let least = spec.fit_min_height(work_area);
        assert_eq!(number("minimumHeight"), least);
        assert!(
            open.root
                .set_text("preferences", "height", &least.to_string())
        );
        support::settle();
        assert_eq!(number("height"), least, "the height is not free");

        let long = "Fensterverwaltungseinstellungen ".repeat(40);
        for (object, property) in [
            ("preferences", "title"),
            ("page-title", "text"),
            ("page-description", "text"),
        ] {
            assert!(
                open.root.set_text(object, property, &long),
                "{object}.{property}"
            );
        }
        support::settle();
        assert_eq!(number("width"), width, "a long text widened the window");
        let body: f64 = open.text("body", "width").parse().unwrap();
        assert!(
            body <= f64::from(width) + 0.5,
            "the page is {body}px wide in a {width}px window"
        );
    }

    /// The core forbids maximizing and fullscreening the window (`WindowSpec::PREFERENCES`
    /// declares `maximizable == false` and `fullscreenable == false`): the title bar offers no
    /// maximize button, a state a caller asks for is undone, and the width the core fits stays
    /// the one the window keeps.
    fn the_window_refuses_to_maximize_or_go_fullscreen() {
        let open = open();
        assert_eq!(
            open.root.has_maximize_button(),
            Some(false),
            "the title bar offers a maximize button"
        );
        let width = open.number("preferences", "width");

        assert!(
            open.root.invoke("showMaximized"),
            "Qt knows the maximize request"
        );
        support::settle();
        assert_eq!(
            open.root.is_maximized(),
            Some(false),
            "the window stayed maximized"
        );
        assert_eq!(
            open.number("preferences", "width"),
            width,
            "maximizing widened the window"
        );

        assert!(
            open.root.invoke("showFullScreen"),
            "Qt knows the fullscreen request"
        );
        support::settle();
        assert_eq!(
            open.root.is_fullscreen(),
            Some(false),
            "the window stayed fullscreen"
        );
        assert_eq!(
            open.number("preferences", "width"),
            width,
            "fullscreen widened the window"
        );
        assert_eq!(
            open.text("preferences", "visible"),
            "true",
            "undoing the state hid the window"
        );
    }

    /// The compact window (one whose work area is narrower than the compact width) has no room
    /// for the sidebar: a band under the header takes its place with the search field, the
    /// "Section" caption and the selector of the sections, which opens the page it names; the
    /// field goes back to the sidebar when the window widens again.
    fn the_compact_window_replaces_the_sidebar_with_a_section_selector() {
        let open = open();
        let number =
            |object: &str, property: &str| -> f64 { open.text(object, property).parse().unwrap() };
        assert_eq!(open.text("sidebar", "visible"), "true");
        assert_eq!(open.text("section-band", "visible"), "false");
        assert_eq!(open.text("section-label", "visible"), "false");
        let home_in_sidebar = number("search-home", "width");
        // The threshold comes from Rust; a wider one puts this window in the compact form.
        assert!(open.root.set_text("preferences", "compactWidth", "2000"));
        assert!(
            support::until(|| open.text("preferences", "compact") == "true"),
            "the window did not take the compact layout"
        );
        assert_eq!(open.text("preferences", "compact"), "true");
        assert_eq!(open.text("sidebar", "visible"), "false");
        assert_eq!(open.text("section-band", "visible"), "true");
        // The header keeps only the switch: the text beside it has no room.
        assert_eq!(open.text("header.tiling-state", "visible"), "false");
        assert_eq!(open.text("header.tiling", "visible"), "true");
        assert_eq!(open.text("section-choice", "visible"), "true");
        assert_eq!(open.text("section-label", "visible"), "true");
        assert_eq!(
            open.text("section-label", "text"),
            open.state.text("ui-nav-section-label")
        );
        assert_ne!(
            open.text("section-label", "text"),
            "ui-nav-section-label",
            "the catalog has no text for the caption"
        );
        // The caption sits over the selector, inside the band; as in the prototype, the narrow
        // window has no search field (it stays in the hidden sidebar).
        // The band's column lays its children out on the next polish after the flip.
        assert!(
            support::until(|| number("section-label", "y") < number("section-choice", "y")),
            "the caption does not sit over the selector"
        );
        assert_eq!(open.text("search-box", "visible"), "false");
        // The selector opens the section it names.
        assert!(open.root.activate("section-choice", 2));
        support::settle();
        assert_eq!(open.text("preferences", "section"), "2");

        // Wide again: the field is back at the top of the sidebar.
        assert!(open.root.set_text("preferences", "compactWidth", "0"));
        support::settle();
        assert_eq!(open.text("preferences", "compact"), "false");
        assert_eq!(open.text("header.tiling-state", "visible"), "true");
        assert_eq!(open.text("section-band", "visible"), "false");
        assert_eq!(open.text("search-box", "visible"), "true");
        assert!((number("search-box", "width") - number("search-home", "width")).abs() < 0.5);
        assert!((number("search-home", "width") - home_in_sidebar).abs() < 0.5);
    }

    /// The narrow form starts at `tessera_ui::preferences`' compact breakpoint.
    fn the_compact_form_starts_at_its_declared_breakpoint() {
        let open = open();
        let compact_width = open
            .text("preferences", "compactWidth")
            .parse::<u32>()
            .expect("the core supplies the compact breakpoint");
        assert!(compact_width > 0, "the compact breakpoint is nonzero");
        for (width, compact) in [
            (compact_width - 1, true),
            (compact_width, true),
            (compact_width + 1, false),
        ] {
            assert!(
                open.root
                    .set_text("preferences", "fixedWidth", &width.to_string())
            );
            support::settle();
            assert_eq!(open.text("preferences", "width"), width.to_string());
            assert_eq!(open.text("preferences", "compact"), compact.to_string());
            assert_eq!(open.text("sidebar", "visible"), (!compact).to_string());
            assert_eq!(
                open.text("section-band", "visible"),
                compact.to_string(),
                "{width} px"
            );
            assert_eq!(
                open.text("header.tiling-state", "visible"),
                (!compact).to_string()
            );
        }
    }

    /// The compact page uses the inset supplied by the live Qt translation table.
    fn the_compact_page_inset_uses_the_translation_value() {
        let open = open();
        let compact_width = open
            .text("preferences", "compactWidth")
            .parse::<u32>()
            .expect("the core supplies the compact breakpoint");
        assert!(open
            .root
            .set_text("preferences", "fixedWidth", &compact_width.to_string()));
        support::settle();
        assert_eq!(open.text("preferences", "compact"), "true");
        assert_eq!(
            open.number("preferences", "pageInset"),
            open.number("preferences", "compactPageInset")
        );
        // `Translation.measureCompactInset` once read itself through `Ui.measure`: a binding
        // loop that left the narrow page flush with the window edge.
        assert!(
            open.number("preferences", "compactPageInset") > 0.0,
            "the narrow page pads its sides"
        );
    }

    /// The status of the core is spoken, and a change of spelling with the same status does not
    /// repeat it. A list that leaves answers out says so under them too.
    fn search_speaks_the_status_of_the_core_once() {
        let open = open();
        let app = open.app();
        let status = |query: &str| {
            let mut search = NavigationSearch::default();
            search.set_query(query);
            app.search_status(&search).expect("a query has a status")
        };
        let edit = |query: &str| {
            shim::record_announcements(true);
            let changed = open.root.set_text("search", "text", query);
            support::settle();
            let heard = shim::take_announcements();
            shim::record_announcements(false);
            assert!(changed);
            heard
        };
        for (query, respelled, leaves_out) in [
            ("margin", "Margin", false),
            ("window", "Window", true),
            ("zzzzqqqq", "zzzzqqqqx", false),
        ] {
            let said = status(query);
            assert_eq!(said.under_answers, leaves_out, "{query}");
            assert_eq!(edit(query), vec![(Politeness::Polite, said.text.clone())]);
            assert!(edit(respelled).is_empty());
            if app.search(query).is_empty() {
                continue;
            }
            assert_eq!(open.text("search-count", "text"), said.text);
            let drawn = open.number("search-count", "height") > 0.0
                && open.number("search-count", "opacity") > 0.0;
            assert_eq!(drawn, leaves_out, "{query}");
        }
        assert!(edit("").is_empty());
    }

    /// Only moving to a different answer speaks its name and localized page.
    fn search_speaks_each_answer_chosen_with_the_arrows() {
        let open = open();
        let app = open.app();
        let hits = app.search("shortcut");
        assert!(hits.len() >= 2);
        assert!(open.root.set_text("search", "text", "shortcut"));
        support::settle();
        for (key, index) in [(KEY_DOWN, 0), (KEY_DOWN, 1), (KEY_UP, 0)] {
            shim::record_announcements(true);
            let pressed = open.root.press_key("search", key, 0, "");
            support::settle();
            let heard = shim::take_announcements();
            shim::record_announcements(false);
            assert!(pressed);
            let hit = &hits[index];
            let page = navigation_result_label(&app.localizer(), hit.section);
            assert_eq!(heard, vec![(Politeness::Polite, format!("{}. {page}", hit.label))]);
        }
    }

    fn search_return_focuses_the_visible_control_in_settings_and_rules() {
        // The gap size takes the focus only while the gaps are on.
        let open = OpenWindow::builder()
            .edit(|model| model.general.window_margins = true)
            .open();
        assert!(open.root.set_text("preferences", "height", "420"));
        for (query, anchor, control, view) in [
            ("margin", "tiling.outer-margins", "settings-row-tiling.outer-margins", "settings-scroller"),
            ("gap size", "tiling.gap", "settings-row-tiling.gap-field", "settings-scroller"),
            ("float small windows", "window-rules.small-windows", "rules-small-windows-switch", "rules-view"),
        ] {
            assert!(open.root.emit("search", "forceActiveFocus"));
            assert!(open.root.set_text("search", "text", query));
            support::settle();
            let index = open.app().search(query).iter().position(|hit| hit.anchor == anchor)
                .unwrap_or_else(|| panic!("missing result for {anchor}"));
            for _ in 0..=index {
                assert!(open.root.press_key("search", KEY_DOWN, 0, ""));
            }
            open.root.press_key("search", KEY_RETURN, 0, "");
            support::settle();
            assert_eq!(open.text("search-popup", "visible"), "false");
            assert_eq!(open.text(control, "activeFocus"), "true", "{anchor}");
            // A page that has just opened finishes its layout first.
            let place = |name: &str| open.root.item_rect(name).expect("a drawn item");
            let shown = support::until(|| {
                let ([_, y, _, height], [_, top, _, room]) = (place(control), place(view));
                y >= top && y + height <= top + room
            });
            assert!(shown, "{anchor}: {:?} in {:?}", place(control), place(view));
        }
    }

    /// The search field sits at the top of the sidebar, before its sections, with no label of its
    /// own and the shortcut drawn inside it; what is typed floats its answers in a popup under
    /// the field.
    fn the_search_field_tops_the_sidebar_and_its_answers_float_in_a_popup() {
        let open = open();
        let number =
            |object: &str, property: &str| -> f64 { open.text(object, property).parse().unwrap() };
        // The field's home and the list of sections are both rows of the sidebar's column.
        assert!(
            number("search-home", "y") + number("search-home", "height")
                <= number("sections", "y") + 0.5,
            "the search field is not above the sections"
        );
        assert!(
            number("search-home", "x") + number("search-home", "width")
                <= number("sidebar", "width") + 0.5,
            "the search field reaches out of the sidebar"
        );
        assert!(
            open.root.type_of("search-label").is_none(),
            "the field still has a label above it"
        );
        assert!(open.root.type_of("search-bar").is_none());
        assert_eq!(open.text("search-hint", "text"), "Ctrl K");
        assert_eq!(
            open.root.accessible_name("search").as_deref(),
            Some(open.state.text("ui-nav-search-label").as_str())
        );
        assert_eq!(open.text("search-popup", "visible"), "false");

        // What is typed lists its answers and their count in the popup, and the sidebar keeps
        // every section in view.
        let sections = open.state.pages().len();
        assert!(open.root.set_text("search", "text", "shortcut"));
        support::settle();
        assert_eq!(open.text("search-popup", "visible"), "true");
        assert_eq!(open.text("search-hint", "visible"), "true");
        assert_eq!(open.text("search-results", "visible"), "true");
        assert_eq!(open.text("no-results", "visible"), "false");
        assert_eq!(open.text("search-count", "visible"), "true");
        assert!(!open.text("search-count", "text").is_empty());
        assert!(
            open.root
                .type_of(&format!("section-{}", sections - 1))
                .is_some(),
            "the search took the sections out of the sidebar"
        );

        // The arrows move over the answers and Enter opens the one they stopped on.
        let hits = open.app().search("shortcut");
        assert!(hits.len() >= 2, "{} answers for \"shortcut\"", hits.len());
        assert!(open.root.press_key("search", KEY_DOWN, 0, ""));
        assert!(open.root.press_key("search", KEY_DOWN, 0, ""));
        support::settle();
        assert_eq!(open.text("search-result-0", "highlighted"), "false");
        assert_eq!(open.text("search-result-1", "highlighted"), "true");
        assert!(open.root.press_key("search", KEY_UP, 0, ""));
        support::settle();
        assert_eq!(open.text("search-result-0", "highlighted"), "true");
        assert!(open.root.press_key("search", KEY_DOWN, 0, ""));
        // A text field emits `accepted` on Enter and ignores the event, so its answer is not
        // the proof: the section that opens is.
        open.root.press_key("search", KEY_RETURN, 0, "");
        support::settle();
        assert_eq!(
            open.text("preferences", "section"),
            hits[1].page.to_string()
        );
        // Opening a result closes the popup and empties the field.
        assert_eq!(open.text("search-popup", "visible"), "false");
        assert_eq!(open.text("search", "text"), "");

        assert!(open.root.set_text("search", "text", "zzzzqqqq"));
        support::settle();
        assert_eq!(open.text("search-popup", "visible"), "true");
        assert_eq!(open.text("no-results", "visible"), "true");
        assert_eq!(open.text("search-results", "visible"), "false");
        assert!(
            open.root
                .type_of(&format!("section-{}", sections - 1))
                .is_some(),
            "no answer took the sections out of the sidebar"
        );

        // Escape in the field clears it and the popup closes.
        assert!(open.root.press_key("search", KEY_ESCAPE, 0, ""));
        support::settle();
        assert_eq!(open.text("search", "text"), "");
        assert_eq!(open.text("search-popup", "visible"), "false");
        assert_eq!(open.text("search-hint", "visible"), "true");
    }

    /// Ctrl+K takes the reader to the search field: the window's shortcut is Ctrl+K and its
    /// activation focuses the field. (The offscreen platform has no shortcut map to press the
    /// key through, so the activation is what the test fires; the key itself is the live
    /// Plasma smoke.)
    fn ctrl_k_focuses_the_search_field() {
        let open = open();
        assert_eq!(open.text("search-shortcut", "sequence"), "Ctrl+K");
        assert_eq!(open.text("search", "activeFocus"), "false");
        assert!(open.root.emit("search-shortcut", "activated"));
        support::settle();
        assert_eq!(open.text("search", "activeFocus"), "true");
    }

    /// Typing the same character four times in a search field of the window keeps the keyboard
    /// focus in it: the sidebar's field (which opens its popup as it fills) and the Areas page's
    /// search both stay `activeFocus` after every character.
    fn typing_in_a_search_field_keeps_its_focus() {
        let open = open();
        open.choose(tessera_ui::preferences::navigation::SectionId::Session);
        for field in ["search", "areas-search"] {
            assert!(open.root.emit(field, "forceActiveFocus"), "{field} takes focus");
            assert!(
                support::until(|| open.text(field, "activeFocus") == "true"),
                "{field} never took focus"
            );
            let mut typed = String::new();
            for _ in 0..4 {
                typed.push('z');
                assert!(open.root.set_text(field, "text", &typed));
                support::settle();
                assert_eq!(open.text(field, "text"), typed);
                assert_eq!(
                    open.text(field, "activeFocus"),
                    "true",
                    "focus left {field} after {typed:?}"
                );
            }
            assert!(open.root.set_text(field, "text", ""));
            support::settle();
        }
    }

    /// The sidebar is the list named `sections`; arrows move its current row and Enter or
    /// Space opens it, so a reader without a pointer reaches every section.
    fn the_sidebar_is_one_focus_stop_where_arrows_move_and_enter_or_space_open_a_section() {
        let first = open();
        assert_eq!(
            first.text("sections", "activeFocusOnTab"),
            "true",
            "the sidebar list is not a focus stop"
        );
        for position in 0..first.state.pages().len() {
            assert_eq!(
                first.text(&format!("section-{position}"), "activeFocusOnTab"),
                "false",
                "row {position} is a focus stop of its own: the sidebar has more than one"
            );
        }

        for (name, key) in [("Enter", KEY_RETURN), ("Space", KEY_SPACE)] {
            let open = open();
            // Two arrows, so the target is never the section the window opened on.
            assert!(open.root.press_key("sections", KEY_DOWN, 0, ""));
            assert!(open.root.press_key("sections", KEY_DOWN, 0, ""));
            support::settle();
            let current: usize = open.text("sections", "currentIndex").parse().unwrap();
            assert!(
                current > 0,
                "{name}: the arrow keys did not move the current row"
            );
            let previous = open.text("page-title", "text");
            assert!(open.root.press_key("sections", key, 0, ""));
            support::settle();
            let heading = open.state.pages()[current].title.clone();
            assert_eq!(
                open.text("page-title", "text"),
                heading,
                "{name} did not open the current row of the sidebar"
            );
            assert_ne!(heading, previous, "{name}: the page did not change");

            assert!(open.root.press_key("sections", KEY_UP, 0, ""));
            support::settle();
            let after: usize = open.text("sections", "currentIndex").parse().unwrap();
            assert_eq!(after, current - 1, "{name}: Up did not move the row up");
        }
    }
}
