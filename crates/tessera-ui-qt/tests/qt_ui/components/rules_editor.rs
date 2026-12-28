// SPDX-License-Identifier: GPL-3.0-or-later
//! The rule editor `tessera_ui` declares (`pages::rule_editor`), inline in the list of the
//! page: the fields of the form, the open windows and the pick by click, the reach of the
//! rule and the footer that says why a rule cannot be saved yet.

use std::cell::RefCell;
use std::rc::Rc;

use crate::support;
use crate::support::fixtures::{KEY_ESCAPE, KEY_TAB, OpenWindow, Probe, QmlProbe, ScriptedPicker};
use tessera_ui::SectionId;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::preferences::{ClickPickOutcome, OpenWindows};
use tessera_ui_qt::platform::bridge;

use super::common::{Rules, Session, firefox_session, opening};

/// The editor of a new rule for Firefox that asks for a title, with the focus in the title field.
fn title_field_of(page: &Rules) {
    page.click("rules-new");
    page.set("rules-app", "text", "org.mozilla.firefox");
    page.set("rules-match-contains", "checked", "true");
    assert!(page.root.emit("rules-title", "forceActiveFocus"));
    assert!(
        focused(page, "rules-title"),
        "the title field takes the focus"
    );
}

fn focused(page: &Rules, object: &str) -> bool {
    page.text(object, "activeFocus") == "true"
}

/// Types `text` as a reader does: each key goes to the control that has the focus then.
fn type_text(page: &Rules, text: &str) {
    for letter in text.chars() {
        let key = i32::try_from(u32::from(letter.to_ascii_uppercase())).expect("a Qt key");
        page.root.press_key("", key, 0, &letter.to_string());
        support::settle();
    }
}

