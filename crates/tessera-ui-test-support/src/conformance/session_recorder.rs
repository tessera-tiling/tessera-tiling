// SPDX-License-Identifier: GPL-3.0-or-later
//! Contributed shortcut rows on GTK, Adwaita, Qt, WinUI and AppKit.
//! iced is unsupported because its recorder cannot receive keys.

use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::recorder::{RecordingEdit, record};
use tessera_ui::toolkit::component::{NodeKind, NodeState, TextRef, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};

/// Gestures on the same row, including a second recording after a successful one.
#[derive(Clone, Copy, Debug)]
pub enum Gesture {
    Draw,
    Press,
    ControlAltK,
    Escape,
}

/// Each adapter reports whether the recorder listens and the shortcut the row holds.
pub fn assert_session_recorder(mut drive: impl FnMut(Gesture) -> (bool, String)) {
    use Gesture::{ControlAltK, Draw, Escape, Press};
    let keys = "<Control><Alt>k";
    for (gesture, listening, held) in [
        (Draw, false, ""),
        (Press, true, ""),
        (ControlAltK, false, keys),
        (Press, true, keys),
        (Escape, false, keys),
    ] {
        assert_eq!(drive(gesture), (listening, held.to_owned()), "{gesture:?}");
    }
}

/// A minimal contributed page for adapters that exercise the peers directly.
#[derive(Default)]
pub struct SessionRow {
    recording: Option<String>,
    held: String,
}

impl SessionRow {
    #[must_use]
    pub fn id() -> NodeId {
        NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .keyed("page", "window-sessions")
            .child("sessions")
            .child("card")
            .keyed("row", "Morning")
            .child("controls")
            .child("recorder")
    }

    #[must_use]
    pub fn node(&self) -> TreeNode {
        TreeNode::new(Self::id(), NodeKind::ShortcutRecorder)
            .with_text(TextRef::verbatim("Set shortcut"))
            .with_subject(TextRef::verbatim("Morning"))
            .with_state(NodeState::Text(self.held.clone()))
            .with_recording(self.recording.is_some())
    }

    pub fn receive(&mut self, id: &NodeId, input: Edit) {
        assert_eq!(id, &Self::id());
        if matches!(input, Edit::Text(_)) {
            assert!(self.recording.is_some());
        }
        if let RecordingEdit::Accepted(text) = record(&mut self.recording, "Morning", input) {
            self.held = text;
        }
    }

    #[must_use]
    pub fn observed(&self) -> (bool, String) {
        (self.recording.is_some(), self.held.clone())
    }
}
