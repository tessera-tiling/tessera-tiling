// SPDX-License-Identifier: GPL-3.0-or-later
//! The chord capture of the shortcut recorder that is recording. Every press is stepped through
//! the core's [`ShortcutCaptureMachine`] on the key callback itself, so the callback can tell WinUI
//! whether the recorder keeps the press or lets it reach the focus (Tab leaves the recorder).

use tessera_ui::preferences::chord::accelerator_of;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::recorder::{
    CaptureTransition, KeyCaptureTranslator, ShortcutCaptureMachine,
};
use tessera_ui_platform_windows::{Win32KeyCaptureTranslator, Win32KeyEvent};

use std::collections::VecDeque;
use tessera_ui::preferences::window_controller::WindowInput;

/// Cancel before another control edits. A late focus loss from the previous
/// recorder must not cancel the one that just started.
pub(super) fn enqueue(
    queue: &mut VecDeque<WindowInput>,
    input: WindowInput,
    active: impl FnOnce() -> Option<NodeId>,
) {
    if let WindowInput::Edit(target, edit) = &input
        && !matches!(edit, Edit::Toggle(false))
        && let Some(id) = active()
        && &id != target
    {
        queue.push_back(WindowInput::Edit(id, Edit::Toggle(false)));
    }
    queue.push_back(input);
}

/// The recorder being recorded and its capture.
#[derive(Debug, Default)]
pub(crate) struct RecorderCapture(Option<(NodeId, ShortcutCaptureMachine)>);

impl RecorderCapture {
    /// Hands `event` on recorder `id` to the core and answers what the core decided; a capture
    /// the core ended starts over on the next press.
    pub(crate) fn step(&mut self, id: &NodeId, event: &Win32KeyEvent) -> CaptureTransition {
        if self.0.as_ref().is_none_or(|(known, _)| known != id) {
            let mut machine = ShortcutCaptureMachine::new();
            machine.begin();
            self.0 = Some((id.clone(), machine));
        }
        let Some((_, machine)) = &mut self.0 else {
            return CaptureTransition::Ignored;
        };
        let transition = machine.handle_native(&Win32KeyCaptureTranslator, event);
        if !machine.is_active() {
            self.0 = None;
        }
        transition
    }
}

/// Whether the recorder keeps the press from WinUI: a press the core leaves on, ignores or reads
/// only as held modifiers goes on to the focused control.
pub(crate) const fn keeps_press(transition: &CaptureTransition) -> bool {
    !matches!(
        transition,
        CaptureTransition::Left
            | CaptureTransition::Ignored
            | CaptureTransition::PreviewModifiers(_)
    )
}

/// What the recorder reports to the window.
#[derive(Debug, PartialEq)]
pub(crate) enum Report {
    Edit(Edit),
    /// The core ends the recording and names the place of the focus.
    Escape,
}

/// What the recorder reports for `transition` on `event`: a chord or a clear is the new value, a
/// cancel is the Escape key, a leave ends the recording, and a press without a modifier goes to
/// the core as the bare key, which the core refuses under the row while the recording goes on.
pub(crate) fn report_of(transition: CaptureTransition, event: &Win32KeyEvent) -> Option<Report> {
    let edit = match transition {
        CaptureTransition::Cancelled => return Some(Report::Escape),
        CaptureTransition::Committed(text) => Some(Edit::Text(text)),
        CaptureTransition::Cleared => Some(Edit::Text(String::new())),
        CaptureTransition::Left => Some(Edit::Toggle(false)),
        CaptureTransition::RejectedNeedsModifier => Win32KeyCaptureTranslator
            .translate(event)
            .and_then(|stroke| accelerator_of(stroke.mods, stroke.key))
            .map(Edit::Text),
        CaptureTransition::PreviewModifiers(_) | CaptureTransition::Ignored => None,
    };
    edit.map(Report::Edit)
}

/// The input of the core for `report` of the recorder `id`, while `recording` listens. An Escape
/// that comes after its recording ended is dropped: it would close the window.
pub(crate) fn input_of(
    id: NodeId,
    report: Report,
    recording: Option<&NodeId>,
) -> Option<WindowInput> {
    match report {
        Report::Edit(edit) => Some(WindowInput::Edit(id, edit)),
        Report::Escape => (recording == Some(&id)).then_some(WindowInput::Escape),
    }
}

