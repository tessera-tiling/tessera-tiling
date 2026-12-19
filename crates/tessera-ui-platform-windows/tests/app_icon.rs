// SPDX-License-Identifier: GPL-3.0-or-later
//! The About mark, the title bar and the tray show the real Tessera icon, not the stand-in.

use tessera_ui::tray::ICON_SIZES;
use tessera_ui_platform_windows::app_icon::{self, ICO};

const TRAY: [&[u8]; 3] = [
    include_bytes!("../../tessera-ui/assets/tray/tessera-tray-16.png"),
    include_bytes!("../../tessera-ui/assets/tray/tessera-tray-24.png"),
    include_bytes!("../../tessera-ui/assets/tray/tessera-tray-32.png"),
];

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
fn the_tray_mark_is_the_exe_icon_frame() {
    for (png, side) in TRAY.into_iter().zip(ICON_SIZES) {
        assert_eq!(app_icon::frame_for(side), Some(png), "tray {side}");
    }
}
