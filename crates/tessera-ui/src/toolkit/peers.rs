// SPDX-License-Identifier: GPL-3.0-or-later
//! The peer of a node: the native object a provider library makes for it. A peer keeps what
//! the tree cannot hold (focus, scroll, text in edit, an open dialog) and reports to the view
//! model with neutral events only, through the [`EventSink`](super::event::EventSink) its
//! factory got. HUD, tray and notifier peers are the traits that already
//! exist for them ([`HudSurface`](crate::HudSurface),
//! [`NativeTrayBackend`](crate::NativeTrayBackend),
//! [`NativeNotificationBackend`](crate::notification::NativeNotificationBackend)), joined
//! with [`Peer`] in [`ToolkitFactory`](super::factory::ToolkitFactory).

use super::component::Live;
use super::factory::ResolvedNode;
use super::id::NodeId;

mod toast;
pub use toast::{
    NoticeWindow, ToastChange, ToastFrame, ToastScheme, ToastWidth, iced_toast_frames,
    toast_is_high_priority, toast_outline,
};

/// What every peer does when the tree changes around it. It keeps its identity through all
/// three, so the focus, the scroll and the text in edit survive.
pub trait Peer {
    /// Applies the node as it is now. The one writer of node values: the realizer calls it
    /// right after the factory made the peer and on every later change, so a created peer and
    /// a patched one show the same node alike.
    fn update(&mut self, node: &ResolvedNode);
    /// Puts the peer at `index` among the children of its parent, as the earlier patches of
    /// the same realization left them, placed as a peer created at that index would be.
    fn move_to(&mut self, index: usize);
    /// The node left the tree: detaches the peer from what holds it.
    fn remove(&mut self);
    /// The text of the live node changed to `text`: tell a screen reader once, as `live`
    /// asks. The realizer calls it once per change, after the update; the peer keeps no record
    /// of what it told. A library with no such path tells nothing.
    fn announce(&mut self, _text: &str, _live: Live) {}
}

/// A window: the Preferences window.
pub trait WindowPeer: Peer {
    /// Shows the window.
    fn present(&mut self);
    /// Closes the window.
    fn close(&mut self);
}

/// A scrolling list of rows.
pub trait ListPeer: Peer {
    /// Scrolls the row `row` into view.
    fn scroll_to(&mut self, row: &NodeId);
}

/// A card drawn with the card values of the realization: all it does is
/// [`Peer::update`].
pub trait CardPeer: Peer {}

/// The area board, whose drag state lives in the peer; the view model gets the result.
pub trait BoardPeer: Peer {}

/// A diagram or a preview drawn with the drawn values of the realization: all it does is
/// [`Peer::update`].
pub trait DiagramPeer: Peer {}

/// A modal dialog, a question, a sheet or another secondary surface. It stays alive across
/// `present` and `close`, so a form built once opens again.
pub trait DialogPeer: Peer {
    /// Shows it over the window that holds its node.
    fn present(&mut self);
    /// Closes it; nothing happens when it is closed.
    fn close(&mut self);
    /// Whether it is on screen.
    fn is_open(&self) -> bool;
}

/// The transient message at the foot of a window.
pub trait ToastPeer: Peer {
    /// Takes the toast away before its time.
    fn dismiss(&mut self);
}

/// The control that records a key chord; the chord in progress lives here until it becomes a
/// neutral event.
pub trait ShortcutRecorderPeer: Peer {
    /// Drops the chord in progress.
    fn cancel(&mut self);
}

/// The search field and its popup of results.
pub trait SearchPeer: Peer {
    /// Moves the focus into the field.
    fn focus(&mut self);
}
