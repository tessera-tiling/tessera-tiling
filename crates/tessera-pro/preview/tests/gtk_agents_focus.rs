// SPDX-License-Identifier: Elastic-2.0
#![cfg(target_os = "linux")]
//! The focus of the AI agents page while an agent works, in both GTK looks.

use std::rc::Rc;
use std::time::Instant;

use gtk4::prelude::*;
use tessera_core::mcp::activity::{Action, ActionResult};
use tessera_i18n::Localizer;
use tessera_pro::preferences::agents;
use tessera_settings::McpMode;
use tessera_ui::preferences::McpListenerState;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};
use tessera_ui_linux_test_support::adwaita::{adwaita_look, libadwaita_or_unrun};
use tessera_ui_linux_test_support::gtk::{
    OpenPreferences, focus_is_inside, label_showing, synced, wait_until, widgets_under,
};
use tessera_ui_test_support::assert_eq;

/// The boxes of the open subject, in the order of the page.
fn boxes(page: &gtk4::Widget) -> Vec<gtk4::CheckButton> {
    widgets_under(page)
        .into_iter()
        .filter_map(|widget| widget.downcast().ok())
        .filter(|check: &gtk4::CheckButton| check.is_mapped())
        .collect()
}

fn check(look: Rc<dyn GtkLook>, id: &str) {
    let words = Localizer::with_locale("en");
    let preview = tessera_pro_preview::for_capture_page("agents");
    let open = OpenPreferences::builder(look)
        .id(&format!("agents-focus.{id}"))
        .sections(preview.sections)
        .model(preview.reference)
        .model(|model| {
            model.general.mcp_enabled = true;
            model.general.mcp_listener = McpListenerState::Running;
            model.general.mcp_mode = McpMode::ReadOnly;
        })
        .size(1120, 900)
        .open();
    let page = open.page(agents::SECTION);
    let shown = |id: &str| label_showing(&page, &words.text(id)).filter(|label| label.is_mapped());
    shown("ui-mcp-subject-windows")
        .and_then(|title| title.ancestor(gtk4::Button::static_type()))
        .and_downcast::<gtk4::Button>()
        .expect("the subject has its title button")
        .emit_clicked();
    assert!(wait_until(|| boxes(&page).len() > 1), "the subject opens");
    boxes(&page)[1].grab_focus();
    // The second box, so that a focus thrown back to the start of the page or of the subject shows.
    let focused = || {
        boxes(&page)
            .iter()
            .position(|check| focus_is_inside(&open.window, check))
    };
    assert_eq!(focused(), Some(1), "the box takes the focus");
    assert!(shown("ui-mcp-see-all").is_none(), "no action yet");

    let action = Action {
        number: 1,
        agent: "Client".into(),
        permission: "list_windows",
        result: ActionResult::Done,
        at: Instant::now(),
    };
    let mut session = open.session.borrow_mut();
    session.general.agent_activity.actions.push(action);
    session.general.agent_revision += 1;
    drop(session);
    assert!(
        wait_until(|| shown("ui-mcp-see-all").is_some()),
        "the page shows the new action"
    );
    assert_eq!(focused(), Some(1), "the action took the focus from the box");
}

/// Red when a new action rebuilds the open subject without its focus, or closes the subject.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_action_of_an_agent_leaves_the_focus_in_the_open_subject() {
    synced(|| {
        gtk4::init().expect("GTK display is available");
        check(Rc::new(PlainLook), "gtk");
    });
}

/// Red when a new action rebuilds the open subject without its focus, or closes the subject.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_action_of_an_agent_leaves_the_focus_in_the_open_subject_of_adwaita() {
    synced(|| {
        gtk4::init().expect("GTK display is available");
        if libadwaita_or_unrun(
            "an_action_of_an_agent_leaves_the_focus_in_the_open_subject_of_adwaita",
        ) {
            check(adwaita_look(), "adwaita");
        }
    });
}
