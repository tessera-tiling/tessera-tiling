// SPDX-License-Identifier: GPL-3.0-or-later
//! The Rules page across a new snapshot: what the editor keeps and what it drops, and what a
//! language switch does to the text the page holds. The page keeps no value of its own; these
//! tests watch what `RulesPageState` does when the session is read again.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe, QmlProbe, ScriptedPicker};
use tessera_ui::preferences::pages::rule_editor;
use tessera_ui::preferences::{
    ClickPickOutcome, OpenWindows, PreferencesChange, PreferencesModel, RuleCondition, RuleEffect,
    RuleSource,
};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_qt::platform::bridge;
use tessera_ui_qt::preferences::window::Services;

use super::common::{Rules, Session, firefox_session, floating_model, opening, rules_page_on};

/// A model whose rules are the floating rules of `apps`, then the workspace rules
/// `assigned` (application and area).
fn assigned_model(apps: &[&str], assigned: &[(&str, u32)]) -> PreferencesModel {
    let mut model = floating_model(apps);
    model.workspace_assignment_rows = assigned
        .iter()
        .map(
            |(app, area)| tessera_ui::preferences::WorkspaceAssignmentRow {
                id: (*app).to_owned(),
                window_titles: Vec::new(),
                workspace: *area,
                enabled: true,
            },
        )
        .collect();
    model
}

/// The rules page on the floating rules of `apps`, and the services a new state is built on.
fn floating_page(apps: &[&str]) -> (Rules, Services) {
    rules_page(floating_model(apps))
}

/// The rules page on `model`, and the services a new state is built on.
fn rules_page(model: PreferencesModel) -> (Rules, Services) {
    rules_page_on(model, OpenWindows::Unsupported)
}

/// The rules page on the floating rules of `apps`, refusing every edit with `reason`: the
/// save fails and the editor keeps the refusal.
fn refusing_page(reason: &'static str) -> (Rules, Services) {
    let probe = QmlProbe::write_file(
        "RulesToast.qml",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/qml/RulesToast.qml"
        )),
    );
    let window = OpenWindow::builder()
        .locale("en")
        .model(floating_model(&[]))
        .windows(OpenWindows::Unsupported)
        .refuse(Some(reason))
        .open_at(&probe.url);
    (
        Rules {
            state: window.state,
            root: window.root,
            sent: window.sent,
            held: window.held,
        },
        window.services,
    )
}

/// What the runtime does when the application's rules change elsewhere (a reload, a monitor
/// plugged in): the session holds the floating rules of `apps` and a refresh is announced.
fn replace_rules(page: &Rules, apps: &[&str]) {
    replace_state(page, floating_model(apps));
}

/// The session holds `model` and a refresh is announced.
fn replace_state(page: &Rules, model: PreferencesModel) {
    *page.held.borrow_mut() = model;
    bridge::announce(bridge::Announcement::Refresh);
    support::settle();
}

/// The runtime rebuilds the window state in `locale` over the session's `model`, as it does
/// after the language changed, and announces the language before the refresh.
fn replace_state_in(page: &Rules, services: &Services, model: PreferencesModel, locale: &str) {
    *page.held.borrow_mut() = model.clone();
    bridge::open_window(
        services,
        &tessera_i18n::Localizer::with_locale(locale),
        &model,
    );
    // The window controller speaks the new language first, as `set_localizer` of the runtime does.
    if let Some(app) = bridge::app() {
        app.post(
            tessera_ui::preferences::window_controller::WindowInput::LanguageChanged(
                std::rc::Rc::new(tessera_i18n::Localizer::with_locale(locale)),
            ),
        );
    }
    bridge::announce(bridge::Announcement::Language);
    bridge::announce(bridge::Announcement::Refresh);
    support::settle();
}

/// The applications the rows of both lists name, in the order of the lists.
fn apps(page: &Rules) -> Vec<String> {
    page.rule_rows()
        .iter()
        .map(|(list, key)| page.node_text(&format!("/{list}/list/row:{key}/copy/words/when/app")))
        .collect()
}

