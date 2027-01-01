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
