// SPDX-License-Identifier: Elastic-2.0
//! Run the same provider assertions in a process with contributed sections registered.
#[cfg(all(target_os = "linux", tessera_qt_available))]
#[allow(dead_code)]
#[path = "../../../tessera-ui-qt/tests/qt_ui/pages/areas_common.rs"]
mod areas_common;
#[cfg(all(target_os = "linux", tessera_qt_available))]
#[allow(dead_code)]
#[path = "../../../tessera-ui-qt/tests/qt_ui/pages/declared_nodes.rs"]
mod declared_nodes;
#[cfg(all(target_os = "linux", tessera_qt_available))]
#[allow(dead_code, unused_imports)]
#[path = "../../../tessera-ui-qt/tests/support/mod.rs"]
mod support;
#[cfg(all(target_os = "linux", tessera_qt_available))]
#[allow(dead_code)]
#[path = "../../../tessera-ui-qt/tests/qt_ui/window/whole_texts.rs"]
mod whole_texts;

#[cfg(all(target_os = "linux", tessera_qt_available))]
use tessera_ui_test_support::conformance::SWEPT_WIDTHS;

/// The pages of the official program and its About page, with the notice of its licence.
#[cfg(all(target_os = "linux", tessera_qt_available))]
fn check_whole_texts(width: u32) {
    let extension = tessera_pro_preview::for_capture_page("sync");
    let mut model = areas_common::model();
    (extension.reference)(&mut model);
    let mut sections: Vec<_> = tessera_pro::preferences::SECTIONS
        .iter()
        .map(|section| section.id)
        .filter(|section| section.offered(&model))
        .collect();
    assert_eq!(sections.len(), 5);
    sections.push(tessera_ui::SectionId::About);
    let open = support::fixtures::OpenWindow::builder()
        .model(model)
        .sections(extension.sections)
        .windows(areas_common::windows())
        .open();
    whole_texts::assert_whole_texts(&open, width, &sections);
}

/// Red when a new action draws the open subject again without its focus, or closes the subject.
#[cfg(all(target_os = "linux", tessera_qt_available))]
fn an_action_of_an_agent_leaves_the_focus_in_the_open_subject() {
    use support::fixtures::{KEY_BACKTAB, KEY_SPACE, SHIFT};
    use tessera_core::mcp::activity::{Action, ActionResult};
    use tessera_pro::preferences::agents;
    use tessera_ui::preferences::McpListenerState;
    use tessera_ui::preferences::window_controller::WindowInput;
    use tessera_ui::toolkit::component::NodeKind;
    use tessera_ui::toolkit::id::{NodeId, Surface};

    let extension = tessera_pro_preview::for_capture_page("agents");
    let mut model = areas_common::model();
    (extension.reference)(&mut model);
    model.general.mcp_enabled = true;
    model.general.mcp_listener = McpListenerState::Running;
    model.general.mcp_mode = tessera_settings::McpMode::ReadOnly;
    let open = support::fixtures::OpenWindow::builder()
        .model(model)
        .sections(extension.sections)
        .windows(areas_common::windows())
        .open();
    open.show(agents::SECTION);
    let is = |object: &str, property: &str| {
        open.root.text_of(object, property).as_deref() == Some("true")
    };
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let card = agents::page_id(&content)
        .keyed("group", "ui-mcp-tools-title")
        .child("card");

    // The title of the subject is the stop before its levels.
    let level = card
        .keyed("row", "windows")
        .child("level")
        .keyed("level", "none");
    assert!(open.root.emit(&level.to_string(), "forceActiveFocus"));
    support::settle();
    open.root.press_key("", KEY_BACKTAB, SHIFT, "");
    support::settle();
    open.root.press_key("", KEY_SPACE, 0, " ");
    open.root.release_key(KEY_SPACE, 0);
    let subject = card.keyed("actions", "windows");
    let boxes = || -> Vec<String> {
        let app = open.app();
        let controller = app.controller();
        let page = controller.page().expect("the window shows a page");
        page.tree()
            .nodes()
            .filter(|node| node.kind == NodeKind::Switch && node.id.is_under(&subject))
            .filter_map(|node| Some(format!("settings-row-{}-tool", node.id.key("row")?)))
            .collect()
    };
    assert!(support::until(|| boxes().len() > 1), "the subject opens");
    // The second box, so that a focus thrown back to the start of the subject shows.
    let focused = boxes().swap_remove(1);
    assert!(
        support::until(|| is(&focused, "visible")),
        "{focused} is drawn"
    );
    assert!(open.root.emit(&focused, "forceActiveFocus"));
    assert!(
        support::until(|| is(&focused, "activeFocus")),
        "the box takes the focus"
    );
    let history = "settings-row-activity-see-all";
    assert!(!is(history, "visible"), "no action yet");

    let action = Action {
        number: 1,
        agent: "Client".into(),
        permission: "list_windows",
        result: ActionResult::Done,
        at: std::time::Instant::now(),
    };
    open.held
        .borrow_mut()
        .general
        .agent_activity
        .actions
        .push(action);
    open.app().post(WindowInput::ModelChanged);
    assert!(
        support::until(|| is(history, "visible")),
        "the page shows the new action"
    );
    support::settle();
    assert!(
        is(&focused, "activeFocus"),
        "the action took the focus from {focused}"
    );
}