/// Whether the rows say `expected`, one application each, in order.
fn rows_name(page: &Rules, expected: &[&str]) -> bool {
    let rows = apps(page);
    rows.len() == expected.len()
        && rows
            .iter()
            .zip(expected)
            .all(|(row, app)| row.contains(app))
}

fn replaced_rules(page: &Rules) -> bool {
    page.sent()
        .iter()
        .any(|change| matches!(change, PreferencesChange::ReplaceRule { .. }))
}

/// The editor on B's rule, its draft matching a title: a refresh came that left the rules as
/// they were (the session changed something else), so the editor stays.
fn draft_through_a_refresh() -> Rules {
    let (page, _) = floating_page(&["A.app", "B.app"]);
    page.click("rules-exceptions-edit-1");
    page.set("rules-match-contains", "checked", "true");
    page.set("rules-title", "text", "Docs");
    let mut model = floating_model(&["A.app", "B.app"]);
    model.floating.is_blacklist = !model.floating.is_blacklist;
    replace_state(&page, model);
    assert!(
        page.visible("rules-editor"),
        "the refresh left the editor open"
    );
    assert_eq!(page.text("rules-title", "text"), "Docs", "and its draft");
    assert_eq!(page.text("rules-match-contains", "checked"), "true");
    page
}

/// A model with X's workspace rule on the first area, the session's areas named `names`.
fn named_areas_model(names: &[&str]) -> PreferencesModel {
    let mut model = assigned_model(&[], &[("X.app", 0)]);
    model.workspace_layout_rows = names
        .iter()
        .zip(0..)
        .map(
            |(name, workspace)| tessera_ui::preferences::WorkspaceLayoutRow {
                workspace,
                name: (*name).to_owned(),
                layout: tessera_core::layout::LayoutId::Tall,
            },
        )
        .collect();
    model
}