#[cfg(test)]
mod queue_tests {
    use super::*;
    use tessera_ui::toolkit::id::Surface;
    use tessera_ui_test_support::assert_eq;

    #[test]
    fn rename_receives_the_press_and_typed_text_after_recording_stops() {
        use tessera_ui_test_support::conformance::session_recorder::SessionRow;

        let row = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .keyed("page", "window-sessions")
            .child("sessions")
            .child("card")
            .keyed("row", "Morning");
        let controls = row.child("controls");
        let rename = controls.child("rename");
        let field = controls.child("rename-field");
        for active in [
            SessionRow::id(),
            row.child("copy").child("shortcut").child("recorder"),
        ] {
            let mut session = SessionRow::default();
            session.receive(&SessionRow::id(), Edit::Toggle(true));
            let mut queue = VecDeque::new();
            enqueue(
                &mut queue,
                WindowInput::Edit(rename.clone(), Edit::Press),
                || Some(active.clone()),
            );
            let Some(WindowInput::Edit(id, edit)) = queue.pop_front() else {
                panic!("expected cancellation before Rename");
            };
            assert_eq!(id, active);
            assert_eq!(edit, Edit::Toggle(false));
            session.receive(&SessionRow::id(), edit);
            assert_eq!(session.observed(), (false, String::new()));
            assert!(
                matches!(queue.pop_front(), Some(WindowInput::Edit(id, Edit::Press)) if id == rename)
            );
            assert!(queue.is_empty());
            let mut typed = String::new();
            enqueue(
                &mut queue,
                WindowInput::Edit(field.clone(), Edit::Text("Evening".into())),
                || None,
            );
            if let Some(WindowInput::Edit(id, Edit::Text(text))) = queue.pop_front() {
                assert_eq!(id, field);
                typed = text;
            }
            assert_eq!(typed, "Evening");
            assert!(queue.is_empty());
        }
    }

    #[test]
    fn shortcuts_search_and_button_edits_follow_cancellation() {
        let page = NodeId::root(Surface::Preferences).child("shortcuts");
        let active = page.child("recorder");
        for (target, edit) in [
            (page.child("search"), Edit::Text("tile".into())),
            (page.child("clear"), Edit::Press),
        ] {
            let mut queue = VecDeque::new();
            enqueue(
                &mut queue,
                WindowInput::Edit(target.clone(), edit.clone()),
                || Some(active.clone()),
            );
            assert!(
                matches!(queue.pop_front(), Some(WindowInput::Edit(id, Edit::Toggle(false))) if id == active)
            );
            assert!(
                matches!(queue.pop_front(), Some(WindowInput::Edit(id, value)) if id == target && value == edit)
            );
            assert!(queue.is_empty());
        }
    }

