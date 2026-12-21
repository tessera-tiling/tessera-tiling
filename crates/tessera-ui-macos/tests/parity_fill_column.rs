// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]

#[allow(dead_code, clippy::items_after_test_module)]
#[path = "../examples/preferences_preview/dump.rs"]
mod dump;

use objc2_app_kit::{NSBezelStyle, NSColor};

#[test]
fn fill_column_ignores_a_bezel_color_the_automatic_style_does_not_paint() {
    let bezel =
        NSColor::colorWithSRGBRed_green_blue_alpha(210.0 / 255.0, 70.0 / 255.0, 30.0 / 255.0, 1.0);
    let background =
        NSColor::colorWithSRGBRed_green_blue_alpha(10.0 / 255.0, 20.0 / 255.0, 30.0 / 255.0, 1.0);

    assert_eq!(
        dump::fill_column(
            Some(NSBezelStyle::Automatic),
            Some(&bezel),
            Some(&background),
        ),
        "10,20,30,255"
    );
    assert_eq!(
        dump::fill_column(Some(NSBezelStyle::Automatic), Some(&bezel), None),
        "-"
    );
    assert_eq!(
        dump::fill_column(Some(NSBezelStyle::Push), Some(&bezel), Some(&background),),
        "210,70,30,255"
    );
}
