// SPDX-License-Identifier: GPL-3.0-or-later
//! The Rules page `tessera_ui` declares, drawn by `qml/RulesPagePanel.qml`: the button that adds
//! a rule, the test of a window against the rules, the two lists of rules and the default for
//! the windows no rule names. What the page draws is what its tree says: these tests read the
//! tree the `RulesController` hands to QML and the controls that carry it.

use crate::support;
use crate::support::fixtures::{
    ALT, KEY_DOWN, KEY_UP, OpenWindow, Probe, QmlProbe, keep_both_schemes, logged_on_stderr,
};
use tessera_ui::preferences::{OpenWindows, PreferencesChange, RuleCondition, RuleEffect};
use tessera_ui_qt::platform::bridge;

use super::common::{Session, firefox_session, opening, plain};

/// The first button node called `name` in the model the page draws, if any.
fn find_node(value: &serde_json::Value, name: &str, kind: &str) -> Option<serde_json::Value> {
    fn walk(node: &serde_json::Value, name: &str, kind: &str) -> Option<serde_json::Value> {
        if node.get("name").and_then(|name| name.as_str()) == Some(name)
            && node.get("kind").and_then(|kind| kind.as_str()) == Some(kind)
        {
            return Some(node.clone());
        }
        node.get("children")?
            .as_array()?
            .iter()
            .find_map(|child| walk(child, name, kind))
    }
    // The data the controller hands over wraps the tree and the dialog: the walk starts at both.
    walk(value, name, kind)
        .or_else(|| value.get("tree").and_then(|tree| walk(tree, name, kind)))
        .or_else(|| {
            value
                .get("dialog")
                .and_then(|dialog| walk(dialog, name, kind))
        })
}

