// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn session_recorder_sheet_targets_the_contributed_row() {
    let id = content_id()
        .keyed("page", "window-sessions")
        .keyed("row", "Morning")
        .child("controls")
        .child("recorder");
    let row = TreeNode::new(id.clone(), NodeKind::ShortcutRecorder)
        .with_subject(TextRef::verbatim("Morning"))
        .with_recording(true);
    let (target, _) = recording_of(&row).expect("the recording opens a sheet");
    let sheet = dialogs::question_id(&dialogs::window_id(), "shortcuts-change");
    assert_eq!(
        stand_in(&RefCell::new(Some(target)), &sheet.child("recorder")),
        id
    );
}

#[test]
fn session_recorder_press_opens_sheet_and_routes_its_keys() {
    use tessera_ui::preferences::chord::ChordMods;
    use tessera_ui::toolkit::recorder::{CaptureTransition, RawKeyStroke, ShortcutCaptureMachine};
    use tessera_ui_test_support::conformance::session_recorder::{
        Gesture, SessionRow, assert_session_recorder,
    };
    let mut row = SessionRow::default();
    let sheet = dialogs::question_id(&dialogs::window_id(), "shortcuts-change");
    let mut capture = ShortcutCaptureMachine::new();
    let shortcuts = recorder_id(&shortcuts_page(&content_id()), "Morning");
    assert_eq!(crate::peers::recorder_press(&shortcuts), None);
    assert_session_recorder(|gesture| {
        let node = row.node();
        match gesture {
            Gesture::Draw => assert_eq!(node.kind, NodeKind::ShortcutRecorder),
            Gesture::Press => {
                row.receive(&node.id, crate::peers::recorder_press(&node.id).unwrap());
                assert!(recording_of(&row.node()).is_some());
                capture.begin();
            }
            Gesture::ControlAltK | Gesture::Escape => {
                let (target, _) = recording_of(&node).expect("sheet is open");
                let escape = matches!(gesture, Gesture::Escape);
                let stroke = RawKeyStroke {
                    key: crate::preferences::pages::shortcuts::chord_key(
                        if escape { 53 } else { 40 },
                        (!escape).then_some('k'),
                    ),
                    mods: ChordMods {
                        control: !escape,
                        alt: !escape,
                        ..ChordMods::default()
                    },
                    pressed: true,
                };
                let input = match capture.handle_key_stroke(stroke) {
                    CaptureTransition::Committed(keys) => Edit::Text(keys),
                    CaptureTransition::Cancelled => Edit::Toggle(false),
                    other => panic!("unexpected key {other:?}"),
                };
                let id = stand_in(&RefCell::new(Some(target)), &sheet.child("recorder"));
                row.receive(&id, input);
            }
        }
        (recording_of(&row.node()).is_some(), row.observed().1)
    });
}
