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

pub(crate) enum RecorderInteraction<'a> {
    Control(&'a NodeId),
    FieldFocus(bool),
    LostFocus(&'a NodeId),
}

impl RecorderInteraction<'_> {
    pub(crate) fn cancellation(&self, _active: &NodeId) -> Option<Edit> {
        None
    }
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

/// The edit the recorder reports for `transition` on `event`: a chord or a clear is the new
/// value, a cancel or a leave ends the recording, and a press without a modifier goes to the core
/// as the bare key, which the core refuses under the row while the recording goes on.
pub(crate) fn edit_of(transition: CaptureTransition, event: &Win32KeyEvent) -> Option<Edit> {
    match transition {
        CaptureTransition::Committed(text) => Some(Edit::Text(text)),
        CaptureTransition::Cleared => Some(Edit::Text(String::new())),
        CaptureTransition::Cancelled | CaptureTransition::Left => Some(Edit::Toggle(false)),
        CaptureTransition::RejectedNeedsModifier => Win32KeyCaptureTranslator
            .translate(event)
            .and_then(|stroke| accelerator_of(stroke.mods, stroke.key))
            .map(Edit::Text),
        CaptureTransition::PreviewModifiers(_) | CaptureTransition::Ignored => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::preferences::chord::ChordMods;
    use tessera_ui::toolkit::id::Surface;
    use tessera_ui_test_support::assert_eq;

    #[test]
    fn another_control_or_field_focus_cancels_without_saving_on_both_pages() {
        for page in ["sessions", "shortcuts"] {
            let root = NodeId::root(Surface::Preferences).child(page);
            let active = root.child("recorder");
            let button = root.child("rename");
            assert_eq!(
                RecorderInteraction::Control(&button).cancellation(&active),
                Some(Edit::Toggle(false))
            );
            assert_eq!(
                RecorderInteraction::FieldFocus(true).cancellation(&active),
                Some(Edit::Toggle(false))
            );
            assert_eq!(
                RecorderInteraction::LostFocus(&active).cancellation(&active),
                Some(Edit::Toggle(false))
            );
            for interaction in [
                RecorderInteraction::Control(&active),
                RecorderInteraction::FieldFocus(false),
                RecorderInteraction::LostFocus(&button),
            ] {
                assert_eq!(interaction.cancellation(&active), None);
            }
        }
    }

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
        assert_eq!(edit_of(transition, &escape), Some(Edit::Toggle(false)));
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
                    row.receive(
                        &id,
                        edit_of(capture.step(&id, &key), &key).expect("captured key"),
                    );
                }
            }
            (recording_recorder(&row.node()).is_some(), row.observed().1)
        });
    }
}
