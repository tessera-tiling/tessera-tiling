// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn another_window_before_the_first_check_closes_the_panel() {
    let (before, panel, other) = (Some(7), Some(8), Some(9));
    assert!(should_close(None, before, panel, other));
    assert!(should_close(None, before, None, other));
}

#[test]
fn a_notification_that_keeps_the_keyboard_leaves_the_panel_open() {
    let (notification, panel) = (Some(7), Some(8));
    assert!(!should_close(None, notification, panel, notification));
    assert!(!should_close(None, notification, None, notification));
}

#[test]
fn the_panel_stays_open_during_handoff_and_closes_on_return_to_the_previous_window() {
    let (before, panel) = (Some(7), Some(8));
    assert!(!should_close(None, before, panel, None));
    assert!(!should_close(None, before, panel, panel));
    assert!(!should_close(panel, before, None, None));
    assert!(!should_close(panel, before, panel, panel));
    assert!(should_close(panel, before, None, before));
}

#[test]
fn the_panel_asks_for_the_front_of_the_window_before_it_only() {
    let (before, other) = (Some(7), Some(8));
    let mut asks = 2;
    assert!(asks_for_front(&mut asks, before, before, false));
    assert!(asks_for_front(&mut asks, before, before, false));
    assert!(!asks_for_front(&mut asks, before, before, false), "used up");

    let mut asks = FOREGROUND_CHECKS;
    assert!(!asks_for_front(&mut asks, before, other, false));
    assert!(
        !asks_for_front(&mut asks, before, before, false),
        "for good"
    );

    let mut asks = 3;
    assert!(!asks_for_front(&mut asks, before, before, true));
    assert!(!asks_for_front(&mut asks, before, None, false));
    assert_eq!(asks, 1, "each check uses one up");
    assert!(asks_for_front(&mut asks, before, before, false));
}
