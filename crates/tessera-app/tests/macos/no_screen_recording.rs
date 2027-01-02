// SPDX-License-Identifier: GPL-3.0-or-later
//! Tessera never asks for the Screen Recording permission of macOS.

use tessera_app_test_support::harness::cli::cli_test_binary;
use tessera_app_test_support::harness::imports::{
    assert_never_asks_for_screen_recording, screen_recording,
};

#[test]
fn the_built_program_never_asks_for_screen_recording() {
    assert_never_asks_for_screen_recording(&cli_test_binary());
}

#[test]
fn each_way_to_read_the_screen_is_found_and_the_window_list_is_none() {
    let imports = "
                 (undefined) external _CGWindowListCopyWindowInfo (from CoreGraphics)
                 (undefined) external _CGWindowListCreateImageFromArray (from CoreGraphics)
                 (undefined) external _CGRequestScreenCaptureAccess (from CoreGraphics)
                 (undefined) external _OBJC_CLASS_$_SCStream (from ScreenCaptureKit)";
    let found = screen_recording(imports);
    assert_eq!(found.len(), 3, "{found:?}");
}
