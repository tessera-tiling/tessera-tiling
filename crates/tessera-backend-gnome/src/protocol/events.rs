// SPDX-License-Identifier: GPL-3.0-or-later
//! `GnomeEvent`: the events the extension pushes and how each one sequences.

use super::*;

/// Asynchronous events emitted by the extension to notify state changes.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", content = "payload", rename_all = "snake_case")]
pub enum GnomeEvent {
    WindowAppeared {
        seq: u64,
        epoch: u64,
        window_id: u64,
    },
    WindowDisappeared {
        seq: u64,
        epoch: u64,
        window_id: u64,
    },
    WindowFrameChanged {
        seq: u64,
        epoch: u64,
        window_id: u64,
        frame: WireRect,
    },
    WindowStateChanged {
        seq: u64,
        epoch: u64,
        window_id: u64,
        state: WindowStateDto,
    },
    WindowResizeStarted {
        seq: u64,
        epoch: u64,
        window_id: u64,
        frame: WireRect,
    },
    WindowResizeFinished {
        seq: u64,
        epoch: u64,
        window_id: u64,
        frame: WireRect,
    },
    /// The user began moving a window with the pointer or keyboard.
    WindowDragBegan {
        seq: u64,
        epoch: u64,
        window_id: u64,
        frame: WireRect,
    },
    /// The move ended; `x`, `y` are the pointer at the release.
    WindowDragEnded {
        seq: u64,
        epoch: u64,
        window_id: u64,
        x: i32,
        y: i32,
    },
    ActiveWindowChanged {
        seq: u64,
        epoch: u64,
        window_id: Option<u64>,
    },
    WorkspaceChanged {
        seq: u64,
        epoch: u64,
        workspace_id: u32,
    },
    /// A workspace was added, removed or reordered (GNOME workspaces are dynamic): `active_workspace`
    /// is the active index.
    WorkspacesChanged {
        seq: u64,
        epoch: u64,
        active_workspace: u32,
    },
    /// A grabbed accelerator was pressed; `hotkey_id` is the id `register_hotkeys` gave it.
    HotkeyTriggered {
        seq: u64,
        epoch: u64,
        hotkey_id: u32,
    },
    /// The user picked an entry of the panel indicator; `publish_seq` names the publication
    /// the entry was drawn from and `id` the entry in it.
    IndicatorActivated {
        seq: u64,
        epoch: u64,
        publish_seq: u64,
        id: u32,
    },
    OutputsChanged {
        seq: u64,
        epoch: u64,
    },
    SessionInvalidated {
        seq: u64,
        epoch: u64,
        reason: String,
    },
}

impl GnomeEvent {
    pub const fn seq(&self) -> u64 {
        match self {
            Self::WindowAppeared { seq, .. }
            | Self::WindowDisappeared { seq, .. }
            | Self::WindowFrameChanged { seq, .. }
            | Self::WindowStateChanged { seq, .. }
            | Self::WindowResizeStarted { seq, .. }
            | Self::WindowResizeFinished { seq, .. }
            | Self::WindowDragBegan { seq, .. }
            | Self::WindowDragEnded { seq, .. }
            | Self::ActiveWindowChanged { seq, .. }
            | Self::WorkspaceChanged { seq, .. }
            | Self::WorkspacesChanged { seq, .. }
            | Self::HotkeyTriggered { seq, .. }
            | Self::IndicatorActivated { seq, .. }
            | Self::OutputsChanged { seq, .. }
            | Self::SessionInvalidated { seq, .. } => *seq,
        }
    }

    pub const fn epoch(&self) -> u64 {
        match self {
            Self::WindowAppeared { epoch, .. }
            | Self::WindowDisappeared { epoch, .. }
            | Self::WindowFrameChanged { epoch, .. }
            | Self::WindowStateChanged { epoch, .. }
            | Self::WindowResizeStarted { epoch, .. }
            | Self::WindowResizeFinished { epoch, .. }
            | Self::WindowDragBegan { epoch, .. }
            | Self::WindowDragEnded { epoch, .. }
            | Self::ActiveWindowChanged { epoch, .. }
            | Self::WorkspaceChanged { epoch, .. }
            | Self::WorkspacesChanged { epoch, .. }
            | Self::HotkeyTriggered { epoch, .. }
            | Self::IndicatorActivated { epoch, .. }
            | Self::OutputsChanged { epoch, .. }
            | Self::SessionInvalidated { epoch, .. } => *epoch,
        }
    }
}

impl SequencedEvent for GnomeEvent {
    fn seq(&self) -> u64 {
        GnomeEvent::seq(self)
    }

    fn effect(&self) -> EventEffect {
        match self {
            Self::WindowFrameChanged {
                window_id, frame, ..
            } => EventEffect::Frame {
                window: *window_id,
                frame: frame.to_rect(),
            },
            Self::WindowDisappeared { window_id, .. } => {
                EventEffect::Disappeared { window: *window_id }
            }
            Self::SessionInvalidated { .. } => EventEffect::Invalidated,
            _ => EventEffect::Other,
        }
    }
}
