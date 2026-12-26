// SPDX-License-Identifier: GPL-3.0-or-later
//! The size of the layout thumbnail beside a tray entry is a core value; a library only
//! converts the unit.

use tessera_ui::toolkit::drawn::DrawnValues;

#[test]
fn the_menu_thumbnail_is_thirty_wide_at_the_hud_aspect() {
    let menu = DrawnValues::DEFAULT.menu;
    assert!((menu.thumbnail_width - 30.0).abs() < f64::EPSILON);
    assert!((menu.thumbnail_height() - 18.75).abs() < f64::EPSILON);
}

#[test]
fn the_desktop_notice_lasts_two_and_a_half_seconds() {
    assert_eq!(DrawnValues::DEFAULT.notice.timeout_ms, 2500);
}
