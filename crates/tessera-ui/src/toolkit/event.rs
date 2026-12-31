// SPDX-License-Identifier: GPL-3.0-or-later
//! What a view model receives from any peer: neutral events only, never a toolkit signal.

use std::rc::Rc;

use super::id::NodeId;
use crate::TrayAction;
use crate::preferences::edit::Edit;
use crate::preferences::{OrderArrow, PreferencesChange};

pub mod reorder;
pub mod routing;

/// What the reader did to a notice (a HUD card or a notification).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NoticeEvent {
    Dismissed,
    Activated,
}

/// The one input type of the view model. State of a control in edit (a half-typed
/// field, a recorded key in progress) stays in the peer until it becomes one of these.
#[derive(Clone, Debug, PartialEq)]
pub enum UiEvent {
    Preferences(PreferencesChange),
    Tray(TrayAction),
    Notification(NoticeEvent),
    Hud(NoticeEvent),
    /// The user acted on the control `node`: what its native control read, nothing decided.
    /// `tessera-ui` turns it into a change with
    /// [`control_change`](super::input::control_change).
    Control {
        node: NodeId,
        input: Edit,
    },
    /// The reader pressed Alt and `arrow` on the node `node` to move what it shows one place
    /// (a layout of the cycle, an area rule). The window turns it into
    /// [`WindowInput::Reorder`](crate::preferences::window_controller::WindowInput::Reorder).
    Reorder {
        node: NodeId,
        arrow: OrderArrow,
    },
    /// The reader dragged the row `node` and dropped it onto the row `onto`. The window turns it
    /// into [`WindowInput::Drop`](crate::preferences::window_controller::WindowInput::Drop).
    Drop {
        node: NodeId,
        onto: NodeId,
    },
}

/// The only way a peer reports input. The composition root hands one to the factory when it
/// builds it, and every peer the factory makes sends its events through it.
pub type EventSink = Rc<dyn Fn(UiEvent)>;

impl From<PreferencesChange> for UiEvent {
    fn from(change: PreferencesChange) -> Self {
        Self::Preferences(change)
    }
}

impl From<TrayAction> for UiEvent {
    fn from(action: TrayAction) -> Self {
        Self::Tray(action)
    }
}
