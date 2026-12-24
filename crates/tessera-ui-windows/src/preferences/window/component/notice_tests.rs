// SPDX-License-Identifier: GPL-3.0-or-later
//! Send edits to the mounted window and listen outside the process for live region events.

use super::*;
use std::thread::sleep;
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
    let init = WinUiInit::new(model, OpenWindows::Unsupported, channel, section);
    tessera_ui_platform_windows::shell::open_window(
        "preferences",
        Box::new(move || {
            Box::new(move |view| view.window::<PreferencesWindow>("preferences", init.clone()))
        }),
    )
    .unwrap();
    for _ in 0..300 {
        if mounted(false) {
            break;
        }
        sleep(Duration::from_millis(100));
    }
    let target = page()
        .nodes()
        .find(|node| node.enabled && control(node))
        .unwrap()
        .id
        .clone();
    if section == SectionId::Shortcuts {
        post(Message::RecorderStep(
            target.clone(),
            Some(Edit::Toggle(true)),
        ));
        // Let the recording prompt finish before listening for the refusal.
        let _ = page();
        sleep(Duration::from_millis(800));
    }
    let mut events = NoticeEvents::listen();
    for _ in 0..2 {
        let edit = Edit::Text(input.to_owned());
        post(if section == SectionId::Shortcuts {
            Message::RecorderStep(target.clone(), Some(edit))
        } else {
            Message::Control(target.clone(), edit)
        });
        let tree = page();
        let reason = tree
            .nodes()
            .find(|node| node.id.name() == Some(line) && node.id.key("row") == target.key("row"))
            .expect("the refusal appears under the edited row");
        let words = reason.text.as_ref().unwrap().resolve(&localizer);
        sleep(Duration::from_millis(800));
        events.check(Some(&words));
        // Reading the page sends a component message and runs the view again.
        let _ = page();
        sleep(Duration::from_millis(600));
        events.check(None);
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
