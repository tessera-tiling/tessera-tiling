// SPDX-License-Identifier: GPL-3.0-or-later
//! The modal dialog and sheet peers: a confirmation dialog and the sheet the core opens over a page.

use super::*;

/// The peer of a neutral [`NodeKind::Sheet`] surface, hosted in an in-window `ContentDialog`
/// while keeping its own identity, name, enabled state, and open/close lifecycle apart from
/// questions and generic dialogs.
#[derive(Clone, Debug)]
pub struct WinUiSheetPeer {
    pub(super) open: bool,
    pub(super) accessible_name: Option<String>,
    pub(super) enabled: bool,
}

impl WinUiSheetPeer {
    pub(super) fn from_node(node: &ResolvedNode) -> Self {
        Self {
            open: false,
            accessible_name: Self::resolve_name(node),
            enabled: node.enabled,
        }
    }

    pub(super) fn resolve_name(node: &ResolvedNode) -> Option<String> {
        if node.decorative {
            None
        } else {
            node.accessible_name.clone().or_else(|| node.text.clone())
        }
    }

    pub const fn control(&self) -> &'static str {
        WinUiProfile::control(NodeKind::Sheet)
    }

    pub const fn kind(&self) -> NodeKind {
        NodeKind::Sheet
    }

    pub fn accessible_name(&self) -> Option<&str> {
        self.accessible_name.as_deref()
    }

    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    pub const fn is_sheet(&self) -> bool {
        true
    }
}

impl Peer for WinUiSheetPeer {
    fn update(&mut self, node: &ResolvedNode) {
        self.accessible_name = Self::resolve_name(node);
        self.enabled = node.enabled;
    }

    fn move_to(&mut self, _index: usize) {}

    fn remove(&mut self) {
        self.open = false;
    }
}

impl DialogPeer for WinUiSheetPeer {
    fn present(&mut self) {
        self.open = true;
    }

    fn close(&mut self) {
        self.open = false;
    }

    fn is_open(&self) -> bool {
        self.open
    }
}

/// Realized secondary surface peer: distinguishes sheets ([`WinUiSheetPeer`]) from dialogs and
/// questions ([`WinUiPeer`]).
#[derive(Clone, Debug)]
pub enum WinUiDialogPeer {
    Dialog(WinUiPeer),
    Sheet(WinUiSheetPeer),
}

impl WinUiDialogPeer {
    pub const fn control(&self) -> &'static str {
        match self {
            Self::Dialog(peer) => peer.control(),
            Self::Sheet(peer) => peer.control(),
        }
    }

    pub const fn kind(&self) -> NodeKind {
        match self {
            Self::Dialog(peer) => peer.kind(),
            Self::Sheet(peer) => peer.kind(),
        }
    }

    pub fn accessible_name(&self) -> Option<&str> {
        match self {
            Self::Dialog(peer) => peer.accessible_name(),
            Self::Sheet(peer) => peer.accessible_name(),
        }
    }

    pub const fn enabled(&self) -> bool {
        match self {
            Self::Dialog(peer) => peer.enabled(),
            Self::Sheet(peer) => peer.enabled(),
        }
    }

    pub const fn is_sheet(&self) -> bool {
        matches!(self, Self::Sheet(_))
    }

    pub const fn as_sheet(&self) -> Option<&WinUiSheetPeer> {
        match self {
            Self::Sheet(sheet) => Some(sheet),
            Self::Dialog(_) => None,
        }
    }
}

impl Peer for WinUiDialogPeer {
    fn update(&mut self, node: &ResolvedNode) {
        match self {
            Self::Dialog(peer) => peer.update(node),
            Self::Sheet(peer) => peer.update(node),
        }
    }

    fn move_to(&mut self, index: usize) {
        match self {
            Self::Dialog(peer) => peer.move_to(index),
            Self::Sheet(peer) => peer.move_to(index),
        }
    }

    fn remove(&mut self) {
        match self {
            Self::Dialog(peer) => peer.remove(),
            Self::Sheet(peer) => peer.remove(),
        }
    }
}

impl DialogPeer for WinUiDialogPeer {
    fn present(&mut self) {
        match self {
            Self::Dialog(peer) => DialogPeer::present(peer),
            Self::Sheet(peer) => peer.present(),
        }
    }

    fn close(&mut self) {
        match self {
            Self::Dialog(peer) => DialogPeer::close(peer),
            Self::Sheet(peer) => peer.close(),
        }
    }

    fn is_open(&self) -> bool {
        match self {
            Self::Dialog(peer) => DialogPeer::is_open(peer),
            Self::Sheet(peer) => peer.is_open(),
        }
    }
}
