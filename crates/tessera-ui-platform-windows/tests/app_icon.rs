// SPDX-License-Identifier: GPL-3.0-or-later
//! The About mark and title bar use the executable's approved window icon frames.

use tessera_ui::tray::ICON_SIZES;
use tessera_ui_platform_windows::app_icon::{self, ICO};
use tessera_ui_test_support::{assert_eq, assert_ne};

#[test]
fn the_about_mark_frame_is_a_png_of_the_exe_icon() {
    for side in ICON_SIZES.into_iter().chain([48, 64, 96, 128, 256, 512]) {
        let frame = app_icon::frame_for(side).expect("a frame");
        assert!(frame.starts_with(b"\x89PNG"), "side {side}");
        assert!(ICO.windows(frame.len()).any(|w| w == frame));
    }
    assert_ne!(app_icon::frame_for(48), app_icon::frame_for(128));
}

#[test]
fn the_window_mark_uses_the_smallest_frame_that_fits() {
    let cases = [
        (16, 16),
        (24, 24),
        (32, 32),
        (48, 48),
        (64, 64),
        (128, 128),
        (256, 256),
        (0, 16),
        (15, 16),
        (17, 24),
        (23, 24),
        (25, 32),
        (31, 32),
        (33, 48),
        (49, 64),
        (65, 128),
        (129, 256),
        (255, 256),
        (257, 256),
        (512, 256),
        (u32::MAX, 256),
    ];
    for (requested, expected) in cases {
        let frame = app_icon::frame_for(requested).expect("a window icon frame");
        assert!(frame.starts_with(b"\x89PNG"));
        let width = u32::from_be_bytes(frame[16..20].try_into().expect("PNG width"));
        let height = u32::from_be_bytes(frame[20..24].try_into().expect("PNG height"));
        assert_eq!(
            (width, height),
            (expected, expected),
            "requested {requested}"
        );
    }
}
