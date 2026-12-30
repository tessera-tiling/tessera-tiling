// SPDX-License-Identifier: GPL-3.0-or-later
//! The rules the page lists: the rows of the two lists, the switch that turns a rule off, the
//! removal with its Undo, and why a refused change says so. Everything is read from the tree
//! `tessera_ui` declares and driven through the controls that carry it.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe, art_keys};
use tessera_ui::preferences::{OpenWindows, PreferencesChange, RuleSource};
use tessera_ui::{ChangeFailure, SectionId};
use tessera_ui_qt::platform::bridge;

/// What the failure band of the window says now.
fn band() -> String {
    bridge::app()
        .expect("the window has its controller")
        .feedback()
        .bands
        .first()
        .map(|band| band.text.clone())
        .unwrap_or_default()
}

use super::common::{Session, firefox_session, floating_model, opening, plain, rules_page_on};

crate::support::qt_tests! {
    /// An exception names its application by the readable name the system gives it, not by
    /// its id.
    fn an_exception_row_names_its_application_by_the_system_name() {
        let mut window = opening("org.gimp.GIMP", "gimp", Some("Caixa de ferramentas"));
        window.app_name = Some("Gimp".to_owned());
        let page = Session::with(&["org.gimp.GIMP"])
            .windows(OpenWindows::Listed(vec![window]))
            .open();
        assert_eq!(page.text("rules-exceptions-app-0", "text"), "Gimp");
    }

    /// An exception row draws its application on an icon tile, says its condition after one
    /// separator dot, and its bin is the secondary text colour, not the red of the theme.
    fn an_exception_row_has_a_tile_one_separator_and_a_neutral_bin() {
        let page = Session::with(&["org.mozilla.firefox"]).open();
        assert_eq!(page.text("rules-exceptions-tile-0", "visible"), "true");
        let tile_width: f64 = page.text("rules-exceptions-tile-0", "width").parse().unwrap();
        let icon_width: f64 = page.text("rules-exceptions-icon-0", "width").parse().unwrap();
        assert!(tile_width > icon_width, "the icon has a visible tile around it");
        assert_ne!(page.text("rules-exceptions-tile-0", "color"), "#00000000");
        let said = page.text("rules-exceptions-text-0", "text");
        assert!(!said.contains("· ·"), "no loose dots: {said}");
        assert_eq!(
            page.text("rules-exceptions-remove-0", "inkColor"),
            page.text("rules-exceptions-text-0", "color"),
            "the bin takes the secondary text colour"
        );
    }

    /// The area rule handle uses the symbol the core declared; edge buttons remain dimmed.
    fn the_area_rule_handle_uses_the_core_symbol_and_edge_buttons_are_dimmed() {
        let page = Session::with(&[])
            .assigned(&[("a", 0), ("b", 1)])
            .open();
        let grip = page.painted_symbol("rules-areas-grip-0");
        assert!(art_keys(&page.data(), "symbol", "grip").contains(&grip));
        // The core dims the edge buttons in the picture it paints for them.
        for (edge, inner) in [
            ("rules-areas-move-earlier-0", "rules-areas-move-earlier-1"),
            ("rules-areas-move-later-1", "rules-areas-move-later-0"),
        ] {
            assert_eq!(page.text(edge, "enabled"), "false");
            assert_eq!(page.text(inner, "enabled"), "true");
            assert_ne!(
                page.symbol(edge, "icon.source").1.rgba,
                page.symbol(inner, "icon.source").1.rgba,
                "{edge} is painted like {inner}"
            );
        }
    }

    /// The handle is drawn in an icon theme without the Breeze handle too: a name Qt cannot
    /// resolve leaves an invalid, blank icon where the reader looks for the handle.
    fn the_area_rule_handle_draws_its_icon() {
        let page = Session::with(&[]).assigned(&[("a", 0), ("b", 1)]).open();
        for index in 0..2 {
            let grip = format!("rules-areas-grip-{index}");
            let key = page.painted_symbol(&grip);
            assert!(art_keys(&page.data(), "symbol", "grip").contains(&key), "{grip}");
        }
    }

    /// The place, the application and the effect of a rule take the weight of their nodes.
    fn a_rule_row_draws_the_weight_of_its_nodes() {
        let page = Session::with(&[]).assigned(&[("a", 0), ("b", 1)]).open();
        for (object, node) in [
            ("rules-areas-place-0", "/grip/place"),
            ("rules-areas-app-0", "/words/when/app"),
            ("rules-areas-effect-0-text", "/words/effect"),
        ] {
            let declared = page.node(node).expect("the row has the node")["weight"].to_string();
            assert_ne!(declared, "400", "{object}: the core gives the node a weight of its own");
            assert_eq!(page.text(object, "font.weight"), declared, "{object}");
        }
    }

    /// New rule draws the symbol of its node.
    fn the_new_rule_button_draws_the_symbol_of_its_node() {
        let page = Session::with(&[]).open();
        let key = page.symbol("rules-new", "icon.source").0;
        let node = page.text("rules-new", "nodeId");
        assert!(art_keys(&page.data(), "id", &node).contains(&key));
    }

    /// The fields of the rule editor show their titles beside them: the tree's words name each
    /// field for everyone, not only as the placeholder that goes when the reader types in it.
    fn the_editor_fields_keep_their_titles_beside_them() {
        let page = Session::with(&["org.mozilla.firefox"]).open();
        page.click("rules-new");
        assert!(page.visible("rules-editor"), "the editor opens");
        // The title field is there once the rule means its window by its title.
        page.set("rules-match-contains", "checked", "true");
        for (field, label, node) in [
            ("rules-app", "rules-app-label", "/when/app/entry"),
            ("rules-title", "rules-title-label", "/when/title/entry"),
        ] {
            let title = page.node_text(node);
            assert!(!title.is_empty(), "{field}: the node says what it is");
            assert_eq!(page.text(label, "text"), title);
            assert_eq!(page.text(label, "visible"), "true", "{field}");

            // The reader types: the title stays beside the field.
            page.set(field, "text", "typed in");
            assert_eq!(
                page.text(label, "visible"),
                "true",
                "{field}: the title vanishes when the field holds letters"
            );
            assert_eq!(page.text(label, "text"), title);
            assert_eq!(
                page.text(field, "placeholderText"),
                "",
                "{field}: the title is drawn, not only a placeholder"
            );
            assert_eq!(page.text(field, "text"), "typed in");
        }
    }

    fn the_rules_page_lists_the_rules_of_the_state_and_names_the_empty_list() {
        let page = Session::with(&[]).open();
        assert_eq!(
            page.node_text("/exceptions/heading"),
            page.state.text("ui-rules-exceptions-title"),
            "the list is named"
        );
        let (title, hint) = page.rules().exceptions_empty_text();
        assert_eq!(page.node_text("/exceptions/list/empty/title"), plain(&title));
        assert_eq!(
            page.node_text("/exceptions/list/empty/hint"),
            plain(&hint),
            "the empty list says what goes in it"
        );
        assert_eq!(
            page.node_text("/exceptions/list/empty/action"),
            page.state.text("ui-rules-empty-action"),
            "and offers the rule to add"
        );
    }

    /// The focus goes to the rule that takes the place, never to its button "Remove": a second
    /// Enter would remove that rule too.
    fn a_removed_rule_hands_the_focus_to_the_row_that_takes_its_place() {
        for list in ["exceptions", "areas"] {
            let page = Session::with(&["a.A", "b.B", "c.C"])
                .assigned(&[("d.D", 0), ("e.E", 1), ("f.F", 2)])
                .open();
            // The middle rule, the last one, then the only one that is left.
            for (removed, next) in [(1, Some(1)), (1, Some(0)), (0, None)] {
                let button = format!("rules-{list}-remove-{removed}");
                assert!(page.root.emit(&button, "forceActiveFocus"), "no {button}");
                assert!(support::until(|| page.text(&button, "activeFocus") == "true"));
                page.click(&button);
                support::settle();
                support::settle();
                let target = next.map_or("rules-new".to_owned(), |at| format!("rules-{list}-row-{at}"));
                let holder = ["row", "remove", "edit"]
                    .iter()
                    .flat_map(|part| (0..3).map(move |at| format!("rules-{list}-{part}-{at}")))
                    .chain(["rules-new".to_owned()])
                    .find(|name| page.exists(name) && page.text(name, "activeFocus") == "true");
                assert_eq!(holder, Some(target), "after {button}");
            }
        }
    }

    fn the_undo_button_follows_the_state_of_the_removals() {
        let page = Session::with(&["org.mozilla.firefox"]).open();
        assert!(
            !page.exists("rules-undo"),
            "nothing to undo on opening"
        );
        page.click("rules-exceptions-remove-0");
        assert_eq!(
            plain(&page.text("toast-message", "text")),
            page.state.text("ui-rules-removed"),
            "the removal is announced"
        );
        assert_eq!(
            plain(&page.text("rules-undo", "text")),
            page.state.text("ui-rules-undo"),
            "with the Undo"
        );
        page.click("rules-undo");
        assert_eq!(page.rule_rows().len(), 1, "the rule is back");
    }

    fn a_refused_removal_keeps_the_rule_and_offers_no_undo() {
        let page = Session::with(&["org.mozilla.firefox"])
            .refusing("no changes today")
            .open();
        page.click("rules-exceptions-remove-0");
        assert_eq!(page.rule_rows().len(), 1, "the rule stays");
        assert!(!page.exists("rules-undo"), "no Undo for a removal that did not happen");
    }

    fn the_rule_switch_turns_a_rule_off_and_on_and_dims_its_card() {
        let page = Session::with(&["org.mozilla.firefox"]).open();
        assert_eq!(page.text("rules-exceptions-enabled-0", "checked"), "true");
        page.set("rules-exceptions-enabled-0", "checked", "false");
        assert_eq!(
            page.sent(),
            [PreferencesChange::SetRuleEnabled {
                source: RuleSource::Floating { index: 0 },
                enabled: false,
            }]
        );
        assert_eq!(page.text("rules-exceptions-enabled-0", "checked"), "false");
        assert_eq!(
            page.text("rules-exceptions-row-0", "opacity"),
            "0.6",
            "its row is dimmed"
        );
        page.set("rules-exceptions-enabled-0", "checked", "true");
        assert_eq!(
            page.sent().last(),
            Some(&PreferencesChange::SetRuleEnabled {
                source: RuleSource::Floating { index: 0 },
                enabled: true,
            })
        );
        assert_eq!(page.text("rules-exceptions-row-0", "opacity"), "1");
    }

    fn a_refused_rule_switch_goes_back_and_says_why() {
        let page = Session::with(&["org.mozilla.firefox"])
            .refusing("read only")
            .open();
        page.set("rules-exceptions-enabled-0", "checked", "false");
        assert_eq!(
            page.text("rules-exceptions-enabled-0", "checked"),
            "true",
            "the switch goes back to the state"
        );
    }

    fn a_refused_undo_says_why_and_keeps_the_undo() {
        let page = Session::with(&["org.mozilla.firefox"])
            .refusing_after(1, "no undo today")
            .open();
        page.click("rules-exceptions-remove-0");
        assert_eq!(page.rule_rows().len(), 0);
        page.click("rules-undo");
        assert_eq!(page.rule_rows().len(), 0, "the rule stays removed");
        // The refusal is the window's to say: the core's failure band names the session's reason.
        assert!(
            support::until(|| band().contains("no undo today")),
            "the band says why: {}",
            band()
        );
    }

    fn the_remove_buttons_are_named_by_their_rule_in_every_language() {
        for locale in ["en", "pt-BR", "de"] {
            let page = Session::with(&["org.mozilla.firefox"]).locale(locale).open();
            let rules = page.rules();
            let app = rules.app_display_name(&rules.rows()[0].app);
            // The button shows the short label; a reader hears the sentence naming the rule.
            let text = page.text("rules-exceptions-remove-0", "text");
            assert_eq!(text, page.state.text("ui-rules-remove"), "{locale}");
            let name = page
                .root
                .accessible_name("rules-exceptions-remove-0")
                .expect("the button has a name");
            assert!(
                name.contains(&app),
                "the button names its rule ({app}) in {locale}: {name}"
            );
        }
    }

    /// The refusal stays in the window's band while the editor of a rule is open (the core keeps
    /// it until its control is saved), and a later accepted save of that control clears it.
    fn the_failure_band_keeps_a_refusal_until_its_control_is_saved() {
        let open = OpenWindow::builder()
            .model(floating_model(&["org.mozilla.firefox"]))
            .judge(|_, before| {
                if before == 0 {
                    Err(ChangeFailure::Rejected("read only".to_owned()))
                } else {
                    Ok(())
                }
            })
            .open();
        open.show(SectionId::Rules);
        let switch = "rules-exceptions-enabled-0";
        assert!(open.root.set_text(switch, "checked", "false"));
        assert!(
            support::until(|| open.text("feedback", "text").contains("read only")),
            "the band says the refusal: {}",
            open.text("feedback", "text")
        );
        open.click("rules-new", "the page offers a new rule");
        assert_eq!(open.text("rules-editor", "visible"), "true", "the editor opens");
        assert!(
            open.text("feedback", "text").contains("read only"),
            "opening the editor saves nothing: the refusal stays"
        );
        open.click("rules-cancel", "the editor offers Cancel");
        assert!(open.root.set_text(switch, "checked", "false"));
        assert!(
            support::until(|| open.text("feedback", "text").is_empty()),
            "an accepted save of the control clears the refusal: {}",
            open.text("feedback", "text")
        );
    }

    fn a_saved_rule_clears_the_list_refusal() {
        let page = Session::with(&["org.mozilla.firefox"])
            .refusing_first(1, "read only")
            .open();
        page.set("rules-exceptions-enabled-0", "checked", "false");
        page.click("rules-new");
        page.set("rules-app", "text", "org.gnome.Terminal");
        page.set("rules-float", "checked", "true");
        page.click("rules-save");
        assert!(!page.visible("rules-editor"), "the rule was saved");
        assert_eq!(page.rule_rows().len(), 2, "the new rule is listed");
    }

    fn the_editor_offers_the_three_choices_for_the_chosen_window() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        for key in ["app", "contains", "exact"] {
            assert!(
                page.node(&format!("/when/match/option:{key}")).is_some(),
                "{key} is offered"
            );
        }
        assert_eq!(
            plain(&page.node_text("/when/match")),
            page.state.text("ui-rule-editor-match-label")
        );
    }

    fn the_preview_lists_the_titles_of_the_windows_the_rule_reaches() {
        let page = super::common::firefox_session(&["org.mozilla.firefox"]).open();
        page.click("rules-new");
        page.set("rules-app", "text", "org.mozilla.firefox");
        let windows = ["0", "1", "2"]
            .iter()
            .filter_map(|place| page.node(&format!("/reach/window:{place}")))
            .count();
        assert_eq!(windows, 2, "the two Firefox windows are named");
    }

    fn the_apply_checkbox_sends_the_rule_to_the_open_windows() {
        let (page, _services) = rules_page_on(
            floating_model(&["org.mozilla.firefox"]),
            OpenWindows::Listed(vec![opening(
                "org.mozilla.firefox",
                "navigator",
                Some("Docs"),
            )]),
        );
        page.click("rules-new");
        page.set("rules-app", "text", "org.mozilla.firefox");
        page.set("rules-float", "checked", "true");
        assert_eq!(page.text("rules-apply-existing", "enabled"), "true");
        page.set("rules-apply-existing", "checked", "true");
        page.click("rules-save");
        assert!(
            page.sent().iter().any(|change| matches!(
                change,
                PreferencesChange::ApplyRuleToOpenWindows { .. }
            )),
            "the rule is asked for the windows open now: {:?}",
            page.sent()
        );
    }

    fn removing_or_undoing_a_rule_closes_an_editor_that_named_another_position() {
        let page = firefox_session(&[
            "org.gnome.Calculator",
            "org.mozilla.firefox",
            "org.example.Third",
        ])
        .open();
        page.click("rules-exceptions-edit-1");
        assert!(page.visible("rules-editor"), "the editor opens");
        page.click("rules-exceptions-remove-0");
        assert!(
            !page.visible("rules-editor"),
            "the list moved under the editor: it closes instead of saving over another rule"
        );
        assert!(
            !page
                .sent()
                .iter()
                .any(|change| matches!(change, PreferencesChange::ReplaceRule { .. })),
            "nothing was replaced"
        );

        page.click("rules-exceptions-edit-0");
        assert!(page.visible("rules-editor"), "the editor opens again");
        page.click("rules-undo");
        assert!(!page.visible("rules-editor"), "an undo moves the list too");
        assert!(
            !page
                .sent()
                .iter()
                .any(|change| matches!(change, PreferencesChange::ReplaceRule { .. })),
            "undo did not replace another rule"
        );
    }

    fn a_refused_removal_leaves_the_editor_open() {
        let page = firefox_session(&["org.gnome.Calculator", "org.mozilla.firefox"])
            .refusing("the session said no")
            .open();
        page.click("rules-exceptions-edit-1");
        page.click("rules-exceptions-remove-0");
        assert!(page.visible("rules-editor"), "the list did not move");
    }

    fn a_refused_undo_leaves_the_editor_open() {
        let page = firefox_session(&["org.gnome.Calculator", "org.mozilla.firefox"])
            .refusing_after(1, "no undo today")
            .open();
        page.click("rules-exceptions-remove-0");
        page.click("rules-exceptions-edit-0");
        page.click("rules-undo");
        assert!(page.visible("rules-editor"), "the list did not move");
    }
}
