// SPDX-License-Identifier: GPL-3.0-or-later
//! The user accent preferences: defaults and the `#rrggbb` reading.

use tessera_settings::{Preferences, parse_hex_rgb};

#[test]
fn a_new_profile_follows_the_system_accent() {
    let preferences = Preferences::default();
    assert!(preferences.accent_follow);
    assert_eq!(preferences.accent_color, "");
    assert_eq!(preferences.accent_override(), None);
}

#[test]
fn hex_reads_exactly_six_digits_after_a_hash_in_either_case() {
    assert_eq!(parse_hex_rgb("#336699"), Some([0x33, 0x66, 0x99]));
    assert_eq!(parse_hex_rgb("#AbCdEf"), Some([0xab, 0xcd, 0xef]));
    for bad in [
        "", "blue", "336699", "#369", "#33669", "#3366990", "#33669g", "# 36699", "#+33669",
    ] {
        assert_eq!(parse_hex_rgb(bad), None, "{bad:?}");
    }
}

#[test]
fn the_override_needs_follow_off_and_a_valid_colour_and_keeps_the_colour_otherwise() {
    let mut preferences = Preferences {
        accent_color: "#336699".to_owned(),
        ..Preferences::default()
    };
    assert_eq!(preferences.accent_override(), None, "follow on");

    preferences.accent_follow = false;
    assert_eq!(preferences.accent_override(), Some([0x33, 0x66, 0x99]));

    preferences.accent_color = "blue".to_owned();
    assert_eq!(preferences.accent_override(), None, "invalid colour");
}