crate::support::qt_tests! {
    fn rapid_move_native_conformance() {
        use std::rc::Rc;
        use tessera_ui::SectionId;
        use tessera_ui_test_support::conformance::rapid_moves::{self, HoldFirst, LAYOUTS, MoveInput, RULES};

        for section in [SectionId::Rules, SectionId::Layouts] {
            for input in [MoveInput::Key, MoveInput::Button] {
                let hold = Rc::new(HoldFirst::default());
                let session = Rc::clone(&hold);
                let window = OpenWindow::builder()
                    .model(rapid_moves::model())
                    .judge(move |_, _| { session.before_answer(); Ok(()) })
                    .follow(rapid_moves::advance)
                    .open();
                window.show(section);
                let root = window.root;
                hold.press_twice(move || {
                    assert!(match (section, input) {
                        (SectionId::Rules, MoveInput::Key) => {
                            let button = "rules-areas-move-later-0";
                            let space = crate::support::fixtures::KEY_SPACE;
                            for _ in 0..36 {
                                if root.text_of(button, "activeFocus").as_deref() == Some("true") { break; }
                                root.press_key("", crate::support::fixtures::KEY_TAB, 0, "");
                            }
                            assert_eq!(root.text_of(button, "activeFocus").as_deref(), Some("true"));
                            root.type_key(space, 0, " ")
                        },
                        (SectionId::Rules, MoveInput::Button) => root.emit("rules-areas-move-later-0", "clicked"),
                        (SectionId::Layouts, MoveInput::Key) => root.press_key(&format!("layout-card-{}", LAYOUTS[0].key()), KEY_DOWN, ALT, ""),
                        (SectionId::Layouts, MoveInput::Button) => root.emit_int("layout-move", "activated", 0),
                        _ => unreachable!(),
                    });
                });
                support::settle();
                let (order, focused) = if section == SectionId::Rules {
                    let order = std::array::from_fn(|rank| {
                        let name = root.accessible_name(&format!("rules-areas-row-{rank}")).expect("drawn row name").to_ascii_lowercase();
                        RULES.iter().position(|rule| name.contains(&rule.rsplit('.').next().unwrap().to_ascii_lowercase())).unwrap_or_else(|| panic!("unexpected rule row {name:?}"))
                    });
                    (order, window.text("rules-areas-row-2", "activeFocus") == "true")
                } else {
                    let mut order = [0, 1, 2];
                    order.sort_by(|a, b| {
                        let y = |i: usize| window.number(&format!("layout-card-{}", LAYOUTS[i].key()), "y");
                        y(*a).total_cmp(&y(*b))
                    });
                    (order, window.text(&format!("layout-card-{}", LAYOUTS[0].key()), "activeFocus") == "true")
                };
                rapid_moves::assert_native_move(section, input, &window.sent.borrow(), order, focused);
            }
        }
    }

    fn the_page_has_one_list_per_kind_of_rule() {
        let page = Session::with(&["org.mozilla.firefox"])
            .assigned(&[("org.gnome.Terminal", 1)])
            .open();
        assert_eq!(
            page.node_text("/areas/heading"),
            page.state.text("ui-rules-area-title")
        );
        assert_eq!(
            page.node_text("/exceptions/heading"),
            page.state.text("ui-rules-exceptions-title")
        );
        let rules = page.rules();
        assert_eq!(rules.area_rows().len(), 1);
        assert_eq!(rules.exception_rows().len(), 1);
        let rows = rules.rows();
        assert!(!rows.is_empty());
        // Each row is named by its sentence, marked when the rule is off.
        let shown: Vec<String> = page
            .rule_rows()
            .iter()
            .map(|(list, key)| {
                let suffix = format!("/{list}/list/row:{key}");
                let node = page.node(&suffix).unwrap();
                plain(node["accessibleName"].as_str().unwrap_or_default())
            })
            .collect();
        assert_eq!(shown.len(), rows.len());
        // Each row says what its rule is (`row_label`), the tree's own words.
        for text in &shown {
            assert!(
                rows.iter().any(|row| plain(text) == page.rules().row_label(row)),
                "{text:?} is what the tree says of a rule"
            );
        }
    }

    fn choosing_a_window_shows_its_verdict() {
        let none = Session::with(&["org.mozilla.firefox"]).open();
        assert!(
            none.node("/test/verdict").is_none(),
            "no window to test, no verdict"
        );

        let page = firefox_session(&["org.mozilla.firefox"]).open();
        let (windows, chosen) = page.options("/test/window");
        assert_eq!(
            plain(page.node("/test/window").expect("no node /test/window")["accessibleName"].as_str().unwrap_or_default()),
            page.state.text("ui-rules-test-label")
        );
        assert_eq!(chosen, Some(0), "the first open window is tested on opening");
        assert!(page.node("/test/verdict").is_some());
        let verdict = page.node("/test/verdict").expect("no verdict node");
        let level_color = verdict["levelColor"].as_str().unwrap_or_default();
        assert_eq!(level_color, "success", "the core gives this verdict its semantic role");
        page.assert_verdict_glyph();
        let rules = page.rules();
        assert!(!rules.open_window_choices().is_empty());
        // The verdict says what the rules do to the window, and why.
        let what = page.node_text("/test/verdict/lines/line:0/what");
        assert!(
            [page.state.text("ui-rules-verdict-float"), page.state.text("ui-rules-verdict-tile")]
                .contains(&plain(&what)),
            "the first line says what happens: {what}"
        );
        assert!(
            !page.node_text("/test/verdict/lines/line:0/why").is_empty(),
            "and why"
        );
        assert!(
            page.node("/test/verdict/lines/line:1").is_some(),
            "the second line says where the window opens"
        );
        assert!(windows.len() >= 3, "the open windows are offered");
    }

    fn the_exceptions_hint_names_todays_exception() {
        let page = Session::with(&["org.mozilla.firefox"]).open();
        let rules = page.rules();
        let hint = page.node_text("/exceptions/hint");
        assert!(
            hint.contains(&rules.effect_label(RuleEffect::Float)),
            "the note says what the exception does today: {hint}"
        );
        assert!(!hint.is_empty(), "the note says what goes in the list");
    }

    /// In the compact window the buttons of a rule go under its sentence, starting at the left:
    /// the order, the switch, the editor.
    fn the_rule_buttons_start_at_the_left_in_the_compact_window() {
        let probe = QmlProbe::write_file("RulesCompact.qml", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/RulesCompact.qml")));
        let page = Session::with(&[])
            .assigned(&[("org.gnome.Terminal", 1)])
            .open_at(&probe.url);
        let x = |object| page.number(object, "x");
        assert!(
            x("rules-areas-move-earlier-0") < x("rules-areas-move-later-0")
                && x("rules-areas-move-later-0") < x("rules-areas-enabled-0")
                && x("rules-areas-enabled-0") < x("rules-areas-edit-0"),
            "the order, the switch, then the editor"
        );
        assert!(
            x("rules-areas-move-earlier-0") < page.number("rules-page", "width") / 2.0,
            "the buttons start at the left"
        );
        // The buttons stand in their own object, so their `y` is read in it: the stacked row is
        // as tall as the sentence and the buttons together, side by side it is the taller one.
        assert!(
            page.number("rules-areas-line-0", "height")
                >= page.number("rules-areas-row-0", "height") + page.number("rules-areas-edit-0", "height"),
            "the buttons are under the sentence"
        );
    }

    /// The panel's own New rule button comes first, as wide as its text, before the tester.
    fn the_new_rule_button_comes_before_the_tester() {
        let probe = QmlProbe::write_file("RulesCompact.qml", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/RulesCompact.qml")));
        let page = Session::with(&[]).open_at(&probe.url);
        assert!(
            page.number("rules-new", "y") < page.number("rules-tester", "y"),
            "the New rule button is not before the tester"
        );
        assert_eq!(
            page.text("rules-new", "text"),
            page.state.text("ui-rules-new")
        );
        let prominent = find_node(&page.data(), "new", "Button")
            .and_then(|node| node.get("prominent").and_then(|prominent| prominent.as_bool()))
            .expect("the new-rule button carries the emphasis the core declares");
        assert_eq!(
            page.text("rules-new", "primary"),
            prominent.to_string(),
            "the new rule draws the emphasis the core declares"
        );
    }

    /// The New rule button takes default-button paint from the `prominent` role of the node.
    fn the_new_rule_button_draws_the_core_declared_emphasis() {
        let page = Session::with(&[]).open();
        let data = page.data();
        let prominent = find_node(&data, "new", "Button")
            .and_then(|node| node.get("prominent").and_then(|prominent| prominent.as_bool()))
            .expect("the new-rule button carries the emphasis the core declares");
        assert!(prominent, "the core marks the new-rule button prominent");
        assert_eq!(
            page.text("rules-new", "primary"),
            prominent.to_string(),
            "the new rule draws the emphasis the core declares"
        );
    }

    /// Without `prominent` the button is not the default.
    fn without_the_prominent_role_the_new_rule_button_draws_no_emphasis() {
        let page = Session::with(&[]).open();
        let mut data = page.data();
        fn unmark(node: &mut serde_json::Value) {
            if node.get("name").and_then(|name| name.as_str()) == Some("new")
                && let Some(object) = node.as_object_mut()
            {
                object.remove("prominent");
            }
            for child in node
                .get_mut("children")
                .and_then(|children| children.as_array_mut())
                .into_iter()
                .flatten()
            {
                unmark(child);
            }
        }
        unmark(&mut data["tree"]);
        page.set("rules-controller", "data", &data.to_string());
        assert_eq!(
            page.text("rules-new", "primary"),
            "false",
            "a tree without the role draws a plain button"
        );
    }

    /// Alt+Up and Alt+Down move the focused area rule: the core declares both sequences,
    /// the row binds them, and the move is what the reader does.
    fn alt_up_and_down_move_the_focused_area_rule() {
        let page = Session::with(&[])
            .assigned(&[("a", 0), ("b", 1), ("c", 2)])
            .open();
        let order = || {
            page.rules()
                .area_rows()
                .into_iter()
                .map(|row| row.app)
                .collect::<Vec<_>>()
        };
        assert_eq!(order(), ["a", "b", "c"]);
        assert!(
            page.root.press_key("rules-areas-row-1", KEY_UP, ALT, ""),
            "the second row takes Alt+Up"
        );
        assert!(
            support::until(|| page.sent().iter().any(|change| matches!(
                change,
                PreferencesChange::MoveWorkspaceAssignment { index: 1, to: 0 }
            ))),
            "Alt+Up moves the second rule earlier"
        );
        assert_eq!(order(), ["b", "a", "c"]);
        let heard = page.text("rules-announcement", "text");
        assert!(
            heard.contains('1') && heard.to_lowercase().contains('b'),
            "the move names the place it took: {heard}"
        );
        assert!(
            page.root.press_key("rules-areas-row-1", KEY_DOWN, ALT, ""),
            "the row takes Alt+Down"
        );
        assert!(
            support::until(|| page.sent().iter().any(|change| matches!(
                change,
                PreferencesChange::MoveWorkspaceAssignment { index: 1, to: 2 }
            ))),
            "Alt+Down moves the rule later"
        );
        assert_eq!(order(), ["b", "c", "a"]);
        let heard = page.text("rules-announcement", "text");
        assert!(
            heard.contains('3') && heard.to_lowercase().contains('a'),
            "and the move names the place it took: {heard}"
        );
        let asked = page.sent().len();
        for (row, key, reason) in [
            (0, KEY_UP, "Already the first rule."),
            (2, KEY_DOWN, "Already the last rule."),
        ] {
            let row = format!("rules-areas-row-{row}");
            assert!(page.root.press_key(&row, key, ALT, ""), "{row} takes the keys");
            assert_eq!(page.text("rules-announcement", "text"), reason);
        }
        assert_eq!(page.sent().len(), asked, "a rule at the edge stays");
        assert_eq!(order(), ["b", "c", "a"]);
    }

    /// The drop a pointer makes: the grip carries one rule onto another row and the drop of
    /// the drag is what reorders the list, the same move the keyboard makes, and it says
    /// where the rule landed.
    fn dragging_a_rule_onto_another_reorders_and_says_where_it_landed() {
        let probe = QmlProbe::write_file(
            "RulesDrag.qml",
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/qml/RulesDrag.qml"
            )),
        );
        let page = Session::with(&[])
            .assigned(&[("a", 0), ("b", 1), ("c", 2)])
            .open_at(&probe.url);
        let order = || {
            page.rules()
                .area_rows()
                .into_iter()
                .map(|row| row.app)
                .collect::<Vec<_>>()
        };
        let moves = || {
            page.sent()
                .iter()
                .filter_map(|change| match change {
                    PreferencesChange::MoveWorkspaceAssignment { index, to } => Some((*index, *to)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(
            page.root.invoke_text("dragRow", "2", 0),
            "the grip of rule 2 or the row 0 is not found"
        );
        support::settle();
        assert_eq!(
            moves(),
            [(2, 1), (1, 0)],
            "the drop moves the third rule up to the first place, one place at a time"
        );
        assert_eq!(order(), ["c", "a", "b"]);
        let heard = page.text("rules-announcement", "text");
        assert!(
            heard.contains('1') && heard.to_lowercase().contains('c'),
            "the drop names the place it took: {heard}"
        );
        assert!(
            page.root.invoke_text("dragRow", "0", 2),
            "the grip of rule 0 or the row 2 is not found"
        );
        support::settle();
        assert_eq!(
            moves(),
            [(2, 1), (1, 0), (0, 1), (1, 2)],
            "the drop moves the first rule down to the last place, one place at a time"
        );
        assert_eq!(order(), ["a", "b", "c"]);
        let heard = page.text("rules-announcement", "text");
        assert!(
            heard.contains('3') && heard.to_lowercase().contains('c'),
            "and the drop names the place it took: {heard}"
        );
    }

    /// A rule with two titles has two rows, so the place of a row is not the place of its rule.
    fn a_rule_dragged_above_a_rule_with_two_titles_moves_itself() {
        let probe = QmlProbe::write_file(
            "RulesDrag.qml",
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/qml/RulesDrag.qml"
            )),
        );
        let page = Session::with(&[])
            .assigned(&[("a", 0), ("b", 1), ("c", 2)])
            .first_area_titles(&["Docs", "Mail"])
            .open_at(&probe.url);
        assert_eq!(page.rules().area_rows().len(), 4, "one row for each title");
        assert!(
            page.root.invoke_text("dragRow", "2", 0),
            "the grip of the second rule or the first row is not found"
        );
        support::settle();
        let moves: Vec<_> = page
            .sent()
            .iter()
            .filter_map(|change| match change {
                PreferencesChange::MoveWorkspaceAssignment { index, to } => Some((*index, *to)),
                _ => None,
            })
            .collect();
        assert_eq!(moves, [(1, 0)], "only the second rule moves, to the top");
        let saved: Vec<_> = page
            .held
            .borrow()
            .workspace_assignment_rows
            .iter()
            .map(|rule| rule.id.clone())
            .collect();
        assert_eq!(saved, ["b", "a", "c"]);
    }

    /// The rows and the tester are built before the core has realized its drawn values, while
    /// `drawn` is still null: creating the panel and holding its rows through that logs no
    /// binding warning for the values the page has nothing of yet. (The Kirigami theme of the
    /// container logs its own font noise; the warning of a null read is what this fails on.)
    fn the_panel_is_created_without_a_binding_warning() {
        let ((_page, dropped), logged) = logged_on_stderr(|| {
            let probe = QmlProbe::write_file(
                "RulesPanelWarning.qml",
                include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/tests/qml/RulesPanelWarning.qml"
                )),
            );
            let page = Session::with(&["a", "b"])
                .assigned(&[("a", 0), ("b", 1)])
                .open_at(&probe.url);
            // A panic inside the capture loses its message to the redirected stderr.
            let dropped = page.root.invoke_text("dropDrawn", "", 0);
            support::settle();
            (page, dropped)
        });
        assert!(
            dropped,
            "the panel does not give its drawn node up"
        );
        assert!(
            !logged.contains("TypeError")
                && !logged.contains("of null")
                && !logged.contains("of undefined"),
            "the panel logged: {logged}"
        );
    }

    fn a_rule_row_is_drawn_in_parts() {
        let page = Session::with(&["org.mozilla.firefox"])
            .assigned(&[("org.gnome.Terminal", 1)])
            .open();
        let rules = page.rules();
        let rows = rules.rows();
        for (place, row) in rows.iter().enumerate() {
            let list = if rules.area_index(row).is_some() {
                "areas"
            } else {
                "exceptions"
            };
            let key = row_key(&rules, place);
            let row_node = page.node(&format!("/{list}/list/row:{key}")).unwrap();
            let label = plain(row_node["accessibleName"].as_str().unwrap_or_default());
            assert_eq!(
                label,
                rules.row_label(row),
                "the row carries the sentence of its rule"
            );
            assert!(
                page.node(&format!("/{list}/list/row:{key}/copy")).is_some(),
                "the row carries its copy"
            );
            assert!(
                page.node(&format!("/{list}/list/row:{key}/controls")).is_some(),
                "the row carries its controls"
            );
        }
    }

    fn a_rule_row_header_has_one_separator_a_readable_name_and_the_icon() {
        let page = Session::with(&["org.mozilla.firefox"])
            .assigned(&[("org.gnome.Terminal", 1)])
            .open();
        let rules = page.rules();
        let (mut areas, mut exceptions) = (0, 0);
        for row in rules.rows().iter() {
            let (list, at) = if rules.area_index(row).is_some() {
                ("areas", &mut areas)
            } else {
                ("exceptions", &mut exceptions)
            };
            let parts = rules.row_parts(row);
            let app = page.text(&format!("rules-{list}-app-{at}"), "text");
            let text = page.text(&format!("rules-{list}-text-{at}"), "text");
            assert_eq!(text.matches('\u{b7}').count(), 1, "one separator: {text:?}");
            assert_eq!(app, parts.app, "the readable name, in bold");
            assert_eq!(text, parts.condition, "the condition after it");
            // One symbolic tile glyph, as `.app-ic`.
            assert!(
                !page.text(&format!("rules-{list}-icon-{at}"), "source").is_empty(),
                "the row draws the glyph of its application ({})",
                row.app
            );
            *at += 1;
        }
        assert!(areas + exceptions > 0, "the page lists rules");
    }

    fn a_new_rule_editor_opens_under_the_tester_with_the_app_focused() {
        let page = Session::with(&[]).open();
        assert!(!page.exists("rules-editor") || !page.visible("rules-editor"), "no editor on opening");
        page.click("rules-new");
        assert!(page.visible("rules-editor"), "the editor opens");
        assert_eq!(
            page.text("rules-app", "text"),
            "",
            "a new rule names nothing yet"
        );
        assert_eq!(
            page.text("rules-app", "activeFocus"),
            "true",
            "the application field takes the focus"
        );
    }

    fn the_application_row_offers_a_field_a_window_box_and_a_click_pick() {
        let page = firefox_session(&["org.mozilla.firefox"]).open();
        page.click("rules-new");
        assert!(page.exists("rules-app"), "the application field");
        assert!(page.exists("rules-window-pick"), "the open windows");
        let (windows, _) = page.options("/when/app/windows");
        assert_eq!(windows.len(), 3, "one entry per open window");
    }

    fn the_match_choices_sit_in_one_row() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        for key in ["app", "contains", "exact"] {
            assert!(
                page.node(&format!("/when/match/option:{key}")).is_some(),
                "{key} is offered"
            );
        }
        assert_eq!(
            page.text("rules-match-app", "checked"),
            "true",
            "a new rule means every window of the application"
        );
    }

    fn the_area_combo_sits_beside_its_checkbox_and_is_off_until_ticked() {
        let page = Session::with(&[]).assigned(&[("org.gnome.Terminal", 1)]).open();
        page.click("rules-new");
        assert!(page.exists("rules-area"), "the area switch");
        assert!(page.exists("rules-area-choice"), "the area pop-up");
        assert_eq!(
            page.text("rules-area-choice", "enabled"),
            "false",
            "the choice is for a rule that names an area"
        );
        page.set("rules-area", "checked", "true");
        assert_eq!(
            page.text("rules-area-choice", "enabled"),
            "true",
            "ticking the switch offers the choice"
        );
    }

    fn the_reach_box_says_what_the_rule_reaches() {
        let page = firefox_session(&["org.mozilla.firefox"]).open();
        page.click("rules-new");
        page.set("rules-app", "text", "org.mozilla.firefox");
        let rules = page.rules();
        assert_eq!(
            page.node_text("/reach/count"),
            rules.preview_count_text(2),
            "the reach names how many windows the rule reaches"
        );
        let windows = ["0", "1", "2"]
            .iter()
            .filter_map(|place| page.node(&format!("/reach/window:{place}")))
            .count();
        assert_eq!(windows, 2, "one node per window the rule reaches");
    }

    fn the_editor_of_an_existing_rule_opens_under_its_row() {
        let page = Session::with(&["org.mozilla.firefox"]).open();
        let rules = page.rules();
        let rows = rules.rows();
        assert!(!rows.is_empty());
        page.click("rules-exceptions-edit-0");
        assert!(page.visible("rules-editor"), "the editor opens");
        assert_eq!(
            page.text("rules-app", "text"),
            rows[0].app,
            "the editor holds the rule it rewrites"
        );
    }

    fn a_reload_keeps_the_editor_under_its_row() {
        let page = Session::with(&["org.mozilla.firefox"]).open();
        page.click("rules-new");
        page.set("rules-app", "text", "org.gnome.Terminal");
        bridge::announce(bridge::Announcement::Refresh);
        support::settle();
        assert!(page.visible("rules-editor"), "the editor stays through a reload");
        assert_eq!(
            page.text("rules-app", "text"),
            "org.gnome.Terminal",
            "the draft is kept"
        );
    }

    fn translation_singleton_covers_every_semantic_name() {
        // The spacing names the tree declares are the ones the panel reads (`Ui.space`).
        let page = Session::with(&[]).open();
        let gaps: Vec<String> = {
            fn walk(node: &serde_json::Value, gaps: &mut Vec<String>) {
                if let Some(gap) = node["gap"].as_str() {
                    gaps.push(gap.to_owned());
                }
                for child in node["children"].as_array().into_iter().flatten() {
                    walk(child, gaps);
                }
            }
            let mut gaps = Vec::new();
            walk(&page.data()["tree"], &mut gaps);
            gaps
        };
        assert!(!gaps.is_empty(), "the page declares the gaps of its groups");
        assert!(
            gaps.iter().all(|gap| ["page", "section", "related", "tight", "head", "row", "listrowgap", "optioncolumn"].contains(&gap.as_str())),
            "every gap is one the translation table names: {gaps:?}"
        );
    }

    fn the_default_changes_the_pills_the_hint_the_verdict_and_the_note() {
        let page = Session::with(&["org.mozilla.firefox"])
            .windows(OpenWindows::Listed(vec![opening(
                "org.mozilla.firefox",
                "navigator",
                Some("Docs"),
            )]))
            .open();
        assert_eq!(
            page.text("rules-mode-tile", "checked"),
            "true",
            "the window tiles the applications no rule names"
        );
        let verdict = page.node_text("/test/verdict/lines/line:0/what");
        assert_eq!(
            verdict,
            page.state.text("ui-rules-verdict-float"),
            "a window of a floating rule floats"
        );
        page.set("rules-mode-float", "checked", "true");
        assert_eq!(
            page.text("rules-mode-float", "checked"),
            "true",
            "the default is the reader's choice"
        );
        assert_eq!(
            page.node_text("/test/verdict/lines/line:0/what"),
            page.state.text("ui-rules-verdict-tile"),
            "the verdict follows the default"
        );
        assert!(page.exists("rules-default-note"), "the page says what the default makes of the exceptions");
    }

    fn the_editor_is_one_step_and_save_is_off_until_an_effect_is_chosen() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        assert_eq!(
            page.text("rules-save", "enabled"),
            "false",
            "a rule that does nothing is not saved"
        );
        page.set("rules-float", "checked", "true");
        assert_eq!(
            page.text("rules-save", "enabled"),
            "false",
            "the rule still names no application"
        );
        page.set("rules-app", "text", "org.mozilla.firefox");
        assert_eq!(page.text("rules-save", "enabled"), "true");
    }

    fn the_editor_footer_is_one_line_and_names_what_is_missing() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        assert_eq!(
            page.text("rules-needs", "text"),
            page.state.text("ui-rule-editor-needs-app"),
            "the footer says what the rule is missing"
        );
        page.set("rules-app", "text", "org.mozilla.firefox");
        assert_eq!(
            page.text("rules-needs", "text"),
            "",
            "the footer names nothing once the rule can be saved"
        );
        page.set("rules-float", "checked", "false");
        assert_eq!(
            page.text("rules-needs", "text"),
            page.state.text("ui-rule-editor-needs-effect"),
            "and the effect is what it asks for next"
        );
    }

    fn a_save_failure_keeps_the_editor_open_with_the_fields() {
        let page = Session::with(&[])
            .refusing("no rules today")
            .open();
        page.click("rules-new");
        page.set("rules-app", "text", "org.mozilla.firefox");
        page.set("rules-float", "checked", "true");
        page.click("rules-save");
        assert!(page.visible("rules-editor"), "the editor stays open");
        assert_eq!(
            page.text("rules-app", "text"),
            "org.mozilla.firefox",
            "the fields stay as typed"
        );
        assert!(
            page.visible("rules-refusal") && page.text("rules-refusal", "text").contains("no rules today"),
            "the reason is said under the fields"
        );
    }

    fn without_areas_the_area_list_and_the_area_effect_are_gone() {
        let page = Session::with(&["org.mozilla.firefox"])
            .without_areas()
            .assigned(&[("org.gnome.Terminal", 1)])
            .open();
        assert!(
            page.node("/areas").is_none(),
            "no list of workspace rules without areas"
        );
        page.click("rules-new");
        assert!(
            !page.visible("rules-area"),
            "no effect that opens a window on an area"
        );
    }

    fn the_default_for_the_other_windows_is_a_radio_row_and_the_rules_follow_it() {
        let page = Session::with(&["org.mozilla.firefox"]).open();
        assert!(page.exists("rules-mode-tile") && page.exists("rules-mode-float"), "both options are there");
        assert_eq!(
            page.node_text("/others/card/mode"),
            page.state.text("ui-label-floating-is-blacklist"),
            "the group is named"
        );
        assert_eq!(
            page.node_text("/others/card/mode/option:tile/hint"),
            page.state.text("ui-rules-mode-tile-unlisted-hint")
        );
    }

    fn a_hand_written_expression_keeps_its_expression_and_the_editor_says_so() {
        let page = Session::with(&["org.mozilla.firefox"])
            .titled("^Doc.*s$")
            .open();
        let rules = page.rules();
        let rows = rules.rows();
        let place = rows
            .iter()
            .position(|row| matches!(row.condition, RuleCondition::Regex(_)));
        assert!(place.is_some(), "the rule is written by hand");
        let list = "exceptions";
        let key = row_key(&rules, place.unwrap());
        assert!(
            page.node(&format!("/{list}/list/row:{key}/copy/words/tag")).is_some(),
            "the row is marked as an expression"
        );
        page.click("rules-exceptions-edit-0");
        assert!(
            page.visible("rules-regex"),
            "the editor shows the expression and keeps it"
        );
        assert_eq!(
            super::fixed_font::family_of(&page.text("rules-regex-pattern", "font")),
            super::fixed_font::fixed_width_family(),
            "the hand-written expression is set in the fixed-width font"
        );
    }

    /// Red when a new result is only drawn: a reader with the focus on the list hears none of it.
    fn a_new_result_of_the_rule_tester_is_announced_once() {
        use tessera_ui_qt::platform::shim::{self, Politeness};

        let panel = "rules-verdict-panel";
        // The recorder keeps the first line of a text: what happens to the window.
        let result = |page: &super::common::Rules| {
            let name = page.root.accessible_name(panel).unwrap_or_default();
            name.lines().next().unwrap_or_default().to_owned()
        };
        shim::record_announcements(true);
        let page = firefox_session(&["org.mozilla.firefox"]).open();
        let opened = shim::take_announcements();
        let first = result(&page);
        let (windows, _) = page.options("/test/window");
        let terminal = windows.iter().position(|window| window.contains("Terminal")).unwrap();
        assert!(page.root.activate("rules-test", i32::try_from(terminal).unwrap()));
        support::settle();
        let picked = shim::take_announcements();
        let second = result(&page);
        bridge::announce(bridge::Announcement::Refresh);
        support::settle();
        let drawn_again = shim::take_announcements();
        shim::record_announcements(false);

        assert!(opened.is_empty(), "a page says nothing on opening: {opened:?}");
        assert_ne!(first, second, "the two windows have different results");
        assert_eq!(picked, vec![(Politeness::Polite, second.clone())]);
        assert_eq!(result(&page), second, "the page kept the picked window");
        assert!(drawn_again.is_empty(), "the same result is said again: {drawn_again:?}");
    }

    /// The rule that decides the verdict: the page draws the way from the window to the
    /// outcome over the lines, and its button opens that rule in the editor.
    fn the_rule_tester_chain_is_drawn_and_its_button_opens_the_rule() {
        let page = firefox_session(&["org.mozilla.firefox"]).open();
        let trail = "rules-verdict-trail";
        assert_eq!(page.text(trail, "visible"), "true");
        assert_eq!(
            plain(&page.text(trail, "text")),
            page.node_text("/test/verdict/lines/chain/trail")
        );
        let edit = "rules-verdict-edit-rule";
        assert_eq!(page.text(edit, "visible"), "true");
        assert_eq!(page.text(edit, "text"), page.state.text("ui-rules-verdict-edit"));
        keep_both_schemes(page.root, "rules-verdict-chain");
        page.click(edit);
        assert!(page.visible("rules-editor"), "the button opens the rule");

        let without = firefox_session(&[]).open();
        assert_eq!(
            without.text(trail, "visible"),
            "false",
            "no rule decides, so there is no way to show"
        );
    }

    /// The level changes neither the box nor the glyph: the box is accent-soft at every level
    /// and the core inks the glyph itself.
    fn a_failure_verdict_keeps_the_accent_soft_fill_and_the_ink_of_its_glyph() {
        let page = firefox_session(&["org.mozilla.firefox"]).open();
        let fill = page.text("rules-verdict-fill", "color");
        let mut data = page.data();
        fn fail(node: &mut serde_json::Value) {
            if node["id"].as_str().is_some_and(|id| id.ends_with("/test/verdict")) {
                node["levelColor"] = "danger".into();
            }
            for child in node["children"].as_array_mut().into_iter().flatten() {
                fail(child);
            }
        }
        fail(&mut data["tree"]);
        page.set("rules-controller", "data", &data.to_string());
        assert_eq!(page.node("/test/verdict").unwrap()["levelColor"], "danger");
        assert_eq!(page.text("rules-verdict-fill", "color"), fill);
        page.assert_verdict_glyph();
    }
}

/// The key the tree gives the rule row at `place`.
fn row_key(rules: &tessera_ui::preferences::RulesState, place: usize) -> String {
    let rows = rules.rows();
    let row = &rows[place];
    let source = row.source;
    let title = rows[..place]
        .iter()
        .filter(|other| other.source == source)
        .count();
    format!("{}#{title}", source.enabled_control_id())
}
