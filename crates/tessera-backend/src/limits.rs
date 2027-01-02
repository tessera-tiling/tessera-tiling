// SPDX-License-Identifier: GPL-3.0-or-later
//! Resource bounds shared by the core and its platform adapters.

/// Largest IPC frame payload, in bytes.
pub const MAX_FRAME_BYTES: usize = 1_048_576;
/// Maximum number of windows in one backend inventory page.
pub const MAX_WINDOWS_PER_PAGE: usize = 256;

/// Maximum number of pages in one backend inventory snapshot.
pub const MAX_SNAPSHOT_PAGES: usize = 1024;

/// Per-peer request budget: requests a peer may send back to back.
pub const RATE_BURST: f64 = 256.0;
/// Sustained requests per second before a peer is dropped.
pub const RATE_PER_SECOND: f64 = 128.0;
/// Request bytes a peer may send back to back; at least one maximal frame.
pub const BYTES_BURST: f64 = 2.0 * MAX_FRAME_BYTES as f64;
/// Sustained request bytes per second.
pub const BYTES_PER_SECOND: f64 = MAX_FRAME_BYTES as f64;

/// Upper bound on retained operation trace records per session.
pub const MAX_TRACE_RECORDS: usize = 1024;

/// Upper bound of `read` calls one wake-pipe drain performs.
pub const MAX_DRAIN_READS: usize = 1024;
/// Bytes read in each wake-pipe drain call.
pub const WAKE_DRAIN_BUFFER_BYTES: usize = 64;

/// Indicator opacity when organization is off and on, respectively.
pub const INDICATOR_ORGANIZING_OPACITY: [u8; 2] = [110, 255];

/// Indicator menu icon when attention is absent and present, respectively.
pub const INDICATOR_ATTENTION_ICON: [Option<&str>; 2] = [None, Some("dialog-warning-symbolic")];

/// Maximum accelerators submitted in one request.
pub const MAX_HOTKEYS_PER_REQUEST: usize = 256;
/// Maximum accelerators held concurrently by one extension.
pub const MAX_HOTKEY_GRABS: usize = 256;
/// Shell modes in which registered accelerators are active: GNOME `Shell.ActionMode`, where 3 is
/// the normal desktop (1) and the overview (2).
pub const HOTKEY_MODES: u32 = 3;

/// Maximum indicator menu entries, including submenu entries.
pub const MAX_INDICATOR_ITEMS: usize = 64;
/// Maximum indicator submenu depth.
pub const MAX_INDICATOR_DEPTH: usize = 2;
/// Maximum indicator label, tooltip or hint length in characters.
pub const MAX_INDICATOR_TEXT: usize = 256;
/// Indicator image size in straight-alpha RGBA bytes.
pub const INDICATOR_IMAGE_BYTES: usize =
    tessera_core::shell::INDICATOR_IMAGE_WIDTH * tessera_core::shell::INDICATOR_IMAGE_HEIGHT * 4;
/// Indicator shortcut hint opacity.
pub const INDICATOR_HINT_OPACITY: u8 = 178;
/// Indicator shortcut hint left padding in pixels.
pub const INDICATOR_HINT_PADDING_PX: u32 = 24;
/// Fallback indicator icon when image pixels are absent.
pub const INDICATOR_FALLBACK_ICON: &str = "view-grid-symbolic";

/// Concurrent peers a shell extension tracks; beyond it a newcomer needs a peer to make room.
pub const MAX_EXTENSION_CONNECTIONS: usize = 8;
/// Largest installed component file that is read; a larger one is unreadable. The shipped script
/// is ~19 KiB, so this leaves room for an edited copy while a device or a huge file cannot grow
/// memory.
pub const MAX_INSTALLED_COMPONENT_BYTES: usize = 1 << 20;
/// What a shell extension does with a new peer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PeerAdmission {
    Accept,
    /// Drop the tracked peer at this position, then accept.
    Evict(usize),
    Refuse,
}

/// Judges a new peer against the tracked ones, oldest first, each `true` once it has handshaken:
/// at the cap the oldest peer that has not handshaken makes room, else the newcomer is refused.
#[must_use]
pub fn admit_peer(handshaken: &[bool]) -> PeerAdmission {
    if handshaken.len() < MAX_EXTENSION_CONNECTIONS {
        return PeerAdmission::Accept;
    }
    handshaken
        .iter()
        .position(|done| !done)
        .map_or(PeerAdmission::Refuse, PeerAdmission::Evict)
}
/// Seconds from accept to a completed handshake before a shell extension drops the peer.
pub const EXTENSION_HANDSHAKE_DEADLINE_S: u32 = 8;
/// Seconds a handshaken peer may stay silent: the protocol has no keepalive, so a daemon that only
/// listens is dropped too and the connector redials under a new epoch.
pub const EXTENSION_IDLE_DEADLINE_S: u32 = 600;
/// A declared maximum size at or above this, or not positive, limits nothing on that axis.
pub const UNLIMITED_WINDOW_EXTENT: u32 = 16_384;
/// Compositor scripts restore a maximized window before applying a tiled frame.
pub const UNMAXIMIZE_BEFORE_MOVE: bool = true;
/// Maximum bytes requested for one X11 property payload.
pub const MAX_PROPERTY_PAYLOAD_BYTES: usize = 65_536;

#[cfg(test)]
mod admission_tests {
    use super::{MAX_EXTENSION_CONNECTIONS, PeerAdmission, admit_peer};

    #[test]
    fn at_the_cap_the_oldest_unhandshaken_peer_makes_room() {
        let mut peers = vec![true; MAX_EXTENSION_CONNECTIONS];
        assert_eq!(admit_peer(&peers[1..]), PeerAdmission::Accept);
        assert_eq!(admit_peer(&peers), PeerAdmission::Refuse);
        peers[3] = false;
        peers[5] = false;
        assert_eq!(admit_peer(&peers), PeerAdmission::Evict(3));
    }
}
