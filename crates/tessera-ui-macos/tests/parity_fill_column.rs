// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]

#[allow(dead_code, clippy::items_after_test_module)]
#[path = "../examples/preferences_preview/dump.rs"]
mod dump;

use objc2::rc::Retained;
use objc2_app_kit::{NSBezelStyle, NSColor};

fn color(red: u8, green: u8, blue: u8) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(
        f64::from(red) / 255.0,
        f64::from(green) / 255.0,
        f64::from(blue) / 255.0,
        1.0,
    )
}

#[test]
fn automatic_bezel_color_is_not_reported_as_painted() {
    let bezel = color(210, 70, 30);
    let background = color(10, 20, 30);

    assert_eq!(
        dump::fill_column(
            true,
            Some(NSBezelStyle::Automatic),
            Some(&bezel),
            Some(&background),
        ),
        "10,20,30,255"
    );
    assert_eq!(
        dump::fill_column(true, Some(NSBezelStyle::Automatic), Some(&bezel), None),
        "-"
    );
}

#[test]
fn bordered_push_bezel_reports_its_bezel_color() {
    let bezel = color(210, 70, 30);
    let background = color(10, 20, 30);

    assert_eq!(
        dump::fill_column(
            true,
            Some(NSBezelStyle::Push),
            Some(&bezel),
            Some(&background),
        ),
        "210,70,30,255"
    );
}

#[test]
fn unbordered_push_style_does_not_report_a_bezel_color_as_painted() {
    let bezel = color(210, 70, 30);
    let background = color(10, 20, 30);

    assert_eq!(
        dump::fill_column(
            false,
            Some(NSBezelStyle::Push),
            Some(&bezel),
            Some(&background),
        ),
        "10,20,30,255"
    );
    assert_eq!(
        dump::fill_column(false, Some(NSBezelStyle::Push), Some(&bezel), None),
        "-"
    );
}