    #[test]
    fn late_blur_session_answer_and_recorder_press_leave_capture_alone() {
        use tessera_ui::preferences::PreferencesChange;
        let active = NodeId::root(Surface::Preferences).child("recorder");
        let previous = active.child("previous");
        let mut queue = VecDeque::new();
        for input in [
            WindowInput::Edit(previous.clone(), Edit::Toggle(false)),
            WindowInput::ChangeAnswered(PreferencesChange::Relaunch, Ok(())),
            WindowInput::Edit(active.clone(), Edit::Toggle(true)),
        ] {
            enqueue(&mut queue, input, || Some(active.clone()));
        }
        assert!(
            matches!(queue.pop_front(), Some(WindowInput::Edit(id, Edit::Toggle(false))) if id == previous)
        );
        assert!(matches!(
            queue.pop_front(),
            Some(WindowInput::ChangeAnswered(_, Ok(())))
        ));
        assert!(
            matches!(queue.pop_front(), Some(WindowInput::Edit(id, Edit::Toggle(true))) if id == active)
        );
        assert!(queue.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::preferences::chord::ChordMods;
    use tessera_ui::toolkit::id::Surface;
    use tessera_ui_test_support::assert_eq;

    const TAB: u32 = 0x09;
    const ESCAPE: u32 = 0x1B;

    fn press(virtual_key: u32, mods: ChordMods) -> Win32KeyEvent {
        Win32KeyEvent {
            virtual_key,
            mods,
            pressed: true,
        }
    }

    fn recorder() -> NodeId {
        NodeId::root(Surface::Preferences).child("recorder")
    }

    fn edit_of(transition: CaptureTransition, event: &Win32KeyEvent) -> Option<Edit> {
        match report_of(transition, event)? {
            Report::Edit(edit) => Some(edit),
            Report::Escape => panic!("Escape is not an edit"),
        }
    }

    #[test]
    fn a_letter_without_a_modifier_goes_to_the_core_as_the_bare_key() {
        let mut capture = RecorderCapture::default();
        let letter = press(u32::from(b'A'), ChordMods::default());
        let transition = capture.step(&recorder(), &letter);
        assert_eq!(transition, CaptureTransition::RejectedNeedsModifier);
        assert!(keeps_press(&transition), "the letter is typed nowhere");
        assert_eq!(
            edit_of(transition, &letter),
            Some(Edit::Text("a".to_owned())),
            "the core refuses the bare key and says a modifier is needed"
        );
        let control_alt = ChordMods {
            control: true,
            alt: true,
            ..ChordMods::default()
        };
        let chord = press(u32::from(b'J'), control_alt);
        assert_eq!(
            edit_of(capture.step(&recorder(), &chord), &chord),
            Some(Edit::Text("<Control><Alt>j".to_owned())),
            "the same capture records the next combination"
        );
    }

    #[test]
    fn tab_leaves_the_recorder_and_reaches_the_focus() {
        let mut capture = RecorderCapture::default();
        let tab = press(TAB, ChordMods::default());
        let transition = capture.step(&recorder(), &tab);
        assert_eq!(transition, CaptureTransition::Left);
        assert!(!keeps_press(&transition), "WinUI moves the focus on Tab");
        assert_eq!(edit_of(transition, &tab), Some(Edit::Toggle(false)));
    }

    #[test]
    fn escape_cancels_and_is_kept_from_the_window() {
        let mut capture = RecorderCapture::default();
        let escape = press(ESCAPE, ChordMods::default());
        let transition = capture.step(&recorder(), &escape);
        assert_eq!(transition, CaptureTransition::Cancelled);
        assert!(
            keeps_press(&transition),
            "Escape does not also close the window"
        );
        assert_eq!(report_of(transition, &escape), Some(Report::Escape));
        assert!(matches!(
            input_of(recorder(), Report::Escape, Some(&recorder())),
            Some(WindowInput::Escape)
        ));
    }

    #[test]
    fn a_late_escape_of_a_recorder_does_not_reach_the_window() {
        let other = recorder().child("other");
        for recording in [None, Some(&other)] {
            assert!(input_of(recorder(), Report::Escape, recording).is_none());
        }
    }

    #[cfg(windows)]
    #[test]
    fn session_recorder_installs_capture_only_while_listening() {
        use super::super::component::recording_recorder;
        use tessera_ui_test_support::conformance::session_recorder::{
            Gesture, SessionRow, assert_session_recorder,
        };
        let mut row = SessionRow::default();
        let mut capture = RecorderCapture::default();
        assert_session_recorder(|gesture| {
            let node = row.node();
            match gesture {
                Gesture::Draw => assert!(super::super::component::page_has_recorder(&node)),
                Gesture::Press => row.receive(&node.id, Edit::Toggle(true)),
                Gesture::ControlAltK | Gesture::Escape => {
                    let id = recording_recorder(&node).expect("chrome installs capture");
                    let key = if matches!(gesture, Gesture::Escape) {
                        press(ESCAPE, ChordMods::default())
                    } else {
                        press(
                            u32::from(b'K'),
                            ChordMods {
                                control: true,
                                alt: true,
                                ..ChordMods::default()
                            },
                        )
                    };
                    match report_of(capture.step(&id, &key), &key).expect("captured key") {
                        Report::Edit(edit) => row.receive(&id, edit),
                        Report::Escape => row.receive(&id, Edit::Toggle(false)),
                    }
                }
            }
            (recording_recorder(&row.node()).is_some(), row.observed().1)
        });
    }
}
