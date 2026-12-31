// SPDX-License-Identifier: GPL-3.0-or-later
//! Send edits to the mounted window and listen outside the process for live region events.

use super::*;
use std::time::Instant;
use tessera_ui_test_support::conformance::NoticeEvents;

fn post(message: Message) {
    let completion = bridge_for(false)
        .lock()
        .unwrap()
        .completion
        .clone()
        .unwrap();
    assert!(completion.complete(message));
}

fn page() -> Tree {
    let (tx, rx) = std::sync::mpsc::channel();
    post(Message::ReadPage(tx));
    Tree::new(rx.recv_timeout(Duration::from_secs(10)).unwrap().unwrap()).unwrap()
}

fn refusal(section: SectionId, control: impl Fn(&TreeNode) -> bool, input: &str, line: &str) {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(crate::platform::STYLE);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let (channel, _owner) = OwnerChannel::detached();
    let init = WinUiInit::new(model, OpenWindows::Unsupported, channel, Some(section));
    tessera_ui_platform_windows::shell::open_window(
        "preferences",
        Box::new(move || {
            Box::new(move |view| view.window::<PreferencesWindow>("preferences", init.clone()))
        }),
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while !mounted(false) {
        assert!(Instant::now() < deadline, "the window never mounted");
        std::thread::yield_now();
    }
    let target = page()
        .nodes()
        .find(|node| node.enabled && control(node))
        .unwrap()
        .id
        .clone();
    let mut events = NoticeEvents::listen();
    if section == SectionId::Shortcuts {
        post(Message::RecorderStep(
            target.clone(),
            Some(Report::Edit(Edit::Toggle(true))),
        ));
        // The recording prompt is not the refusal.
        events.wait_for_quiet();
    }
    for _ in 0..2 {
        let edit = Edit::Text(input.to_owned());
        post(if section == SectionId::Shortcuts {
            Message::RecorderStep(target.clone(), Some(Report::Edit(edit)))
        } else {
            Message::Control(target.clone(), edit)
        });
        let tree = page();
        let reason = tree
            .nodes()
            .find(|node| node.id.name() == Some(line) && node.id.key("row") == target.key("row"))
            .expect("the refusal appears under the edited row");
        let words = crate::peers::tree::text_on_windows(reason.text.as_ref().unwrap(), &localizer);
        events.wait_for_announcement(Some(&words));
        // Reading the page sends a component message and runs the view again.
        let _ = page();
        events.wait_for_announcement(None);
    }
}

#[test]
fn native_row_refusal_announcements() {
    refusal(
        SectionId::Layouts,
        |node| node.kind == NodeKind::Number && node.id.key("row") == Some("layouts.min-width"),
        "abc",
        "error",
    );
}

#[test]
fn native_shortcut_refusal_announcements() {
    refusal(
        SectionId::Shortcuts,
        |node| node.kind == NodeKind::ShortcutRecorder,
        "a",
        "refusal",
    );
}