crate::support::qt_tests! {
    fn rules_refusal_survives_refresh_and_clears_or_retranslates_on_language_change() {
        let text = |locale| {
            tessera_i18n::Localizer::with_locale(locale).text_with_pairs(
                "ui-rule-editor-save-failed-reason",
                &[("reason", "no rules today".to_owned())],
            )
        };
        assert_ne!(text("en"), text("pt-BR"), "the refusal differs by locale");
        let (page, services) = refusing_page("no rules today");
        page.click("rules-new");
        page.set("rules-app", "text", "org.mozilla.firefox");
        page.set("rules-float", "checked", "true");
        page.click("rules-save");
        let english = page.text("rules-refusal", "text");
        assert!(english.contains("no rules today"), "the save refusal is shown: {english}");

        replace_state(&page, floating_model(&[]));
        assert_eq!(page.text("rules-refusal", "text"), english, "ordinary refresh keeps it");

        replace_state_in(&page, &services, floating_model(&[]), "pt-BR");
        let translated = page.text("rules-refusal", "text");
        assert!(translated.is_empty() || translated != english, "language switch drops or retranslates stale refusal: {translated}");
    }

    fn a_refresh_that_moves_the_rules_closes_the_editor_instead_of_saving_over_another() {
        let (page, _) = floating_page(&["A.app", "B.app", "C.app"]);
        page.click("rules-exceptions-edit-1");
        assert!(page.visible("rules-editor"));

        // The application's rules changed elsewhere: A is gone, so B is now first.
        replace_rules(&page, &["B.app", "C.app"]);

        assert!(
            !page.visible("rules-editor"),
            "the list moved under the editor: it closes"
        );
        assert!(
            rows_name(&page, &["B.app", "C.app"]),
            "the list shows the new rules: {:?}",
            apps(&page)
        );
        assert!(!replaced_rules(&page), "nothing was replaced");
    }

    fn a_refresh_that_changes_the_edited_row_closes_the_editor() {
        let (page, _) = floating_page(&["A.app", "B.app"]);
        page.click("rules-exceptions-edit-1");

        // The rows before it are the same, but B's row now holds D's rule.
        replace_rules(&page, &["A.app", "D.app"]);

        assert!(
            !page.visible("rules-editor"),
            "the edited row holds another rule: the editor closes"
        );
        assert!(page.sent().is_empty(), "nothing was replaced");
    }

    fn a_refresh_that_shifts_an_identical_rule_into_the_edited_row_closes_the_editor() {
        let (page, _) = floating_page(&["B.app", "B.app"]);
        page.click("rules-exceptions-edit-1");
        page.set("rules-match-contains", "checked", "true");
        page.set("rules-title", "text", "Docs");

        // A rule came first: the second B now sits where the first was, the first in row 1.
        replace_rules(&page, &["A.app", "B.app", "B.app"]);

        assert!(
            !page.visible("rules-editor"),
            "row 1 holds the same sentence but another rule: the editor closes"
        );
        assert!(rows_name(&page, &["A.app", "B.app", "B.app"]));
    }

    fn a_refresh_that_leaves_the_rules_as_they_were_keeps_the_open_editor_and_its_draft() {
        let page = draft_through_a_refresh();
        page.click("rules-cancel");
        assert!(!page.visible("rules-editor"));
        assert!(
            rows_name(&page, &["A.app", "B.app"]),
            "the list shows the rules of the state: {:?}",
            apps(&page)
        );
    }

    fn a_draft_kept_through_a_refresh_saves_over_its_own_rule() {
        let page = draft_through_a_refresh();
        page.click("rules-save");
        assert!(!page.visible("rules-editor"), "a saved rule closes the editor");
        assert_eq!(
            page.sent(),
            [PreferencesChange::ReplaceRule {
                source: RuleSource::Floating { index: 1 },
                title_position: 0,
                app: "B.app".to_owned(),
                condition: RuleCondition::TitleContains("Docs".to_owned()),
                effect: RuleEffect::Float,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            }],
            "B's rule is the one replaced"
        );
        assert!(
            rows_name(&page, &["A.app", "B.app"]),
            "the list shows the rules of the state: {:?}",
            apps(&page)
        );
    }

    fn a_language_switch_keeps_the_open_editor_and_its_draft_in_the_new_language() {
        let label =
            |locale| tessera_i18n::Localizer::with_locale(locale).text("ui-rules-edit");
        assert_ne!(
            label("en"),
            label("pt-BR"),
            "the label differs between the languages"
        );
        let (page, services) = floating_page(&["A.app", "B.app"]);
        page.click("rules-exceptions-edit-1");
        page.set("rules-match-contains", "checked", "true");
        page.set("rules-title", "text", "Docs");
        assert_eq!(page.text("rules-editor", "title"), label("en"));

        // The language switched: the runtime rebuilds the same state in it and refreshes.
        replace_state_in(&page, &services, floating_model(&["A.app", "B.app"]), "pt-BR");

        assert!(page.visible("rules-editor"), "the language switch left the editor open");
        assert_eq!(page.text("rules-title", "text"), "Docs", "and its draft");
        assert_eq!(
            page.text("rules-editor", "title"),
            label("pt-BR"),
            "the editor speaks the new language"
        );
        page.click("rules-save");
        assert_eq!(
            page.sent(),
            [PreferencesChange::ReplaceRule {
                source: RuleSource::Floating { index: 1 },
                title_position: 0,
                app: "B.app".to_owned(),
                condition: RuleCondition::TitleContains("Docs".to_owned()),
                effect: RuleEffect::Float,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            }],
            "B's rule is the one replaced"
        );
    }

    fn a_language_switch_retranslates_the_new_rule_editor_and_its_footer() {
        let text = |locale, id| tessera_i18n::Localizer::with_locale(locale).text(id);
        let note = "ui-window-picker-unsupported";
        assert_ne!(text("en", note), text("pt-BR", note), "the note differs");
        let (page, services) = floating_page(&["A.app"]);
        page.click("rules-new");
        page.set("rules-app", "text", "B.app");
        page.set("rules-float", "checked", "false");
        assert_eq!(
            page.text("rules-needs", "text"),
            text("en", "ui-rule-editor-needs-effect")
        );
        assert_eq!(page.text("rules-windows-note", "text"), text("en", note));

        replace_state_in(&page, &services, floating_model(&["A.app"]), "pt-BR");

        assert!(page.visible("rules-editor"), "the editor stays open");
        assert_eq!(
            page.text("rules-windows-note", "text"),
            text("pt-BR", note),
            "the note speaks pt-BR"
        );
        assert_eq!(
            page.text("rules-needs", "text"),
            text("pt-BR", "ui-rule-editor-needs-effect"),
            "what the footer says is not held in the old language"
        );
    }

    fn a_draft_kept_through_a_refresh_saves_over_its_own_workspace_rule() {
        let (page, _) = rules_page(assigned_model(&[], &[("X.app", 0), ("Y.app", 1)]));
        page.click("rules-areas-edit-1");
        page.set("rules-match-contains", "checked", "true");
        page.set("rules-title", "text", "Docs");
        let mut model = assigned_model(&[], &[("X.app", 0), ("Y.app", 1)]);
        model.floating.is_blacklist = !model.floating.is_blacklist;
        replace_state(&page, model);
        assert!(
            page.visible("rules-editor"),
            "the rules are as they were: the editor stays open"
        );
        page.click("rules-save");
        assert_eq!(
            page.sent(),
            [PreferencesChange::ReplaceRule {
                source: RuleSource::Assignment { index: 1 },
                title_position: 0,
                app: "Y.app".to_owned(),
                condition: RuleCondition::TitleContains("Docs".to_owned()),
                effect: RuleEffect::Workspace(1),
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            }],
            "Y's rule is the one replaced"
        );
    }

    fn a_rule_added_after_the_edited_one_closes_the_editor_of_a_rule() {
        let (page, _) = rules_page(assigned_model(&[], &[("X.app", 0), ("Y.app", 1)]));
        page.click("rules-areas-edit-1");
        replace_state(
            &page,
            assigned_model(&[], &[("X.app", 0), ("Y.app", 1), ("Z.app", 0)]),
        );
        assert!(
            !page.visible("rules-editor"),
            "the rules changed: the editor closes whatever the change"
        );
        assert!(page.sent().is_empty(), "nothing was replaced");
    }

    fn a_new_exception_that_shifts_the_workspace_rules_closes_the_editor() {
        let (page, _) = rules_page(assigned_model(&[], &[("X.app", 0), ("Y.app", 1)]));
        page.click("rules-areas-edit-1");

        // The exceptions come first: a new one moves every workspace rule one row down.
        replace_state(
            &page,
            assigned_model(&["E.app"], &[("X.app", 0), ("Y.app", 1)]),
        );

        assert!(
            !page.visible("rules-editor"),
            "the rule Y's editor named moved: it closes"
        );
        assert!(page.sent().is_empty(), "nothing was replaced");
    }

    fn an_editor_kept_through_a_refresh_lists_the_new_areas_and_keeps_the_choice() {
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let badges = |model: &PreferencesModel, count| -> Vec<String> {
            (0..count)
                .map(|area| {
                    let mut args = tessera_i18n::FluentArgs::new();
                    args.set("area", model.workspace_name(&localizer, area));
                    localizer.text_with("ui-rules-badge-area", &args)
                })
                .collect()
        };
        let first = named_areas_model(&["Mail", "Web"]);
        let named = badges(&first, 2);
        let (page, _) = rules_page(first);
        page.click("rules-areas-edit-0");
        assert!(page.root.emit_int("rules-area-choice", "activated", 1));
        support::settle();
        let (before, chosen) = page.options("/then/area/choice");
        assert_eq!(before, named);
        assert_eq!(chosen, Some(1));

        let model = named_areas_model(&["Chat", "Code", "Docs"]);
        let names = badges(&model, 3);
        replace_state(&page, model);

        assert!(
            page.visible("rules-editor"),
            "X's row is unchanged: the editor stays open"
        );
        let (after, chosen) = page.options("/then/area/choice");
        assert_eq!(after, names, "the list shows the areas of the new state");
        assert_eq!(chosen, Some(1), "and the choice stays");
    }

    fn editing_only_the_area_keeps_the_literal_spaces_of_the_title() {
        let pattern = tessera_core::rules::literal_title_pattern(" Docs ");
        let page = firefox_session(&["org.mozilla.firefox"])
            .titled(&pattern)
            .open();
        page.click("rules-exceptions-edit-0");
        assert_eq!(page.text("rules-title", "text"), " Docs ");
        page.set("rules-area", "checked", "true");
        page.set("rules-area-choice", "currentIndex", "0");
        page.click("rules-save");
        assert_eq!(
            page.sent(),
            [PreferencesChange::ReplaceRule {
                source: RuleSource::Floating { index: 0 },
                title_position: 0,
                app: "org.mozilla.firefox".to_owned(),
                condition: RuleCondition::TitleContains(" Docs ".to_owned()),
                effect: RuleEffect::Both(0),
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            }],
            "the title is saved as it was, spaces included"
        );

        let blank = firefox_session(&["org.mozilla.firefox"]).open();
        blank.click("rules-exceptions-edit-0");
        blank.set("rules-match-contains", "checked", "true");
        blank.set("rules-title", "text", "   ");
        // The title is literal text, spaces included: only an empty one saves nothing.
        assert_eq!(blank.text("rules-save", "enabled"), "true", "spaces are a title");
        blank.set("rules-title", "text", "");
        assert_eq!(
            blank.text("rules-save", "enabled"),
            "false",
            "an empty title saves nothing"
        );
    }

    fn editing_a_rule_replaces_it_through_the_same_editor() {
        let page = firefox_session(&["org.mozilla.firefox"]).open();
        page.click("rules-exceptions-edit-0");
        assert!(
            page.visible("rules-editor"),
            "the window is fixed: the editor opens with the rule's fields"
        );
        assert_eq!(page.text("rules-app", "text"), "org.mozilla.firefox");
        assert_eq!(page.text("rules-float", "checked"), "true", "the rule floats");

        page.set("rules-match-contains", "checked", "true");
        page.set("rules-title", "text", "Docs");
        page.click("rules-save");
        assert_eq!(
            page.sent(),
            [PreferencesChange::ReplaceRule {
                source: RuleSource::Floating { index: 0 },
                title_position: 0,
                app: "org.mozilla.firefox".to_owned(),
                condition: RuleCondition::TitleContains("Docs".to_owned()),
                effect: RuleEffect::Float,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            }],
            "an edit rewrites the row, it does not add one"
        );
        assert!(!page.visible("rules-editor"));
    }

    fn a_language_switch_keeps_a_running_pick_with_the_page_it_was_started_in() {
        let picker = ScriptedPicker::waiting();
        let page = Session::with(&[]).picker(&picker).open();
        page.click("rules-new");
        page.click("rules-pick");
        assert!(picker.running());
        let services = page.state.services().clone();
        replace_state_in(&page, &services, floating_model(&[]), "pt-BR");
        assert!(picker.running() && !picker.cancelled(), "the page stays: its pick goes on");
    }

    /// A pick that found a window ends outside any control: the page says where the focus goes
    /// (the application field of the editor) the way it does after an input.
    fn a_pick_that_found_a_window_hands_the_focus_to_the_application_field() {
        let picker = ScriptedPicker::waiting();
        let page = Session::with(&[]).picker(&picker).open();
        page.click("rules-new");
        page.click("rules-pick");
        let before = page.data()["heard"]["seq"].as_u64().unwrap();
        picker.finish(ClickPickOutcome::Picked(Box::new(opening(
            "org.gnome.Terminal",
            "",
            Some("Terminal"),
        ))));
        let field = rule_editor::dialog_id(&NodeId::root(Surface::Preferences).child("window"))
            .child("when")
            .child("app")
            .child("entry")
            .to_string();
        assert!(
            support::until(|| page.data()["heard"]["focus"] == field.as_str()),
            "the pick never named the application field: {}",
            page.data()["heard"]
        );
        assert!(page.data()["heard"]["seq"].as_u64().unwrap() > before);
    }
}
