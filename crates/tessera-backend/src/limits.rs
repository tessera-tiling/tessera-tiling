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
/// Shell modes in which registered accelerators are active.
pub const HOTKEY_MODES: u32 = 3;

#[cfg(test)]
mod tests {
    use super::{INDICATOR_ATTENTION_ICON, INDICATOR_ORGANIZING_OPACITY};

    #[test]
    fn indicator_opacity_matches_organizing_state() {
        assert_eq!(INDICATOR_ORGANIZING_OPACITY, [110, 255]);
    }

    #[test]
    fn indicator_attention_selects_a_warning_icon() {
        assert_eq!(
            INDICATOR_ATTENTION_ICON,
            [None, Some("dialog-warning-symbolic")]
        );
    }

    #[test]
    fn accelerator_policy_limits_registration_and_active_grabs() {
        assert_eq!(super::MAX_HOTKEYS_PER_REQUEST, 256);
        assert_eq!(super::MAX_HOTKEY_GRABS, 256);
        assert_eq!(super::HOTKEY_MODES, 3);
    }
}