#[cfg(all(target_os = "linux", tessera_qt_available))]
fn main() -> std::process::ExitCode {
    fn every_text_the_core_declares_is_drawn_on_every_page() {
        use tessera_pro::preferences;
        for page in ["pro", "sync"] {
            let extension = tessera_pro_preview::for_capture_page(page);
            let mut model = areas_common::model();
            (extension.reference)(&mut model);
            let expected: Vec<_> = preferences::SECTIONS
                .iter()
                .filter(|s| s.id.offered(&model))
                .map(|s| s.id)
                .collect();
            assert_eq!(expected.len(), if page == "pro" { 1 } else { 5 });
            let open = support::fixtures::OpenWindow::builder()
                .model(model)
                .sections(extension.sections)
                .windows(areas_common::windows())
                .open();
            declared_nodes::check_pages(&open, &expected);
        }
    }
    /// The first letter makes the draft complete, and the core then shows other lines in the sheet.
    fn typing_a_profile_name_keeps_the_focus_in_its_field() {
        use tessera_pro::preferences::profiles;
        use tessera_ui::toolkit::id::{NodeId, Surface};
        let extension = tessera_pro_preview::for_capture_page("sync");
        let mut model = areas_common::model();
        (extension.reference)(&mut model);
        // The draft of a new profile takes the monitor and its layout from the session.
        let unknown = serde_json::json!({ "Unknown": "NotYetObserved" });
        let page = model.pages.get_mut(profiles::SECTION.id());
        page.expect("the Profiles page is offered")["facts"] = serde_json::json!({
            "revision": "",
            "context": {
                "outputs": { "Known": [{ "names": ["DP-1"], "connector": "DP-1" }] },
                "local_time": unknown,
                "focused_app": unknown,
                "network": unknown,
            },
            "applications": [],
            "layouts": { "DP-1": "tall" },
            "gap": 8,
            "padding": 8,
        });
        let open = support::fixtures::OpenWindow::builder()
            .model(model)
            .sections(extension.sections)
            .windows(areas_common::windows())
            .open();
        open.show(profiles::SECTION);
        let content = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        let page = profiles::page_id(&content);
        let sheet = page.keyed("sheet", "edit");
        let name = sheet.child("name").to_string();
        let is = |object: &str, property: &str| {
            open.root.text_of(object, property).as_deref() == Some("true")
        };
        let missing = || {
            open.root
                .text_of(&sheet.child("reason").to_string(), "text")
        };
        open.click(
            &page.child("list").child("new").to_string(),
            "the button of a new profile",
        );
        assert!(
            support::until(|| is(&name, "activeFocus")),
            "the sheet opens with the focus in the name"
        );
        assert!(missing().is_some(), "only the name is missing");
        for letter in "desk".chars() {
            let key = i32::try_from(u32::from(letter.to_ascii_uppercase())).expect("a Qt key");
            open.root.press_key("", key, 0, &letter.to_string());
            support::settle();
            assert_eq!(missing(), None, "the draft is complete with a name");
        }
        assert_eq!(open.root.text_of(&name, "text").as_deref(), Some("desk"));
        assert!(is(&name, "activeFocus"), "the focus left the name");
    }
    fn sync_folder_buttons_share_a_line_at_430px() {
        use tessera_pro::preferences::sync;
        let extension = tessera_pro_preview::for_capture_page("sync");
        let mut model = areas_common::model();
        (extension.reference)(&mut model);
        let open = support::fixtures::OpenWindow::builder()
            .model(model)
            .sections(extension.sections)
            .windows(areas_common::windows())
            .open();
        open.show(sync::SECTION);
        assert!(open.root.set_text("preferences", "compactWidth", "680"));
        assert!(open.root.set_text("preferences", "fixedWidth", "430"));
        support::settle();
        // A button of a settings row is named by the anchor of the row and its own name.
        let [choose, disable] = ["choose", "disable-sync"].map(|name| {
            let object = format!("settings-row-path-{name}");
            open.root
                .item_rect(&object)
                .unwrap_or_else(|| panic!("missing {object}"))
        });
        assert!(
            choose[2] > 0.0
                && disable[2] > 0.0
                && (choose[1] - disable[1]).abs() < 1.0
                && choose[0] + choose[2] <= disable[0]
                && disable[0] + disable[2] <= 430.0,
            "folder buttons are not side by side: {choose:?}, {disable:?}"
        );
    }
    support::run_binary(
        "qt_declared_nodes",
        &[
            (
                "every_text_the_core_declares_is_drawn_on_every_page",
                every_text_the_core_declares_is_drawn_on_every_page,
            ),
            (
                "typing_a_profile_name_keeps_the_focus_in_its_field",
                typing_a_profile_name_keeps_the_focus_in_its_field,
            ),
            (
                "sync_folder_buttons_share_a_line_at_430px",
                sync_folder_buttons_share_a_line_at_430px,
            ),
            (
                "an_action_of_an_agent_leaves_the_focus_in_the_open_subject",
                an_action_of_an_agent_leaves_the_focus_in_the_open_subject,
            ),
            ("every_official_text_is_whole_in_the_narrow_window", || {
                check_whole_texts(SWEPT_WIDTHS[0]);
            }),
            ("every_official_text_is_whole_in_the_wide_window", || {
                check_whole_texts(SWEPT_WIDTHS[1]);
            }),
        ],
    )
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
fn main() -> std::process::ExitCode {
    use tessera_backend_test_support::{live_session, runner};
    const CASE: &str = "qt_declared_nodes";
    fn unavailable() {
        live_session::unrun(CASE, "Qt 6 on Linux", "this build has no Qt");
    }
    runner::run_cases("tessera-pro-preview", CASE, &[(CASE, unavailable)])
}