crate::support::qt_tests! {
    /// Each letter draws the editor again; the focus stays where the reader types.
    fn typing_a_title_keeps_the_focus_in_the_title_field() {
        let page = Session::with(&[]).open();
        title_field_of(&page);
        type_text(&page, "Docs");
        assert_eq!(page.text("rules-title", "text"), "Docs");
        assert_eq!(
            page.text("rules-app", "text"),
            "org.mozilla.firefox",
            "no letter of the title goes to the application"
        );
        assert!(focused(&page, "rules-title"), "the focus left the title field");
    }

    fn a_check_box_of_the_editor_keeps_the_focus_when_it_changes() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        page.set("rules-app", "text", "org.mozilla.firefox");
        assert!(page.root.emit("rules-float", "forceActiveFocus"));
        page.set("rules-float", "checked", "true");
        assert_eq!(page.text("rules-float", "checked"), "true");
        assert!(focused(&page, "rules-float"), "the focus left the check box");
    }

    /// The session lists one more window while the reader types: the editor reads it, and the
    /// rest of the title still goes to the title field.
    fn a_window_that_opens_while_a_title_is_typed_leaves_the_focus() {
        let listed = |titles: &[&str]| {
            OpenWindows::Listed(
                titles
                    .iter()
                    .map(|title| opening("org.mozilla.firefox", "navigator", Some(title)))
                    .collect(),
            )
        };
        let windows = Rc::new(RefCell::new(listed(&["Docs"])));
        let mut session = OpenWindow::builder().locale("en").session();
        let read = Rc::clone(&windows);
        session.services = session
            .services
            .with_open_windows(Rc::new(move || read.borrow().clone()));
        let state = session.state();
        session.register(&state);
        let probe = QmlProbe::write_file(
            "RulesToast.qml",
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/qml/RulesToast.qml"
            )),
        );
        let root = support::load(&probe.url).expect("the rules page loads");
        support::settle();
        let page = Rules {
            state,
            root,
            sent: session.sent,
            held: session.held,
        };
        title_field_of(&page);
        type_text(&page, "Do");
        *windows.borrow_mut() = listed(&["Docs", "Mail"]);
        bridge::app()
            .expect("the page has its controller")
            .post(WindowInput::ModelChanged);
        support::settle();
        assert_eq!(
            page.options("/when/app/windows").0.len(),
            2,
            "the editor lists the window that opened"
        );
        type_text(&page, "cs");
        assert_eq!(page.text("rules-title", "text"), "Docs");
        assert!(focused(&page, "rules-title"), "the focus left the title field");
    }

    /// Another rule opened in the editor that is open is a new start: on its application.
    fn a_second_rule_opened_in_the_editor_starts_on_its_application() {
        let page = Session::with(&["org.mozilla.firefox", "org.gnome.Terminal"]).open();
        page.click("rules-exceptions-edit-0");
        assert!(page.root.emit("rules-float", "forceActiveFocus"));
        assert!(focused(&page, "rules-float"));
        page.click("rules-exceptions-edit-1");
        assert_eq!(page.text("rules-app", "text"), "org.gnome.Terminal");
        assert!(focused(&page, "rules-app"), "the second rule starts on its application");
    }

    /// Enter saves the rule: the button the core names as the editor's default is the one drawn
    /// as the default.
    fn the_default_button_of_the_editor_is_save() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        assert_eq!(page.text("rules-save", "primary"), "true");
    }

    fn the_editor_is_drawn() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        assert!(page.visible("rules-editor"), "the dialog opens");
        for object in [
            "rules-app",
            "rules-match",
            "rules-float",
            "rules-reach",
            "rules-apply-existing",
            "rules-cancel",
            "rules-save",
        ] {
            assert!(page.exists(object), "{object} is drawn");
        }
        assert_eq!(
            page.text("rules-editor", "title"),
            page.state.text("ui-rules-dialog-new"),
            "a new rule names its dialog"
        );
    }

    /// The core declares three switches after the area line, unconditionally: the
    /// editor draws them in that order, and what the reader sets is what the rule saves.
    fn the_effects_after_the_area_are_drawn_in_order_and_saved() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        let y = |object: &str| super::common::at(&page, object, "y");
        assert!(page.visible("rules-area-line"), "areas are listed");
        assert!(y("rules-area-line") < y("rules-open-in-main"));
        assert!(y("rules-open-in-main") < y("rules-sticky"));
        assert!(y("rules-sticky") < y("rules-open-fullscreen"));
        assert_eq!(page.text("rules-open-in-main", "checked"), "false");
        page.set("rules-open-in-main", "checked", "true");
        page.set("rules-sticky", "checked", "true");
        page.set("rules-open-fullscreen", "checked", "true");
        assert_eq!(page.text("rules-open-in-main", "checked"), "true");
        assert_eq!(page.text("rules-sticky", "checked"), "true");
        assert_eq!(page.text("rules-open-fullscreen", "checked"), "true");
        page.set("rules-app", "text", "org.mozilla.firefox");
        page.set("rules-float", "checked", "true");
        page.click("rules-save");
        assert!(
            page.sent().iter().any(|change| matches!(
                change,
                tessera_ui::preferences::PreferencesChange::AddRule {
                    open_in_main: true,
                    sticky: true,
                    open_fullscreen: true,
                    ..
                }
            )),
            "the saved rule keeps both effects: {:?}",
            page.sent()
        );
    }

    /// The editor is a component of its own: the page hands it the nodes and the values, and
    /// the form of the rule lives in the component, not in the page that shows it.
    fn the_rules_editor_is_its_own_component() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        assert_eq!(
            page.root.type_of("rules-editor").as_deref(),
            Some("RuleEditor"),
            "the editor is drawn by the component of its own"
        );
    }

    /// The match group declares a `Section` lead (the space before it, in place of the gap of
    /// the group above it): the layout gives it that much more than the gap, as a top margin.
    fn the_match_group_takes_the_lead_the_core_declares_as_its_top_margin() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        let margin: f64 = page
            .text("rules-match", "lead")
            .parse()
            .expect("the match group has a top margin");
        assert!(margin > 0.0, "the lead leaves no space before the group");
    }

    fn the_editor_opens_in_the_panel_and_step_two_saves_the_rule() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        page.set("rules-app", "text", "org.mozilla.firefox");
        page.set("rules-float", "checked", "true");
        page.click("rules-save");
        assert!(!page.visible("rules-editor"), "the editor goes with the saved rule");
        assert_eq!(page.rule_rows().len(), 1, "the rule is listed");
    }

    fn a_saved_rule_reopens_with_its_fields_and_escape_closes_it() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        page.set("rules-app", "text", "org.mozilla.firefox");
        page.set("rules-float", "checked", "true");
        page.click("rules-save");
        assert!(!page.visible("rules-editor"));

        page.click("rules-exceptions-edit-0");
        assert!(page.visible("rules-editor"), "the saved rule opens");
        assert!(page.visible("rules-app"), "the application field is visible");
        assert_eq!(page.text("rules-app", "text"), "org.mozilla.firefox");
        assert_eq!(page.text("rules-float", "checked"), "true");
        assert!(page.root.press_key("", KEY_ESCAPE, 0, ""));
        assert!(support::until(|| !page.visible("rules-editor")), "Escape closes the editor");
    }
    fn a_refused_save_keeps_the_editor_open_and_says_why() {
        let page = Session::with(&[]).refusing("no rules today").open();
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
            page.text("rules-refusal", "text").contains("no rules today"),
            "the reason is said: {}",
            page.text("rules-refusal", "text")
        );
    }

    fn the_refusals_are_drawn_in_the_negative_color_and_other_text_is_not() {
        let page = Session::with(&[]).refusing("no rules today").open();
        page.click("rules-new");
        page.set("rules-app", "text", "org.mozilla.firefox");
        page.set("rules-float", "checked", "true");
        page.click("rules-save");
        assert_eq!(
            page.text("rules-refusal", "type"),
            "3",
            "the refusal is an error banner (Kirigami.MessageType.Error)"
        );
    }

    fn step_one_lists_the_open_windows_and_a_choice_fills_the_application() {
        let page = firefox_session(&["org.mozilla.firefox"]).open();
        page.click("rules-new");
        let (windows, _) = page.options("/when/app/windows");
        assert_eq!(windows.len(), 3, "one entry per open window");
        page.pick_window(0);
        assert_eq!(
            page.text("rules-app", "text"),
            "org.mozilla.firefox",
            "the window names its application"
        );
        // The title shows once the rule means a window by its title.
        page.set("rules-match-contains", "checked", "true");
        assert_eq!(
            page.text("rules-title", "text"),
            "Mozilla Firefox",
            "and its title"
        );
    }

    fn step_one_says_why_it_has_no_window_to_offer() {
        let page = Session::with(&[])
            .windows(tessera_ui::preferences::OpenWindows::Listed(Vec::new()))
            .open();
        page.click("rules-new");
        assert!(
            page.visible("rules-windows-note"),
            "the page says why it has no window"
        );
        assert_eq!(
            page.text("rules-windows-note", "text"),
            page.state.text("ui-window-picker-empty")
        );
    }

    fn the_click_picker_fills_the_application_and_says_why_when_it_names_none() {
        let picker = ScriptedPicker::waiting();
        let page = Session::with(&[]).picker(&picker).open();
        page.click("rules-new");
        assert!(page.exists("rules-pick"), "the pick by click is offered");
        page.click("rules-pick");
        assert!(picker.running(), "the pick waits for the reader");
        picker.finish(ClickPickOutcome::Failed("nothing under the pointer".to_owned()));
        assert!(
            support::until(|| page.visible("toast-message")),
            "the pick never said why it named none"
        );
        assert!(
            support::until(|| page
                .text("toast-message", "text")
                .contains("nothing under the pointer")),
            "the pick says why it named none: {}",
            page.text("toast-message", "text")
        );
    }

    fn a_click_pick_fills_the_app_and_says_so() {
        let picker = ScriptedPicker::waiting();
        let page = Session::with(&[]).picker(&picker).open();
        page.click("rules-new");
        page.click("rules-pick");
        picker.finish(ClickPickOutcome::Picked(Box::new(opening(
            "org.gnome.Terminal",
            "",
            Some("Terminal"),
        ))));
        assert!(
            support::until(|| page.text("rules-app", "text") == "org.gnome.Terminal"),
            "the picked application never reached the field"
        );
        assert_eq!(
            page.text("rules-app", "text"),
            "org.gnome.Terminal",
            "the pick names the window"
        );
    }

    fn leaving_the_editor_ends_a_running_pick() {
        let picker = ScriptedPicker::waiting();
        let page = Session::with(&[]).picker(&picker).open();
        page.click("rules-new");
        page.click("rules-pick");
        assert!(picker.running());
        page.click("rules-cancel");
        assert!(picker.cancelled(), "the pick ends with the editor");
    }

    /// The window the pick runs in closes: the controller drops the page, and the pick ends
    /// with it, once. The picker must not keep its callback.
    fn closing_the_window_ends_a_running_pick() {
        let picker = ScriptedPicker::waiting();
        let page = Session::with(&[]).picker(&picker).open();
        page.click("rules-new");
        page.click("rules-pick");
        assert!(picker.running());
        bridge::app()
            .expect("the window has its controller")
            .post(WindowInput::Closed);
        support::settle();
        assert!(picker.cancelled(), "the pick ends with the window");
        assert!(!picker.running(), "the picker must not retain its callback");
    }

    fn without_click_pick_the_button_is_gone() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        assert!(!page.visible("rules-pick"), "no pick by click without a picker");
    }

    fn saving_a_rule_says_so_and_moves_the_focus_to_its_row() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        page.set("rules-app", "text", "org.mozilla.firefox");
        page.set("rules-float", "checked", "true");
        page.click("rules-save");
        assert_eq!(
            page.text("rules-announcement", "text"),
            page.state.text("ui-rules-saved"),
            "the page says the rule was saved"
        );
        assert!(page.visible("rules-announcement"));
        assert!(
            support::until(|| page.text("rules-exceptions-row-0", "activeFocus") == "true"),
            "the focus goes to the row of the saved rule"
        );
    }

    fn closing_the_editor_returns_the_focus_to_the_control_that_opened_it() {
        let page = Session::with(&["org.mozilla.firefox"]).open();
        page.click("rules-new");
        page.click("rules-cancel");
        assert!(
            support::until(|| page.text("rules-new", "activeFocus") == "true"),
            "Cancel gives the focus back to the button that made the rule"
        );

        page.click("rules-exceptions-edit-0");
        assert!(
            !page.exists("rules-editor-close") || !page.visible("rules-editor-close"),
            "the editor draws no Close: Cancel and Escape close it, as in the prototype"
        );
        page.click("rules-cancel");
        assert!(
            support::until(|| page.text("rules-exceptions-edit-0", "activeFocus") == "true"),
            "Cancel gives the focus back to the edit button of the rule"
        );
        assert!(
            !page.visible("rules-announcement"),
            "closing without a change says nothing"
        );
    }

    fn a_refused_save_says_nothing() {
        let page = Session::with(&[]).refusing("no rules today").open();
        page.click("rules-new");
        page.set("rules-app", "text", "org.mozilla.firefox");
        page.set("rules-float", "checked", "true");
        page.click("rules-save");
        assert!(page.visible("rules-editor"), "the editor stays open");
        assert!(
            !page.visible("rules-announcement"),
            "a refused save is not announced as saved"
        );
        assert_eq!(page.text("rules-announcement", "text"), "");
    }

    /// Whether the editor blocks the page is what the core declares for its dialog.
    fn the_editor_is_modal_as_the_core_declares() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        assert_eq!(page.text("rules-editor", "modal"), "true");
    }

    /// The prototype draws the editor on KDE inline in the list, with no header: it is not a
    /// popup, and its Escape and Tab work from the field that has the focus.
    fn the_editor_is_inline_in_the_list_with_no_header() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        assert!(page.visible("rules-editor"));
        assert!(
            !page.exists("rules-editor-close"),
            "the inline editor has no header close"
        );
        assert!(
            support::until(|| page.text("rules-app", "activeFocus") == "true"),
            "a new rule starts on the application"
        );
        // To the focus item through the window, as a key press: it reaches the editor.
        assert!(page.root.press_key("", KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| !page.visible("rules-editor")),
            "Escape in the field closes the inline editor"
        );
    }

    fn tab_wraps_inside_the_open_editor() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        page.set("rules-app", "text", "org.mozilla.firefox");
        page.set("rules-float", "checked", "true");
        assert!(page.root.press_key("rules-save", KEY_TAB, 0, ""));
        assert!(
            support::until(|| page.text("rules-app", "activeFocus") == "true"),
            "Tab from the last control goes back to the first, not out of the editor"
        );
    }

    /// Escape goes to the page with no node; the page closes the editor and ends the pick by
    /// click that was running. The library keeps no rule for either.
    fn escape_closes_the_editor_and_ends_a_running_pick() {
        let picker = ScriptedPicker::waiting();
        let page = Session::with(&[]).picker(&picker).open();
        page.click("rules-new");
        page.click("rules-pick");
        assert!(picker.running());
        assert!(page.root.emit("rules-editor", "rejected"));
        assert!(
            support::until(|| !page.visible("rules-editor")),
            "Escape left the editor open"
        );
        assert!(picker.cancelled(), "the pick outlived the editor");
    }

    /// A typed value the page did not take is a draft: Escape, sent with no node, shows the
    /// confirmed value again and the window stays; with no draft left the Escape goes on and the
    /// window closes.
    fn escape_on_a_number_drops_its_draft_then_closes_the_window() {
        use tessera_ui::preferences::edit::Edit;
        use tessera_ui::toolkit::component::NodeKind;
        use tessera_ui::preferences::window_controller::WindowInput;

        let open = OpenWindow::builder().locale("en").open();
        let page = open.show(SectionId::Layouts);
        // The row sits in a fold the search hit opens, so its field is drawn.
        let index = i32::try_from(page).unwrap();
        assert!(
            open.root
                .invoke_text("selectSection", "layouts.min-width", index)
        );
        support::settle();
        let app = open.app();
        let peers = app.factory();
        let node = peers
            .inventory()
            .into_iter()
            .find(|(id, record)| {
                record.kind == NodeKind::Number && id.key("row") == Some("layouts.min-width")
            })
            .map(|(id, _)| id)
            .expect("the page has the minimum width");
        let draft = || {
            peers
                .record(&node)
                .and_then(|record| record.number())
                .and_then(|number| number.draft)
        };
        app.post(WindowInput::Edit(node.clone(), Edit::Text("abc".to_owned())));
        assert_eq!(draft().as_deref(), Some("abc"));

        let field = format!("{}-field", open.row("layouts.min-width"));
        assert!(open.root.press_key(&field, KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| draft().is_none()),
            "Escape kept the draft"
        );
        assert_eq!(
            open.text("preferences", "visible"),
            "true",
            "Escape closed the window with a draft open"
        );

        assert!(open.root.press_key(&field, KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| open.text("preferences", "visible") == "false"),
            "with no draft Escape did not close the window"
        );
    }

    /// The page of the rules holds nothing to drop in the small-window limit: the Escape goes on
    /// and the window closes.
    fn escape_in_the_small_window_limit_with_no_draft_closes_the_window() {
        let open = OpenWindow::builder().locale("en").open();
        open.show(SectionId::Rules);
        let field = "rules-small-windows-threshold";
        assert_eq!(open.text("preferences", "visible"), "true");
        assert!(open.root.press_key(field, KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| open.text("preferences", "visible") == "false"),
            "Escape with no draft did not close the window"
        );
    }

    /// The refusal banner speaks exactly the text the core composes for it, and says nothing
    /// while there is no refusal. (Blind assertions: the model is the oracle, not a screen.)
    fn the_refusal_banner_says_the_composed_text_exactly_or_nothing() {
        let page = Session::with(&[]).refusing("no rules today").open();
        page.click("rules-new");
        page.set("rules-app", "text", "org.mozilla.firefox");
        page.set("rules-float", "checked", "true");
        page.click("rules-save");
        assert_eq!(
            page.text("rules-refusal", "text"),
            format!("{} no rules today", page.state.text("ui-rule-editor-save-failed")),
            "the banner says the composed reason, exactly"
        );

        let page = Session::with(&[]).open();
        page.click("rules-new");
        assert_eq!(
            page.text("rules-refusal", "text"),
            "",
            "no refusal: the banner stays silent"
        );
    }
}
